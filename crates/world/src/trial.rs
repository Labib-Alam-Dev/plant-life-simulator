//! Computer players, for tuning the world and checking that its promise holds: a seed wins by growing the way
//! the mature trees of its species grow.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{DAY, FOREST_AGE, Genes, Outcome, Size, World, species};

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
    for _ in 0..FOREST_AGE * DAY + 5 { world.tick() }
    world
}

/// Plays one game in a copy of `forest` with fixed genes, for at most `days`.
pub fn play(forest: &World, kind: u32, genes: Genes, days: u32) -> Trial {
    let mut world = forest.clone();
    world.plant_player(kind, genes);
    let mut ticks = 0;
    while world.outcome() == Outcome::Playing && ticks < days * DAY {
        world.tick();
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
