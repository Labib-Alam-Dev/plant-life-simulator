//! Measures how a plant is built. Comparing shapes is how the player learns, so nothing here looks at genes.

use world::{NONE, Plant, World, part, stage};

/// Below this much root or leaf a plant looks like every other seedling.
const YOUNG_ROOTS: f32 = 12.0;
const YOUNG_LEAVES: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    /// Mean depth of the roots divided by how far they reach sideways. Big is deep, small is wide.
    pub root_slope: f32,
    /// Metres of root for each square metre of leaf.
    pub root_share: f32,
    /// Height divided by the crown's radius.
    pub crown_slope: f32,
    /// Pieces of shoot for each square metre of leaf. Big means bare wood.
    pub bareness: f32,
    pub roots_formed: bool,
    pub crown_formed: bool,
}

impl Shape {
    pub fn of(world: &World, id: u32) -> Self {
        let plant = &world.plants[id as usize];
        let (mut length, mut depth, mut reach) = (0.0, 0.0, 0.0);
        for n in world.live_nodes().iter().filter(|n| n.plant == id && n.kind == part::ROOT) {
            length += n.length;
            depth += n.length * (world.ground(n.x, n.z) - n.y).max(0.0);
            reach += n.length * (n.x - plant.x).hypot(n.z - plant.z);
        }
        let leaf = plant.leaf_area.max(0.01);
        Self {
            root_slope: depth / f32::max(reach, 0.01),
            root_share: length / leaf,
            crown_slope: plant.height / plant.spread.max(0.05),
            bareness: plant.shoots as f32 / leaf,
            roots_formed: length > YOUNG_ROOTS,
            crown_formed: plant.leaf_area > YOUNG_LEAVES && plant.spread > 0.3,
        }
    }
}

/// The average way of growing of the living adults of a species that aren't the player or its children.
pub fn adult_genes(world: &World, species: u32) -> Option<[f32; 8]> {
    let genes: Vec<[f32; 8]> = teachers(world, species).map(|(_, p)| p.genes.to_array()).collect();
    if genes.is_empty() { return None }
    Some(std::array::from_fn(|i| genes.iter().map(|g| g[i]).sum::<f32>() / genes.len() as f32))
}

/// Living wild adults of a species, with their slots.
pub fn teachers(world: &World, species: u32) -> impl Iterator<Item = (u32, &Plant)> {
    let player = world.env.player;
    world.plants.iter().enumerate().map(|(i, p)| (i as u32, p)).filter(move |(id, p)| {
        p.stage == stage::ADULT && p.species == species && *id != player && p.founder != player
    })
}

/// How much a cut would take off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cut {
    pub pieces: u32,
    /// Share of the plant's leaves or roots, whichever is larger. 0 to 1.
    pub share: f32,
}

pub fn cut(world: &World, node: usize) -> Cut {
    let nodes = world.live_nodes();
    let id = nodes[node].plant;
    let mut gone = vec![false; nodes.len() - node];
    let (mut leaf, mut root, mut pieces) = (0.0, 0.0, 0);
    for (i, n) in nodes.iter().enumerate().skip(node) {
        let taken = i == node || (n.parent != NONE && n.parent as usize >= node && gone[n.parent as usize - node]);
        if !taken || n.kind == part::REMOVED { continue }
        gone[i - node] = true;
        pieces += 1;
        leaf += n.leaf;
        if n.kind == part::ROOT { root += n.length }
    }
    let plant = &world.plants[id as usize];
    Cut { pieces, share: (leaf / plant.leaf_area.max(0.01)).max(root / plant.root_length.max(0.01)).min(1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::{Genes, Size};

    #[test]
    fn a_cut_counts_everything_beyond_it() {
        let mut world = World::new(4, Size { x: 24, y: 48, z: 24, nodes: 6000 });
        world.env.player = world.sow(1, 6.0, 6.0, &Genes::EVEN);
        for _ in 0..200 { world.tick() }
        let nodes = world.live_nodes();
        let base = nodes.iter().position(|n| n.parent == NONE && n.kind == part::ROOT).unwrap();
        let roots = nodes.iter().filter(|n| n.kind == part::ROOT).count() as u32;
        let all = cut(&world, base);
        assert_eq!(all.pieces, roots);
        assert!(all.share > 0.99);
        let last = nodes.iter().rposition(|n| n.kind != part::REMOVED).unwrap();
        assert_eq!(cut(&world, last).pieces, 1);
    }
}
