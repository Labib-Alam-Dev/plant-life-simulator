//! Times one soil step in Blood against the same loop in Rust.
//! Run with `cargo run --release --example speed`.

use sim_bridge::{GridSize, Sim};
use std::time::Instant;

fn spread_rust(src: &[f32], dst: &mut [f32], size: GridSize, rate: f32) {
    let (nx, ny, nz) = (size.x as usize, size.y as usize, size.z as usize);
    let layer = nx * nz;
    for y in 0..ny {
        for z in 0..nz {
            let row = nx * (z + nz * y);
            for x in 0..nx {
                let i = row + x;
                let here = src[i];
                let mut flow = 0.0;
                if x > 0 { flow += src[i - 1] - here }
                if x + 1 < nx { flow += src[i + 1] - here }
                if z > 0 { flow += src[i - nx] - here }
                if z + 1 < nz { flow += src[i + nx] - here }
                if y > 0 { flow += src[i - layer] - here }
                if y + 1 < ny { flow += src[i + layer] - here }
                dst[i] = here + rate * flow;
            }
        }
    }
}

fn median_ms(mut step: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..41)
        .map(|_| {
            let start = Instant::now();
            step();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() {
    let sim = Sim::load().unwrap();
    let size = GridSize { x: 256, y: 64, z: 256 };
    let src: Vec<f32> = (0..size.cells()).map(|i| (i % 97) as f32).collect();
    let mut a = vec![0.0; size.cells()];
    let mut b = a.clone();
    let blood = median_ms(|| sim.soil_spread(&src, &mut a, size, 0.1));
    let rust = median_ms(|| spread_rust(&src, &mut b, size, 0.1));
    assert_eq!(a, b, "Blood and Rust disagree");
    println!("{} cells, one thread: Blood {blood:.2} ms, Rust {rust:.2} ms", size.cells());
}
