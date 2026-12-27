use sim_bridge::{GridSize, Sim};

#[test]
fn water_spreads_and_none_is_lost() {
    let sim = Sim::load().unwrap();
    let size = GridSize { x: 9, y: 7, z: 5 };
    let mut now = vec![0.0; size.cells()];
    let mut next = now.clone();
    now[4 + 9 * (2 + 5 * 3)] = 100.0;
    for _ in 0..50 {
        sim.soil_spread(&now, &mut next, size, 0.1);
        std::mem::swap(&mut now, &mut next);
    }
    let total: f32 = now.iter().sum();
    assert!((total - 100.0).abs() < 0.01, "total is {total}");
    assert!(now.iter().all(|&w| w > 0.0));
}

#[test]
#[should_panic(expected = "refused")]
fn a_wrong_size_is_refused() {
    let sim = Sim::load().unwrap();
    sim.soil_spread(&[0.0; 4], &mut [0.0; 4], GridSize { x: 3, y: 1, z: 1 }, 0.1);
}
