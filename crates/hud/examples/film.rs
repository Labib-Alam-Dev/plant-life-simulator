//! Films one whole game in auto mode, from the seed to the win.
//!
//! `cargo run --release -p hud --example film -- <out.mp4> [species=0] [seed=1] [width=1920] [height=1080] [every=1]
//! [size=full] [settle=40] [ffmpeg=ffmpeg] [stills=folder] [only=shot]`
//! It draws into an image and opens no window. The game is played once to find out when things happen, and then again
//! for the camera. `every=30` films only one frame a second, and `stills` saves the frames as pictures instead, both to
//! try things out, and so does `only`, which films a single shot. `settle` is how many frames are drawn after a cut before filming goes on, so that everything in the new
//! view gets built. The light and the weather are held steady, because days pass too fast for them. The world itself has
//! its real nights, rain and storms.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command as Program, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    prelude::*,
    render::render_resource::TextureFormat,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    time::TimeUpdateStrategy,
    window::{ExitCondition, WindowResolution},
    winit::WinitPlugin,
};
use hud::{Action, BOLD, HudPlugin};
use scene::{CameraFocus, Forest, SceneCamera, ScenePlugin};
use session::{Auto, Clock, Conducted, Game, Happened, Screen, SessionPlugin, View};
use world::{DAY, Env, Outcome, Size, World, part, stage, trial::Bot};

const FPS: u32 = 30;
/// Seconds into the film at which auto mode goes on.
const AUTO_AT: f32 = 3.5;
/// Pictures on their way from the graphics card at most.
const PENDING: u32 = 6;

/// When things happened in the game, in hours after planting.
#[derive(Clone, Copy, Debug, Default)]
struct Story {
    leaf: u32,
    adult: u32,
    seed: u32,
    sapling: u32,
    won: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// At the plant from above ground.
    Plant,
    /// At its roots, from this far away at least.
    Roots,
    /// At the plant and the young around it.
    Family,
}

struct Shot {
    seconds: f32,
    /// The hour that it ends at.
    until: u32,
    look: Look,
    /// Radians a second.
    turn: f32,
    words: &'static str,
    /// Shows each node as it is grown.
    picks: bool,
}

fn shots(s: &Story) -> Vec<Shot> {
    let shot = |seconds, until, look, turn, words, picks| Shot { seconds, until, look, turn, words, picks };
    let roots = s.leaf + (s.adult - s.leaf) * 2 / 5;
    let spread = s.adult + (s.seed.max(s.adult) - s.adult) * 2 / 3;
    vec![
        shot(8.0, 0, Look::Plant, 0.10, "One seed in a wild forest. Auto in the top bar makes every move from here. Time is sped up.", false),
        shot(15.0, s.leaf.saturating_sub(1).max(4), Look::Roots, 0.05, "First, the root has to find water and minerals.", true),
        shot(8.0, s.leaf + 14, Look::Plant, 0.12, "Then the shoot can open its first leaf.", true),
        shot(15.0, roots, Look::Roots, 0.09, "It grows its roots the way the old trees of its kind do. Rival roots flash pink.", false),
        shot(14.0, s.adult + 6, Look::Plant, 0.16, "More leaves catch more sunlight, which pays for more growth.", false),
        shot(12.0, spread, Look::Roots, -0.10, "Grown up. Blue roots are hidden behind the cut.", false),
        shot(12.0, s.sapling.max(spread + 1), Look::Plant, 0.14, "Now it fruits and drops its own seeds.", false),
        shot(20.0, s.won, Look::Family, 0.10, "Ten of its seedlings must become saplings to win.", false),
        shot(7.0, s.won, Look::Family, 0.05, "", false),
    ]
}

/// Plays the game to its end, and tells when things happened if it was won.
fn rehearse(start: &World) -> Option<Story> {
    let mut world = start.clone();
    let mut bot = bot(&world);
    let mut s = Story::default();
    for hour in 1..=130 * DAY {
        world.tick();
        bot.play(&mut world);
        let me = world.player()?;
        if s.leaf == 0 && me.leaf_area > 0.0 { s.leaf = hour }
        if s.adult == 0 && me.stage == stage::ADULT { s.adult = hour }
        if s.seed == 0 && me.seeds > 0 { s.seed = hour }
        if s.sapling == 0 && world.env.established > 0 { s.sapling = hour }
        match world.outcome() {
            Outcome::Won => {
                s.won = hour;
                return Some(s);
            }
            Outcome::Lost => return None,
            Outcome::Playing => {}
        }
    }
    None
}

/// The player that auto mode uses.
fn bot(world: &World) -> Bot { Bot::take_over(world).expect("a plant to take over") }

/// Puts pictures in order and passes them on.
struct Lab {
    next: u32,
    early: BTreeMap<u32, Vec<u8>>,
    developed: Developed,
    size: UVec2,
}

enum Developed {
    Film(Child),
    Stills(PathBuf),
}

impl Lab {
    fn take(&mut self, number: u32, picture: Vec<u8>) {
        self.early.insert(number, picture);
        while let Some(picture) = self.early.remove(&self.next) {
            match &mut self.developed {
                Developed::Film(ffmpeg) => ffmpeg.stdin.as_mut().expect("it was piped").write_all(&picture).expect("ffmpeg takes pictures"),
                Developed::Stills(folder) => {
                    let file = folder.join(format!("{:04}.ppm", self.next));
                    let rgb: Vec<u8> = picture.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                    std::fs::write(file, [format!("P6 {} {} 255\n", self.size.x, self.size.y).into_bytes(), rgb].concat()).expect("the folder can be written");
                }
            }
            self.next += 1;
        }
    }
}

#[derive(Resource)]
struct Film {
    shots: Vec<Shot>,
    at: usize,
    /// Seconds into the shot.
    clock: f32,
    settling: u32,
    settle: u32,
    /// Frames left of standing still at the end of a shot, because the last picture is taken a little later.
    holding: u32,
    from: u32,
    hour: u32,
    /// Hours moved on in the shot, with a fraction.
    turned: f32,
    bot: Bot,
    /// The world's own light and weather, while it shows the steady ones.
    real: Option<Env>,
    picture: Handle<Image>,
    step: f32,
    taken: u32,
    lab: Arc<Mutex<Lab>>,
}

#[derive(Component)]
struct Caption;

/// Rings the Auto button around the moment that it goes on, and presses it.
fn press_auto(film: Res<Film>, auto: Res<Auto>, buttons: Query<(Entity, &Action)>, mut actions: MessageWriter<Action>, mut pressed: Local<bool>, mut commands: Commands) {
    if film.settling > 0 { return }
    // A film of a later shot begins with it on.
    let late = film.from > 0 || film.at > 0;
    if !*pressed && !auto.on && (late || film.clock >= AUTO_AT) {
        *pressed = true;
        actions.write(Action::Auto);
    }
    let ringed = !late && (AUTO_AT - 1.5..AUTO_AT + 2.0).contains(&film.clock);
    for (button, _) in buttons.iter().filter(|(_, action)| **action == Action::Auto) {
        if ringed {
            commands.entity(button).insert(Outline::new(px(3), px(3), Color::srgb(1.0, 0.85, 0.3)));
        } else {
            commands.entity(button).remove::<Outline>();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| args.iter().find_map(|a| a.strip_prefix(&format!("{name}=")).map(str::to_string));
    let number = |name: &str, usual: u32| option(name).map_or(usual, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")));
    let out = args.first().expect("say where to save the film").clone();
    let (kind, first) = (number("species", 0), number("seed", 1));
    let (width, height, every) = (number("width", 1920), number("height", 1080), number("every", 1));
    let settle = number("settle", 40);
    let size = if option("size").as_deref() == Some("small") { Size::SMALL } else { Size::FULL };

    // Keeps the settings and saves of this computer's player out of it, and plays no sound.
    let home = std::env::temp_dir().join("plant-film");
    // SAFETY: no other thread has started yet.
    unsafe {
        for name in ["HOME", "LOCALAPPDATA"] { std::env::set_var(name, &home) }
    }
    let settings = session::save_path().with_file_name("settings.txt");
    std::fs::create_dir_all(settings.parent().unwrap()).expect("the temporary folder can be written");
    std::fs::write(settings, "volume=0\nmuted=true\nguide_seen=true\n").expect("the temporary folder can be written");

    let (seed, mut world, story) = (first..first + 20).find_map(|seed| {
        println!("rehearsing world {seed}");
        let world = World::new_game(seed, kind, size, |_| true)?;
        rehearse(&world).map(|story| (seed, world, story))
    }).expect("one of 20 games is won");
    println!("world {seed}: won on day {}, {story:?}", story.won / DAY);

    let (mut shots, mut bot, mut hour) = (shots(&story), bot(&world), 0);
    if let Some(only) = option("only") {
        let only: usize = only.parse().expect("only is a number");
        while hour < only.checked_sub(1).map_or(0, |before| shots[before].until) {
            world.tick();
            bot.play(&mut world);
            hour += 1;
        }
        shots = vec![shots.swap_remove(only)];
    }

    let developed = match option("stills") {
        Some(folder) => {
            std::fs::create_dir_all(&folder).expect("the folder can be made");
            Developed::Stills(folder.into())
        }
        None => Developed::Film(Program::new(option("ffmpeg").unwrap_or("ffmpeg".into()))
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{width}x{height}"), "-r", &FPS.to_string(), "-i", "-"])
            .args(["-c:v", "libx264", "-preset", "medium", "-crf", "21", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &out])
            .stdin(Stdio::piped()).spawn().expect("ffmpeg starts")),
    };
    let lab = Lab { next: 0, early: default(), developed, size: UVec2::new(width, height) };

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        // It never opens. The interface reads its size.
        primary_window: Some(Window { resolution: WindowResolution::new(width, height), ..default() }),
        exit_condition: ExitCondition::DontExit,
        ..default()
    }).disable::<WinitPlugin>());
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    let picture = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None));
    app.add_plugins((SessionPlugin, HudPlugin, ScenePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / FPS as f32)))
        .insert_resource(View { inspected: Some(world.env.player), ..default() })
        .insert_resource(Conducted)
        .insert_resource(Film {
            shots, at: 0, clock: 0.0, settling: settle * 3, settle, holding: 0, from: hour, hour, turned: 0.0, bot, real: None,
            picture, step: every as f32 / FPS as f32, taken: 0, lab: Arc::new(Mutex::new(lab)),
        })
        .insert_resource(Game { outcome: Outcome::Playing, world, seed, revision: 0 })
        .add_systems(Startup, caption)
        .add_systems(PreUpdate, (conduct, press_auto).chain())
        .add_systems(PostUpdate, aim_cameras.before(bevy::camera::CameraUpdateSystems));
    app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Playing);
    app.run();
}

fn aim_cameras(film: Res<Film>, mut targets: Query<(Entity, &mut RenderTarget)>, mut commands: Commands) {
    for (entity, mut target) in &mut targets {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(film.picture.clone().into());
            commands.entity(entity).insert(IsDefaultUiCamera);
        }
    }
}

fn caption(mut commands: Commands) {
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(118), justify_content: JustifyContent::Center, ..default() },
        GlobalZIndex(60),
    )).with_children(|line| {
        line.spawn((
            Node { max_width: px(640), padding: UiRect::axes(px(16), px(8)), border_radius: BorderRadius::all(px(8)), ..default() },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.04, 0.82)),
            Caption,
        )).with_child((Text::default(), TextFont { font: BOLD.into(), font_size: FontSize::Px(19.0), ..default() }, TextLayout::justify(Justify::Center)));
    });
}

/// Moves the world, the camera and the film on by one frame.
fn conduct(
    mut film: ResMut<Film>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
    mut view: ResMut<View>,
    mut camera: ResMut<CameraFocus>,
    mut pace: ResMut<TimeUpdateStrategy>,
    mut happened: MessageWriter<Happened>,
    mut actions: MessageWriter<Action>,
    forest: Res<Forest>,
    ready: Query<(), With<SceneCamera>>,
    caption: Single<(&mut Node, &Children), With<Caption>>,
    mut texts: Query<&mut Text>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let film = &mut *film;
    let pending = film.taken - film.lab.lock().unwrap().next;
    // Time stands still while pictures are on their way.
    let wait = |pace: &mut TimeUpdateStrategy, seconds| *pace = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds));
    if film.at == film.shots.len() {
        if pending > 0 { return }
        if let Developed::Film(ffmpeg) = &mut film.lab.lock().unwrap().developed {
            drop(ffmpeg.stdin.take());
            assert!(ffmpeg.wait().expect("ffmpeg ends").success(), "ffmpeg failed");
        }
        println!("filmed {} frames", film.taken);
        exit.write(AppExit::Success);
        return;
    }
    if pending >= PENDING {
        wait(&mut pace, 0.0);
        return;
    }
    if film.holding > 0 {
        film.holding -= 1;
        wait(&mut pace, 0.0);
        if film.holding > 0 { return }
        let look = film.shots[film.at].look;
        film.at += 1;
        if film.shots.get(film.at).is_some_and(|next| next.look != look) { film.settling = film.settle }
        return;
    }
    if film.taken == 0 { actions.write(Action::GuideSkip); }

    let shot = &film.shots[film.at];
    let filming = film.settling == 0;
    if let Some(real) = film.real.take() { game.world.env = real }
    if filming {
        film.clock += film.step;
        let hours = shot.until.saturating_sub(film.from) as f32;
        film.turned = hours * (film.clock / shot.seconds).min(1.0);
        while film.hour < film.from + film.turned as u32 {
            game.world.tick();
            for &event in game.world.recent_events() { happened.write(Happened(event)); }
            film.bot.play(&mut game.world);
            film.hour += 1;
            game.revision += 1;
        }
    }
    let world = &game.world;
    let me = *world.player().expect("the plant lives until the win");
    view.picked = (shot.picks && film.hour > 6).then(|| {
        world.live_nodes().iter().enumerate().filter(|(_, n)| n.plant == world.env.player && n.kind != part::REMOVED).max_by_key(|(i, n)| (n.born, *i)).map(|(i, _)| i)
    }).flatten();
    if film.at + 1 == film.shots.len() { game.outcome = game.world.outcome() }
    // The end page pauses the game.
    *clock = Clock { paused: false, speed: 5, fraction: film.turned.fract() };

    let turn = shot.turn * film.step * if filming { 1.0 } else { 0.0 };
    let foot = vec3(me.x, me.y, me.z);
    view.underground = shot.look == Look::Roots;
    camera.core = foot;
    camera.to_yaw += turn;
    match shot.look {
        Look::Plant => {
            camera.frame_plant(foot, me.height.max(0.35));
            camera.to_pitch = 0.24;
        }
        Look::Roots => {
            camera.fly_to(foot - Vec3::Y * (me.root_depth * 0.45).max(0.3), (me.root_depth * 1.7).max(me.root_spread * 0.9).clamp(0.9, 7.5) + 0.8);
            camera.to_pitch = 0.10;
        }
        Look::Family => {
            camera.fly_to(foot + Vec3::Y * (me.height * 0.35), (me.height * 1.7).clamp(8.0, 15.0));
            camera.to_pitch = 0.42;
        }
    }
    if !filming {
        camera.jump();
        wait(&mut pace, 1.0 / FPS as f32);
    } else {
        wait(&mut pace, film.step);
    }

    // Steady light, moving slowly over the film.
    let around = 0.9 + film.taken as f32 * film.step * 0.006;
    let env = &mut game.world.env;
    film.real = Some(*env);
    let sun = vec3(around.cos() * 0.75, 0.80, around.sin() * 0.75).normalize();
    (env.sun_x, env.sun_y, env.sun_z, env.daylight) = (sun.x, sun.y, sun.z, 1.0);
    (env.wind_x, env.wind_z, env.wind, env.rain) = (0.8, 0.6, 3.0, 0.0);

    let (mut frame, children) = caption.into_inner();
    let words = shot.words;
    frame.display = if words.is_empty() { Display::None } else { Display::Flex };
    if let Ok(mut text) = texts.get_mut(children[0]) && text.0 != words { text.0 = words.into() }

    if !filming {
        if !ready.is_empty() && (film.settling > 1 || forest.is_ready()) { film.settling -= 1 }
        return;
    }
    let (number, lab) = (film.taken, film.lab.clone());
    commands.spawn(Screenshot::image(film.picture.clone())).observe(move |shot: On<ScreenshotCaptured>| {
        lab.lock().unwrap().take(number, shot.image.data.clone().expect("a picture has data"));
    });
    film.taken += 1;
    if film.clock >= shot.seconds {
        (film.from, film.clock, film.turned) = (film.hour, 0.0, 0.0);
        film.holding = 4;
        println!("{} frames, day {}", film.taken, film.hour / DAY);
    }
}
