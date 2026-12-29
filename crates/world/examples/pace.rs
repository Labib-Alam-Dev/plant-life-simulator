//! How long the player's plant takes to open its first leaf, grow up and win, and what becomes of one that is left alone.
//! `cargo run --release --example pace -- [games]`

use world::{trial::*, *};

const DAYS: u32 = 160;
/// Minutes that a day lasts at normal speed.
const MINUTES: f32 = 5.0;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// A computer player that copies the mature trees of its kind.
    Copies,
    /// The same one, but it stops once the first leaf is open.
    OnlyStarts,
    Nobody,
}

#[derive(Clone, Copy, Default)]
struct Run {
    leaf: Option<u32>,
    adult: Option<u32>,
    won: Option<u32>,
    died: Option<u32>,
    area: f32,
}

fn run(forest: &World, kind: u32, way: Way) -> Run {
    let mut world = forest.clone();
    world.plant_player(kind);
    let mut bot = Bot::new(species()[kind as usize].genes, world.env.seed * 31 + kind + 7);
    let mut out = Run::default();
    for hour in 0..DAYS * DAY {
        world.tick();
        let me = *world.player().expect("there is a player");
        if out.leaf.is_none() && me.leaf_area > 0.0 { out.leaf = Some(hour) }
        if out.adult.is_none() && me.stage == stage::ADULT { out.adult = Some(hour) }
        out.area = out.area.max(me.leaf_area);
        match world.outcome() {
            Outcome::Won => { out.won = Some(hour); break }
            Outcome::Lost => { out.died = Some(hour); break }
            Outcome::Playing => {}
        }
        if way == Way::Copies || way == Way::OnlyStarts && out.leaf.is_none() { bot.play(&mut world) }
    }
    out
}

fn main() {
    let games: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8);
    let seeds: Vec<u32> = (0..games).map(|i| 9000 + i * 17).collect();
    let forests = parallel(&seeds, 4, |&seed| forest(seed, Size::SMALL));
    for (kind, info) in species().iter().enumerate() {
        for (way, name) in [(Way::Copies, "copies its kind"), (Way::OnlyStarts, "left alone after its first leaf"), (Way::Nobody, "left alone")] {
            let runs = parallel(&forests, 4, |f| run(f, kind as u32, way));
            let tell = |get: fn(&Run) -> Option<u32>| {
                let mut days: Vec<f32> = runs.iter().filter_map(get).map(|h| h as f32 / DAY as f32).collect();
                days.sort_by(f32::total_cmp);
                let Some(&middle) = days.get(days.len() / 2) else { return "none".to_string() };
                let hours = middle * MINUTES / 60.0;
                format!("{} of {games}, middle day {middle:.1} ({:.1} to {:.1}), {hours:.1} h at 1x, {:.1} min at 50x", days.len(), days[0], days[days.len() - 1], hours * 60.0 / 50.0)
            };
            let leaf = runs.iter().map(|r| r.area).sum::<f32>() / games as f32;
            println!("{} {name}: most leaf {leaf:.1} m2\n  first leaf {}\n  mature {}\n  won {}\n  died {}", info.name, tell(|r| r.leaf), tell(|r| r.adult), tell(|r| r.won), tell(|r| r.died));
        }
    }
}
