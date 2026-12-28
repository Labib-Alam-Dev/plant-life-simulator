//! Renders one picture of the game without a window, to check how it looks.
//!
//! `cargo run -p scene --example shot -- out.png view=oak hour=17 dist=12`
//!
//! Options: `size=960x540`, `seed=1`, `world=full|small|menu`, `plays=oak|pine|birch` (the player's species), `days=0` (days
//! to live before the picture), `hour=12`, `view=player|oak|pine|birch|wide`, `dist=`, `yaw=`, `pitch=`, `lift=` (metres
//! added to the focus), `rain=0..1`, `wind=` (metres a second), `under=soil|water|nitrogen|phosphorus|potassium`, `mark=1` (shows the
//! picked piece and where it would grow), `frames=` (extra frames to wait), `speed=0..4` (lets the world live on during those
//! frames, and prints how long the game's own work took in each), `blind=1` (draws only the last few frames, for true times).
//! Grown worlds are kept in `/tmp/scene-cache`, so later pictures are quick. Delete it after changing the simulation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use scene::{CameraFocus, Cover, Forest, SceneCamera, ScenePlugin};
use session::{Clock, Game, Overlay, Screen, SessionPlugin, View};
use world::{trial::Bot, DAY, Move, Outcome, Size, World as Sim, part, stage};

#[derive(Resource)]
struct Options {
    out: PathBuf,
    words: HashMap<String, String>,
}

impl Options {
    fn read() -> Self {
        let mut options = Self { out: "/tmp/shots/shot.png".into(), words: HashMap::new() };
        for word in std::env::args().skip(1) {
            match word.split_once('=') {
                Some((name, value)) => { options.words.insert(name.into(), value.into()); }
                None => options.out = word.into(),
            }
        }
        options
    }

    fn word<'a>(&'a self, name: &str, other: &'a str) -> &'a str {
        self.words.get(name).map_or(other, |w| w)
    }

    fn number(&self, name: &str) -> Option<f32> {
        self.words.get(name).map(|w| w.parse().unwrap_or_else(|_| panic!("{name} should be a number")))
    }
}

fn species(name: &str) -> Option<u32> {
    ["oak", "pine", "birch"].iter().position(|&n| n == name).map(|i| i as u32)
}

fn grown_world(options: &Options) -> Sim {
    let seed = options.number("seed").unwrap_or(1.0) as u32;
    let small = options.word("world", "full") == "small";
    let plays = options.word("plays", "oak");
    let days = options.number("days").unwrap_or(0.0) as u32;
    let cache = PathBuf::from(format!("/tmp/scene-cache/{seed}-{small}-{plays}-{days}.save"));
    if let Ok(world) = Sim::load(&cache) { return world }
    let start = Instant::now();
    let kind = species(plays).expect("plays= takes oak, pine or birch");
    let mut world = Sim::new_game(seed, kind, if small { Size::SMALL } else { Size::FULL }, |_| true).unwrap();
    // The computer player grows the plant, by the same moves as a person.
    let mut bot = Bot::new(world::species()[kind as usize].genes, seed);
    for _ in 0..days * DAY {
        world.tick();
        bot.play(&mut world);
    }
    println!("grew a world in {:.0?}", start.elapsed());
    if let Err(e) = world.save(&cache) { println!("couldn't keep it: {e}") }
    world
}

fn main() {
    let options = Options::read();
    let (wide, high) = options.word("size", "960x540").split_once('x').expect("size looks like 960x540");
    let size = UVec2::new(wide.parse().expect("a width"), high.parse().expect("a height"));
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        SessionPlugin,
        ScenePlugin,
    ));
    // Steady steps, however slowly a picture is drawn.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(33)));

    if options.word("world", "full") != "menu" {
        let mut world = grown_world(&options);
        let hour = options.number("hour").unwrap_or(12.0);
        // Lives on to just before the wanted hour, and lets the clock's fraction do the rest.
        while (world.env.tick % DAY) as f32 != hour.floor() { world.tick() }
        if let Some(rain) = options.number("rain") { world.env.rain = rain }
        if let Some(wind) = options.number("wind") { world.env.wind = wind }
        let player = world.env.player;
        let mut view = View { inspected: Some(player), ..default() };
        if let Some(overlay) = options.words.get("under") {
            view.underground = true;
            view.overlay = match overlay.as_str() {
                "water" => Overlay::Water,
                "nitrogen" => Overlay::Nitrogen,
                "phosphorus" => Overlay::Phosphorus,
                "potassium" => Overlay::Potassium,
                _ => Overlay::Soil,
            };
            // The nearest grown tree of the player's kind, to learn from.
            let me = world.plants[player as usize];
            view.inspected = (0..world.plants.len())
                .filter(|&i| i as u32 != player && world.plants[i].species == me.species && world.plants[i].stage == stage::ADULT)
                .min_by(|&a, &b| {
                    let far = |i: usize| (world.plants[i].x - me.x).hypot(world.plants[i].z - me.z);
                    far(a).total_cmp(&far(b))
                })
                .map(|i| i as u32);
        }
        if options.words.contains_key("mark") {
            let kind = if view.underground { part::ROOT } else { part::SHOOT };
            view.picked = world.live_nodes().iter().rposition(|n| n.plant == player && n.kind == kind);
            view.plan = view.picked.map(|_| Move::Extend { angle: 0.5, turn: 1.0 });
        }
        println!("{} nodes", world.env.node_count);
        app.insert_resource(Game { world, seed: 1, outcome: Outcome::Playing, revision: 0 })
            .insert_resource(view)
            .insert_resource(Clock { paused: true, speed: options.number("speed").unwrap_or(0.0) as usize, fraction: hour.fract() });
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Playing);
    }
    app.insert_resource(options)
        .add_systems(PostStartup, move |mut commands: Commands, mut images: ResMut<Assets<Image>>, camera: Single<Entity, With<SceneCamera>>| {
            let target = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
            commands.entity(*camera).insert(RenderTarget::Image(target.clone().into()));
            commands.insert_resource(Target(target));
        })
        .add_systems(PostUpdate, aim)
        .init_resource::<Work>()
        .add_systems(First, |mut work: ResMut<Work>| work.began = Some(Instant::now()))
        .add_systems(Last, shoot)
        .run();
}

#[derive(Resource)]
struct Target(Handle<Image>);

/// Time spent on each frame outside of drawing, in milliseconds.
#[derive(Resource, Default)]
struct Work {
    began: Option<Instant>,
    spent: Vec<f32>,
}

/// Points the camera where the options say, once the world is on show.
fn aim(options: Res<Options>, game: Option<Res<Game>>, mut focus: ResMut<CameraFocus>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame != 2 { return }
    if let Some(game) = game {
        let world = &game.world;
        let view = options.word("view", "player");
        let plant = match species(view) {
            // The biggest of its kind.
            Some(kind) => world.plants.iter().filter(|p| p.species == kind && p.stage == stage::ADULT)
                .max_by(|a, b| a.leaf_area.total_cmp(&b.leaf_area)),
            None => world.player(),
        };
        if view == "wide" {
            let (x, z) = (world.width() * 0.5, world.length() * 0.5);
            focus.fly_to(vec3(x, world.ground(x, z) + 2.0, z), 48.0);
            focus.to_pitch = 0.42;
        } else if let Some(p) = plant {
            println!("stage {} height {:.1} spread {:.1} leaf {:.1} shoots {} roots {} depth {:.1} root spread {:.1}",
                p.stage, p.height, p.spread, p.leaf_area, p.shoots, p.roots, p.root_depth, p.root_spread);
            focus.frame_plant(vec3(p.x, p.y, p.z), p.height);
        }
    }
    if let Some(v) = options.number("dist") { focus.to_distance = v }
    if let Some(v) = options.number("yaw") { focus.to_yaw = v }
    if let Some(v) = options.number("pitch") { focus.to_pitch = v }
    if let Some(v) = options.number("lift") { focus.to_focus.y += v }
    focus.jump();
}

/// Takes the picture once every mesh is ready, and then stops.
#[allow(clippy::too_many_arguments)]
fn shoot(
    options: Res<Options>, target: Res<Target>, forest: Res<Forest>, cover: Res<Cover>, time: Res<Time<Real>>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>, mut frames: Local<(u32, u32)>, mut commands: Commands,
    mut camera: Single<&mut Camera>, mut clock: ResMut<Clock>, mut work: ResMut<Work>,
) {
    frames.0 += 1;
    let ready = frames.1 > 0 || frames.0 > 4 && forest.is_ready() && cover.is_ready();
    // Drawing is the slow part on a computer without a graphics card, so wait with it.
    camera.is_active = ready;
    if !ready { return }
    frames.1 += 1;
    let wait = options.number("frames").unwrap_or(20.0) as u32;
    let blind = options.words.contains_key("blind") && frames.1 + 20 <= wait;
    camera.is_active = !blind;
    if options.words.contains_key("speed") {
        clock.paused = false;
        let spent = work.began.map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
        if blind || !options.words.contains_key("blind") { work.spent.push(spent) }
        // Keep to real time, as threads that build meshes do.
        if blind { std::thread::sleep(Duration::from_millis(33).saturating_sub(Duration::from_secs_f32(spent / 1000.0))) }
    }
    if frames.1 != wait { return }
    let (above, below) = forest.triangles();
    println!("frame {} at {:.0} s: {} of {} meshes in view, plant triangles {above} above and {below} below",
        frames.0, time.elapsed_secs(), meshes.iter().filter(|v| v.get()).count(), meshes.iter().count());
    if !work.spent.is_empty() {
        work.spent.sort_by(f32::total_cmp);
        let at = |share: f32| work.spent[((work.spent.len() - 1) as f32 * share) as usize];
        println!("frame work: middle {:.1} ms, 95% under {:.1} ms, worst {:.1} ms", at(0.5), at(0.95), at(1.0));
    }
    if let Some(folder) = options.out.parent() { std::fs::create_dir_all(folder).expect("the folder can be made") }
    let mut save = save_to_disk(options.out.clone());
    commands.spawn(Screenshot::image(target.0.clone())).observe(move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
        save(shot);
        exit.write(AppExit::Success);
    });
}
