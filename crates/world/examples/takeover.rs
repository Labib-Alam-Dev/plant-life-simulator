//! Checks auto mode: how often the computer player still wins when it takes a badly grown plant over partway.
//! `cargo run --release --example takeover -- [games] [species]`

use world::{trial::*, *};

const DAYS: u32 = 160;

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u32>().expect("numbers only"));
    let games = args.next().unwrap_or(12);
    let only = args.next();
    let seeds: Vec<u32> = (0..games).map(|i| 12000 + i * 17).collect();
    let forests = parallel(&seeds, 4, |&seed| forest(seed, Size::SMALL));
    for (kind, species) in species().iter().enumerate().filter(|(k, _)| only.is_none_or(|o| o as usize == *k)) {
        for day in [0, 1, 10, 20] {
            // 1: won, 2: died after the change, 3: died before it.
            let ends = parallel(&forests, 4, |forest| {
                let mut world = forest.clone();
                world.plant_player(kind as u32);
                let mut first = Bot::new(random_genes(world.env.seed * 3 + kind as u32), 5);
                let mut auto = None;
                for hour in 0..DAYS * DAY {
                    world.tick();
                    match world.outcome() {
                        Outcome::Won => return 1,
                        Outcome::Lost => return if hour < day * DAY { 3 } else { 2 },
                        Outcome::Playing => {}
                    }
                    if hour < day * DAY { first.play(&mut world); continue }
                    if auto.is_none() { auto = Bot::take_over(&world) }
                    if let Some(bot) = &mut auto { bot.play(&mut world) }
                }
                0
            });
            let count = |end| ends.iter().filter(|&&e| e == end).count();
            println!("{} from day {day}: won {} of {games}, died after {}, died before {}", species.name, count(1), count(2), count(3));
        }
    }
}
