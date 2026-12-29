//! Every sound, made in code: wind, rain, birds, crickets, clicks and chimes.
//!
//! Without an audio device Bevy never makes a sink, so nothing plays and nothing piles up.

use std::{f32::consts::TAU, sync::Arc, time::Duration};

use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source, Volume},
    prelude::*,
    ui_widgets::{SliderValue, ValueChange},
};
use session::{Game, Happened, Screen};
use world::{Outcome, event};

use crate::{actions::{Acting, Action}, facts::Facts, pages::Pages, settings::Settings};

const RATE: u32 = 22_050;

/// The volume slider of the pause menu.
#[derive(Component)]
pub struct VolumeSlider;

#[derive(Asset, TypePath)]
struct Clip {
    samples: Arc<[f32]>,
    looped: bool,
}

struct Player {
    samples: Arc<[f32]>,
    at: usize,
    looped: bool,
}

impl Iterator for Player {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.looped && self.at >= self.samples.len() { self.at = 0 }
        let sample = self.samples.get(self.at).copied();
        self.at += 1;
        sample
    }
}

impl Source for Player {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).expect("the rate is not zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        (!self.looped).then(|| Duration::from_secs_f32(self.samples.len() as f32 / RATE as f32))
    }
}

impl Decodable for Clip {
    type Decoder = Player;

    fn decoder(&self) -> Player {
        Player { samples: self.samples.clone(), at: 0, looped: self.looped }
    }
}

/// Sounds that never stop and only grow louder or softer.
#[derive(Component, Clone, Copy, PartialEq)]
enum Ambience {
    Wind,
    Rain,
    Crickets,
    Hail,
}

#[derive(Resource)]
struct Clips {
    birds: Vec<Handle<Clip>>,
    click: Handle<Clip>,
    win: Handle<Clip>,
    lose: Handle<Clip>,
    thunder: Vec<Handle<Clip>>,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Clip>()
            .add_observer(change_volume)
            .add_systems(Startup, make)
            .add_systems(Update, (blend, birds, thunders, clicks.after(Acting), chime, follow_volume));
    }
}

fn make(mut clips: ResMut<Assets<Clip>>, mut commands: Commands) {
    let mut add = |samples: Vec<f32>, looped| clips.add(Clip { samples: samples.into(), looped });
    for (kind, samples) in [(Ambience::Wind, wind()), (Ambience::Rain, rain()), (Ambience::Crickets, crickets()), (Ambience::Hail, hail())] {
        commands.spawn((kind, AudioPlayer(add(samples, true)), PlaybackSettings::LOOP.with_volume(Volume::SILENT)));
    }
    let clips = Clips {
        birds: (0..5).map(|i| add(bird(i), false)).collect(),
        click: add(click(), false),
        win: add(chimes(&[523.25, 659.25, 783.99, 1046.5], 0.16), false),
        lose: add(chimes(&[440.0, 349.23, 293.66], 0.38), false),
        thunder: (0..3).map(|i| add(thunder(i), false)).collect(),
    };
    commands.insert_resource(clips);
}

/// Halfway up the slider should sound half as loud, which takes a quarter of the power.
fn master(settings: &Settings) -> f32 {
    if settings.muted { 0.0 } else { settings.volume * settings.volume }
}

/// Moves each ambient sound towards what the weather asks for.
fn blend(
    time: Res<Time<Real>>,
    facts: Res<Facts>,
    pages: Res<Pages>,
    settings: Res<Settings>,
    mut sounds: Query<(&Ambience, &mut AudioSink)>,
    mut levels: Local<[f32; 4]>,
) {
    let playing = facts.outcome.is_some();
    // Night falls every second at the highest speed, so changes have to be slow.
    let ease = 1.0 - (-time.delta_secs() / 0.9).exp();
    let hush = if pages.is_open() { 0.4 } else { 1.0 };
    for (kind, mut sink) in &mut sounds {
        let wanted = match kind {
            _ if !playing => if *kind == Ambience::Wind { 0.16 } else { 0.0 },
            Ambience::Wind => (0.06 + facts.env.wind * 0.055).min(0.95),
            Ambience::Rain => facts.env.rain * 0.5,
            Ambience::Hail => facts.env.hail * 0.4,
            Ambience::Crickets => if facts.env.rain > 0.0 || facts.env.wind > 7.5 || facts.env.temperature < 11.0 { 0.0 } else { (0.12 - facts.env.daylight).max(0.0) * 1.1 },
        };
        let level = &mut levels[*kind as usize];
        *level += (wanted * hush - *level) * ease;
        sink.set_volume(Volume::Linear(*level * master(&settings)));
        // Strong wind is also higher.
        if *kind == Ambience::Wind { sink.set_speed(0.85 + level.min(1.0) * 0.5) }
    }
}

/// Plays a clip once, if there is something to play it on.
fn play(commands: &mut Commands, sinks: &Query<(), With<AudioSink>>, clip: &Handle<Clip>, volume: f32) {
    if sinks.is_empty() || volume <= 0.001 { return }
    commands.spawn((AudioPlayer(clip.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume))));
}

fn birds(
    time: Res<Time<Real>>,
    facts: Res<Facts>,
    pages: Res<Pages>,
    settings: Res<Settings>,
    clips: Res<Clips>,
    sinks: Query<(), With<AudioSink>>,
    mut wait: Local<f32>,
    mut turn: Local<u32>,
    mut commands: Commands,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 { return }
    *turn += 1;
    let mut noise = Noise(*turn);
    let env = &facts.env;
    // They sing most in spring, and hardly at all in the cold.
    let quiet = match env.season { s if s < 1.2 => 1.0, s if s < 2.0 => 1.6, s if s < 3.0 => 2.5, _ => 5.0 };
    *wait = (1.5 + 6.0 * noise.next().abs()) * quiet;
    if facts.outcome.is_none() || pages.is_open() || env.daylight < 0.2 || env.rain + env.snow > 0.0 || env.wind > 7.5 || env.fog > 0.5 { return }
    let which = (noise.next().abs() * clips.birds.len() as f32) as usize % clips.birds.len();
    play(&mut commands, &sinks, &clips.birds[which], (0.05 + 0.10 * noise.next().abs()) * master(&settings));
}

/// A crack for lightning that strikes nearby, and rumbling far away while a thunderstorm lasts.
fn thunders(
    time: Res<Time<Real>>,
    mut happened: MessageReader<Happened>,
    facts: Res<Facts>,
    pages: Res<Pages>,
    settings: Res<Settings>,
    clips: Res<Clips>,
    sinks: Query<(), With<AudioSink>>,
    mut wait: Local<f32>,
    mut turn: Local<u32>,
    mut commands: Commands,
) {
    *wait -= time.delta_secs();
    let struck = happened.read().any(|Happened(e)| e.kind == event::LIGHTNING);
    if facts.outcome.is_none() || pages.is_open() || *wait > 0.0 { return }
    if struck {
        *wait = 2.5;
        play(&mut commands, &sinks, &clips.thunder[0], 0.7 * master(&settings));
    } else if facts.env.thunder > 0.2 {
        *turn += 1;
        *wait = 5.0 + 6.0 * Noise(*turn).next().abs();
        play(&mut commands, &sinks, &clips.thunder[1 + (*turn % 2) as usize], 0.45 * facts.env.thunder * master(&settings));
    }
}

fn clicks(mut actions: MessageReader<Action>, settings: Res<Settings>, clips: Res<Clips>, sinks: Query<(), With<AudioSink>>, mut commands: Commands) {
    if actions.read().last().is_some() { play(&mut commands, &sinks, &clips.click, 0.35 * master(&settings)); }
}

fn chime(
    game: Option<Res<Game>>,
    screen: Res<State<Screen>>,
    settings: Res<Settings>,
    clips: Res<Clips>,
    sinks: Query<(), With<AudioSink>>,
    mut before: Local<Option<Outcome>>,
    mut commands: Commands,
) {
    let now = game.filter(|_| *screen.get() == Screen::Playing).map(|g| g.outcome);
    if *before == Some(Outcome::Playing) {
        match now {
            Some(Outcome::Won) => play(&mut commands, &sinks, &clips.win, 0.5 * master(&settings)),
            Some(Outcome::Lost) => play(&mut commands, &sinks, &clips.lose, 0.5 * master(&settings)),
            _ => {}
        }
    }
    *before = now;
}

fn change_volume(change: On<ValueChange<f32>>, sliders: Query<(), With<VolumeSlider>>, mut settings: ResMut<Settings>) {
    if !sliders.contains(change.source) { return }
    settings.volume = change.value;
    settings.muted = false;
}

fn follow_volume(settings: Res<Settings>, sliders: Query<(Entity, &SliderValue), With<VolumeSlider>>, mut commands: Commands) {
    for (entity, value) in &sliders {
        if value.0 != settings.volume { commands.entity(entity).insert(SliderValue(settings.volume)); }
    }
}

/// Repeatable noise from -1 to 1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mixed = (self.0 ^ (self.0 >> 15)).wrapping_mul(0x2C1B_3C6D);
        ((mixed ^ (mixed >> 12)) >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

fn seconds(s: f32) -> usize {
    (s * RATE as f32) as usize
}

/// Makes `length` seconds that repeat without a seam, by fading the overlap into the start.
fn seamless(length: f32, mut sample: impl FnMut(f32) -> f32) -> Vec<f32> {
    let (whole, fade) = (seconds(length), seconds(0.5));
    let mut out: Vec<f32> = (0..whole + fade).map(|i| sample(i as f32 / RATE as f32)).collect();
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        // Noise keeps its loudness when the squares add up to one.
        out[i] = out[i] * t.sqrt() + out[whole + i] * (1.0 - t).sqrt();
    }
    out.truncate(whole);
    out
}

fn wind() -> Vec<f32> {
    let mut noise = Noise(11);
    let (mut a, mut b, mut rumble) = (0.0, 0.0, 0.0);
    let length = 12.0;
    seamless(length, |t| {
        let turn = t / length * TAU;
        let gust = 0.65 + 0.2 * (turn * 2.0).sin() + 0.15 * (turn * 5.0 + 1.0).sin();
        let white = noise.next();
        // Two low-pass filters in a row, opened further by each gust.
        let open = 0.035 + 0.06 * gust;
        a += (white - a) * open;
        b += (a - b) * open;
        rumble += (white - rumble) * 0.008;
        (b * 3.2 + rumble * 2.0) * gust
    })
}

fn rain() -> Vec<f32> {
    let mut noise = Noise(23);
    let (mut low, mut drop, mut pitch, mut turn) = (0.0, 0.0, 3000.0, 0.0f32);
    seamless(6.0, |_| {
        let white = noise.next();
        low += (white - low) * 0.35;
        if noise.next() > 0.9975 {
            drop = 0.25 + 0.25 * noise.next().abs();
            pitch = 1800.0 + 2200.0 * noise.next().abs();
        }
        drop *= 0.992;
        turn = (turn + pitch / RATE as f32).fract();
        (white - low) * 0.22 + low * 0.10 + (turn * TAU).sin() * drop * 0.35
    })
}

/// Hard little knocks on leaves and ground.
fn hail() -> Vec<f32> {
    let mut noise = Noise(57);
    let (mut knock, mut pitch, mut turn) = (0.0, 900.0, 0.0f32);
    seamless(5.0, |_| {
        if noise.next() > 0.9955 {
            knock = 0.3 + 0.6 * noise.next().abs();
            pitch = 500.0 + 1300.0 * noise.next().abs();
        }
        knock *= 0.985;
        turn = (turn + pitch / RATE as f32).fract();
        (turn * TAU).sin() * knock * 0.6 + noise.next() * knock * 0.5
    })
}

/// The first is a crack close by, the others roll far away.
fn thunder(kind: u32) -> Vec<f32> {
    let mut noise = Noise(301 + kind * 13);
    let length = 4.5;
    let (mut low, mut deep) = (0.0, 0.0);
    (0..seconds(length)).map(|i| {
        let t = i as f32 / RATE as f32;
        let white = noise.next();
        low += (white - low) * if kind == 0 { 0.10 } else { 0.035 };
        deep += (low - deep) * 0.05;
        let roll = 0.55 + 0.45 * (t * (3.1 + kind as f32 * 0.7) + 1.5 * (t * 1.3).sin()).sin();
        let swell = if kind == 0 { (t * 60.0).min(1.0) } else { (t * 1.6).min(1.0) };
        let crack = if kind == 0 { (white - low) * (-t * 9.0).exp() * 0.5 } else { 0.0 };
        (deep * 7.0 * roll + low * if kind == 0 { 1.4 * (-t * 3.0).exp() } else { 0.0 } + crack) * swell * (-t * 0.8).exp() * ((length - t) * 2.0).min(1.0)
    }).map(|s| s.clamp(-1.0, 1.0)).collect()
}

fn crickets() -> Vec<f32> {
    // Each one sings bursts of pulses. All of them fit a whole number of times into the loop.
    let singers = [(4300.0, 0.5, 0.0, 0.55), (4720.0, 0.8, 0.27, 0.35), (3980.0, 1.0, 0.61, 0.25)];
    seamless(8.0, |t| singers.iter().map(|&(pitch, every, late, loud)| {
        let into = (t + late) % every;
        if into > 0.21 { return 0.0 }
        let pulse = (into / 0.03 * std::f32::consts::PI).sin().abs().powi(2);
        (t * pitch * TAU).sin() * pulse * loud
    }).sum())
}

/// A short phrase of whistles.
fn bird(kind: u32) -> Vec<f32> {
    let mut noise = Noise(100 + kind * 37);
    let notes = 2 + kind % 4;
    let base = 2300.0 + 350.0 * kind as f32;
    let mut out = Vec::new();
    for _ in 0..notes {
        let (from, to) = (base * (1.0 + 0.25 * noise.next()), base * (1.0 + 0.35 * noise.next()));
        let length = 0.07 + 0.08 * noise.next().abs();
        let count = seconds(length);
        let mut turn = 0.0f32;
        for i in 0..count {
            let t = i as f32 / count as f32;
            turn += (from + (to - from) * t + 60.0 * (t * 40.0).sin()) / RATE as f32;
            out.push((turn * TAU).sin() * (t * std::f32::consts::PI).sin().powi(2) * 0.8);
        }
        out.extend(std::iter::repeat_n(0.0, seconds(0.04 + 0.07 * noise.next().abs())));
    }
    out
}

/// Like a knock on wood.
fn click() -> Vec<f32> {
    (0..seconds(0.06)).map(|i| {
        let t = i as f32 / RATE as f32;
        ((t * 620.0 * TAU).sin() + 0.4 * (t * 1510.0 * TAU).sin()) * (-t * 95.0).exp() * (t * 1500.0).min(1.0) * 0.6
    }).collect()
}

/// Bell notes, one after the other, that ring into each other.
fn chimes(notes: &[f32], apart: f32) -> Vec<f32> {
    let ring = 2.2;
    let mut out = vec![0.0; seconds(notes.len() as f32 * apart + ring)];
    for (n, pitch) in notes.iter().enumerate() {
        for (i, sample) in out[seconds(n as f32 * apart)..].iter_mut().take(seconds(ring)).enumerate() {
            let t = i as f32 / RATE as f32;
            let tone = (t * pitch * TAU).sin() + 0.35 * (t * pitch * 2.0 * TAU).sin() * (-t * 3.0).exp();
            // The last stretch fades to nothing, so that it doesn't end in a click.
            *sample += tone * (-t * 2.2).exp() * (t * 200.0).min(1.0) * ((ring - t) * 4.0).min(1.0) * 0.3;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_and_never_clips() {
        let mut all = vec![hail(), thunder(0), thunder(1), thunder(2), wind(), rain(), crickets(), click(), chimes(&[523.25, 659.25, 783.99, 1046.5], 0.16)];
        all.extend((0..5).map(bird));
        for (i, clip) in all.iter().enumerate() {
            let peak = clip.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            assert!((0.1..=1.2).contains(&peak), "sound {i} peaks at {peak}");
        }
    }

    #[test]
    fn loops_have_no_seam() {
        for clip in [wind(), crickets()] {
            let steps = clip.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!((clip[0] - clip[clip.len() - 1]).abs() <= steps * 1.5);
        }
    }
}
