//! The structs shared with Blood. They mirror `sim/types.blood` field for field, and `World::load` relies on that.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Clock, weather and counters for one world. Distances are metres, angles radians, one tick is an hour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Env {
    pub seed: u32,
    pub tick: u32,
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub cell: f32,
    pub node_count: u32,
    pub event_count: u32,
    /// Index of the player's plant, or 4294967295.
    pub player: u32,
    /// Descendants of the player's plant that have become saplings.
    pub established: u32,
    /// 0 to 1, zero at night.
    pub daylight: f32,
    /// Unit vector towards the sun.
    pub sun_x: f32,
    pub sun_y: f32,
    pub sun_z: f32,
    pub wind_x: f32,
    pub wind_z: f32,
    /// Metres a second.
    pub wind: f32,
    /// 0 to 1.
    pub rain: f32,
    /// Scales storms and drought. 1 is normal.
    pub harshness: f32,
    /// Goes up each time the node list is packed, which changes node indexes.
    pub packs: u32,
    /// Time of year from 0 up to 4: whole numbers are the first days of spring, summer, autumn and winter.
    pub season: f32,
    /// Of the air and of the ground, in degrees Celsius.
    pub temperature: f32,
    pub ground_heat: f32,
    /// 0 to 1.
    pub cloud: f32,
    pub fog: f32,
    /// Falling snow, 0 to 1, in place of rain.
    pub snow: f32,
    /// Snow lying on the ground, 0 to 1, and how much of it melted in the last hour.
    pub snow_cover: f32,
    pub melt: f32,
    /// Strength of a thunderstorm, 0 to 1, and 1 while hail falls.
    pub thunder: f32,
    pub hail: f32,
    /// 0 while plants grow, 1 in the depth of their winter sleep.
    pub dormant: f32,
}

/// Fixed traits of a species.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Species {
    /// Sugar made by a square metre of leaf in full sun, each hour.
    pub photosynthesis: f32,
    /// Light level at which leaves work at half speed. Shade plants have a low value.
    pub half_light: f32,
    /// Water lost by a square metre of leaf in full sun, each hour.
    pub thirst: f32,
    /// Nitrogen and phosphorus used for each square metre of leaf.
    pub need_n: f32,
    pub need_p: f32,
    pub need_k: f32,
    /// Length of one new piece of shoot and root.
    pub shoot_step: f32,
    pub root_step: f32,
    /// Largest leaf area one twig carries.
    pub leaf_max: f32,
    /// Angle between a branch and its parent.
    pub branch_angle: f32,
    /// Sugar for a cubic metre of wood. Dense wood is also stronger.
    pub wood_cost: f32,
    pub wood_strength: f32,
    /// 0 to 1: how well roots live in waterlogged soil.
    pub flood_tolerance: f32,
    /// Sugar for one fruit, and what each seed starts with.
    pub fruit_cost: f32,
    pub seed_sugar: f32,
    /// Metres a seed drifts for each m/s of wind and each metre of height.
    pub seed_drift: f32,
    /// Leaf area at which the plant can flower.
    pub adult_leaf: f32,
    /// 1 keeps its leaves in winter, 0 drops them in autumn.
    pub evergreen: f32,
    /// Degrees Celsius below which frost kills its leaves.
    pub frost: f32,
}

/// A growth strategy. Every value is 0 to 1. The player's sliders and the evolved patterns are both this.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Genes {
    /// Share of growth spent below ground.
    pub roots: f32,
    /// Share of above-ground growth spent on leaves instead of wood.
    pub leaves: f32,
    /// 0 keeps roots just under the surface, 1 sends them deep.
    pub depth: f32,
    /// How often roots fork.
    pub root_forks: f32,
    /// 0 grows wide, 1 grows tall.
    pub height: f32,
    /// How often shoots fork.
    pub branching: f32,
    /// Share of an adult's growth spent on fruit.
    pub fruit: f32,
    /// Share of sugar kept back for bad days.
    pub reserve: f32,
}

/// One plant. `stage`: 0 empty slot, 1 seed, 2 seedling, 3 sapling, 4 adult, 5 dead and standing.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Plant {
    pub stage: u32,
    pub species: u32,
    /// The plant this family began with.
    pub founder: u32,
    pub generation: u32,
    pub born: u32,
    pub died: u32,
    /// Why it died: 1 hunger, 2 thirst, 3 wind, 4 seed failed, 5 cut down.
    pub cause: u32,
    /// Seeds let go, and children that became saplings.
    pub seeds: u32,
    pub children: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub genes: Genes,
    pub sugar: f32,
    pub water: f32,
    pub nitrogen: f32,
    pub phosphorus: f32,
    pub potassium: f32,
    /// Carbon taken from the air and not yet built in. `sugar` is the sunlight a plant has caught.
    pub carbon: f32,
    /// 0 to 1. The plant dies at 0.
    pub health: f32,
    /// 0 to 1: how well each need was met lately. The lowest one limits growth.
    pub light_ok: f32,
    pub water_ok: f32,
    pub nitrogen_ok: f32,
    pub phosphorus_ok: f32,
    pub potassium_ok: f32,
    pub leaf_area: f32,
    pub wood: f32,
    pub root_length: f32,
    pub shoots: u32,
    pub roots: u32,
    pub height: f32,
    pub spread: f32,
    pub root_depth: f32,
    pub root_spread: f32,
    /// Sugar made and spent in the last tick.
    pub income: f32,
    pub upkeep: f32,
    /// 1 when somebody grows it piece by piece. Its ends wait for orders instead of growing by the genes.
    pub manual: u32,
    // Working values, only meaningful inside a tick.
    pub w_shoot: f32,
    pub w_root: f32,
    pub w_leaf: f32,
    pub b_shoot: f32,
    pub b_root: f32,
    pub b_leaf: f32,
    pub fruit_store: f32,
    pub transpire: f32,
    pub uptake: f32,
    pub n_shoot: u32,
    pub n_root: u32,
    /// Sugar made and spent an hour, averaged over about two days.
    pub mean_income: f32,
    pub mean_upkeep: f32,
}

/// One piece of stem or root, from its parent's end to `x, y, z`. A parent always comes before its children.
/// `kind`: 0 removed, 1 shoot, 2 root.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Node {
    pub kind: u32,
    pub plant: u32,
    /// Index of the piece this grows from, or 4294967295 at the base.
    pub parent: u32,
    /// 0 for the main stem or taproot, 1 for its branches, and so on.
    pub order: u32,
    /// 1 while the end is growing.
    pub tip: u32,
    pub born: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub dx: f32,
    pub dy: f32,
    pub dz: f32,
    pub radius: f32,
    pub length: f32,
    /// Square metres of leaf.
    pub leaf: f32,
    /// Leaf area carried by this piece and everything beyond it.
    pub load: f32,
    /// 0 none, up to 1 ripe.
    pub fruit: f32,
    /// Average light on a shoot, or usefulness of the soil around a root.
    pub food: f32,
    /// Sugar saved towards the next piece.
    pub saved: f32,
    /// Working value: sum of the squared radii of the children.
    pub pipe: f32,
    /// Upgrades, 0 to 3. Each lets the piece split once more, and carry more leaves or drink more.
    pub level: u32,
}

/// Something worth showing. `kind`: 1 sprouted, 2 became a sapling, 3 became an adult, 4 died, 5 branch broke,
/// 6 seed released, 7 fruit set.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Event {
    pub kind: u32,
    pub plant: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub value: f32,
}

/// The "no plant" and "no parent" index.
/// A lens of ground that is rich in one thing. `kind` is the material that marks it, or 0 for an unused slot.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Patch {
    pub kind: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Half its width and half its height.
    pub wide: f32,
    pub tall: f32,
}

pub const NONE: u32 = u32::MAX;

/// Values of `World::kind`.
pub mod soil {
    pub const AIR: u8 = 0;
    pub const LOAM: u8 = 1;
    pub const SAND: u8 = 2;
    pub const PEAT: u8 = 3;
    pub const ROCK: u8 = 4;
    pub const CLAY: u8 = 5;
    pub const GRAVEL: u8 = 6;
    /// Open water: a pond above ground, a spring below.
    pub const WATER: u8 = 7;
    /// Minerals rich in nitrogen, phosphorus and potassium.
    pub const NITRATE: u8 = 8;
    pub const PHOSPHATE: u8 = 9;
    pub const POTASH: u8 = 10;
}

/// Values of `Event::value` for `event::BY_ITSELF`.
pub mod by_itself {
    pub const EXTENDED: u32 = 0;
    pub const SPLIT: u32 = 1;
    pub const UPGRADED: u32 = 2;
}

/// Values of `Plant::stage`.
pub mod stage {
    pub const EMPTY: u32 = 0;
    pub const SEED: u32 = 1;
    pub const SEEDLING: u32 = 2;
    pub const SAPLING: u32 = 3;
    pub const ADULT: u32 = 4;
    pub const DEAD: u32 = 5;
}

/// Values of `Node::kind`.
pub mod part {
    pub const REMOVED: u32 = 0;
    pub const SHOOT: u32 = 1;
    pub const ROOT: u32 = 2;
}

/// Values of `Event::kind`.
pub mod event {
    pub const SPROUTED: u32 = 1;
    pub const SAPLING: u32 = 2;
    pub const ADULT: u32 = 3;
    pub const DIED: u32 = 4;
    pub const BRANCH_BROKE: u32 = 5;
    pub const SEED_RELEASED: u32 = 6;
    pub const FRUIT_SET: u32 = 7;
    /// The player's plant made a move by itself. Rust adds this one.
    pub const BY_ITSELF: u32 = 8;
    /// `Event::plant` is the tree that was struck, or `NONE` when it hit the ground.
    pub const LIGHTNING: u32 = 9;
}

/// Values of `Plant::cause`.
pub mod cause {
    pub const HUNGER: u32 = 1;
    pub const THIRST: u32 = 2;
    pub const WIND: u32 = 3;
    pub const SEED_FAILED: u32 = 4;
    pub const LIGHTNING: u32 = 6;
}

impl Plant {
    pub fn is_alive(&self) -> bool {
        (stage::SEEDLING..=stage::ADULT).contains(&self.stage)
    }
}

impl Genes {
    /// The even strategy the player starts with.
    pub const EVEN: Genes = Genes {
        roots: 0.5, leaves: 0.5, depth: 0.5, root_forks: 0.5, height: 0.5, branching: 0.5, fruit: 0.5, reserve: 0.5,
    };

    pub fn to_array(self) -> [f32; 8] {
        bytemuck::cast(self)
    }

    pub fn from_array(values: [f32; 8]) -> Self {
        bytemuck::cast(values)
    }
}
