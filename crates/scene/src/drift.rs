//! Small things in the air: seeds on the wind, leaves in autumn and in storms, splinters from a broken branch, rain and
//! snow. And lightning.

use std::f32::consts::TAU;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use session::{Clock, Game, Happened};
use world::{event, stage};

use crate::ambience::{Ambience, SharedBuffer};
use crate::camera::SceneCamera;
use crate::land::Land;
use crate::material::{Palette, RainMaterial};
use crate::paint::{OAK, PINE};
use crate::stage::Stage;
use crate::texture::Dice;
use crate::tree::{Surface, bead};

/// Most bits in the air at once.
const MOST: usize = 260;
/// Bits farther away than this aren't worth drawing.
const SEEN: f32 = 45.0;

/// Something light that is blown about until it lands.
#[derive(Component)]
struct Bit {
    speed: Vec3,
    spin: Vec3,
    /// How fast it falls in still air, and how readily the wind takes it.
    fall: f32,
    catch: f32,
    /// Seconds left once it lies still.
    rest: f32,
    size: f32,
    /// How many times larger than life it may be drawn from afar.
    most: f32,
    phase: f32,
}

#[derive(Component)]
struct Rain;

/// Meshes for each species.
#[derive(Resource)]
struct Bits {
    leaf: Vec<Handle<Mesh>>,
    seed: Vec<Handle<Mesh>>,
    splinter: Handle<Mesh>,
    glare: Handle<StandardMaterial>,
}

/// A bolt of lightning, and the seconds left of it.
#[derive(Component)]
struct Bolt(f32);

pub struct DriftPlugin;

impl Plugin for DriftPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare).add_systems(Update, (thunder, release, blow, show_rain, fade).chain().in_set(crate::Draw::World));
    }
}

fn prepare(shared: Res<SharedBuffer>, mut meshes: ResMut<Assets<Mesh>>, mut rains: ResMut<Assets<RainMaterial>>, mut standard: ResMut<Assets<StandardMaterial>>, mut commands: Commands) {
    let white = vec4(0.95, 0.95, 0.90, 1.0);
    let card = |wide: f32, long: f32, tile: Vec2, colour: Vec4| {
        let mut out = Surface::default();
        // Slightly folded, so that it catches the light as it turns.
        for (x, y) in [(-1.0, 0.12), (0.0, 0.0), (1.0, 0.12)] {
            for z in [0.0, 1.0] {
                let at = vec3(x * wide * 0.5, y * wide, (z - 0.5) * long);
                let normal = vec3(-x * 0.3, 1.0, 0.0).normalize();
                out.push(at, normal, [tile.x + 0.25 + x * 0.21, tile.y + 0.02 + z * 0.46], [0.0; 2], colour);
            }
        }
        out.quad([0, 1, 2, 3]);
        out.quad([2, 3, 4, 5]);
        out
    };
    let single = vec2(0.0, 0.5);
    let leaf = [(0.09, 0.10), (0.05, 0.06), (0.05, 0.06)].map(|(w, l)| meshes.add(card(w, l, single, white).mesh())).into();
    let mut acorn = Surface::default();
    bead(&mut acorn, Vec3::ZERO, Vec3::Z, vec2(0.012, 0.020), 8, vec3(0.60, 0.38, 0.16), [0.0; 2]);
    // Pine and birch seeds have papery wings. They are drawn larger than life.
    let winged = |size: f32| {
        let mut out = card(size, size * 2.4, vec2(0.5, 0.5), vec4(0.95, 0.80, 0.52, 1.0));
        bead(&mut out, Vec3::Z * size * 1.1, Vec3::Z, vec2(size * 0.35, size * 0.5), 6, vec3(0.42, 0.28, 0.15), [0.0; 2]);
        out
    };
    let seed = vec![meshes.add(acorn.mesh()), meshes.add(winged(0.020).mesh()), meshes.add(winged(0.015).mesh())];
    let mut chip = Surface::default();
    bead(&mut chip, Vec3::ZERO, Vec3::Z, vec2(0.006, 0.030), 4, vec3(0.80, 0.62, 0.40), [0.0; 2]);
    commands.insert_resource(Bits { leaf, seed, splinter: meshes.add(chip.mesh()), glare: standard.add(StandardMaterial {
        base_color: Color::linear_rgb(14.0, 16.0, 22.0),
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    }) });

    let mut dice = Dice::new(9);
    let mut streaks = Surface::default();
    for _ in 0..3600 {
        let seed = vec3(dice.roll(), dice.roll(), dice.roll());
        let corner = |out: &mut Surface, u, v| out.push(seed, Vec3::Y, [u, v], [0.0; 2], Vec4::ONE);
        let four = [corner(&mut streaks, 0.0, 0.0), corner(&mut streaks, 1.0, 0.0), corner(&mut streaks, 0.0, 1.0), corner(&mut streaks, 1.0, 1.0)];
        streaks.quad(four);
    }
    commands.spawn((
        Rain,
        Mesh3d(meshes.add(streaks.mesh())),
        MeshMaterial3d(rains.add(RainMaterial { shared: shared.0.clone() })),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn show_rain(ambience: Res<Ambience>, mut rain: Single<&mut Visibility, With<Rain>>) {
    rain.set_if_neq(if ambience.falling() > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
}

fn thunder(mut happened: MessageReader<Happened>, time: Res<Time>, mut ambience: ResMut<Ambience>, bits: Res<Bits>, mut wait: Local<f32>, mut commands: Commands) {
    *wait -= time.delta_secs();
    for Happened(e) in happened.read() {
        if e.kind == event::LIGHTNING && *wait <= 0.0 {
            *wait = 1.5;
            ambience.flash(1.0);
            strike(vec3(e.x, e.y, e.z), &bits, &mut Dice::new(e.x.to_bits() ^ e.z.to_bits()), &mut commands);
        }
    }
}

/// Puts new bits in the air when something happens, and in strong wind.
fn release(
    mut happened: MessageReader<Happened>,
    game: Option<Res<Game>>,
    clock: Res<Clock>,
    ambience: Res<Ambience>,
    bits: Res<Bits>,
    palette: Res<Palette>,
    time: Res<Time>,
    camera: Single<&Transform, With<SceneCamera>>,
    flying: Query<(), With<Bit>>,
    mut owed: Local<f32>,
    mut count: Local<u32>,
    mut commands: Commands,
) {
    let Some(game) = game else {
        happened.clear();
        return;
    };
    *count += 1;
    let mut dice = Dice::new(*count);
    let mut room = MOST.saturating_sub(flying.iter().len());
    let eye = camera.translation;
    let mut throw = |at: Vec3, mesh: &Handle<Mesh>, species: usize, push: f32, fall: f32, catch: f32, dice: &mut Dice| {
        if room == 0 || at.distance(eye) > SEEN { return }
        room -= 1;
        let any = |dice: &mut Dice| vec3(dice.range(-1.0, 1.0), dice.range(-1.0, 1.0), dice.range(-1.0, 1.0));
        let size = dice.range(0.8, 1.2);
        let most = if bits.leaf.contains(mesh) { 2.2 } else { 7.0 };
        commands.spawn((
            Bit { speed: any(dice) * push, spin: any(dice) * 5.0, fall, catch, rest: 4.0, size, most, phase: dice.range(0.0, TAU) },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(palette.leaves[species].clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(dice.range(0.0, TAU))).with_scale(Vec3::splat(size)),
            NotShadowCaster,
        ));
    };
    for Happened(e) in happened.read() {
        let Some(plant) = game.world.plants.get(e.plant as usize) else { continue };
        let species = plant.species as usize;
        let at = vec3(e.x, e.y, e.z);
        match e.kind {
            event::SEED_RELEASED => {
                let (fall, catch) = if species == OAK { (6.0, 0.05) } else if species == PINE { (0.9, 0.55) } else { (0.6, 0.75) };
                throw(at, &bits.seed[species], species, 0.2, fall, catch, &mut dice);
            }
            event::BRANCH_BROKE => {
                for k in 0..22 {
                    if k % 3 == 0 {
                        throw(at, &bits.splinter, species, 2.4, 7.0, 0.1, &mut dice);
                    } else {
                        throw(at + vec3(dice.range(-0.4, 0.4), dice.range(-0.2, 0.4), dice.range(-0.4, 0.4)), &bits.leaf[species], species, 1.6, 1.1, 0.5, &mut dice);
                    }
                }
            }
            _ => {}
        }
    }

    // Storms and hail tear leaves off, and in autumn they fall by themselves.
    let wind = ambience.wind().length();
    let (bare, turned) = (ambience.bare(), ambience.turned());
    let autumn = if turned > 0.3 && bare < 0.97 { 0.6 + 4.0 * bare * (1.0 - bare) } else { 0.0 };
    let rate = (wind - 8.0).max(0.0) * 3.0 + autumn * 14.0 + ambience.now.fall.y * 12.0;
    if rate <= 0.0 || clock.paused { return }
    *owed += rate * time.delta_secs();
    let grown = |p: &&world::Plant| matches!(p.stage, stage::SAPLING | stage::ADULT) && p.leaf_area > 1.5 && (wind > 8.5 || p.species as usize != PINE) && vec3(p.x, p.y, p.z).distance(eye) < SEEN * 0.8;
    let near: Vec<_> = game.world.plants.iter().filter(grown).collect();
    if near.is_empty() { *owed = 0.0 }
    while *owed >= 1.0 {
        *owed -= 1.0;
        let plant = near[(dice.roll() * near.len() as f32) as usize];
        let (turn, far) = (dice.range(0.0, TAU), plant.spread * dice.roll().sqrt() * 0.8);
        let at = vec3(plant.x + turn.cos() * far, plant.y + plant.height * dice.range(0.45, 0.95), plant.z + turn.sin() * far);
        throw(at, &bits.leaf[plant.species as usize], plant.species as usize, 0.5, 1.0, 0.65, &mut dice);
    }
}

/// A jagged bolt from the clouds down to a point, with a few side branches.
fn strike(to: Vec3, bits: &Bits, dice: &mut Dice, commands: &mut Commands) {
    let mut out = Surface::default();
    let mut path = |from: Vec3, to: Vec3, steps: usize, wide: f32, dice: &mut Dice| {
        let mut points = Vec::new();
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let jag = from.distance(to) * 0.032 * if k == 0 || k == steps { 0.0 } else { 1.0 };
            points.push(from.lerp(to, t) + vec3(dice.range(-jag, jag), dice.range(-jag, jag) * 0.3, dice.range(-jag, jag)));
        }
        // Two crossed ribbons, so that it shows from every side.
        for side in [Vec3::X, Vec3::Z] {
            for (k, pair) in points.windows(2).enumerate() {
                let thin = |k: usize| side * wide * (1.0 - 0.6 * k as f32 / steps as f32);
                let four = [pair[0] - thin(k), pair[0] + thin(k), pair[1] - thin(k + 1), pair[1] + thin(k + 1)]
                    .map(|at| out.push(at, Vec3::Y, [0.0; 2], [0.0; 2], Vec4::ONE));
                out.quad(four);
            }
        }
        points
    };
    let from = vec3(dice.range(-9.0, 9.0), 55.0, dice.range(-9.0, 9.0));
    let main = path(from, Vec3::ZERO, 34, 0.10, dice);
    for k in [8, 14, 20] {
        let start = main[k];
        let end = start + vec3(dice.range(-9.0, 9.0), -dice.range(6.0, 13.0), dice.range(-9.0, 9.0));
        path(start, end, 8, 0.045, dice);
    }
    commands.queue({
        let glare = bits.glare.clone();
        move |world: &mut World| {
            let mesh = world.resource_mut::<Assets<Mesh>>().add(out.mesh());
            world.spawn((Bolt(0.45), Mesh3d(mesh), MeshMaterial3d(glare), Transform::from_translation(to), NoFrustumCulling, NotShadowCaster));
        }
    });
}

fn fade(time: Res<Time>, mut bolts: Query<(Entity, &mut Bolt)>, mut commands: Commands) {
    for (entity, mut bolt) in &mut bolts {
        // Slow frames must not swallow it.
        bolt.0 -= time.delta_secs().min(0.04);
        if bolt.0 <= 0.0 { commands.entity(entity).despawn() }
    }
}

fn blow(
    time: Res<Time>, stage: Res<Stage>, ambience: Res<Ambience>, mut bits: Query<(Entity, &mut Bit, &mut Transform), Without<SceneCamera>>,
    camera: Single<&Transform, With<SceneCamera>>, mut commands: Commands,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let land: &Land = &stage.land;
    for (entity, mut bit, mut place) in &mut bits {
        // Small things are drawn larger than life from afar.
        let size = bit.size * (place.translation.distance(camera.translation) * 0.45).clamp(1.0, bit.most);
        place.scale = Vec3::splat(size);
        let ground = land.ground(place.translation.x, place.translation.z) + 0.01;
        if place.translation.y <= ground {
            place.translation.y = ground;
            bit.rest -= dt;
            // It shrinks away at the end of its rest.
            place.scale = Vec3::splat(size * (bit.rest * 2.0).clamp(0.01, 1.0));
            if bit.rest <= 0.0 { commands.entity(entity).despawn() }
            continue;
        }
        let flutter = vec3((t * 3.1 + bit.phase).sin(), (t * 4.3 + bit.phase * 2.0).sin() * 0.5, (t * 2.7 + bit.phase * 3.0).cos()) * bit.catch * 1.4;
        let goal = ambience.wind() * bit.catch + flutter - Vec3::Y * bit.fall;
        let ease = 1.0 - (-dt * 2.2).exp();
        let speed = bit.speed.lerp(goal, ease);
        bit.speed = speed;
        place.translation += speed * dt;
        place.rotation = Quat::from_scaled_axis(bit.spin * dt) * place.rotation;
        if land.beyond(place.translation.x, place.translation.z) > 25.0 { commands.entity(entity).despawn() }
    }
}
