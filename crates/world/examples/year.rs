//! How a wild forest gets through the seasons, and what the weather is like.
//! `cargo run --release --example year -- [years] [seed]`

use world::*;

fn main() {
    let arg = |n: usize, or: u32| std::env::args().nth(n).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (years, seed) = (arg(1, 3), arg(2, 9000));
    let mut world = World::new(seed, Size::SMALL);
    world.plant_forest();
    let kinds = species().len();
    let mut died = vec![[0; 7]; kinds];
    for day in 0..years * YEAR {
        let (mut cold, mut warm, mut wet, mut snow, mut wind, mut light, mut bolts, mut hail, mut fog, mut broken) = (99f32, -99f32, 0.0, 0.0, 0f32, 0.0, 0, 0.0, 0.0, 0);
        for _ in 0..DAY {
            world.tick();
            let e = &world.env;
            (cold, warm, wind) = (cold.min(e.temperature), warm.max(e.temperature), wind.max(e.wind));
            wet += e.rain;
            snow += e.snow;
            light += e.daylight;
            hail += e.hail;
            fog += e.fog;
            for event in world.recent_events() {
                match event.kind {
                    event::DIED => died[world.plants[event.plant as usize].species as usize][world.plants[event.plant as usize].cause as usize] += 1,
                    event::LIGHTNING => bolts += 1,
                    event::BRANCH_BROKE => broken += 1,
                    _ => {}
                }
            }
        }
        println!(
            "day {day:3} season {:.1}  {cold:5.1} to {warm:4.1} C  ground {:4.1}  light {light:4.1}  rain {wet:3.1} snow {snow:3.1} lying {:.2} fog {fog:3.1} hail {hail:.0} bolts {bolts} wind {wind:4.1} broken {broken}",
            world.env.season, world.env.ground_heat, world.env.snow_cover,
        );
        if day % 5 == 4 {
            for (k, info) in species().iter().enumerate() {
                let of = |s| world.plants.iter().filter(|p| p.species as usize == k && p.stage == s).count();
                let big: Vec<&Plant> = world.plants.iter().filter(|p| p.species as usize == k && p.is_alive() && p.stage >= stage::SAPLING).collect();
                let mean = |f: fn(&Plant) -> f32| big.iter().map(|p| f(p)).sum::<f32>() / big.len().max(1) as f32;
                println!(
                    "    {:5} seeds {:3} seedlings {:3} saplings {:3} adults {:3}  leaf {:4.1} sugar {:5.1} upkeep {:.3} health {:.2} water {:.2} n {:.2}  died {:?}",
                    info.name, of(1), of(2), of(3), of(4), mean(|p| p.leaf_area), mean(|p| p.sugar), mean(|p| p.mean_upkeep), mean(|p| p.health), mean(|p| p.water_ok), mean(|p| p.nitrogen_ok), died[k],
                );
            }
        }
    }
}
