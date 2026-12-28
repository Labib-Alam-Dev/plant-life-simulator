//! One game in progress. The scene draws it and the interface controls it, and neither depends on the other.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}};

use bevy::prelude::*;
use world::{Event as WorldEvent, Move, Outcome, Size, World, trial::Bot};

/// Real seconds for one tick (an hour of world time) at normal speed, so that a day lasts five minutes.
pub const TICK_SECONDS: f32 = 300.0 / world::DAY as f32;
pub const SPEEDS: [f32; 6] = [1.0, 2.0, 5.0, 10.0, 25.0, 50.0];

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Menu,
    /// The forest is growing in the background. `Loading::day` says how far it is.
    Growing,
    Playing,
}

/// The world being played. It exists only in `Screen::Playing`.
#[derive(Resource)]
pub struct Game {
    pub world: World,
    pub seed: u32,
    /// Stays `Playing` until the end, and then stays won or lost even if the player keeps watching.
    pub outcome: Outcome,
    /// Goes up with every tick.
    pub revision: u64,
}

#[derive(Resource)]
pub struct Clock {
    pub paused: bool,
    /// Index into `SPEEDS`.
    pub speed: usize,
    /// 0 to 1: how far real time is between the last tick and the next. For smooth motion of the sun.
    pub fraction: f32,
}

impl Default for Clock {
    fn default() -> Self {
        Self { paused: false, speed: 0, fraction: 0.0 }
    }
}

/// While this exists, time stands still on its own and something else moves the world on, such as the film recorder.
#[derive(Resource)]
pub struct Conducted;

/// Auto mode: a computer player makes the moves, growing the plant the way the mature trees of its species grow. The
/// player can still make moves too. Every game starts with it off.
#[derive(Resource, Default)]
pub struct Auto {
    pub on: bool,
    /// Takes the plant over as it finds it when the mode goes on.
    player: Option<Bot>,
}

/// What the underground view colours the soil by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    Soil,
    Water,
    Nitrogen,
    Phosphorus,
    Potassium,
}

/// Choosing points of the grid for the picked node to grow to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aim {
    /// One point for every free fork, instead of just one.
    pub split: bool,
    /// Every cell that can be chosen, and whether there is enough to pay for it.
    pub points: Vec<(usize, bool)>,
    /// Cells chosen so far.
    pub chosen: Vec<usize>,
    /// The cell under the mouse.
    pub over: Option<usize>,
    /// Goes up whenever the points or the choice change.
    pub version: u32,
}

/// How the player is looking at the world.
#[derive(Resource, Default)]
pub struct View {
    /// Cuts the ground away so roots and soil show.
    pub underground: bool,
    pub overlay: Overlay,
    /// The plant being inspected, usually the player's or a mature tree to learn from.
    pub inspected: Option<u32>,
    /// The piece of the player's plant that is picked, as an index into the world's nodes.
    pub picked: Option<usize>,
    /// The move that is about to be made with it. The scene shows where it would grow.
    pub plan: Option<Move>,
    /// The player is choosing the points that new growth goes to.
    pub aim: Option<Aim>,
    /// The point of the grid that the mouse is over, as an index into the world's cells.
    pub pointed: Option<usize>,
}

/// Sent once for everything that happened in a tick.
#[derive(Message, Clone, Copy)]
pub struct Happened(pub WorldEvent);

#[derive(Message, Clone, Debug)]
pub enum Command {
    Start { seed: u32, species: u32 },
    Load,
    Save,
    Leave,
}

/// Short messages for the player, such as "Saved".
#[derive(Message, Clone, Debug)]
pub struct Notice(pub String);

#[derive(Resource)]
pub struct Loading {
    day: Arc<AtomicU32>,
    result: Arc<Mutex<Option<World>>>,
    seed: u32,
}

impl Loading {
    /// Days that the forest has grown so far.
    pub fn day(&self) -> u32 {
        self.day.load(Ordering::Relaxed)
    }
}

pub fn save_path() -> PathBuf {
    let home = if cfg!(windows) { std::env::var_os("LOCALAPPDATA") } else { std::env::var_os("HOME") };
    home.map(PathBuf::from).unwrap_or_default().join("plant-life-simulator").join("game.save")
}

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Screen>()
            .init_resource::<Clock>()
            .init_resource::<View>()
            .init_resource::<Auto>()
            .add_message::<Happened>()
            .add_message::<Command>()
            .add_message::<Notice>()
            .add_systems(PreUpdate, commands)
            .add_systems(Update, finish_growing.run_if(in_state(Screen::Growing)))
            .add_systems(Update, advance.run_if(resource_exists::<Game>.and_then(not(resource_exists::<Conducted>))));
    }
}

fn begin(commands: &mut Commands, world: World, seed: u32) {
    let player = world.env.player;
    let outcome = world.outcome();
    commands.insert_resource(Game { world, seed, outcome, revision: 0 });
    commands.insert_resource(Clock::default());
    commands.insert_resource(Auto::default());
    commands.insert_resource(View { inspected: Some(player), ..default() });
}

fn commands(
    mut orders: MessageReader<Command>,
    mut notices: MessageWriter<Notice>,
    mut next: ResMut<NextState<Screen>>,
    game: Option<Res<Game>>,
    mut commands: Commands,
) {
    for order in orders.read() {
        match order {
            Command::Start { seed, species } => {
                let loading = Loading { day: default(), result: default(), seed: *seed };
                let (day, result, seed, species) = (Arc::downgrade(&loading.day), loading.result.clone(), *seed, *species);
                std::thread::spawn(move || {
                    // Dropping `Loading` stops the work.
                    let hear = |now| day.upgrade().map(|slot| slot.store(now, Ordering::Relaxed)).is_some();
                    *result.lock().unwrap() = World::new_game(seed, species, Size::FULL, hear);
                });
                commands.insert_resource(loading);
                commands.remove_resource::<Game>();
                next.set(Screen::Growing);
            }
            Command::Load => match World::load(&save_path()) {
                Ok(world) => {
                    let seed = world.env.seed;
                    begin(&mut commands, world, seed);
                    next.set(Screen::Playing);
                }
                Err(e) => { notices.write(Notice(format!("Couldn't load: {e}"))); }
            },
            Command::Save => if let Some(game) = &game {
                let text = match game.world.save(&save_path()) {
                    Ok(()) => "Game saved".into(),
                    Err(e) => format!("Couldn't save: {e}"),
                };
                notices.write(Notice(text));
            },
            Command::Leave => {
                commands.remove_resource::<Loading>();
                commands.remove_resource::<Game>();
                next.set(Screen::Menu);
            }
        }
    }
}

fn finish_growing(loading: Res<Loading>, mut next: ResMut<NextState<Screen>>, mut commands: Commands) {
    if let Some(world) = loading.result.lock().unwrap().take() {
        begin(&mut commands, world, loading.seed);
        commands.remove_resource::<Loading>();
        next.set(Screen::Playing);
    }
}

fn advance(
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut auto: ResMut<Auto>,
    mut happened: MessageWriter<Happened>,
) {
    if !auto.on && auto.player.is_some() { auto.player = None }
    if clock.paused { return }
    clock.fraction += time.delta_secs() * SPEEDS[clock.speed] / TICK_SECONDS;
    // At most two ticks a frame: on a slow computer the world runs slower instead of freezing.
    let mut left = 2;
    while clock.fraction >= 1.0 && left > 0 {
        clock.fraction -= 1.0;
        left -= 1;
        let packs = game.world.env.packs;
        let picked = view.picked.and_then(|i| game.world.nodes.get(i).copied());
        game.world.tick();
        game.revision += 1;
        for &event in game.world.recent_events() { happened.write(Happened(event)); }
        // Packing moves nodes, so find the picked one again by its place.
        if game.world.env.packs != packs && let Some(old) = picked {
            view.picked = game.world.live_nodes().iter().position(|n| n.plant == old.plant && n.born == old.born && n.x == old.x && n.y == old.y && n.z == old.z);
        }
        if let Some(i) = view.picked && game.world.nodes[i].kind == world::part::REMOVED { view.picked = None }
        if game.outcome == Outcome::Playing {
            game.outcome = game.world.outcome();
            if game.outcome != Outcome::Playing { clock.paused = true; break }
        }
        if auto.on {
            if auto.player.is_none() { auto.player = Bot::take_over(&game.world) }
            if let Some(bot) = &mut auto.player { bot.play(&mut game.world) }
        }
    }
    clock.fraction = clock.fraction.min(1.0);
}
