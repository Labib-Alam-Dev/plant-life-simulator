//! Checks the game's promise: copy the mature trees of your species and you win, grow any other way and you don't.
//! `cargo run --release --example contest -- [games] [small] [from SEED] [only SPECIES]`

use world::{trial::*, *};

const DAYS: u32 = 160;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: u32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(10);
    let size = if args.iter().any(|a| a == "small") { Size::SMALL } else { Size::FULL };
    let from = args.iter().position(|a| a == "from").and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(9000);
    let only: Option<usize> = args.iter().position(|a| a == "only").and_then(|i| args.get(i + 1)?.parse().ok());
    let seeds: Vec<u32> = (0..games).map(|i| from + i * 17).collect();
    let kinds = species();
    let played: Vec<usize> = (0..kinds.len()).filter(|k| only.is_none_or(|o| o == *k)).collect();
    let ways: Vec<String> = kinds.iter().map(|s| format!("{} way", s.name)).chain(["random".into(), "even 0.5".into()]).collect();
    let results = parallel(&seeds, 3, |&seed| {
        let forest = forest(seed, size);
        let mut out = Vec::new();
        for &k in &played {
            for w in 0..ways.len() {
                let genes = match w {
                    w if w < kinds.len() => kinds[w].genes,
                    w if w == kinds.len() => random_genes(seed * 3 + k as u32),
                    _ => Genes::EVEN,
                };
                out.push(play(&forest, k as u32, genes, DAYS));
            }
        }
        out
    });
    let (mut own, mut other) = ((0, 0), (0, 0));
    for (row, &k) in played.iter().enumerate() {
        println!("{}", kinds[k].name);
        for (w, way) in ways.iter().enumerate() {
            let of: Vec<Trial> = results.iter().map(|r| r[row * ways.len() + w]).collect();
            let wins = of.iter().filter(|t| t.won).count();
            let mut days: Vec<u32> = of.iter().filter(|t| t.won).map(|t| t.days).collect();
            days.sort();
            let causes: Vec<usize> = [1, 2, 3, 4, 6].into_iter().map(|c| of.iter().filter(|t| !t.won && t.cause == c).count()).collect();
            let mean = of.iter().map(|t| t.established).sum::<u32>() as f32 / of.len() as f32;
            println!(
                "  {way:10} won {wins:2}/{:2}  middle win day {:3}  saplings {mean:4.1}  died of hunger, thirst, storm, no sprout, lightning {causes:?}",
                of.len(), days.get(days.len() / 2).copied().unwrap_or(0),
            );
            let tally = if w == k { &mut own } else if w <= kinds.len() { &mut other } else { continue };
            tally.0 += wins;
            tally.1 += of.len();
        }
    }
    let part = |t: (usize, usize)| t.0 as f32 * 100.0 / t.1.max(1) as f32;
    println!("copying {:.0}% of {}, wrong way {:.0}% of {}", part(own), own.1, part(other), other.1);
}
