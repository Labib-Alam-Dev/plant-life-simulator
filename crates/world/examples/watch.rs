//! Prints how a forest develops. `cargo run --release --example watch -- [seed] [small]`

use std::time::Instant;
use world::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    let size = if args.iter().any(|a| a == "small") { Size::SMALL } else { Size::FULL };
    let mut world = World::new(seed, size);
    world.plant_forest();
    let mut causes = [[0u32; 6]; 3];
    let start = Instant::now();
    for tick in 1..=DAY * 180 {
        world.tick();
        for e in world.recent_events().iter().filter(|e| e.kind == event::DIED) {
            causes[world.plants[e.plant as usize].species as usize][e.value as usize] += 1;
        }
        if tick % (DAY * 15) != 0 { continue }
        println!("day {:3}  {:6} nodes  {:.1} s", tick / DAY, world.env.node_count, start.elapsed().as_secs_f32());
        for (k, info) in species().iter().enumerate() {
            let of: Vec<&Plant> = world.plants.iter().filter(|p| p.species == k as u32 && p.is_alive()).collect();
            let old: Vec<&&Plant> = of.iter().filter(|p| p.generation == 0).collect();
            let mean = |f: fn(&Plant) -> f32| old.iter().map(|p| f(p)).sum::<f32>() / old.len().max(1) as f32;
            println!(
                "  {:5} alive {:3} old {:2} adults {:2} | height {:4.1} leaf {:5.1} depth {:.1} spread {:.1} roots {:5.0} m | sugar {:5.1} health {:.2} light {:.2} water {:.2} N {:.2} P {:.2} | seeds {:3} kids {:2} | died {:?}",
                info.name, of.len(), old.len(), of.iter().filter(|p| p.stage == stage::ADULT).count(), mean(|p| p.height),
                mean(|p| p.leaf_area), mean(|p| p.root_depth), mean(|p| p.root_spread), mean(|p| p.root_length),
                mean(|p| p.sugar), mean(|p| p.health), mean(|p| p.light_ok), mean(|p| p.water_ok), mean(|p| p.nitrogen_ok),
                mean(|p| p.phosphorus_ok), of.iter().map(|p| p.seeds).sum::<u32>(), of.iter().filter(|p| p.generation > 0 && p.stage >= 3).count(),
                &causes[k][1..5],
            );
        }
    }
}
