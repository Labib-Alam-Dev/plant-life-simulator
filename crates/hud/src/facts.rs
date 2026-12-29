//! What the screens show, gathered once a frame so that no panel has to look into the world itself.

use bevy::prelude::*;
use session::{Auto, Clock, Game, Overlay, View};
use world::{Amounts, DAY, Env, Germination, Move, NONE, Outcome, Patch, Plant, Refusal, World, event, stage};

use crate::{
    menu::Choice,
    pages::Pages,
    pick::Picking,
    settings::Settings,
    shape::{self, Cut, Shape},
    words::{self, Danger, Need, Outlook, Vitals},
};

#[derive(Resource, Default)]
pub struct Facts {
    pub outcome: Option<Outcome>,
    pub seed: u32,
    /// Hours since the world began.
    pub tick: u32,
    /// Days since the player's seed was planted, from 1.
    pub day: u32,
    pub hour: u32,
    /// The season and the weather.
    pub env: Env,
    pub forecast: Vec<Outlook>,
    /// Sunlight to put by for the winter, or 0.
    pub winter_store: f32,
    /// The plant sleeps through the winter without leaves.
    pub asleep: bool,
    pub saplings: u32,

    pub paused: bool,
    pub speed: usize,
    pub auto: bool,
    pub underground: bool,
    pub overlay: Overlay,
    pub muted: bool,
    /// Species chosen on the main menu.
    pub chosen: u32,

    pub me: Plant,
    pub kind_name: &'static str,
    pub shape: Shape,
    pub limiting: Option<Need>,
    pub danger: Option<Danger>,
    pub picked: Option<Picked>,
    /// What the seed still needs before its first leaf.
    pub germination: Option<Germination>,
    /// Points are being chosen for new growth.
    pub aim: Option<Aiming>,
    /// What the mouse points at underground.
    pub ground: Option<Ground>,
    /// The cut waits for the player to say yes.
    pub confirm_cut: bool,

    pub other: Option<Other>,
    /// Another tree of the player's kind is there to learn from.
    pub teacher_alive: bool,
}

/// A move, what it costs, and why it can't be made now.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Offer {
    pub cost: Amounts,
    pub refused: Option<Refusal>,
}

/// A point of the grid.
#[derive(Clone, Copy, PartialEq)]
pub struct Ground {
    pub kind: u8,
    pub depth: f32,
    pub point: Amounts,
    pub patch: Option<GroundPatch>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct GroundPatch {
    pub wide: f32,
    pub holds: Amounts,
}

/// The picked node of the player's plant.
#[derive(Clone, Copy, PartialEq)]
pub struct Picked {
    pub node: usize,
    pub is_root: bool,
    pub level: u32,
    /// Runs that can still start here.
    pub forks: u32,
    pub extend: Offer,
    pub split: Offer,
    pub upgrade: Offer,
    /// The first piece of the stem or the roots, which can't be cut.
    pub is_base: bool,
    pub leaf_beyond: f32,
    pub cut: Cut,
}

/// How far the choice of points has come.
#[derive(Clone, Copy, PartialEq)]
pub struct Aiming {
    pub split: bool,
    pub chosen: usize,
    /// Most points that can be chosen.
    pub most: usize,
    /// The move to the points chosen and the one under the mouse.
    pub offer: Offer,
}

/// The wild plant being inspected.
#[derive(Clone)]
pub struct Other {
    pub id: u32,
    pub plant: Plant,
    pub yours: bool,
    pub same_kind: bool,
    pub shape: Shape,
}

/// What happened to the player's plant so far, for the end screen and for things said only once.
#[derive(Resource)]
pub struct Story {
    /// Hours in which each need held the plant back, in the order of `words::NEEDS`.
    limited: [u32; 5],
    last_health: f32,
    health_loss: f32,
    /// The last shape while alive, because dead plants fall apart.
    pub shape: Shape,
    pub adults: Option<Shape>,
}

impl Default for Story {
    fn default() -> Self {
        Self { limited: [0; 5], last_health: 1.0, health_loss: 0.0, shape: Shape::default(), adults: None }
    }
}

impl Story {
    /// The need that held the plant back for the most hours.
    pub fn most_limiting(&self) -> Option<Need> {
        let (i, &hours) = self.limited.iter().enumerate().max_by_key(|(_, hours)| **hours)?;
        (hours > 0).then_some(words::NEEDS[i])
    }

    fn hour(&mut self, p: &Plant) {
        if !p.is_alive() { return }
        if let Some(need) = words::limiting(met(p)) { self.limited[need as usize] += 1 }
        self.health_loss = (self.last_health - p.health).max(0.0);
        self.last_health = p.health;
    }
}

/// How well each need is met, in the order of `words::NEEDS`.
pub fn met(p: &Plant) -> [f32; 5] {
    [p.light_ok, p.water_ok, p.nitrogen_ok, p.phosphorus_ok, p.potassium_ok]
}

/// Real seconds between measurements of whole plants, which read every node.
const MEASURE_EVERY: f32 = 0.3;

#[derive(Default)]
pub struct Measured {
    revision: u64,
    inspected: Option<u32>,
    picked: Option<usize>,
    pointed: Option<usize>,
    wait: f32,
}

pub fn gather(
    time: Res<Time<Real>>,
    game: Option<Res<Game>>,
    clock: Res<Clock>,
    auto: Res<Auto>,
    view: Res<View>,
    picking: Res<Picking>,
    settings: Res<Settings>,
    pages: Res<Pages>,
    choice: Res<Choice>,
    mut facts: ResMut<Facts>,
    mut story: ResMut<Story>,
    mut last: Local<Measured>,
) {
    facts.muted = settings.muted;
    facts.chosen = choice.species;
    let Some(game) = game else {
        facts.outcome = None;
        return;
    };
    let world = &game.world;
    let Some(me) = world.player().copied() else { return };
    if game.is_added() {
        *facts = Facts::default();
        *story = Story { last_health: me.health, ..default() };
        *last = Measured { revision: u64::MAX, ..default() };
    }
    let env = &world.env;
    facts.outcome = Some(game.outcome);
    facts.seed = game.seed;
    facts.tick = env.tick;
    facts.day = env.tick.saturating_sub(me.born) / DAY + 1;
    facts.hour = env.tick % DAY;
    if facts.env.tick / DAY != env.tick / DAY || facts.forecast.is_empty() {
        facts.forecast = world.forecast(3).iter().map(|hours| words::outlook(hours)).collect();
    }
    facts.env = *env;
    facts.winter_store = world.winter_store();
    facts.saplings = env.established;
    // A page pauses the game by itself, and the pause button shouldn't light up for that.
    facts.paused = clock.paused && !pages.is_open();
    facts.speed = clock.speed;
    facts.auto = auto.on;
    (facts.underground, facts.overlay) = (view.underground, view.overlay);
    facts.kind_name = &world::species()[me.species as usize].name;
    facts.confirm_cut = picking.confirm;

    let ticked = game.revision != last.revision;
    if ticked { story.hour(&me) }
    facts.me = me;
    facts.germination = world.germination();
    facts.limiting = words::limiting(met(&me));
    facts.asleep = me.leaf_area < me.w_leaf + 0.01 && !(0.8..2.2).contains(&env.season) && world.species[me.species as usize].evergreen < 0.5
        && facts.germination.is_none();

    last.wait -= time.delta_secs();
    let other_changed = view.inspected != last.inspected;
    if ticked && last.wait <= 0.0 || other_changed || last.revision == u64::MAX {
        last.wait = MEASURE_EVERY;
        last.inspected = view.inspected;
        if me.is_alive() {
            story.shape = Shape::of(world, env.player);
            story.adults = shape::adult_shape(world, me.species);
        }
        facts.shape = story.shape;
        facts.teacher_alive = shape::teachers(world, me.species).next().is_some();
        facts.other = view.inspected.and_then(|id| inspect(world, id));
    }
    if ticked || view.picked != last.picked || game.is_changed() {
        last.picked = view.picked;
        facts.picked = view.picked.and_then(|node| picked(world, node));
    }
    facts.aim = view.aim.as_ref().zip(view.picked).map(|(aim, node)| Aiming {
        split: aim.split,
        chosen: aim.chosen.len(),
        most: if aim.split { world.free_forks(node) as usize } else { 1 },
        offer: view.plan.map_or(Offer::default(), |what| offer(world, node, what)),
    });
    if ticked || view.pointed != last.pointed {
        last.pointed = view.pointed;
        facts.ground = view.pointed.map(|cell| ground(world, cell));
    }
    last.revision = game.revision;

    facts.danger = (game.outcome == Outcome::Playing && me.is_alive()).then(|| {
        words::danger(&Vitals {
            health: me.health,
            loss: story.health_loss,
            sugar: me.sugar,
            asleep: facts.asleep,
            leafless: facts.germination.is_some(),
            met: met(&me),
            height: me.height,
            wind: env.wind,
            root_share: facts.shape.root_share,
        })
    }).flatten();
}

fn inspect(world: &World, id: u32) -> Option<Other> {
    let plant = *world.plants.get(id as usize)?;
    if id == world.env.player || matches!(plant.stage, stage::EMPTY | stage::SEED) { return None }
    let me = world.player()?;
    Some(Other {
        id,
        plant,
        yours: plant.founder == world.env.player,
        same_kind: plant.species == me.species,
        shape: Shape::of(world, id),
    })
}

fn offer(world: &World, node: usize, what: Move) -> Offer {
    Offer { cost: world.cost(node, what), refused: world.check(node, what).err() }
}

fn picked(world: &World, node: usize) -> Option<Picked> {
    let n = world.live_nodes().get(node)?;
    let forks = world.free_forks(node);
    // What the nearest points would cost.
    let near = world.reachable(node);
    let least = |count: usize| offer(world, node, Move::reach(near.iter().copied().take(count)));
    let extend = least(1);
    // With one fork there is something to split only if growth has already left here.
    let split = match forks {
        1 if world.arms_of(node) == 0 => Offer { refused: Some(Refusal::Full), ..default() },
        0 | 1 => extend,
        _ => least(2),
    };
    Some(Picked {
        node,
        is_root: n.kind == world::part::ROOT,
        level: n.level,
        forks,
        extend,
        split,
        upgrade: offer(world, node, Move::Upgrade),
        is_base: n.parent == NONE,
        leaf_beyond: n.load,
        cut: shape::cut(world, node),
    })
}

fn ground(world: &World, cell: usize) -> Ground {
    let (nx, nz) = (world.env.nx as usize, world.env.nz as usize);
    let height = (cell / nx / nz) as f32 * world.env.cell + world.env.cell * 0.5;
    let patch = (world.patch[cell] as usize).checked_sub(1).map(|i| {
        let Patch { wide, .. } = world.patches[i];
        GroundPatch { wide, holds: world.patch_holds(i) }
    });
    Ground { kind: world.kind[cell], depth: (world.height[cell % (nx * nz)] - height).max(0.0), point: world.cell_holds(cell), patch }
}

/// Whether an event is about the player's plant itself.
pub fn is_mine(world: &World, e: &world::Event) -> bool {
    e.plant == world.env.player
}

/// Whether an event says that a child of the player's plant became a sapling.
pub fn child_established(world: &World, e: &world::Event) -> bool {
    e.kind == event::SAPLING && !is_mine(world, e) && world.plants[e.plant as usize].founder == world.env.player
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_remembers_what_limited_most() {
        let mut story = Story::default();
        assert_eq!(story.most_limiting(), None);
        let mut p = Plant { stage: stage::SEEDLING, health: 1.0, light_ok: 1.0, water_ok: 0.2, nitrogen_ok: 1.0, phosphorus_ok: 1.0, potassium_ok: 1.0, ..default() };
        for _ in 0..5 { story.hour(&p) }
        p.water_ok = 1.0;
        p.light_ok = 0.3;
        for _ in 0..3 { story.hour(&p) }
        assert_eq!(story.most_limiting(), Some(Need::Water));
    }
}
