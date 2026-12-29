//! The promise the game makes, in short form: grow the way the mature trees of your kind grow and you win,
//! grow the way another kind does and you don't. `examples/contest.rs` checks it at length.

use world::{trial::*, *};

const DAYS: u32 = 160;

#[test]
fn copying_wins_and_the_wrong_way_loses() {
    // Evolution never saw these worlds.
    let seeds = [9001, 9018, 9035];
    let forests = parallel(&seeds, 4, |&seed| forest(seed, Size::SMALL));
    let kinds = species().len();
    let mut games = Vec::new();
    for f in 0..seeds.len() {
        for k in 0..kinds {
            games.push((f, k, k));
            games.push((f, k, (k + 1 + f % 2) % kinds));
        }
    }
    let ends = parallel(&games, 4, |&(f, k, way)| play(&forests[f], k as u32, species()[way].genes, DAYS));
    let wins = |copy: bool| games.iter().zip(&ends).filter(|((_, k, way), t)| (k == way) == copy && t.won).count();
    let told: Vec<String> = games
        .iter()
        .zip(&ends)
        .map(|(&(f, k, way), t)| format!("{} growing like {} in world {}: {t:?}", species()[k].name, species()[way].name, seeds[f]))
        .collect();
    assert!(wins(true) >= 7, "copying won only {} of 9\n{}", wins(true), told.join("\n"));
    assert!(wins(false) <= 1, "the wrong way won {} of 9\n{}", wins(false), told.join("\n"));
}
