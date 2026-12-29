//! Opens a screen with a grown world, saves a picture of it and exits.
//!
//! `cargo run -p hud --example shot -- <screen> <width> <height> <file.png> [hour=11] [day=25] [look=snow] [real] [bright]`
//! `day` is how many days the plant has lived, and the game starts in spring: 25 is autumn and 33 winter. `look` is the weather:
//! clear, rain, snow, thunder or fog.
//! Without `real` the plants are lines on plain land, dark or `bright`, because the real scene takes minutes to draw on
//! a computer without a graphics card.
//! It draws into an image, so it needs no display. Worlds are kept in /tmp/hud-worlds. Set HOME to an empty folder, so that your own
//! settings and save stay out of it.

use std::time::Duration;

use bevy::{
    app::ScheduleRunnerPlugin,
    asset::RenderAssetUsages,
    camera::{NormalizedRenderTarget, RenderTarget},
    input::{ButtonState, keyboard::{Key, KeyboardInput}, mouse::MouseButtonInput},
    mesh::{Indices, PrimitiveTopology},
    picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput},
    prelude::*,
    render::render_resource::TextureFormat,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{ExitCondition, PrimaryWindow, WindowResolution},
    winit::WinitPlugin,
};
use hud::{Action, HudPlugin, Page};
use scene::{CameraFocus, Cut, Forest, PointerOnPanel, SceneCamera, ScenePlugin};
use session::{Clock, Command, Game, Happened, Overlay, Screen, SessionPlugin, View};
use world::{trial::Bot, DAY, Genes, NONE, Outcome, Size, World, event, part, species, stage};

/// One step on the way to the picture. Each takes a few frames.
#[derive(Clone, Copy, Debug)]
enum Do {
    Act(Action),
    /// Moves the pointer to a place in a 1280 by 720 window.
    Point(f32, f32),
    /// Moves the pointer onto the middle piece of the player's shoots or roots.
    PointAtPlant(u32),
    PointAtTree,
    /// Moves the pointer onto the nearest patch below the player's plant.
    PointAtPatch,
    /// Moves the pointer onto one of the points that can be chosen, counted from the farthest.
    PointAtReach(usize),
    Press,
    Release,
    Tap(KeyCode),
    Wait(u32),
    /// Waits until the other plants' roots show through the soil.
    Flash,
    /// Waits until they don't.
    Quiet,
    /// Moves the world on by hours.
    Hours(u32),
    Change(fn(&mut Game, &mut View)),
    /// Looks up into the trees from near the ground.
    Low,
    /// Lightning strikes behind the player's plant.
    Bolt,
    /// Prints what the player's plant and view are set to.
    Report,
}

#[derive(Resource)]
struct Script {
    steps: Vec<Do>,
    wait: u32,
    file: String,
    shot: bool,
}

struct Scene {
    species: u32,
    days: u32,
    /// The computer grows the plant like the trees of its species, or else by even genes.
    good: bool,
    steps: Vec<Do>,
}

fn scene(name: &str) -> Option<Scene> {
    use Do::*;
    let game = |species, days, good, steps: &[Do]| Some(Scene { species, days, good, steps: steps.to_vec() });
    let skip = Act(Action::GuideSkip);
    match name {
        "guide" => game(1, 0, false, &[Wait(4)]),
        "guide2" => game(1, 0, false, &[Act(Action::GuideNext), Act(Action::FindTeacher), Act(Action::Underground), Wait(10)]),
        "young" => game(1, 9, false, &[skip, Wait(10)]),
        "sky" => game(1, 25, true, &[skip, Wait(10)]),
        "bolt" => game(0, 55, true, &[skip, Wait(10), Low, Wait(12), Bolt]),
        "low" => game(0, 25, true, &[skip, Low, Wait(14)]),
        "play" => game(1, 45, true, &[skip, Hours(4), Wait(10)]),
        "inspect" => game(1, 45, false, &[skip, Act(Action::FindTeacher), Wait(14)]),
        "oak" => game(0, 40, false, &[skip, Act(Action::FindTeacher), Act(Action::Underground), Wait(14)]),
        "worst" => game(0, 9, false, &[skip, Act(Action::FindTeacher), Act(Action::Underground), Wait(14)]),
        // A plant that is watched from its seed on.
        "raised" => game(0, 0, true, &[skip, Hours(20), Wait(14), Change(|g, _| raise(g, 12)), Wait(16)]),
        "other" => game(1, 45, true, &[skip, Change(|g, v| v.inspected = g.world.plants.iter().position(|p| p.is_alive() && p.species != 1).map(|i| i as u32)), Wait(14)]),
        "water" => game(1, 45, false, &[skip, Act(Action::FindTeacher), Act(Action::Show(Overlay::Water)), Wait(10)]),
        "soil" => game(1, 45, false, &[skip, Act(Action::Show(Overlay::Soil)), Wait(10)]),
        "pick" => game(1, 45, true, &[skip, PointAtPlant(part::SHOOT), Press, Release, Wait(10)]),
        "cut" => game(1, 45, true, &[skip, Change(|g, v| v.picked = low_shoot(&g.world)), Act(Action::Cut), Wait(10)]),
        "roots" => game(1, 45, true, &[skip, Act(Action::Underground), PointAtPlant(part::ROOT), Press, Release, Wait(10)]),
        "patch" => game(1, 45, true, &[skip, Act(Action::Underground), Wait(8), PointAtPatch, Wait(10)]),
        "buy" => game(1, 0, true, &[skip, Hours(30), Act(Action::Underground), Act(Action::NextEnd), Report, Tap(KeyCode::KeyG), Wait(30), PointAtReach(3), Report, Press, Release, Report,
            Hours(4), Change(|g, _| g.world.player_mut().unwrap().water = 0.3), Tap(KeyCode::KeyU), Report, Tap(KeyCode::KeyB), Wait(30), PointAtReach(3), Press, Release, Report, PointAtReach(5), Press, Release, Report, Hours(4), Wait(10)]),
        "reach" => game(1, 0, true, &[skip, Hours(30), Act(Action::Underground), Act(Action::NextEnd), Act(Action::Extend), Wait(60), PointAtReach(2), Wait(10)]),
        "reach2" => game(1, 45, true, &[skip, Act(Action::Underground), Act(Action::NextEnd), Act(Action::Upgrade), Act(Action::Upgrade), Act(Action::Split), Wait(60),
            PointAtReach(1), Press, Release, PointAtReach(4), Wait(10), Report]),
        "reach3" => game(1, 20, true, &[skip, Act(Action::NextEnd), Act(Action::Extend), Wait(60), PointAtReach(2), Wait(10), Report]),
        "seed" => game(1, 0, true, &[skip, Hours(14), Act(Action::Underground), Wait(10)]),
        "cutaway" => game(1, 45, true, &[skip, Act(Action::Underground), Wait(14)]),
        "turned" => game(1, 45, true, &[skip, Act(Action::Underground), Wait(10), Act(Action::TurnCut(5.0)), Wait(14)]),
        "teacher" => game(0, 40, true, &[skip, Act(Action::FindTeacher), Act(Action::Underground), Wait(14)]),
        "layers" => game(0, 40, true, &[skip, Act(Action::Underground), Wait(14), Quiet]),
        "flash2" => game(0, 40, true, &[skip, Act(Action::Underground), Wait(14), Flash]),
        "flash" => game(1, 45, true, &[skip, Act(Action::Underground), Wait(14), Flash]),
        "back" => game(1, 45, true, &[skip, Act(Action::Underground), Wait(10), Act(Action::TurnCut(5.0)), Act(Action::NextEnd), Wait(10), Act(Action::Unpick), Act(Action::Underground), Wait(14)]),
        "auto" => game(1, 0, true, &[skip, Act(Action::Auto), Act(Action::Speed(5)), Wait(250), Report, Act(Action::Pause), Wait(6)]),
        "tip" => game(1, 45, true, &[skip, Point(200.0, 480.0), Wait(12)]),
        "tip2" => game(1, 45, true, &[skip, Point(1225.0, 690.0), Wait(12)]),
        "danger" => game(1, 30, true, &[skip, Change(|g, _| { let p = g.world.player_mut().unwrap(); p.sugar = 0.0; p.health = 0.44; p.leaf_area = 0.0; p.light_ok = 0.2; for n in &mut g.world.nodes { if n.plant == g.world.env.player { n.leaf = 0.0 } } }), Hours(2), Wait(4)]),
        "feed" => game(1, 45, true, &[skip, Change(|g, _| g.world.env.established = 3), Act(Action::Save), Wait(4)]),
        "pause" => game(1, 45, true, &[skip, Tap(KeyCode::Escape), Wait(4)]),
        "pause-keys" => game(1, 45, true, &[skip, Tap(KeyCode::Escape), Tap(KeyCode::Tab), Tap(KeyCode::Tab), Tap(KeyCode::Tab), Tap(KeyCode::Enter), Wait(2), Tap(KeyCode::Tab), Wait(4)]),
        "help" => game(1, 45, true, &[skip, Tap(KeyCode::KeyH), Wait(4)]),
        "won" => game(1, 45, true, &[skip, Change(|g, _| { g.world.env.established = 10; g.world.player_mut().unwrap().seeds = 41; g.outcome = Outcome::Won }), Wait(4)]),
        "lost" => game(1, 45, false, &[skip, Change(|g, _| { let now = g.world.env.tick; let p = g.world.player_mut().unwrap(); p.stage = stage::DEAD; p.cause = 2; p.died = now; g.world.env.established = 3; g.outcome = Outcome::Lost }), Wait(4)]),
        // Works every control through the pointer and the keys, and prints what came of it.
        "drive" => game(1, 45, true, &[skip,
            Report,
            Tap(KeyCode::Digit3), Tap(KeyCode::Space), Report, Tap(KeyCode::Space), Tap(KeyCode::Tab), Tap(KeyCode::KeyO), Report,
            Tap(KeyCode::Tab), PointAtPlant(part::SHOOT), Press, Release, Report, Tap(KeyCode::KeyG), Report, Tap(KeyCode::KeyX), Report,
            PointAtTree, Press, Release, Report, Tap(KeyCode::KeyV), Report, Tap(KeyCode::KeyM), Tap(KeyCode::Escape), Report, Tap(KeyCode::Escape), Report]),
        _ => None,
    }
}

fn raise(game: &mut Game, days: u32) {
    let mut bot = Bot::new(species()[game.world.player().unwrap().species as usize].genes, 5);
    for _ in 0..days * DAY {
        game.world.tick();
        bot.play(&mut game.world);
    }
    game.revision += 1;
}

/// Weather for a picture.
fn dress(env: &mut world::Env, look: &str) {
    (env.rain, env.snow, env.fog, env.thunder, env.hail, env.cloud, env.wind) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 2.5);
    match look {
        "clear" => {}
        "rain" => (env.rain, env.cloud) = (0.8, 1.0),
        "snow" => (env.snow, env.cloud, env.snow_cover, env.temperature, env.ground_heat) = (0.9, 0.95, 0.9, -3.0, -1.0),
        "thunder" => (env.rain, env.cloud, env.thunder, env.wind) = (0.9, 1.0, 1.0, 11.0),
        "fog" => (env.fog, env.cloud) = (1.0, 0.3),
        _ => panic!("no weather called {look}"),
    }
}

fn low_shoot(world: &World) -> Option<usize> {
    world.live_nodes().iter().position(|n| n.plant == world.env.player && n.kind == part::SHOOT && n.parent != NONE && n.order == 0 && n.y > world.player().unwrap().y + 0.6)
}

fn grown(species_id: u32, days: u32, good: bool) -> World {
    let folder = std::path::Path::new("/tmp/hud-worlds");
    let file = folder.join(format!("{species_id}-{days}-{good}.save"));
    if let Ok(world) = World::load(&file) { return world }
    let start = folder.join(format!("{species_id}-start.save"));
    let mut world = World::load(&start).unwrap_or_else(|_| {
        let world = World::new_game(3, species_id, Size::SMALL, |_| true).unwrap();
        world.save(&start).expect("/tmp can be written");
        world
    });
    let mut bot = Bot::new(if good { species()[species_id as usize].genes } else { Genes::EVEN }, 5);
    for _ in 0..days * DAY {
        world.tick();
        bot.play(&mut world);
    }
    world.save(&file).expect("/tmp can be written");
    world
}

fn main() {
    // Keeps the settings and saves of this computer's player out of it.
    // SAFETY: no other thread has started yet.
    unsafe {
        for name in ["HOME", "LOCALAPPDATA"] { std::env::set_var(name, "/tmp/hud-home") }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [name, width, height, file, ..] = &args[..] else { panic!("say which screen, how wide, how high, and where to save it") };
    let (width, height): (u32, u32) = (width.parse().expect("a width"), height.parse().expect("a height"));
    let hour: u32 = args.iter().find_map(|a| a.strip_prefix("hour=")).map_or(11, |h| h.parse().expect("an hour"));
    let (real, bright) = (args.iter().any(|a| a == "real"), args.iter().any(|a| a == "bright"));

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        // It never opens. The interface reads its size and its pointer.
        primary_window: Some(Window { resolution: WindowResolution::new(width, height), ..default() }),
        exit_condition: ExitCondition::DontExit,
        ..default()
    }).disable::<WinitPlugin>());
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)));
    let picture = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
    app.insert_resource(Picture(picture)).add_systems(PostUpdate, aim_cameras.before(bevy::camera::CameraUpdateSystems));
    app.add_plugins((SessionPlugin, HudPlugin));
    if real {
        app.add_plugins(ScenePlugin);
    } else {
        app.init_resource::<CameraFocus>()
            .init_resource::<PointerOnPanel>()
            .insert_resource(ClearColor(if bright { Color::srgb(0.75, 0.86, 0.95) } else { Color::srgb(0.03, 0.05, 0.09) }))
            .insert_resource(Bright(bright))
            .add_systems(Startup, stand_in)
            .add_systems(Update, draw_plants.run_if(resource_exists::<Game>));
    }
    let mut steps = vec![Do::Wait(if real { 25 } else { 40 })];
    if let Some(scene) = scene(name) {
        let days = args.iter().find_map(|a| a.strip_prefix("day=")).map_or(scene.days, |d| d.parse().expect("a day"));
        let mut world = grown(scene.species, days, scene.good);
        while world.env.tick % DAY != hour { world.tick() }
        if let Some(look) = args.iter().find_map(|a| a.strip_prefix("look=")) {
            dress(&mut world.env, look);
            if look == "thunder" { steps.push(Do::Wait(6)) }
        }
        let seed = world.env.seed;
        app.insert_resource(View { inspected: Some(world.env.player), ..default() });
        app.insert_resource(Game { outcome: world.outcome(), world, seed, revision: 0 });
        app.world_mut().resource_mut::<Clock>().paused = true;
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Playing);
        steps.extend(scene.steps);
    } else {
        match name.as_str() {
            "menu" => {}
            "menu-help" => steps.push(Do::Act(Action::Open(Page::HowTo))),
            "menu-keys" => steps.extend([Do::Act(Action::ChooseSpecies(2)), Do::Tap(KeyCode::Tab), Do::Tap(KeyCode::Tab)]),
            "growing" => steps.extend([Do::Act(Action::NewGame), Do::Wait(3)]),
            "failed" => {
                let file = session::save_path();
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, "not a save").unwrap();
                steps.push(Do::Act(Action::Continue));
            }
            _ => panic!("no screen called {name}"),
        }
    }
    if !matches!(steps.last(), Some(Do::Flash | Do::Quiet | Do::Bolt)) { steps.push(Do::Wait(4)) }
    app.insert_resource(Script { steps, wait: 0, file: file.clone(), shot: false })
        .add_systems(First, follow.before(bevy::ecs::message::MessageUpdateSystems))
        .run();
}

/// Stands in for the window.
#[derive(Resource)]
struct Picture(Handle<Image>);

fn aim_cameras(picture: Res<Picture>, mut targets: Query<(Entity, &mut RenderTarget)>, mut commands: Commands) {
    for (entity, mut target) in &mut targets {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(picture.0.clone().into());
            commands.entity(entity).insert(IsDefaultUiCamera);
        }
    }
}

#[derive(Resource)]
struct Bright(bool);

/// Land and a camera instead of the real scene, enough to judge the panels and to click on plants.
fn stand_in(
    game: Option<Res<Game>>, bright: Res<Bright>,
    mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let Some(game) = game else {
        commands.spawn((SceneCamera, Camera3d::default()));
        return;
    };
    let world = &game.world;
    let (nx, nz) = (world.env.nx, world.env.nz);
    let spots: Vec<Vec3> = (0..nz).flat_map(|z| (0..nx).map(move |x| (x as f32 * 0.5, z as f32 * 0.5)))
        .map(|(x, z)| Vec3::new(x, world.ground(x, z), z)).collect();
    let corners = (0..nz - 1).flat_map(|z| (0..nx - 1).flat_map(move |x| {
        let i = x + z * nx;
        [i, i + nx, i + 1, i + 1, i + nx, i + nx + 1]
    })).collect();
    let land = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, spots)
        .with_inserted_indices(Indices::U32(corners))
        .with_computed_normals();
    let color = if bright.0 { Color::srgb(0.70, 0.78, 0.50) } else { Color::srgb(0.10, 0.16, 0.10) };
    commands.spawn((Mesh3d(meshes.add(land)), MeshMaterial3d(paints.add(StandardMaterial { base_color: color, unlit: true, ..default() }))));
    let me = world.player().expect("the game has a player");
    let at = Vec3::new(me.x, me.y + me.height * 0.4, me.z);
    let far = me.height.max(0.5) * 1.9 + 1.0;
    commands.spawn((SceneCamera, Camera3d::default(), Transform::from_translation(at + Vec3::new(far * 0.7, far * 0.35, far * 0.7)).looking_at(at, Vec3::Y)));
}

fn draw_plants(game: Res<Game>, view: Res<View>, mut lines: Gizmos) {
    let nodes = game.world.live_nodes();
    for n in nodes {
        let Some(up) = nodes.get(n.parent as usize) else { continue };
        if n.kind == part::REMOVED || (n.kind == part::ROOT && !view.underground) { continue }
        let color = match n.kind {
            part::ROOT => Color::srgb(0.8, 0.6, 0.4),
            _ if n.leaf > 0.05 => Color::srgb(0.3, 0.6, 0.25),
            _ => Color::srgb(0.45, 0.35, 0.25),
        };
        lines.line(Vec3::new(up.x, up.y, up.z), Vec3::new(n.x, n.y, n.z), color);
    }
}

fn follow(
    mut script: ResMut<Script>,
    mut commands: Commands,
    mut actions: MessageWriter<Action>,
    mut orders: MessageWriter<Command>,
    mut happened: MessageWriter<Happened>,
    mut pointer: MessageWriter<PointerInput>,
    picture: Res<Picture>,
    mut mouse: MessageWriter<MouseButtonInput>,
    mut keys: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
    game: Option<ResMut<Game>>,
    mut view: ResMut<View>,
    clock: Res<Clock>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    eye: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    scene: (Option<Res<Forest>>, Option<Res<Cut>>, ResMut<CameraFocus>),
) {
    let (forest, cut, mut focus) = scene;
    if script.wait > 0 || (game.is_some() && forest.is_some_and(|f| !f.is_ready())) {
        script.wait = script.wait.saturating_sub(1);
        return;
    }
    if script.steps.is_empty() {
        // Saving happens in the background.
        if script.shot {
            if std::path::Path::new(&script.file).exists() { exit.write(AppExit::Success); }
            return;
        }
        let _ = std::fs::remove_file(&script.file);
        std::fs::create_dir_all(std::path::Path::new(&script.file).parent().unwrap()).unwrap();
        commands.spawn(Screenshot::image(picture.0.clone())).observe(save_to_disk(script.file.clone()));
        script.shot = true;
        script.wait = 8;
        return;
    }
    if matches!(script.steps[0], Do::Flash) && cut.as_ref().is_some_and(|c| c.beat() > 0.3) { return }
    if matches!(script.steps[0], Do::Quiet) && cut.is_some_and(|c| c.is_flashing()) { return }
    let step = script.steps.remove(0);
    script.wait = 3;
    let (entity, mut window) = window.into_inner();
    let scale = window.height() / 720.0;
    let before = window.cursor_position().unwrap_or_default();
    let target = NormalizedRenderTarget::Image(picture.0.clone().into());
    let mut point = |at: Vec2| {
        window.set_cursor_position(Some(at));
        let location = Location { target: target.clone(), position: at };
        pointer.write(PointerInput::new(PointerId::Mouse, location, PointerAction::Move { delta: at - before }));
    };
    let mut key = |code, state| {
        let event = KeyboardInput { key_code: code, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window: entity };
        keys.write(event);
    };
    let place = |x: f32, y: f32, z: f32| {
        let (camera, transform) = eye.single().ok()?;
        camera.world_to_viewport(transform, Vec3::new(x, y, z)).ok()
    };
    match step {
        Do::Wait(frames) => script.wait = frames,
        Do::Flash => script.wait = 1,
        Do::Quiet => script.wait = 0,
        Do::Act(Action::Save) => { orders.write(Command::Save); }
        Do::Act(action) => { actions.write(action); }
        Do::Point(x, y) => point(Vec2::new(x, y) * scale),
        Do::PointAtPlant(kind) => {
            let world = &game.as_ref().unwrap().world;
            let mine: Vec<_> = world.live_nodes().iter().filter(|n| n.plant == world.env.player && n.kind == kind).collect();
            let n = mine[mine.len() / 2];
            if let Some(at) = place(n.x, n.y, n.z) { point(at) }
        }
        Do::PointAtTree => {
            let world = &game.as_ref().unwrap().world;
            let seen = world.live_nodes().iter().filter(|n| n.plant != world.env.player && n.kind == part::SHOOT && n.leaf > 0.1)
                .filter_map(|n| place(n.x, n.y, n.z)).find(|p| (330.0 * scale..900.0 * scale).contains(&p.x) && (150.0 * scale..500.0 * scale).contains(&p.y));
            if let Some(at) = seen { point(at) } else { println!("no wild tree in view") }
        }
        Do::PointAtReach(k) => {
            let world = &game.as_ref().unwrap().world;
            let Some(aim) = &view.aim else { println!("nothing to choose"); return };
            let open: Vec<usize> = aim.points.iter().filter(|p| p.1 && !aim.chosen.contains(&p.0)).map(|p| p.0).collect();
            println!("{} points, {} can be paid for", aim.points.len(), open.len());
            let [x, y, z] = world.middle(open[open.len() - 1 - k]);
            if let Some(at) = place(x, y, z) { point(at) }
        }
        Do::PointAtPatch => {
            let world = &game.as_ref().unwrap().world;
            let me = world.player().unwrap();
            let far = |p: &world::Patch| (p.x - me.x).hypot(p.z - me.z) + (p.y - me.y).abs() * 0.3;
            let p = world.patches.iter().filter(|p| p.kind != 0).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            if let Some(at) = place(p.x, p.y, p.z) { point(at) }
        }
        Do::Press | Do::Release => {
            let (state, action) = match step {
                Do::Press => (ButtonState::Pressed, PointerAction::Press(PointerButton::Primary)),
                _ => (ButtonState::Released, PointerAction::Release(PointerButton::Primary)),
            };
            mouse.write(MouseButtonInput { button: MouseButton::Left, state, window: entity });
            pointer.write(PointerInput::new(PointerId::Mouse, Location { target, position: before }, action));
        }
        Do::Tap(code) => {
            key(code, ButtonState::Pressed);
            key(code, ButtonState::Released);
        }
        Do::Hours(hours) => if let Some(mut game) = game {
            for _ in 0..hours {
                game.world.tick();
                game.revision += 1;
            }
        },
        Do::Change(change) => if let Some(mut game) = game {
            change(&mut game, &mut view);
            let player = game.world.env.player;
            let child = game.world.plants.iter().position(|p| p.founder == player && p.generation > 0 && p.stage != stage::EMPTY);
            if game.world.env.established == 3 && game.outcome == Outcome::Playing {
                for kind in [event::ADULT, event::FRUIT_SET, event::SEED_RELEASED, event::BRANCH_BROKE] {
                    happened.write(Happened(world::Event { kind, plant: player, ..default() }));
                }
                if let Some(child) = child { happened.write(Happened(world::Event { kind: event::SAPLING, plant: child as u32, ..default() })); }
            }
        },
        Do::Low => {
            focus.to_pitch = 0.07;
            focus.to_distance = 9.0;
            focus.to_focus.y += 3.2;
        }
        Do::Bolt => if let Some(game) = game {
            let ahead = eye.single().unwrap().1.forward();
            let me = game.world.player().unwrap();
            let (x, z) = (me.x + ahead.x * 16.0, me.z + ahead.z * 16.0);
            happened.write(Happened(world::Event { kind: event::LIGHTNING, plant: NONE, x, y: game.world.ground(x, z) + 8.0, z, value: 1.0 }));
            script.wait = 0;
        },
        Do::Report => if let Some(game) = game {
            let me = game.world.player().unwrap();
            println!("has {:.2?} | speed {} paused {} | underground {} {:?} | picked {:?} inspected {:?} (me {}) | branches {} roots {}",
                me.stores().to_array(), clock.speed, clock.paused, view.underground, view.overlay, view.picked, view.inspected, game.world.env.player, me.shoots, me.roots);
        },
    }
}
