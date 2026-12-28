//! Plays the real game in a window, visits several views, and prints how fast each one ran.
//!
//! `cargo run --release --example tour -- [folder for pictures] [seed]`

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::{PresentMode, WindowResolution};
use scene::{CameraFocus, Cover, Forest};
use session::{Clock, Command, Game, Overlay, Screen, View};
use world::{part, stage};

/// Name, species to look at (none for the player's plant), metres away, hour, speed, underground.
type Stop = (&'static str, Option<u32>, f32, u32, usize, bool);

const STOPS: [Stop; 8] = [
    ("player", None, 2.5, 11, 0, false),
    ("oak", Some(0), 14.0, 13, 0, false),
    ("pine", Some(1), 14.0, 15, 0, false),
    ("birch", Some(2), 18.0, 10, 0, false),
    ("overview", Some(1), 55.0, 12, 0, false),
    ("night", Some(2), 16.0, 23, 0, false),
    ("fastest", Some(0), 40.0, 12, 5, false),
    ("roots", Some(0), 14.0, 13, 0, true),
];
const SETTLE: f32 = 4.0;
const SAVE: f32 = 1.5;
const MEASURE: f32 = 6.0;

#[derive(Resource)]
struct Tour {
    folder: PathBuf,
    stop: usize,
    clock: f32,
    arrived: bool,
    shot: bool,
    frames: Vec<f32>,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().unwrap_or_else(|| "tour".into()));
    std::fs::create_dir_all(&folder).expect("the picture folder can be made");
    let seed = args.next().and_then(|a| a.parse().ok()).unwrap_or(3);
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Plant Life Simulator, speed test".into(),
                resolution: WindowResolution::new(1920, 1080).with_scale_factor_override(1.0),
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((session::SessionPlugin, scene::ScenePlugin, hud::HudPlugin))
        .insert_resource(Tour { folder, stop: 0, clock: 0.0, arrived: false, shot: false, frames: Vec::new() })
        .add_systems(Startup, move |mut orders: MessageWriter<Command>| {
            orders.write(Command::Start { seed, species: 0 });
        })
        .add_systems(Update, visit.run_if(in_state(Screen::Playing)))
        .run();
}

#[expect(clippy::too_many_arguments, reason = "a Bevy system lists what it uses")]
fn visit(
    time: Res<Time<Real>>,
    ready: (Res<Forest>, Res<Cover>),
    mut tour: ResMut<Tour>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
    mut view: ResMut<View>,
    mut camera: ResMut<CameraFocus>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(&(name, species, distance, hour, speed, under)) = STOPS.get(tour.stop) else {
        exit.write(AppExit::Success);
        return;
    };
    if !tour.arrived {
        while game.world.env.tick % 24 != hour { game.world.tick() }
        game.revision += 1;
        let player = game.world.env.player as usize;
        let index = species.and_then(|k| {
            (0..game.world.plants.len())
                .filter(|&i| game.world.plants[i].species == k && game.world.plants[i].stage == stage::ADULT)
                .max_by(|&a, &b| game.world.plants[a].leaf_area.total_cmp(&game.world.plants[b].leaf_area))
        });
        let plant = game.world.plants[index.unwrap_or(player)];
        camera.fly_to(vec3(plant.x, plant.y + plant.height * 0.45, plant.z), distance);
        camera.jump();
        // The hour stays put until the picture is taken. The sky fades in from the hour before until `fraction` is 1.
        *clock = Clock { speed, paused: true, fraction: 1.0 };
        view.underground = under;
        view.overlay = Overlay::Soil;
        view.inspected = Some(index.unwrap_or(player) as u32);
        (tour.arrived, tour.shot, tour.clock) = (true, false, 0.0);
        tour.frames.clear();
        return;
    }
    // Wait until everything in the new place has been built.
    if tour.clock == 0.0 && !(ready.0.is_ready() && ready.1.is_ready()) { return }
    tour.clock += time.delta_secs();
    if tour.clock < SETTLE { return }
    if !tour.shot {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(tour.folder.join(format!("{name}.png"))));
        tour.shot = true;
    }
    // Saving the picture must not count as a slow frame.
    if tour.clock < SETTLE + SAVE { return }
    clock.paused = false;
    tour.frames.push(time.delta_secs() * 1000.0);
    if tour.clock < SETTLE + SAVE + MEASURE { return }
    tour.frames.sort_by(f32::total_cmp);
    let count = tour.frames.len();
    let at = |share: f32| tour.frames[((count - 1) as f32 * share) as usize];
    let nodes = game.world.live_nodes().iter().filter(|n| n.kind != part::REMOVED).count();
    println!(
        "{name:9} middle {:5.1} ms ({:3.0} fps)  slowest 1% {:5.1} ms  worst {:5.1} ms  {nodes} pieces, triangles {:?}",
        at(0.5), 1000.0 / at(0.5), at(0.99), at(1.0), ready.0.triangles(),
    );
    tour.stop += 1;
    tour.arrived = false;
}
