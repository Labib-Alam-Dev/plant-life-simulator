//! Follows one computer player through a grown forest.
//! `cargo run --release --example trace -- SPECIES [seed] [genes-of SPECIES]` (`ALL=1` prints every day)
use world::{trial::*, *};
fn main() {
    let a: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let kind = a[0];
    let genes = species()[*a.get(2).unwrap_or(&kind) as usize].genes;
    let mut w = forest(*a.get(1).unwrap_or(&9000), Size::SMALL);
    w.plant_player(kind);
    let mut bot = Bot::new(genes, w.env.seed * 31 + kind + 7);
    let me = w.env.player;
    let (mut sprouted, mut died, mut dropped) = (0, [0; 7], 0);
    let p = w.player().unwrap();
    println!("soil water {:?}", [0.2, 0.7, 1.2, 2.2, 3.2, 4.2, 5.2].map(|d| w.water[w.cell(p.x, p.y - d, p.z)]));
    for t in 1..=150 * DAY {
        w.tick();
        bot.play(&mut w);
        for e in w.recent_events() {
            let Some(p) = w.plants.get(e.plant as usize) else { continue };
            if e.kind == event::SEED_RELEASED && e.plant == me { dropped += 1 }
            if e.kind == event::BRANCH_BROKE && e.plant == me { println!("  day {} broke, carrying {:.1} wind {:.0}", t / DAY, e.value, w.env.wind) }
            if p.founder != me || e.plant == me { continue }
            if e.kind == event::SPROUTED { sprouted += 1 }
            if e.kind == event::DIED { died[e.value as usize] += 1 }
        }
        if t % (DAY * 10) == 0 || ((t <= 10 * DAY || std::env::var("ALL").is_ok()) && t % DAY == 12) {
            let p = w.player().unwrap();
            let count = |s: u32| w.plants.iter().filter(|p| p.stage == s).count();
            println!("day {:3} need {:.0} st {} leaf {:5.1} h {:4.1} roots {:4.0} deep {:.1} wide {:4.1} sugar {:5.1} in {:.2} up {:.2} L {:.2} W {:.2} N {:.2} P {:.2} K {:.2} C {:.1} hp {:.2} | seeds {} dropped {} sprouted {} died {:?} est {} | seeds {} seedl {} sap {} ad {} dead {} nodes {}",
                t / DAY, w.winter_store(), p.stage, p.leaf_area, p.height, p.root_length, p.root_depth, p.root_spread, p.sugar, p.mean_income, p.mean_upkeep, p.light_ok, p.water_ok, p.nitrogen_ok, p.phosphorus_ok, p.potassium_ok, p.carbon, p.health,
                p.seeds, dropped, sprouted, &died[1..], w.env.established, count(1), count(2), count(3), count(4), count(5), w.env.node_count);
            if p.stage == 5 { println!("cause {}", p.cause); break }
        }
    }
}
