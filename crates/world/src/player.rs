//! What the player buys for their plant, piece by piece: extending, splitting and upgrading nodes.

use crate::{Event, Node, NONE, Plant, World, by_itself, event, part, soil, stage};

/// Most upgrades a node can have.
pub const MOST_LEVEL: u32 = 3;
/// Most runs that can start at one node.
pub const MOST_ARMS: usize = MOST_LEVEL as usize + 1;
/// Pieces in one run of growth. The first comes at once and the others an hour apart.
pub const RUN: u32 = 3;
/// Carbon that goes into each unit of sunlight spent on building. The same as `CARBON_SHARE` in `sim/grow.blood`.
const CARBON_SHARE: f32 = 0.5;
/// Sunlight for a metre of growth.
const SHOOT_COST: f32 = 3.2;
const ROOT_COST: f32 = 1.1;
/// Pieces of root that a seed needs before it can grow upwards: the one it starts with and one run.
const FIRST_ROOTS: u32 = RUN + 1;
/// Water that it needs, and the share of what it can hold of each mineral. Its roots have to find them.
const FIRST_WATER: f32 = 0.25;
const FIRST_FOOD: f32 = 0.6;
/// Leaf on the first upgrade of the shoot, in square metres.
const FIRST_LEAF: f32 = 0.20;
/// Chance in every hour that the player's plant makes a move by itself, and how many times its cost the plant must own.
const BY_ITSELF: f32 = 0.015;
const PLENTY: f32 = 3.0;

/// How much of everything a plant has, or something costs or holds, in the units of `Plant`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Amounts {
    pub sunlight: f32,
    pub carbon: f32,
    pub water: f32,
    pub nitrogen: f32,
    pub phosphorus: f32,
    pub potassium: f32,
}

impl Amounts {
    pub fn to_array(self) -> [f32; 6] {
        [self.sunlight, self.carbon, self.water, self.nitrogen, self.phosphorus, self.potassium]
    }

    /// The first thing this has too little of to pay `cost`, as an index into `to_array`.
    pub fn lacks(self, cost: Amounts) -> Option<usize> {
        self.to_array().iter().zip(cost.to_array()).position(|(have, need)| *have < need)
    }
}

/// Something to do with a node. Angles are in radians: `angle` away from the node's own direction, `turn` around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Grow one run on from here.
    Extend { angle: f32, turn: f32 },
    /// Grow a run into every free fork, spread evenly around.
    Split { angle: f32, turn: f32 },
    /// Grow one run to each of these points of the grid, given as cells. `NONE` fills the rest.
    Reach { points: [u32; MOST_ARMS] },
    Upgrade,
}

impl Move {
    /// Growth to some points of the grid. Those past the most that a node can carry are left out.
    pub fn reach(cells: impl IntoIterator<Item = usize>) -> Self {
        let mut points = [NONE; MOST_ARMS];
        for (slot, cell) in points.iter_mut().zip(cells) { *slot = cell as u32 }
        Self::Reach { points }
    }
}

/// One run of growth: its direction, the length of each piece, and where they end.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub dir: [f32; 3],
    pub length: f32,
    pub ends: Vec<[f32; 3]>,
    /// Nothing is in its way.
    pub clear: bool,
}

/// Why a move can't be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotYours,
    /// The node is still growing.
    Growing,
    /// Every fork is taken. An upgrade makes room for one more.
    Full,
    /// Rock, water, the surface or the edge of the world is in the way.
    Blocked,
    MostLevel,
    /// Too little of one thing, as an index into `Amounts::to_array`.
    TooPoor(usize),
    /// The world holds no more pieces.
    WorldFull,
    /// The seed can't grow upwards until its roots have found what it needs.
    NoGround,
    /// It can't grow upwards before its first leaf is open.
    NoLeaf,
}

/// What a seed still needs before it can grow upwards, as shares from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Germination {
    pub roots: f32,
    pub water: f32,
    pub nitrogen: f32,
    pub phosphorus: f32,
    pub potassium: f32,
}

impl Germination {
    pub fn is_ready(self) -> bool {
        [self.roots, self.water, self.nitrogen, self.phosphorus, self.potassium].iter().all(|&share| share >= 1.0)
    }
}

impl Plant {
    /// What the plant can spend.
    pub fn stores(&self) -> Amounts {
        Amounts {
            sunlight: self.sugar, carbon: self.carbon, water: self.water,
            nitrogen: self.nitrogen, phosphorus: self.phosphorus, potassium: self.potassium,
        }
    }

    fn pay(&mut self, cost: Amounts) {
        self.sugar -= cost.sunlight;
        self.carbon -= cost.carbon;
        self.water -= cost.water;
        self.nitrogen -= cost.nitrogen;
        self.phosphorus -= cost.phosphorus;
        self.potassium -= cost.potassium;
    }
}

impl World {
    /// Living pieces that grow straight out of a node.
    pub fn arms_of(&self, node: usize) -> u32 {
        self.live_nodes()[node + 1..].iter().filter(|n| n.kind != part::REMOVED && n.parent as usize == node).count() as u32
    }

    /// How many more runs can start at a node. A plain node carries one, and each upgrade adds a fork.
    pub fn free_forks(&self, node: usize) -> u32 {
        (self.nodes[node].level + 1).saturating_sub(self.arms_of(node))
    }

    /// Length of one piece grown from here. The first ones are short.
    fn piece_length(&self, node: usize) -> f32 {
        let n = &self.nodes[node];
        let plant = &self.plants[n.plant as usize];
        let traits = &self.species[plant.species as usize];
        let (step, count) = if n.kind == part::ROOT { (traits.root_step, plant.roots) } else { (traits.shoot_step, plant.shoots) };
        step * if count < 4 { 0.5 } else { 0.92f32.powi(n.order.min(4) as i32) }
    }

    pub fn cost(&self, node: usize, what: Move) -> Amounts {
        let n = &self.nodes[node];
        let traits = &self.species[self.plants[n.plant as usize].species as usize];
        let root = n.kind == part::ROOT;
        let build = |sunlight: f32, green: f32, water: f32| Amounts {
            sunlight,
            carbon: sunlight * CARBON_SHARE,
            water,
            nitrogen: traits.need_n * green,
            phosphorus: traits.need_p * green,
            potassium: traits.need_k * green,
        };
        match what {
            Move::Upgrade => {
                let next = (n.level + 1) as f32;
                if root { build(1.3 * next, 0.05 * next, 0.05 * next) } else { build(2.4 * next, 0.12 * next, 0.08 * next) }
            }
            Move::Extend { .. } | Move::Split { .. } | Move::Reach { .. } => {
                // A run that meets something in its way costs less.
                let long: f32 = self.routes(node, what).iter().map(|r| r.length * r.ends.len() as f32).sum();
                let long = if long > 0.0 { long } else { self.piece_length(node) };
                // Roots need nothing from the ground, so a thirsty or starved plant can always look for more.
                // A seedling's first ones are cheap, so that one bad guess about where the water is can be mended.
                let young = 0.35 + 0.65 * (self.plants[n.plant as usize].roots as f32 / 20.0).min(1.0);
                if root { build(ROOT_COST * long * young, 0.0, 0.0) } else { build(SHOOT_COST * long, 0.10 * long, 0.06 * long) }
            }
        }
    }

    /// The directions that a move grows in, whether or not there is room.
    pub fn arms(&self, node: usize, what: Move) -> Vec<[f32; 3]> {
        let n = &self.nodes[node];
        let (angle, turn, count) = match what {
            Move::Upgrade | Move::Reach { .. } => return Vec::new(),
            Move::Extend { angle, turn } => (angle, turn, 1),
            Move::Split { angle, turn } => (angle, turn, self.free_forks(node)),
        };
        (0..count).map(|k| lean([n.dx, n.dy, n.dz], angle, turn + k as f32 * std::f32::consts::TAU / count as f32)).collect()
    }

    /// Every run that a move would grow.
    pub fn routes(&self, node: usize, what: Move) -> Vec<Route> {
        let Move::Reach { points } = what else {
            return self.arms(node, what).into_iter().map(|dir| {
                let ends = self.run(node, dir);
                Route { dir, length: self.piece_length(node), clear: !ends.is_empty(), ends }
            }).collect();
        };
        points.iter().filter(|&&p| p != NONE).map(|&p| self.route_to(node, p as usize)).collect()
    }

    /// A straight run to the middle of a cell.
    fn route_to(&self, node: usize, cell: usize) -> Route {
        let n = &self.nodes[node];
        let to = self.middle(cell);
        let way = [to[0] - n.x, to[1] - n.y, to[2] - n.z];
        let far = way.iter().map(|w| w * w).sum::<f32>().sqrt().max(1e-6);
        let dir = way.map(|w| w / far);
        let count = (far / self.piece_length(node)).ceil().max(1.0) as u32;
        let ends: Vec<[f32; 3]> = (1..=count.min(RUN))
            .map(|k| std::array::from_fn(|i| [n.x, n.y, n.z][i] + way[i] * k as f32 / count as f32))
            .take_while(|&at| self.has_room(n.kind, at))
            .collect();
        // Growth can bend sideways and a little back, but it doesn't turn around.
        let onwards = dir[0] * n.dx + dir[1] * n.dy + dir[2] * n.dz > -0.35;
        Route { dir, length: far / count as f32, clear: onwards && far > 0.3 && ends.len() == count as usize, ends }
    }

    /// The middle of a cell.
    pub fn middle(&self, cell: usize) -> [f32; 3] {
        let (nx, nz) = (self.env.nx as usize, self.env.nz as usize);
        [cell % nx, cell / nx / nz, cell / nx % nz].map(|i| (i as f32 + 0.5) * self.env.cell)
    }

    /// The points of the grid that one run from a node can get to, nearest first. Those that the plant already has a
    /// piece of the same kind in are left out.
    pub fn reachable(&self, node: usize) -> Vec<usize> {
        let Some(&n) = self.live_nodes().get(node) else { return Vec::new() };
        let far = self.piece_length(node) * RUN as f32;
        let taken: Vec<usize> = self.live_nodes().iter()
            .filter(|m| m.plant == n.plant && m.kind == n.kind && (m.x - n.x).abs().max((m.y - n.y).abs()).max((m.z - n.z).abs()) < far + self.env.cell)
            .map(|m| self.cell(m.x, m.y, m.z))
            .collect();
        let steps = (far / self.env.cell).ceil() as i32;
        let around = move || -steps..=steps;
        let (nx, ny, nz) = (self.env.nx as i32, self.env.ny as i32, self.env.nz as i32);
        let [x, y, z] = [n.x, n.y, n.z].map(|v| (v / self.env.cell) as i32);
        let mut found: Vec<(f32, usize)> = around()
            .flat_map(|dy| around().flat_map(move |dz| around().map(move |dx| (x + dx, y + dy, z + dz))))
            .filter(|&(x, y, z)| (0..nx).contains(&x) && (0..ny).contains(&y) && (0..nz).contains(&z))
            .map(|(x, y, z)| (x + nx * (z + nz * y)) as usize)
            .filter(|cell| !taken.contains(cell))
            .filter_map(|cell| {
                let route = self.route_to(node, cell);
                route.clear.then_some((route.length * route.ends.len() as f32, cell))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, cell)| cell).collect()
    }

    /// Where a run of growth would end up, piece by piece, stopping where something is in the way.
    pub fn run(&self, node: usize, dir: [f32; 3]) -> Vec<[f32; 3]> {
        let n = &self.nodes[node];
        let long = self.piece_length(node);
        (1..=RUN)
            .map(|k| [n.x + dir[0] * long * k as f32, n.y + dir[1] * long * k as f32, n.z + dir[2] * long * k as f32])
            .take_while(|&at| self.has_room(n.kind, at))
            .collect()
    }

    fn has_room(&self, kind: u32, [x, y, z]: [f32; 3]) -> bool {
        if x < 0.3 || z < 0.3 || x > self.width() - 0.3 || z > self.length() - 0.3 { return false }
        if y < self.env.cell || y > self.env.ny as f32 * self.env.cell - 0.6 { return false }
        if self.kind[self.cell(x, y, z)] == soil::ROCK { return false }
        let above = y - self.ground(x, z);
        if kind == part::ROOT { above < -0.05 } else { above > 0.05 }
    }

    /// How far the player's seed is on its way to its first leaf. `None` once that is open.
    pub fn germination(&self) -> Option<Germination> {
        let me = self.player().filter(|p| p.is_alive() && p.stage != stage::SEED && p.manual == 1)?;
        if me.shoots > 1 || me.leaf_area > 0.0 { return None }
        let shoot = self.nodes[self.player_bases()[0]?];
        if shoot.level > 0 || shoot.leaf > 0.0 { return None }
        let traits = &self.species[me.species as usize];
        // The same as `nitrogen_room` and its like in `sim/grow.blood`, without leaves.
        let share = |have: f32, need: f32| (have / (need * 0.8 * FIRST_FOOD)).min(1.0);
        let roots = self.live_nodes().iter().filter(|n| n.plant == self.env.player && n.kind == part::ROOT).count();
        Some(Germination {
            roots: (roots as f32 / FIRST_ROOTS as f32).min(1.0),
            water: (me.water / FIRST_WATER).min(1.0),
            nitrogen: share(me.nitrogen, traits.need_n),
            phosphorus: share(me.phosphorus, traits.need_p),
            potassium: share(me.potassium, traits.need_k),
        })
    }

    /// Now and then the player's plant makes a move by itself, somewhere at random and at the usual price. It never opens
    /// its own first leaf, and it is too seldom and too blind to live on.
    pub(crate) fn grow_by_itself(&mut self) {
        let Some(&me) = self.player().filter(|p| p.is_alive() && p.stage != stage::SEED && p.manual == 1) else { return };
        let luck = |k: u32| self.chance(self.env.tick, 7000 + k);
        if luck(0) >= BY_ITSELF { return }
        let kind = if luck(1) < 0.5 { part::ROOT } else { part::SHOOT };
        let mine: Vec<usize> = (0..self.env.node_count as usize).filter(|&i| self.nodes[i].plant == self.env.player && self.nodes[i].kind == kind).collect();
        if mine.is_empty() || (kind == part::SHOOT && self.germination().is_some()) { return }
        let node = mine[(luck(2) * mine.len() as f32) as usize];
        let (what, value) = if luck(3) < 0.3 {
            (Move::Upgrade, by_itself::UPGRADED)
        } else {
            let points = self.reachable(node);
            if points.is_empty() { return }
            let split = self.free_forks(node) > 1;
            let pick = |k: u32| points[(luck(k) * points.len() as f32) as usize];
            let ends = [pick(4), pick(5)];
            if split && ends[0] != ends[1] { (Move::reach(ends), by_itself::SPLIT) } else { (Move::reach([ends[0]]), by_itself::EXTENDED) }
        };
        let Ok(cost) = self.check(node, what) else { return };
        if me.stores().to_array().iter().zip(cost.to_array()).any(|(have, cost)| *have < cost * PLENTY) { return }
        self.order(node, what).expect("it was just checked");
        if let Some(slot) = self.events.get_mut(self.env.event_count as usize) {
            let n = self.nodes[node];
            *slot = Event { kind: event::BY_ITSELF, plant: self.env.player, x: n.x, y: n.y, z: n.z, value: value as f32 };
            self.env.event_count += 1;
        }
    }

    /// Whether the player can make a move now.
    pub fn check(&self, node: usize, what: Move) -> Result<Amounts, Refusal> {
        let n = self.live_nodes().get(node).ok_or(Refusal::NotYours)?;
        let me = self.player().filter(|p| p.is_alive() && p.stage != stage::SEED).ok_or(Refusal::NotYours)?;
        if n.plant != self.env.player || n.kind == part::REMOVED { return Err(Refusal::NotYours) }
        if n.kind == part::SHOOT && let Some(seed) = self.germination() {
            if !seed.is_ready() { return Err(Refusal::NoGround) }
            if what != Move::Upgrade { return Err(Refusal::NoLeaf) }
        }
        if what == Move::Upgrade {
            if n.level >= MOST_LEVEL { return Err(Refusal::MostLevel) }
        } else {
            if n.tip == 1 && n.saved >= 1.0 { return Err(Refusal::Growing) }
            let routes = self.routes(node, what);
            let exact = matches!(what, Move::Reach { .. });
            if self.free_forks(node) < if exact { routes.len().max(1) as u32 } else { 1 } { return Err(Refusal::Full) }
            let blocked = if exact { routes.is_empty() || routes.iter().any(|r| !r.clear) } else { routes.iter().all(|r| !r.clear) };
            if blocked { return Err(Refusal::Blocked) }
            if self.env.node_count as usize + 64 > self.nodes.len() { return Err(Refusal::WorldFull) }
        }
        let cost = self.cost(node, what);
        match me.stores().lacks(cost) {
            Some(what) => Err(Refusal::TooPoor(what)),
            None => Ok(cost),
        }
    }

    /// Pays for a move and makes it.
    pub fn order(&mut self, node: usize, what: Move) -> Result<(), Refusal> {
        let cost = self.check(node, what)?;
        let routes = self.routes(node, what);
        self.player_mut().expect("checked above").pay(cost);
        if what == Move::Upgrade {
            if self.nodes[node].kind == part::SHOOT && self.germination().is_some() { self.nodes[node].leaf = FIRST_LEAF }
            self.nodes[node].level += 1;
            return Ok(());
        }
        let from = self.nodes[node];
        let mut first = self.arms_of(node) == 0;
        self.nodes[node].tip = 0;
        let exact = matches!(what, Move::Reach { .. });
        for Route { dir, length, ends, .. } in routes {
            let Some(&[x, y, z]) = ends.first() else { continue };
            // The first run carries the stem on, and the others branch off it.
            let order = from.order + if first { 0 } else { 1 };
            first = false;
            self.nodes[self.env.node_count as usize] = Node {
                kind: from.kind, plant: from.plant, parent: node as u32, order, tip: 1, born: self.env.tick,
                x, y, z, dx: dir[0], dy: dir[1], dz: dir[2],
                radius: if from.kind == part::ROOT { 0.0036 } else { 0.006 },
                length, food: from.food, saved: if exact { ends.len() as u32 - 1 } else { RUN - 1 } as f32, ..Node::default()
            };
            self.env.node_count += 1;
        }
        Ok(())
    }

    /// Everything a patch still holds.
    pub fn patch_holds(&self, patch: usize) -> Amounts {
        let p = self.patches[patch];
        let mut sum = Amounts::default();
        let (nx, nz) = (self.env.nx as usize, self.env.nz as usize);
        let around = |at: f32, reach: f32, most: usize| {
            let lo = ((at - reach) / self.env.cell - 1.0).max(0.0) as usize;
            lo..(((at + reach) / self.env.cell) as usize + 2).min(most)
        };
        for y in around(p.y, p.tall + 1.5, self.env.ny as usize) {
            for z in around(p.z, p.wide, nz) {
                for x in around(p.x, p.wide, nx) {
                    let i = x + nx * (z + nz * y);
                    if self.patch[i] as usize != patch + 1 { continue }
                    let held = self.cell_holds(i);
                    sum.water += held.water;
                    sum.nitrogen += held.nitrogen;
                    sum.phosphorus += held.phosphorus;
                    sum.potassium += held.potassium;
                }
            }
        }
        sum
    }

    /// What one point of the grid holds, in the units that plants store.
    pub fn cell_holds(&self, i: usize) -> Amounts {
        // The same as `WATER_IN_CELL` and `FOOD_IN_CELL` in `sim/grow.blood`.
        Amounts {
            sunlight: 0.0,
            carbon: if self.kind[i] == soil::AIR { self.carbon[i] } else { 0.0 },
            water: self.water[i] * 5.0,
            nitrogen: self.nitrogen[i] * 0.8,
            phosphorus: self.phosphorus[i] * 0.8,
            potassium: self.potassium[i] * 0.8,
        }
    }

    /// The player's first shoot node and first root node.
    pub fn player_bases(&self) -> [Option<usize>; 2] {
        let me = self.env.player;
        [part::SHOOT, part::ROOT].map(|kind| self.live_nodes().iter().position(|n| n.plant == me && n.kind == kind && n.parent == NONE))
    }
}

/// Turns a direction away from itself by `angle`, `around` radians about it.
fn lean(d: [f32; 3], angle: f32, around: f32) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |v: [f32; 3]| {
        let size = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
        v.map(|c| c / size)
    };
    let d = unit(d);
    // Measured from a fixed direction, so that the same turn means the same thing on every upright node.
    let a = unit(cross(d, if d[1].abs() < 0.95 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] }));
    let b = cross(d, a);
    let (sin, cos) = angle.sin_cos();
    let (u, v) = (around.cos() * sin, around.sin() * sin);
    unit(std::array::from_fn(|i| d[i] * cos + a[i] * u + b[i] * v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaning_turns_by_the_angle() {
        for d in [[0.0, 1.0, 0.0], [0.6, -0.8, 0.0]] {
            for around in [0.0, 1.0, 4.0] {
                let to = lean(d, 0.7, around);
                let dot: f32 = d.iter().zip(to).map(|(a, b)| a * b).sum();
                assert!((dot - 0.7f32.cos()).abs() < 1e-5);
            }
        }
    }
}
