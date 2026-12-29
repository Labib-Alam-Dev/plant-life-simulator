//! Evolves each species' genes for its own habitat, by playing them the way a player's seed is played: planted
//! in a grown forest and scored on the saplings it raises. The winners go into `data/species.toml`.
//!
//! `cargo run --release --example evolve -- [generations] [only SPECIES] [wide] [dry]`
//!
//! `wide` starts by looking far from the genes in the file, for when the rules have changed a lot. `dry` writes nothing.
//!
//! New forests grow by the latest genes, so rivals keep up with the players.

use world::{trial::*, *};

const DAYS: u32 = 160;
const SIZE: Size = Size::SMALL;
const BROOD: usize = 12;
const PARENTS: usize = 4;
const FORESTS: usize = 12;
const NAMES: [&str; 8] = ["roots", "leaves", "depth", "root_forks", "height", "branching", "fruit", "reserve"];

/// Saplings raised, up to the goal, and days to spare once it is reached.
fn score(t: &Trial) -> f32 {
    let alive = if t.cause == 0 { 1.0 } else { t.days as f32 / DAYS as f32 };
    let spare = if t.won { 3.0 + (DAYS - t.days) as f32 / 14.0 } else { 0.0 };
    t.established.min(GOAL) as f32 + spare + alive
}

/// A small repeatable random source.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }

    /// Roughly normal, with mean 0 and spread 1.
    fn bell(&mut self) -> f32 {
        (0..12).map(|_| self.roll()).sum::<f32>() - 6.0
    }
}

fn now(mean: &[[f32; 8]]) -> Vec<Genes> {
    mean.iter().map(|g| Genes::from_array(*g)).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let generations: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(8);
    let only = args.iter().position(|a| a == "only").and_then(|i| args.get(i + 1)?.parse::<usize>().ok());
    let dry = args.iter().any(|a| a == "dry");
    let wide = args.iter().any(|a| a == "wide");
    let kinds: Vec<usize> = (0..species().len()).filter(|k| only.is_none_or(|o| o == *k)).collect();

    let mut mean: Vec<[f32; 8]> = species().iter().map(|s| s.genes.to_array()).collect();
    let mut spread = vec![[if wide { 0.2f32 } else { 0.1 }; 8]; species().len()];
    let mut dice = Dice(20_260_101);
    let mut seeds: Vec<u32> = (0..FORESTS as u32).map(|i| 100 + i * 7).collect();
    let mut forests = parallel(&seeds, 3, |&s| forest_with(s, SIZE, &now(&mean)));
    for generation in 0..generations {
        if generation > 0 {
            // Two forests make way each time, so genes can't lean on the luck of one world.
            let fresh: Vec<u32> = (0..2).map(|i| 500 + (generation * 2 + i) as u32 * 7).collect();
            let grown = parallel(&fresh, 2, |&s| forest_with(s, SIZE, &now(&mean)));
            for (seed, world) in fresh.into_iter().zip(grown) {
                seeds.remove(0);
                forests.remove(0);
                seeds.push(seed);
                forests.push(world);
            }
        }
        let mut jobs = Vec::new();
        for &k in &kinds {
            for b in 0..BROOD {
                let genes: [f32; 8] = std::array::from_fn(|g| match b {
                    0 => mean[k][g],
                    // The first brood also looks far from home.
                    _ if wide && generation == 0 && b % 2 == 0 => dice.roll(),
                    _ => (mean[k][g] + dice.bell() * spread[k][g]).clamp(0.0, 1.0),
                });
                for f in 0..FORESTS { jobs.push((k, b, genes, f)) }
            }
        }
        let trials = parallel(&jobs, 3, |&(k, _, genes, f)| play(&forests[f], k as u32, Genes::from_array(genes), DAYS));
        for &k in &kinds {
            let mut brood: Vec<(f32, usize, [f32; 8])> = (0..BROOD)
                .map(|b| {
                    let mine: Vec<usize> = (0..jobs.len()).filter(|&j| jobs[j].0 == k && jobs[j].1 == b).collect();
                    let wins = mine.iter().filter(|&&j| trials[j].won).count();
                    (mine.iter().map(|&j| score(&trials[j])).sum::<f32>() / FORESTS as f32, wins, jobs[mine[0]].2)
                })
                .collect();
            let old = brood[0];
            brood.sort_by(|a, b| b.0.total_cmp(&a.0));
            for g in 0..8 {
                let middle = brood[..PARENTS].iter().map(|b| b.2[g]).sum::<f32>() / PARENTS as f32;
                let apart = (brood[..PARENTS].iter().map(|b| (b.2[g] - middle).powi(2)).sum::<f32>() / PARENTS as f32).sqrt();
                mean[k][g] += (middle - mean[k][g]) * 0.6;
                spread[k][g] = (spread[k][g] * 0.4 + apart * 0.6).max(0.03);
            }
            println!(
                "{generation:2} {:5} mean {:5.1} ({}/{FORESTS} won)  best {:5.1} ({}/{FORESTS})  {}",
                species()[k].name, old.0, old.1, brood[0].0, brood[0].1,
                mean[k].iter().zip(NAMES).map(|(v, n)| format!("{n} {v:.2}")).collect::<Vec<_>>().join("  "),
            );
        }
        if !dry { write(&mean) }
    }
}

/// Puts the genes into the species file and leaves the rest of it as it was.
fn write(genes: &[[f32; 8]]) {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/species.toml");
    let text = std::fs::read_to_string(path).expect("the species file can be read");
    let (mut kind, mut inside, mut out) = (0, false, String::new());
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.starts_with("[species.genes]");
            if line.starts_with("[[species]]") { kind += 1 }
        }
        let name = line.split('=').next().unwrap_or("").trim();
        match NAMES.iter().position(|n| *n == name) {
            Some(g) if inside => {
                let note = line.find('#').map_or(String::new(), |i| format!(" {}", &line[i..]));
                out += &format!("{name} = {:.2}{note}\n", genes[kind - 1][g]);
            }
            _ => out += &format!("{line}\n"),
        }
    }
    std::fs::write(path, out).expect("the species file can be written");
}
