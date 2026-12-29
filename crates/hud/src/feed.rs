//! News: a short list of what happened to the player's plant and family, and brief notices.

use std::collections::VecDeque;

use bevy::prelude::*;
use session::{Game, Happened, Notice, Screen};
use world::{DAY, GOAL, World, event, species, stage};

use crate::{facts::{child_established, is_mine}, style::*, words};

/// Lines kept in view.
const LINES: usize = 4;
/// Real seconds a line and a notice stay.
const LINE_TIME: f32 = 14.0;
const NOTICE_TIME: f32 = 3.5;
/// Neighbours further away than this many metres, or with fewer square metres of leaf, die unmentioned.
const NEAR: f32 = 7.0;
const NOTABLE: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    Good,
    Plain,
    Bad,
}

struct Line {
    words: String,
    tone: Tone,
    left: f32,
}

#[derive(Resource, Default)]
struct Feed {
    lines: VecDeque<Line>,
    /// Seeds, fruit and lost branches come in crowds, so they are told at most once in a while.
    told: Told,
}

#[derive(Default)]
struct Told {
    fruit: Option<u32>,
    seed: Option<u32>,
    branch: Option<u32>,
    season: Option<usize>,
    snow: Option<u32>,
    hail: Option<u32>,
}

#[derive(Component)]
struct FeedSpot;

#[derive(Component)]
struct Toast(f32);

pub struct FeedPlugin;

impl Plugin for FeedPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Feed>()
            .add_systems(OnEnter(Screen::Playing), |mut feed: ResMut<Feed>| *feed = Feed::default())
            .add_systems(Update, (toasts, (listen.run_if(resource_exists::<Game>), show).chain()));
    }
}

/// Where the feed appears in the layout.
pub fn spot(parent: &mut ChildSpawnerCommands) {
    parent.spawn((FeedSpot, column(4.0), Pickable::IGNORE));
}

fn listen(mut happened: MessageReader<Happened>, game: Res<Game>, mut feed: ResMut<Feed>) {
    if let Some((words, tone)) = weather_news(&game.world, &mut feed.bypass_change_detection().told) {
        feed.lines.push_back(Line { words, tone, left: LINE_TIME });
        if feed.lines.len() > LINES { feed.lines.pop_front(); }
    }
    for Happened(e) in happened.read() {
        if let Some((words, tone)) = tell(&game.world, e, &mut feed.told) {
            feed.lines.push_back(Line { words, tone, left: LINE_TIME });
            if feed.lines.len() > LINES { feed.lines.pop_front(); }
        }
    }
}

/// True the first time, and then again only after `wait` hours.
fn due(last: &mut Option<u32>, now: u32, wait: u32) -> bool {
    let yes = last.is_none_or(|t| now >= t + wait);
    if yes { *last = Some(now) }
    yes
}

/// A new season, snow and hail.
fn weather_news(world: &World, told: &mut Told) -> Option<(String, Tone)> {
    let env = &world.env;
    let me = world.player()?;
    let season = words::season(env);
    let before = told.season.replace(season);
    if before.is_some_and(|b| b != season) {
        return Some((words::season_news(season, world.species[me.species as usize].evergreen > 0.5).into(), Tone::Plain));
    }
    if env.hail > 0.0 && due(&mut told.hail, env.tick, DAY) { return Some(("Hail is tearing at the leaves".into(), Tone::Bad)) }
    if env.snow > 0.0 && due(&mut told.snow, env.tick, DAY * 6) { return Some(("It is snowing. The ground stays warmer under the snow.".into(), Tone::Plain)) }
    None
}

/// What to say about an event, or nothing when it isn't worth the player's attention.
fn tell(world: &World, e: &world::Event, told: &mut Told) -> Option<(String, Tone)> {
    let now = world.env.tick;
    let say = |words: &str, tone| Some((words.to_string(), tone));
    if child_established(world, e) {
        return say(&format!("One of your seedlings is a sapling now, {} of {GOAL}", world.env.established), Tone::Good);
    }
    if e.kind == event::LIGHTNING {
        let struck = world.plants.get(e.plant as usize)?;
        if is_mine(world, e) { return say("Lightning struck your plant", Tone::Bad) }
        let me = world.player()?;
        let near = (struck.x - me.x).hypot(struck.z - me.z) < NEAR * 2.0;
        return near.then(|| (format!("Lightning struck the {} near you", species()[struck.species as usize].name.to_lowercase()), Tone::Plain));
    }
    if is_mine(world, e) {
        let first = |last: &Option<u32>| last.is_none();
        return match e.kind {
            event::SPROUTED => say("Your seed has opened. It waits for its first root.", Tone::Good),
            event::BY_ITSELF => {
                let what = ["grew", "split", "upgraded a node"][e.value as usize % 3];
                say(&format!("Your plant {what} by itself"), Tone::Plain)
            }
            event::SAPLING => say("Your plant is a sapling now", Tone::Good),
            event::ADULT => say("Your plant is an adult now. It can fruit.", Tone::Good),
            event::FRUIT_SET => {
                let new = first(&told.fruit);
                due(&mut told.fruit, now, DAY * 5).then(|| (if new { "Your first fruit is ripening" } else { "More fruit is ripening" }.into(), Tone::Good))
            }
            event::SEED_RELEASED => {
                let new = first(&told.seed);
                let seeds = world.plants[e.plant as usize].seeds;
                due(&mut told.seed, now, DAY * 2).then(|| {
                    (if new { "Your first seed has landed".into() } else { format!("{seeds} of your seeds have landed so far") }, Tone::Plain)
                })
            }
            event::BRANCH_BROKE => {
                let new = first(&told.branch);
                due(&mut told.branch, now, DAY).then(|| {
                    (if new { "The wind broke off a branch. Your plant can regrow it." } else { "The wind broke off another branch" }.into(), Tone::Bad)
                })
            }
            _ => None,
        };
    }
    if e.kind != event::DIED { return None }
    let (me, them) = (world.player()?, &world.plants[e.plant as usize]);
    let near = (them.x - me.x).hypot(them.z - me.z) < NEAR;
    let name = species()[them.species as usize].name.to_lowercase();
    let how = words::short_death(e.value as u32);
    if them.founder == world.env.player && them.leaf_area > 0.5 {
        return say(&format!("One of your young {how}"), Tone::Bad);
    }
    (near && me.stage != stage::DEAD && them.leaf_area > NOTABLE)
        .then(|| (format!("A {name} near you {how}. Its light and soil are free."), Tone::Plain))
}

fn show(
    time: Res<Time<Real>>,
    mut feed: ResMut<Feed>,
    spots: Query<Entity, With<FeedSpot>>,
    mut shown: Local<Vec<String>>,
    mut commands: Commands,
) {
    // Not marked as changed: the text on the screen is compared below.
    let feed = feed.bypass_change_detection();
    for line in &mut feed.lines { line.left -= time.delta_secs() }
    feed.lines.retain(|line| line.left > 0.0);
    let now: Vec<String> = feed.lines.iter().map(|line| line.words.clone()).collect();
    if now == *shown { return }
    *shown = now;
    for spot in &spots {
        commands.entity(spot).despawn_related::<Children>();
        commands.entity(spot).with_children(|spot| {
            for line in &feed.lines {
                let color = match line.tone {
                    Tone::Good => LEAF,
                    Tone::Plain => MUTED,
                    Tone::Bad => DANGER,
                };
                spot.spawn((
                    Node {
                        align_self: AlignSelf::FlexStart,
                        padding: UiRect::axes(px(10), px(3)),
                        border: UiRect::left(px(3)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(color),
                    Pickable::IGNORE,
                )).with_child(text(&line.words, BODY, TEXT));
            }
        });
    }
}

/// Notices show on every screen, above everything else. A new one takes the place of the last.
fn toasts(
    mut notices: MessageReader<Notice>,
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    mut old: Query<(Entity, &mut Toast)>,
    mut commands: Commands,
) {
    let newest = notices.read().last();
    for (entity, mut toast) in &mut old {
        toast.0 -= time.delta_secs();
        if toast.0 <= 0.0 || newest.is_some() { commands.entity(entity).despawn(); }
    }
    let Some(Notice(words)) = newest else { return };
    // Below the warning and the guide, or above the title of the menu.
    let top = if *screen.get() == Screen::Playing { 180 } else { 40 };
    commands.spawn((
        Toast(NOTICE_TIME),
        Node { position_type: PositionType::Absolute, width: percent(100), top: px(top), justify_content: JustifyContent::Center, ..default() },
        GlobalZIndex(50),
        Pickable::IGNORE,
    )).with_children(|line| {
        line.spawn((edged(inset(Node { max_width: px(560), ..default() }), SOLID, LEAF.with_alpha(0.5)), Pickable::IGNORE)).with_child(bold(words, 15.0, TEXT));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::{Event, Plant, Size};

    fn small_world() -> World {
        let mut world = World::new(1, Size { x: 16, y: 32, z: 16, nodes: 100 });
        world.env.player = 0;
        world.plants[0] = Plant { stage: stage::SEEDLING, x: 4.0, z: 4.0, ..default() };
        world.plants[1] = Plant { stage: stage::DEAD, x: 5.0, z: 4.0, leaf_area: 10.0, founder: 1, ..default() };
        world.plants[2] = Plant { stage: stage::SAPLING, founder: 0, generation: 1, ..default() };
        world
    }

    #[test]
    fn only_notable_events_are_told() {
        let mut world = small_world();
        let mut told = Told::default();
        let mut say = |world: &World, kind, plant| tell(world, &Event { kind, plant, value: 2.0, ..default() }, &mut told);
        assert!(say(&world, event::SPROUTED, 0).is_some());
        assert_eq!(say(&world, event::SPROUTED, 1), None);
        assert!(say(&world, event::DIED, 1).unwrap().0.contains("died of thirst"));
        assert!(say(&world, event::SAPLING, 2).unwrap().0.contains("sapling"));
        assert!(say(&world, event::SEED_RELEASED, 0).unwrap().0.contains("first"));
        assert_eq!(say(&world, event::SEED_RELEASED, 0), None);
        world.plants[1].leaf_area = 0.1;
        assert_eq!(say(&world, event::DIED, 1), None);
    }
}
