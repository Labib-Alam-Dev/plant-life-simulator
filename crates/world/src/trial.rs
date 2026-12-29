//! Computer players, for tuning the world and checking that its promise holds: a seed wins by growing the way
//! the mature trees of its species grow.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{PATCHES, soil, DAY, Genes, Move, NONE, Node, Outcome, Refusal, Size, World, part, species, stage};

/// How one computer player's game ended.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trial {
    pub won: bool,
    /// Days from planting to the win, to the death, or to the end of the trial.
    pub days: u32,
    pub established: u32,
    /// The `cause` of death, or 0 while the plant lives.
    pub cause: u32,
}

/// The forest a player's seed is planted in.
pub fn forest(seed: u32, size: Size) -> World {
    let genes: Vec<Genes> = species().iter().map(|s| s.genes).collect();
    forest_with(seed, size, &genes)
}

/// The same, with trees that grow by other genes, one set a species.
pub fn forest_with(seed: u32, size: Size, genes: &[Genes]) -> World {
    let mut world = World::new(seed, size);
    world.plant_forest_with(genes);
    world.mature(&mut |_| true);
    world
}

/// A computer player. It makes the same moves as a person, and picks them to grow a plant shaped by `genes`.
pub struct Bot {
    genes: Genes,
    state: u32,
    /// Sunlight spent on roots and on shoots so far.
    spent: [f32; 2],
    /// Grows more roots before a storm could blow the plant over. Auto mode does, and the trials of growth patterns don't.
    careful: bool,
}

impl Bot {
    pub fn new(genes: Genes, seed: u32) -> Self {
        Self { genes, state: seed | 1, spent: [0.0; 2], careful: false }
    }

    /// One that takes over the plant in `world` as it is, and grows it the way the mature trees of its species grow.
    pub fn take_over(world: &World) -> Option<Self> {
        let me = world.player()?;
        let mut bot = Self::new(species()[me.species as usize].genes, world.env.seed.wrapping_mul(31).wrapping_add(world.env.tick));
        bot.careful = true;
        // What was spent so far, by how much there is of each part.
        bot.spent = [me.roots as f32, me.shoots as f32];
        Some(bot)
    }

    fn roll(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        (self.state >> 8) as f32 / 16_777_216.0
    }

    /// Makes at most one move.
    pub fn play(&mut self, world: &mut World) {
        let Some(&me) = world.player().filter(|p| p.is_alive()) else { return };
        if let Some(seed) = world.germination() {
            // Roots first, but never with what the first leaf costs.
            let base = world.player_bases()[0].expect("a seed has a shoot");
            if seed.is_ready() {
                let _ = world.order(base, Move::Upgrade);
                return;
            }
            if me.sugar < 9.0 || me.roots >= 12 { return }
        }
        // Enough left over for the night.
        let spare = me.sugar - (me.mean_upkeep * (10.0 + 40.0 * self.genes.reserve)).max(world.winter_store());
        if spare < 1.0 { return }
        let mut share = 0.06 + 0.69 * self.genes.roots;
        if me.stage == stage::SEEDLING { share = share.max(0.4) }
        // First a few roots, and more of them whenever the plant goes short of something from the ground.
        let least = me.water_ok.min(me.nitrogen_ok).min(me.phosphorus_ok).min(me.potassium_ok);
        let below = me.roots < 4 || me.shoots == 1 && me.leaf_area == 0.0 || least < 0.25 || self.careful && could_topple(&me) || self.spent[0] <= share * (self.spent[0] + self.spent[1]);
        let kind = if below { part::ROOT } else { part::SHOOT };
        let nodes: Vec<(usize, Node)> = world.live_nodes().iter().copied().enumerate().filter(|(_, n)| n.plant == world.env.player && n.kind == kind).collect();
        let mut ends = vec![true; nodes.len()];
        for (_, n) in &nodes {
            if n.parent != NONE && let Ok(up) = nodes.binary_search_by_key(&(n.parent as usize), |(i, _)| *i) { ends[up] = false }
        }
        // A few tries, since many places have no room.
        for _ in 0..6 {
            // The best of three drawn at random is usually a good one.
            let upgrade = nodes.len() > 4 && self.roll() < if below { 0.45 } else { 0.25 + 0.4 * self.genes.leaves };
            let mut best: Option<(f32, usize, Node)> = None;
            for _ in 0..3 {
                let k = (self.roll() * nodes.len() as f32) as usize;
                let Some(&(i, n)) = nodes.get(k) else { continue };
                if !upgrade && !ends[k] && world.free_forks(i) == 0 { continue }
                let score = n.food + if upgrade { -0.4 * n.level as f32 } else if ends[k] { 0.4 } else { 0.0 } + 0.2 * self.roll();
                if best.is_none_or(|b| score > b.0) { best = Some((score, i, n)) }
            }
            let Some((_, i, n)) = best else { continue };
            let what = if upgrade { Move::Upgrade } else if below { self.root_move(world, &me, i, &n) } else { self.shoot_move(world, i, &n) };
            match world.check(i, what) {
                Ok(cost) if cost.sunlight <= spare => {
                    self.spent[if below { 0 } else { 1 }] += cost.sunlight;
                    world.order(i, what).expect("it was just checked");
                    return;
                }
                // Save up.
                Ok(_) | Err(Refusal::TooPoor(_)) => return,
                Err(_) => {}
            }
        }
    }

    /// The turn, out of a few, whose arms point closest to where they should.
    fn best_turn(&mut self, world: &World, node: usize, make: impl Fn(f32, f32) -> Move, wish: impl Fn([f32; 3]) -> f32) -> Move {
        let mut best = (f32::MIN, make(0.6, 0.0));
        for _ in 0..12 {
            let what = make(0.1 + 1.3 * self.roll(), self.roll() * std::f32::consts::TAU);
            let arms = world.arms(node, what);
            let open = arms.iter().filter(|&&d| !world.run(node, d).is_empty()).count();
            let score = arms.iter().map(|&d| wish(d)).sum::<f32>() / arms.len().max(1) as f32 + open as f32 * 0.5;
            if score > best.0 { best = (score, what) }
        }
        best.1
    }

    fn root_move(&mut self, world: &World, me: &crate::Plant, i: usize, n: &Node) -> Move {
        let goal = 0.3 + 6.7 * self.genes.depth * self.genes.depth;
        let deep = world.ground(n.x, n.z) - n.y;
        let fall = ((goal - deep) / 1.2).clamp(-1.0, 1.0);
        let out = [n.x - me.x, n.z - me.z];
        let far = (out[0] * out[0] + out[1] * out[1]).sqrt().max(0.3);
        // The nearest patch of what it is shortest of, among those at the depth it grows in.
        let short = [
            (me.water_ok, soil::WATER), (me.nitrogen_ok, soil::NITRATE), (me.phosphorus_ok, soil::PHOSPHATE), (me.potassium_ok, soil::POTASH),
        ];
        let need = short.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("four of them").1;
        let to = (0..PATCHES)
            .map(|p| world.patches[p])
            .filter(|p| p.kind as u8 == need && (world.ground(p.x, p.z) - p.y - goal).abs() < 0.3 + 0.35 * goal)
            .map(|p| [p.x - n.x, p.y - n.y, p.z - n.z])
            .map(|d| (d, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.2)))
            .filter(|(_, away)| *away < 7.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let wish = move |d: [f32; 3]| match to {
            Some((to, away)) => 1.5 * (d[0] * to[0] + d[1] * to[1] + d[2] * to[2]) / away,
            None => 1.0 - (d[1] + fall).abs() + 0.5 * (d[0] * out[0] + d[2] * out[1]) / far,
        };
        let split = world.free_forks(i) > 1 && self.roll() < 0.3 + 0.7 * self.genes.root_forks;
        self.best_turn(world, i, |angle, turn| if split { Move::Split { angle, turn } } else { Move::Extend { angle, turn } }, wish)
    }

    fn shoot_move(&mut self, world: &World, i: usize, n: &Node) -> Move {
        let up = if n.order == 0 { 0.6 + 0.4 * self.genes.height } else { 0.1 + 0.6 * self.genes.height };
        let wish = move |d: [f32; 3]| 1.0 - (d[1] - up).abs();
        let split = world.free_forks(i) > 1 && self.roll() < 0.3 + 0.7 * self.genes.branching;
        self.best_turn(world, i, |angle, turn| if split { Move::Split { angle, turn } } else { Move::Extend { angle, turn } }, wish)
    }
}

/// Whether wind could blow the plant over, by the rule in `sim/grow.blood`. The wind is far above any storm's, so that
/// there is time to grow roots.
fn could_topple(me: &crate::Plant) -> bool {
    let push = 30.0 * 30.0 * me.leaf_area * me.height * 0.0006;
    let hold = me.root_length * (0.5 + me.root_spread.min(5.0) * 0.35 + me.root_depth.min(5.0) * 0.2);
    me.height > 1.5 && push > hold * 0.8
}

/// Plays one game in a copy of `forest`, growing a plant shaped by `genes`, for at most `days`.
pub fn play(forest: &World, kind: u32, genes: Genes, days: u32) -> Trial {
    let mut world = forest.clone();
    world.plant_player(kind);
    let mut bot = Bot::new(genes, world.env.seed * 31 + kind + 7);
    let mut ticks = 0;
    while world.outcome() == Outcome::Playing && ticks < days * DAY {
        world.tick();
        bot.play(&mut world);
        ticks += 1;
    }
    Trial {
        won: world.outcome() == Outcome::Won,
        days: ticks / DAY,
        established: world.env.established,
        cause: world.player().map_or(0, |p| p.cause),
    }
}

/// Runs `work` on every item over a few threads, keeping the order.
pub fn parallel<T: Sync, R: Send>(items: &[T], threads: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return mine };
                        mine.push((i, work(item)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("a trial panicked")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// Repeatable random genes for a world seed.
pub fn random_genes(seed: u32) -> Genes {
    let mut state = seed.wrapping_mul(0x9E37_79B1) ^ 0x5BD1_E995;
    Genes::from_array(std::array::from_fn(|_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / 16_777_216.0
    }))
}
