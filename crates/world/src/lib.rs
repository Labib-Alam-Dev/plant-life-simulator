//! The living world. This crate owns the memory, and the Blood code in `sim/` decides what happens in it.

mod player;
mod save;
mod sim;
mod species;
pub mod trial;
mod types;

pub use player::{Amounts, Germination, MOST_ARMS, MOST_LEVEL, Move, Refusal, Route};
pub use sim::check as check_simulation;
pub use species::{Habitat, SpeciesInfo, species};
pub use types::*;

/// Ticks in a day. A tick is an hour of world time.
pub const DAY: u32 = 24;
/// Days in a season, as in `sim/weather.blood`, and in the four of a year. The year starts with spring.
pub const SEASON: u32 = 10;
pub const YEAR: u32 = 4 * SEASON;
/// Days the forest grows before the player's seed is planted: whole years, so that every game starts in spring.
pub const FOREST_AGE: u32 = 2 * YEAR;
/// It grows for another year when not every species has this many adults to learn from.
pub const TEACHERS: usize = 3;
pub const FOREST_AGE_MAX: u32 = 3 * YEAR;
/// Saplings the player needs to win.
pub const GOAL: u32 = 10;
/// Most plants alive at once.
pub const PLANT_SLOTS: usize = 320;

/// Most patches of minerals and springs in a world.
pub const PATCHES: usize = 255;

/// Metres around the player's seed that are free of young plants.
const CLEARING: f32 = 3.0;

/// How big a world is, in cells of half a metre. `y` is height, and the ground is about a third of the way up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub nodes: usize,
}

impl Size {
    /// 64 by 64 metres, for playing.
    pub const FULL: Size = Size { x: 128, y: 64, z: 128, nodes: 160_000 };
    /// 28 by 28 metres, for tests and evolution.
    pub const SMALL: Size = Size { x: 56, y: 64, z: 56, nodes: 60_000 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Debug)]
pub struct World {
    pub env: Env,
    pub species: Vec<Species>,
    pub plants: Vec<Plant>,
    /// Only the first `env.node_count` are in use.
    pub nodes: Vec<Node>,
    /// Only the first `env.event_count` are from the last tick.
    pub events: Vec<Event>,
    // One entry a column, x first and then z.
    pub height: Vec<f32>,
    pub table: Vec<f32>,
    pub rock: Vec<f32>,
    pub zone: Vec<u8>,
    // One entry a cell, x first, then z, then y.
    pub kind: Vec<u8>,
    pub water: Vec<f32>,
    pub nitrogen: Vec<f32>,
    pub phosphorus: Vec<f32>,
    pub potassium: Vec<f32>,
    /// Carbon dioxide in the air, 1 being normal.
    pub carbon: Vec<f32>,
    /// Which patch a cell belongs to, as its index plus 1.
    pub patch: Vec<u8>,
    pub shade: Vec<f32>,
    pub light: Vec<f32>,
    pub patches: Vec<Patch>,
}

impl World {
    /// Bare land with no plants.
    pub fn new(seed: u32, size: Size) -> Self {
        let columns = (size.x * size.z) as usize;
        let cells = columns * size.y as usize;
        let env = Env {
            seed: seed % 1_000_000, nx: size.x, ny: size.y, nz: size.z, cell: 0.5, player: NONE, harshness: 1.0,
            ..Env::default()
        };
        let mut world = Self {
            env,
            species: species().iter().map(|s| s.traits).collect(),
            plants: vec![Plant::default(); PLANT_SLOTS],
            nodes: vec![Node::default(); size.nodes],
            events: vec![Event::default(); 512],
            height: vec![0.0; columns],
            table: vec![0.0; columns],
            rock: vec![0.0; columns],
            zone: vec![0; columns],
            kind: vec![0; cells],
            water: vec![0.0; cells],
            nitrogen: vec![0.0; cells],
            phosphorus: vec![0.0; cells],
            potassium: vec![0.0; cells],
            carbon: vec![0.0; cells],
            patch: vec![0; cells],
            patches: vec![Patch::default(); PATCHES],
            shade: vec![0.0; cells],
            light: vec![1.0; cells],
        };
        sim::build(&mut world);
        sim::light(&mut world);
        world
    }

    /// A grown forest with the player's seed just planted in it. `progress` hears how many days it has grown,
    /// and answers whether to go on.
    pub fn new_game(seed: u32, player_species: u32, size: Size, mut progress: impl FnMut(u32) -> bool) -> Option<Self> {
        let mut world = Self::new(seed, size);
        world.plant_forest();
        if !world.mature(&mut progress) { return None }
        world.plant_player(player_species);
        Some(world)
    }

    /// Lets a new forest grow up. Returns false when `progress` stopped it.
    pub fn mature(&mut self, progress: &mut impl FnMut(u32) -> bool) -> bool {
        let grown = |world: &Self| (0..world.species.len()).all(|k| {
            world.plants.iter().filter(|p| p.species as usize == k && p.stage == stage::ADULT).count() >= TEACHERS
        });
        for day in 0..FOREST_AGE_MAX {
            if day >= FOREST_AGE && day.is_multiple_of(YEAR) && grown(self) { break }
            for _ in 0..DAY {
                self.tick();
                if !progress(day) { return false }
            }
        }
        // The player's seed lands early in the morning.
        for _ in 0..5 { self.tick() }
        true
    }

    /// Sows founders of every species across the land that suits them.
    pub fn plant_forest(&mut self) {
        let genes: Vec<Genes> = species().iter().map(|s| s.genes).collect();
        self.plant_forest_with(&genes);
    }

    /// Sows founders that grow by these genes, one set a species, instead of the evolved ones.
    pub fn plant_forest_with(&mut self, patterns: &[Genes]) {
        let step = 5.0;
        let (wide, long) = (self.width(), self.length());
        let mut row = 0;
        let mut z = 2.5;
        while z < long - 1.5 {
            let mut x = if row % 2 == 0 { 2.0 } else { 4.5 };
            while x < wide - 1.5 {
                let a = self.chance(x as u32 * 31 + 1, z as u32 * 17 + 3);
                let b = self.chance(x as u32 * 13 + 5, z as u32 * 29 + 7);
                let (px, pz) = (x + a * 3.0 - 1.5, z + b * 3.0 - 1.5);
                if self.chance(x as u32 + 91, z as u32 + 57) < 0.72
                    && let Some(kind) = self.native_at(px, pz)
                    && self.open_at(px, pz)
                {
                    let mut genes = patterns[kind as usize].to_array();
                    for (i, gene) in genes.iter_mut().enumerate() {
                        let shift = self.chance(x as u32 * 7 + i as u32, z as u32 * 11 + 19) - 0.5;
                        *gene = (*gene + shift * 0.08).clamp(0.0, 1.0);
                    }
                    self.sow(kind, px, pz, &Genes::from_array(genes));
                }
                x += step;
            }
            z += step * 0.86;
            row += 1;
        }
    }

    /// Puts the player's seed in its habitat, in a gap with light, within sight of a mature tree of its kind.
    pub fn plant_player(&mut self, kind: u32) {
        // Its seedlings are left to themselves, and grow the way their kind does.
        let genes = species()[kind as usize].genes;
        let (x, z) = self.player_spot(kind);
        // The seed lands in a clearing, so young plants close by make way.
        for i in 0..self.plants.len() {
            let p = &self.plants[i];
            let far = ((p.x - x).powi(2) + (p.z - z).powi(2)).sqrt();
            if far < CLEARING && matches!(p.stage, stage::SEED | stage::SEEDLING | stage::SAPLING) { self.clear(i) }
        }
        self.soak(x, z);
        let slot = self.sow(kind, x, z, &genes);
        let slot = if slot == NONE {
            // Every slot is taken, so the smallest wild plant gives way.
            let smallest = (0..self.plants.len())
                .min_by(|&a, &b| self.plants[a].leaf_area.total_cmp(&self.plants[b].leaf_area))
                .expect("a world has plant slots");
            self.clear(smallest);
            self.sow(kind, x, z, &genes)
        } else {
            slot
        };
        self.env.player = slot;
        let me = &mut self.plants[slot as usize];
        me.manual = 1;
        me.sugar = me.sugar.max(20.0);
        me.carbon = me.carbon.max(12.0);
        // What it needs from the ground, its first roots have to find.
        me.water = 0.04;
        me.nitrogen *= 0.12;
        me.phosphorus *= 0.12;
        me.potassium *= 0.12;
        self.env.established = 0;
    }

    /// The seed lands on damp litter, so its first days don't hang on the luck of the rain.
    fn soak(&mut self, x: f32, z: f32) {
        for dx in -4..=4 {
            for dz in -4..=4 {
                let (px, pz) = (x + dx as f32 * self.env.cell, z + dz as f32 * self.env.cell);
                let inside = px > 0.0 && pz > 0.0 && px < self.width() && pz < self.length();
                if !inside || dx * dx + dz * dz > 16 { continue }
                for down in 0..3 {
                    let cell = self.cell(px, self.ground(px, pz) - 0.25 - down as f32 * self.env.cell, pz);
                    if !matches!(self.kind[cell], soil::AIR | soil::ROCK | soil::WATER) { self.water[cell] = self.water[cell].max(0.5) }
                }
            }
        }
    }

    fn clear(&mut self, slot: usize) {
        for node in &mut self.nodes[..self.env.node_count as usize] {
            if node.plant == slot as u32 { node.kind = part::REMOVED }
        }
        self.plants[slot] = Plant::default();
    }

    fn player_spot(&self, kind: u32) -> (f32, f32) {
        let mut best = (self.width() / 2.0, self.length() / 2.0);
        let mut best_score = f32::MIN;
        let mut z = 2.0;
        while z < self.length() - 2.0 {
            let mut x = 2.0;
            while x < self.width() - 2.0 {
                let native = self.native_at(x, z) == Some(kind);
                if !self.open_at(x, z) { x += 0.75; continue }
                // Its own seeds should land on good ground too.
                let around = [(-6.0, 0.0), (6.0, 0.0), (0.0, -6.0), (0.0, 6.0)]
                    .iter()
                    .filter(|(dx, dz)| {
                        let (ax, az) = (x + dx, z + dz);
                        ax > 1.0 && az > 1.0 && ax < self.width() - 1.0 && az < self.length() - 1.0 && self.native_at(ax, az) == Some(kind)
                    })
                    .count() as f32;
                let y = self.ground(x, z);
                let lit = self.light[self.cell(x, y + 0.6, z)];
                let damp = self.water[self.cell(x, y - 0.3, z)].min(0.3);
                let (mut nearest, mut teacher) = (f32::MAX, f32::MAX);
                for p in self.plants.iter().filter(|p| p.is_alive() && p.stage != stage::SEEDLING) {
                    let far = ((p.x - x).powi(2) + (p.z - z).powi(2)).sqrt();
                    nearest = nearest.min(far);
                    if p.stage == stage::ADULT && p.species == kind { teacher = teacher.min(far) }
                }
                let edge = x.min(z).min(self.width() - x).min(self.length() - z).min(8.0) / 8.0;
                let score = if native { 4.0 } else { 0.0 } + around * 0.6 + lit * 2.0 + damp * 5.0 + nearest.min(6.0) * 0.6
                    - (teacher.min(20.0) - 5.0).max(0.0) * 0.08 + edge;
                if score > best_score {
                    best_score = score;
                    best = (x, z);
                }
                x += 0.75;
            }
            z += 0.75;
        }
        best
    }

    /// The weather over the next `days` days, from the day after today, each as its hours.
    pub fn forecast(&self, days: u32) -> Vec<Vec<Env>> {
        let tomorrow = self.env.tick / DAY + 1;
        let hour = |tick| {
            let mut env = Env { tick, ..self.env };
            sim::weather(&mut env);
            env
        };
        (tomorrow..tomorrow + days).map(|day| (day * DAY..(day + 1) * DAY).map(hour).collect()).collect()
    }

    /// Sunlight that the player's plant had better put by, or 0 when it can spend freely. A tree that drops its leaves
    /// lives on its store from autumn until its new leaves are out, and makes those leaves of it.
    pub fn winter_store(&self) -> f32 {
        let Some(me) = self.player().filter(|p| p.is_alive()) else { return 0.0 };
        let traits = &self.species[me.species as usize];
        if traits.evergreen > 0.5 || me.shoots < 2 && me.leaf_area == 0.0 { return 0.0 }
        let season = self.env.season;
        let bare = self.env.tick - me.born > 10 * DAY && me.leaf_area < me.w_leaf * 1.5;
        if (1.5..3.6).contains(&season) || (season >= 3.6 || season < 0.7) && bare {
            // Wood and roots live on it through the winter, and then it turns into leaves.
            let wood: f32 = self.live_nodes().iter().filter(|n| n.plant == self.env.player && n.kind == part::SHOOT).map(|n| n.radius * n.radius * n.length).sum();
            15.0 + me.shoots as f32 * traits.leaf_max * 2.0 + me.root_length * 0.5 + wood * 90.0
        } else {
            0.0
        }
    }

    /// Moves the world on by one hour.
    pub fn tick(&mut self) {
        sim::tick(self);
        self.grow_by_itself();
    }

    /// Plants a seed and returns its slot, or `NONE` when every slot is taken.
    pub fn sow(&mut self, kind: u32, x: f32, z: f32, genes: &Genes) -> u32 {
        sim::sow(self, kind, x, z, genes)
    }

    pub fn ground(&self, x: f32, z: f32) -> f32 {
        sim::ground(self, x, z)
    }

    pub fn outcome(&self) -> Outcome {
        match self.player() {
            None => Outcome::Playing,
            Some(_) if self.env.established >= GOAL => Outcome::Won,
            Some(p) if p.stage == stage::DEAD => Outcome::Lost,
            Some(_) => Outcome::Playing,
        }
    }

    pub fn player(&self) -> Option<&Plant> {
        self.plants.get(self.env.player as usize)
    }

    pub fn player_mut(&mut self) -> Option<&mut Plant> {
        self.plants.get_mut(self.env.player as usize)
    }

    pub fn live_nodes(&self) -> &[Node] {
        &self.nodes[..self.env.node_count as usize]
    }

    pub fn recent_events(&self) -> &[Event] {
        &self.events[..self.env.event_count as usize]
    }

    /// Cuts off a node of the player's plant and everything beyond it. False if it isn't theirs or is the base.
    pub fn prune(&mut self, node: usize) -> bool {
        let player = self.env.player;
        match self.nodes[..self.env.node_count as usize].get_mut(node) {
            Some(n) if n.plant == player && n.kind != part::REMOVED && n.parent != NONE => n.kind = part::REMOVED,
            _ => return false,
        }
        for i in node + 1..self.env.node_count as usize {
            let up = self.nodes[i].parent;
            if up != NONE && self.nodes[up as usize].kind == part::REMOVED { self.nodes[i].kind = part::REMOVED }
        }
        true
    }

    /// The species whose habitat covers this point.
    pub fn native_at(&self, x: f32, z: f32) -> Option<u32> {
        let zone = self.zone[self.column(x, z)];
        species().iter().position(|s| s.habitat as u8 == zone).map(|i| i as u32)
    }

    /// Whether a seed can lie here: no pond and no boulder.
    fn open_at(&self, x: f32, z: f32) -> bool {
        self.kind[self.cell(x, self.ground(x, z) + self.env.cell * 0.6, z)] == soil::AIR
    }

    pub fn column(&self, x: f32, z: f32) -> usize {
        let cx = (x / self.env.cell).clamp(0.0, self.env.nx as f32 - 1.0) as usize;
        let cz = (z / self.env.cell).clamp(0.0, self.env.nz as f32 - 1.0) as usize;
        cx + self.env.nx as usize * cz
    }

    pub fn cell(&self, x: f32, y: f32, z: f32) -> usize {
        let cy = (y / self.env.cell).clamp(0.0, self.env.ny as f32 - 1.0) as usize;
        self.column(x, z) + (self.env.nx * self.env.nz) as usize * cy
    }

    /// Metres along x.
    pub fn width(&self) -> f32 {
        self.env.nx as f32 * self.env.cell
    }

    /// Metres along z.
    pub fn length(&self) -> f32 {
        self.env.nz as f32 * self.env.cell
    }

    /// A repeatable number from 0 up to 1 for this world.
    pub(crate) fn chance(&self, a: u32, b: u32) -> f32 {
        let mut h = self.env.seed ^ a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
        ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
    }
}
