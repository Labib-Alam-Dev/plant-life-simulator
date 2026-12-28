//! What has to hold for every world, whatever the balance.

use world::{trial::{Bot, forest}, *};

/// A young forest with a player in it.
fn game(seed: u32) -> World {
    let mut world = World::new(seed, Size::SMALL);
    world.plant_forest();
    for _ in 0..8 * DAY { world.tick() }
    world.plant_player(1);
    let mut bot = Bot::new(species()[1].genes, seed);
    for _ in 0..12 * DAY {
        world.tick();
        bot.play(&mut world);
    }
    world
}

/// Every byte that a save keeps, by way of a real file.
fn bytes(world: &World, name: &str) -> (std::path::PathBuf, Vec<u8>) {
    let path = std::env::temp_dir().join(format!("plants-test-{}-{name}.save", std::process::id()));
    world.save(&path).expect("the world saves");
    let saved = std::fs::read(&path).expect("the save is there");
    (path, saved)
}

#[test]
fn the_same_seed_grows_the_same_forest() {
    let saves = [(5, "a"), (5, "b"), (6, "c")].map(|(seed, name)| {
        let (path, saved) = bytes(&game(seed), name);
        std::fs::remove_file(path).expect("the save can go");
        saved
    });
    assert!(saves[0] == saves[1]);
    assert!(saves[0] != saves[2]);
}

#[test]
fn a_loaded_game_goes_on_as_if_never_saved() {
    let mut world = game(7);
    let (path, _) = bytes(&world, "before");
    let mut loaded = World::load(&path).expect("the save loads");
    std::fs::remove_file(path).expect("the save can go");
    for _ in 0..10 * DAY {
        world.tick();
        loaded.tick();
    }
    let ends = [(&world, "played"), (&loaded, "loaded")].map(|(w, name)| {
        let (path, saved) = bytes(w, name);
        std::fs::remove_file(path).expect("the save can go");
        saved
    });
    assert!(ends[0] == ends[1]);
}

#[test]
fn a_damaged_save_is_refused() {
    let (path, saved) = bytes(&World::new(8, Size::SMALL), "damaged");
    for broken in [&saved[..saved.len() / 2], b"not a save"] {
        std::fs::write(&path, broken).expect("the file can be written");
        assert!(World::load(&path).is_err());
    }
    std::fs::remove_file(path).expect("the save can go");
}

#[test]
fn values_stay_sane() {
    let world = forest(11, Size::SMALL);
    for (i, cell) in world.water.iter().enumerate() {
        assert!((0.0..=1.001).contains(cell), "water {cell} in cell {i}");
        assert!((0.0..=1.0).contains(&world.light[i]), "light {} in cell {i}", world.light[i]);
        assert!(world.nitrogen[i] >= 0.0 && world.nitrogen[i] < 10.0, "nitrogen {} in cell {i}", world.nitrogen[i]);
        assert!(world.phosphorus[i] >= 0.0 && world.phosphorus[i] < 10.0, "phosphorus {} in cell {i}", world.phosphorus[i]);
    }
    for p in world.plants.iter().filter(|p| p.is_alive()) {
        for value in [p.health, p.light_ok, p.water_ok, p.nitrogen_ok, p.phosphorus_ok] {
            assert!((0.0..=1.0).contains(&value), "{p:?}");
        }
        for value in [p.sugar, p.water, p.nitrogen, p.phosphorus, p.leaf_area, p.fruit_store] {
            assert!(value.is_finite() && value >= 0.0, "{p:?}");
        }
        assert!(p.height < 25.0 && p.root_depth < 12.0, "{p:?}");
    }
    let nodes = world.live_nodes();
    for (i, n) in nodes.iter().enumerate().filter(|(_, n)| n.kind != part::REMOVED) {
        assert!([n.x, n.y, n.z, n.radius, n.leaf, n.food, n.saved].iter().all(|v| v.is_finite()), "{n:?}");
        assert!(n.x > 0.0 && n.z > 0.0 && n.x < world.width() && n.z < world.length() && n.y > 0.0, "{n:?}");
        assert!(n.leaf >= 0.0 && n.radius > 0.0 && n.radius < 1.0, "{n:?}");
        // Parents come first, which drawing and pruning rely on.
        assert!(n.parent == NONE || ((n.parent as usize) < i && nodes[n.parent as usize].plant == n.plant), "{n:?}");
    }
}

#[test]
fn every_habitat_grows_its_own_trees() {
    let world = forest(12, Size::SMALL);
    for (kind, info) in species().iter().enumerate() {
        let adults = world.plants.iter().filter(|p| p.species == kind as u32 && p.stage == stage::ADULT).count();
        assert!(adults >= 2, "{} has {adults} mature trees", info.name);
    }
}

#[test]
fn pruning_takes_off_a_branch_and_all_it_carries() {
    let mut world = game(9);
    let me = world.env.player;
    let nodes = world.live_nodes().to_vec();
    let on_branch = |mut i: usize, root: usize| loop {
        if i == root { return true }
        if nodes[i].parent == NONE { return false }
        i = nodes[i].parent as usize;
    };
    let cut = nodes.iter().position(|n| n.plant == me && n.kind == part::SHOOT && n.parent != NONE).expect("a shoot");
    let base = nodes.iter().position(|n| n.plant == me && n.parent == NONE).expect("a base");
    let rival = nodes.iter().position(|n| n.plant != me && n.parent != NONE).expect("a rival");
    assert!(!world.prune(base) && !world.prune(rival) && !world.prune(usize::MAX));
    assert!(world.prune(cut));
    for (i, n) in world.live_nodes().iter().enumerate().filter(|(_, n)| n.plant == me) {
        assert_eq!(n.kind == part::REMOVED, nodes[i].kind == part::REMOVED || on_branch(i, cut), "node {i}");
    }
    assert!(!world.prune(cut));
    for _ in 0..3 * DAY { world.tick() }
}

#[test]
fn moves_cost_what_they_say_and_grow_pieces() {
    let mut world = World::new(10, Size::SMALL);
    world.plant_player(0);
    while world.player().is_some_and(|p| p.stage == stage::SEED) { world.tick() }
    let [shoot, root] = world.player_bases().map(|n| n.expect("a seedling starts with a node above and one below"));
    assert_eq!(world.live_nodes().iter().filter(|n| n.plant == world.env.player).count(), 2);
    let me = world.player_mut().expect("a player");
    (me.sugar, me.carbon, me.water, me.nitrogen, me.phosphorus, me.potassium) = (50.0, 50.0, 5.0, 5.0, 5.0, 5.0);

    let split = Move::Split { angle: 0.8, turn: 0.0 };
    for node in [shoot, root] {
        world.order(node, Move::Upgrade).expect("it can be paid for");
        let before = world.player().expect("a player").sugar;
        let cost = world.order(node, split).map(|()| before - world.player().expect("a player").sugar).expect("there is room");
        assert!(cost > 0.0);
        assert_eq!(world.arms_of(node), 2);
        assert_eq!(world.check(node, split), Err(Refusal::Full));
    }
    for _ in 0..4 { world.tick() }
    assert_eq!(world.live_nodes().iter().filter(|n| n.plant == world.env.player).count(), 14);
    world.player_mut().expect("a player").sugar = 0.0;
    assert_eq!(world.check(root, Move::Upgrade), Err(Refusal::TooPoor(0)));
}

#[test]
fn growth_goes_to_the_points_that_were_chosen() {
    let mut world = World::new(10, Size::SMALL);
    world.plant_player(0);
    while world.player().is_some_and(|p| p.stage == stage::SEED) { world.tick() }
    for node in world.player_bases().map(|n| n.expect("a base")) {
        let me = world.player_mut().expect("a player");
        (me.sugar, me.carbon, me.water, me.nitrogen, me.phosphorus, me.potassium) = (50.0, 50.0, 5.0, 5.0, 5.0, 5.0);
        let near = world.reachable(node);
        assert!(near.len() > 4, "only {} points to choose from", near.len());
        assert!(near.iter().all(|&cell| world.check(node, Move::reach([cell])).is_ok()));
        // Two at once need a second fork.
        let ends = [near[near.len() - 1], near[near.len() - 2]];
        assert_eq!(world.check(node, Move::reach(ends)), Err(Refusal::Full));
        world.order(node, Move::Upgrade).expect("it can be paid for");
        world.order(node, Move::reach(ends)).expect("both have room");
        for _ in 0..4 { world.tick() }
        let kind = world.nodes[node].kind;
        for end in ends {
            let [x, y, z] = world.middle(end);
            let gap = world.live_nodes().iter().filter(|n| n.plant == world.env.player && n.kind == kind)
                .map(|n| ((n.x - x).powi(2) + (n.y - y).powi(2) + (n.z - z).powi(2)).sqrt()).fold(f32::MAX, f32::min);
            assert!(gap < 0.25, "growth stopped {gap} m short");
        }
        assert_eq!(world.check(node, Move::reach([node])), Err(Refusal::Full));
    }
}

#[test]
fn patches_are_rich_and_lie_where_their_trees_reach() {
    let world = World::new(3, Size::FULL);
    let used: Vec<usize> = (0..PATCHES).filter(|&i| world.patches[i].kind != 0).collect();
    assert!(used.len() > 60, "only {} patches", used.len());
    for i in used {
        let (p, held) = (world.patches[i], world.patch_holds(i));
        let main = match p.kind as u8 {
            soil::NITRATE => held.nitrogen,
            soil::PHOSPHATE => held.phosphorus,
            soil::POTASH => held.potassium,
            _ => held.water,
        };
        assert!(main > 0.8, "patch {p:?} holds {held:?}");
    }
}

#[test]
fn the_goal_wins_and_death_loses() {
    let mut world = game(13);
    assert_eq!(world.outcome(), Outcome::Playing);
    let mut won = world.clone();
    won.env.established = GOAL;
    assert_eq!(won.outcome(), Outcome::Won);

    let player = world.player_mut().expect("a player");
    (player.health, player.sugar, player.water) = (0.001, 0.0, 0.0);
    world.tick();
    assert_eq!(world.outcome(), Outcome::Lost);
    assert!(world.recent_events().iter().any(|e| e.kind == event::DIED && e.plant == world.env.player));
}
