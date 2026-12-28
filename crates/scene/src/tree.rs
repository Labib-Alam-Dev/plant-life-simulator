//! Turns a plant's list of pieces into meshes: smooth tapered wood, leaves on cards, fruit and roots.
//! Nothing here touches the ECS, so it can run on any thread.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshAttributeCompressionFlags, MeshCompressionArgs, PrimitiveTopology};
use bevy::prelude::*;
use world::{NONE, Node, part};

use crate::paint::{OAK, PINE};
use crate::texture::{Dice, hash, smooth};

/// Ticks for a new piece to stretch to its full length.
const STRETCH: f32 = 9.0;
/// Metres of bark covered by one tile of its texture.
const BARK_TILE: f32 = 0.5;

/// Vertices for one mesh.
#[derive(Default)]
pub struct Surface {
    pub at: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub uv: Vec<[f32; 2]>,
    /// How far the wind leans it in a storm, in metres, and how much it flutters.
    pub sway: Vec<[f32; 2]>,
    /// Tint, and how open the place is to the sky.
    pub colour: Vec<[f32; 4]>,
    pub index: Vec<u32>,
}

impl Surface {
    pub fn push(&mut self, at: Vec3, normal: Vec3, uv: [f32; 2], sway: [f32; 2], colour: Vec4) -> u32 {
        self.at.push(at);
        self.normal.push(normal);
        self.uv.push(uv);
        self.sway.push(sway);
        self.colour.push(colour.to_array());
        self.at.len() as u32 - 1
    }

    pub fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        self.index.extend([a, b, c, c, b, d]);
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn triangles(&self) -> usize {
        self.index.len() / 3
    }

    /// Packs the vertices into 36 bytes each. Positions and UVs stay as they are, because meshes that packed
    /// those too were not drawn at all with Bevy 0.20.1.
    pub fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.sway)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colour)
            .with_inserted_indices(Indices::U32(self.index));
        let args = MeshCompressionArgs { compress_attributes: MeshAttributeCompressionFlags::COMPRESS_NORMAL, ..MeshCompressionArgs::regular() };
        mesh.compress_mesh(&args).expect("every attribute can be packed");
        mesh
    }
}

/// How finely to build a plant.
#[derive(Clone, Copy)]
struct Detail {
    /// Fewest and most sides of a branch, and sides for each metre of radius.
    sides: (f32, f32, f32),
    /// Rings for each piece.
    rings: usize,
    /// Branches thinner than this are left out.
    thinnest: f32,
    /// Width of a leafy card, in metres.
    card: f32,
    /// Real leaf area that one card stands for.
    area: f32,
    fruit: bool,
}

/// From close up to far away.
const DETAILS: [Detail; 4] = [
    Detail { sides: (5.0, 14.0, 130.0), rings: 3, thinnest: 0.0, card: 0.30, area: 0.034, fruit: true },
    Detail { sides: (4.0, 9.0, 80.0), rings: 2, thinnest: 0.0, card: 0.42, area: 0.075, fruit: true },
    Detail { sides: (3.0, 6.0, 50.0), rings: 1, thinnest: 0.006, card: 0.64, area: 0.19, fruit: false },
    Detail { sides: (3.0, 5.0, 40.0), rings: 1, thinnest: 0.016, card: 0.95, area: 0.42, fruit: false },
];

pub const LEVELS: usize = DETAILS.len();

/// Everything about one plant that its meshes depend on.
pub struct Shape {
    pub species: usize,
    /// Pieces of this plant only. Parents point into this list and come first.
    pub nodes: Vec<Node>,
    /// The foot of the plant. Meshes are built around it.
    pub foot: Vec3,
    pub dead: bool,
    /// 0 to 1. Leaves of a weak plant turn yellow.
    pub vigour: f32,
    /// World time in ticks, with the part of the tick that has passed.
    pub now: f32,
    /// Tells individuals apart.
    pub seed: u32,
}

/// A piece as it looks now, while it may still be stretching.
#[derive(Clone, Copy, Default)]
struct Piece {
    from: Vec3,
    to: Vec3,
    /// Lean in the wind at both ends.
    lean: (f32, f32),
    /// How far it has stretched, 0 to 1.
    grown: f32,
}

impl Shape {
    pub fn is_growing(&self) -> bool {
        self.nodes.iter().any(|n| self.now - (n.born as f32) < STRETCH)
    }

    fn pieces(&self) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = Vec::with_capacity(self.nodes.len());
        for n in &self.nodes {
            let grown = smooth(-0.6, 1.0, (self.now - n.born as f32) / STRETCH).max(0.05);
            let end = vec3(n.x, n.y, n.z) - self.foot;
            let step = vec3(n.dx, n.dy, n.dz) * n.length;
            let (from, lean, along) = if n.parent == NONE {
                (end - step, 0.0, step)
            } else {
                let up = &self.nodes[n.parent as usize];
                let start = vec3(up.x, up.y, up.z) - self.foot;
                let parent = &pieces[n.parent as usize];
                (parent.to, parent.lean.1, end - start)
            };
            // Thin wood bends more, and every piece passes its lean on to the next.
            let bend = bend(n);
            pieces.push(Piece { from, to: from + along * grown, lean: (lean, lean + bend * grown), grown });
        }
        pieces
    }

    /// Splits pieces of one kind into limbs, each a run of pieces that carry straight on.
    fn limbs(&self, kind: u32) -> Vec<Vec<usize>> {
        let mut next = vec![usize::MAX; self.nodes.len()];
        let mut best = vec![f32::MIN; self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if n.kind != kind || n.parent == NONE { continue }
            let p = n.parent as usize;
            let up = &self.nodes[p];
            if up.kind != kind { continue }
            let straight = n.dx * up.dx + n.dy * up.dy + n.dz * up.dz;
            let score = straight + n.radius / up.radius.max(0.0005) + if n.order == up.order { 1.0 } else { 0.0 };
            if score > best[p] {
                best[p] = score;
                next[p] = i;
            }
        }
        let mut limbs = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if n.kind != kind || (n.parent != NONE && next[n.parent as usize] == i) { continue }
            let mut limb = vec![i];
            let mut at = i;
            while next[at] != usize::MAX {
                at = next[at];
                limb.push(at);
            }
            limbs.push(limb);
        }
        limbs
    }

    fn species_wood(&self, height: f32, radius: f32, top: f32) -> Vec3 {
        if self.dead { return Vec3::splat(0.62) }
        let twig = smooth(0.022, 0.007, radius);
        match self.species {
            OAK => vec3(0.88, 0.86, 0.82).lerp(vec3(0.62, 0.50, 0.40), twig),
            PINE => {
                // The upper trunk and branches shed their grey bark and glow orange.
                let high = smooth(0.25, 0.65, height / top.max(0.5)) * smooth(1.0, 2.6, height);
                vec3(0.60, 0.53, 0.50).lerp(vec3(1.0, 0.60, 0.36), high).lerp(vec3(0.56, 0.38, 0.26), twig * 0.8)
            }
            _ => {
                let rough = smooth(0.45, 0.0, height) * smooth(0.02, 0.05, radius);
                vec3(1.0, 0.98, 0.95).lerp(vec3(0.34, 0.30, 0.27), rough * 0.8).lerp(vec3(0.27, 0.165, 0.13), smooth(0.026, 0.011, radius))
            }
        }
    }

    /// The trunk, branches and twigs.
    pub fn wood(&self, level: usize) -> Surface {
        let detail = &DETAILS[level.min(LEVELS - 1)];
        let pieces = self.pieces();
        let mut out = Surface::default();
        let top = pieces.iter().map(|p| p.to.y).fold(0.0, f32::max);
        // Seedlings are green before they turn woody.
        let green = smooth(0.9, 0.25, top) * if self.dead { 0.0 } else { 1.0 };
        for limb in self.limbs(part::SHOOT) {
            let first = &self.nodes[limb[0]];
            if first.radius < detail.thinnest { continue }
            let trunk = first.parent == NONE;
            let mut tube = Tube::default();
            let start = if trunk {
                first.radius
            } else {
                (first.radius * 1.35).min(self.nodes[first.parent as usize].radius * 0.95)
            };
            if trunk {
                // The foot goes into the ground, so that no gap shows on a slope.
                let sink = (first.radius * 2.5).clamp(0.01, 0.35);
                tube.add(pieces[limb[0]].from - Vec3::Y * sink, start, 0.0, 1.0);
            }
            tube.add(pieces[limb[0]].from, start, pieces[limb[0]].lean.0, 1.0);
            for (k, &i) in limb.iter().enumerate() {
                let n = &self.nodes[i];
                let after = limb.get(k + 1).map(|&j| self.nodes[j].radius);
                let radius = after.map_or(n.radius * 0.45, |r| (n.radius + r) * 0.5) * (0.35 + 0.65 * pieces[i].grown);
                tube.add(pieces[i].to, radius, pieces[i].lean.1, 0.40 + 0.60 * n.food.clamp(0.0, 1.0).sqrt());
            }
            let flare = if trunk && first.radius > 0.02 { first.radius } else { 0.0 };
            tube.build(&mut out, detail, flare, self.seed, |at, radius| {
                self.species_wood(at.y, radius, top).lerp(vec3(0.50, 0.68, 0.20), green * 0.85)
            });
        }
        out
    }

    /// Leaves and fruit.
    pub fn leaves(&self, level: usize) -> Surface {
        let detail = &DETAILS[level.min(LEVELS - 1)];
        let mut out = Surface::default();
        if self.dead { return out }
        let pieces = self.pieces();
        let leafy = || self.nodes.iter().zip(&pieces).filter(|(n, _)| n.kind == part::SHOOT && n.leaf > 0.0);
        let total: f32 = leafy().map(|(n, _)| n.leaf).sum();
        let (mut middle, mut weight) = (Vec3::ZERO, 0.0001);
        for (n, p) in leafy() {
            middle += p.to * n.leaf;
            weight += n.leaf;
        }
        middle /= weight;
        let reach = leafy().map(|(_, p)| (p.to - middle).abs()).fold(Vec3::splat(0.25), Vec3::max);
        // The crown is lit as if it were rounder below than it is.
        middle.y -= reach.y * 0.35;

        // Small plants show each leaf at its real size.
        let single = total < 0.45 && level < 2;
        let few = 0.45 + 0.55 * smooth(0.1, 0.45, total);
        let (size, area) = if single {
            let (long, area) = [(0.105, 0.0052), (0.085, 0.0042), (0.062, 0.0028)][self.species];
            (long, area / few)
        } else {
            (detail.card, detail.area)
        };
        let own = hash(self.seed, 77);
        for (n, p) in self.nodes.iter().zip(&pieces) {
            if n.kind != part::SHOOT { continue }
            if n.leaf > 0.0 {
                // Placed by the piece's position, so leaves stay put when the mesh is rebuilt.
                let key = n.x.to_bits() ^ n.y.to_bits().rotate_left(9) ^ n.z.to_bits().rotate_left(18);
                let mut dice = Dice::new(key);
                let want = n.leaf * p.grown / area + dice.roll();
                for card in 0..(want.ceil() as usize).min(60) {
                    let open = (want - card as f32).min(1.0);
                    // Always draws the same number of dice, whatever is shown.
                    let luck: [f32; 7] = std::array::from_fn(|_| dice.roll());
                    if open > 0.05 {
                        self.card(&mut out, n, p, size * (0.35 + 0.65 * open), single, level, luck, own, (middle, reach));
                    }
                }
            }
            if detail.fruit && n.fruit > 0.12 { self.fruit(&mut out, n, p, level) }
        }
        out
    }

    fn card(
        &self, out: &mut Surface, n: &Node, p: &Piece, size: f32, single: bool, level: usize, luck: [f32; 7], own: f32, crown: (Vec3, Vec3),
    ) {
        let stem = (p.to - p.from).normalize_or(Vec3::Y);
        let around = Quat::from_axis_angle(stem, luck[0] * TAU) * stem.any_orthonormal_vector();
        let along = 0.15 + 0.9 * luck[1];
        let foot = p.from.lerp(p.to, along.min(1.0));
        // Oak spreads, pine needles sweep forward and up, and birch twigs hang.
        let (forward, lift) = match self.species {
            OAK => (0.55, 0.12),
            PINE => (0.95, 0.45),
            _ => (0.45, -0.55),
        };
        let lift = if single { 0.25 } else { lift };
        let dir = (around * (0.75 + luck[2] * 0.4) + stem * forward + Vec3::Y * lift).normalize_or(Vec3::Y);
        let size = size * (0.82 + 0.36 * luck[3]);
        // Broad leaves turn their faces to the sky, more or less.
        let mut side = dir.cross(Vec3::Y).normalize_or(dir.any_orthonormal_vector());
        side = Quat::from_axis_angle(dir, (luck[4] - 0.5) * if single { 1.1 } else { 2.6 }) * side;
        let face = side.cross(dir);
        let foot = foot + around * n.radius * 0.8 - dir * if single { 0.0 } else { size * 0.12 };

        let (middle, reach) = crown;
        let out_from = (foot + dir * size * 0.5 - middle) / reach;
        let depth = out_from.length().min(1.0);
        let soft = (out_from.normalize_or(Vec3::Y) * 0.9 + Vec3::Y * 0.35 + face * face.y.signum() * if single { 0.9 } else { 0.6 }).normalize_or(Vec3::Y);
        let open = (0.30 + 0.70 * depth * depth) * (0.55 + 0.45 * n.food.clamp(0.0, 1.0).sqrt());

        // Each tree and each spray differs a little, and weak plants turn yellow.
        let sick = smooth(0.75, 0.15, self.vigour) * (0.5 + 0.8 * luck[5]);
        let bright = 0.66 + 0.24 * luck[6] + 0.10 * depth;
        let warm = (own - 0.5) * 0.24 + (luck[5] - 0.5) * 0.12;
        let tint = (vec3(0.90 + warm, 0.93, 0.80 - warm) * bright).lerp(vec3(1.0, 0.80, 0.30) * bright, sick.min(0.9));
        let colour = tint.clamp(Vec3::ZERO, Vec3::ONE).extend(open);

        let tile = if single { vec2(0.0, 0.5) } else { vec2(if luck[2] < 0.5 { 0.0 } else { 0.5 }, 0.0) };
        let half = side * size * if single && self.species != PINE { 0.42 } else { 0.5 };
        let uv_half = if single && self.species != PINE { 0.21 } else { 0.248 };
        let flutter = if single { size * 0.05 } else { size * 0.10 };
        let steps = if level == 0 { 2 } else { 1 };
        let mut last = None;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            // Leaves sag towards their tips.
            let sag = face * -face.y.signum() * size * 0.16 * t * t * if steps == 2 { 1.0 } else { 0.0 };
            let at = foot + dir * size * t + sag;
            let v = tile.y + 0.498 - 0.496 * t;
            let sway = [p.lean.1 + t * size * 0.15, flutter * t];
            let a = out.push(at - half, soft, [tile.x + 0.25 - uv_half, v], sway, colour);
            let b = out.push(at + half, soft, [tile.x + 0.25 + uv_half, v], sway, colour);
            if let Some((c, d)) = last { out.quad([c, d, a, b]) }
            last = Some((a, b));
        }
    }

    /// Acorns, cones or catkins hanging from the end of a twig, a little larger than life so they can be seen.
    fn fruit(&self, out: &mut Surface, n: &Node, p: &Piece, level: usize) {
        let ripe = n.fruit.clamp(0.0, 1.0);
        let size = 0.35 + 0.65 * ripe;
        let mut dice = Dice::new(n.x.to_bits() ^ n.z.to_bits());
        let sway = [p.lean.1, 0.004];
        let sides = if level == 0 { 8 } else { 5 };
        for k in 0..if self.species == PINE { 2 } else { 3 } {
            let turn = dice.range(0.0, TAU);
            let off = vec3(turn.cos(), 0.0, turn.sin());
            let at = p.to + off * 0.03 - Vec3::Y * (0.02 + k as f32 * 0.012);
            let green = vec3(0.42, 0.58, 0.16);
            match self.species {
                OAK => {
                    let down = (off * 0.35 - Vec3::Y).normalize();
                    let nut = green.lerp(vec3(0.66, 0.40, 0.15), ripe);
                    bead(out, at + down * 0.022 * size, down, vec2(0.0125, 0.021) * size, sides, nut, sway);
                    scaly_bead(out, at + down * 0.006 * size, down, vec2(0.0155, 0.011) * size, sides, vec3(0.40, 0.33, 0.20), sway);
                }
                PINE => {
                    let down = (off - Vec3::Y * 0.6).normalize();
                    let cone = green.lerp(vec3(0.55, 0.34, 0.17), ripe);
                    scaly_bead(out, at + down * 0.03 * size, down, vec2(0.021, 0.038) * size, sides, cone, sway);
                }
                _ => {
                    let down = (off * 0.18 - Vec3::Y).normalize();
                    let catkin = green.lerp(vec3(0.62, 0.46, 0.20), ripe);
                    scaly_bead(out, at + down * 0.035 * size, down, vec2(0.0075, 0.038) * size, sides, catkin, sway);
                }
            }
        }
    }

    /// Everything below the ground.
    pub fn roots(&self, level: usize) -> Surface {
        let detail = &DETAILS[level.min(LEVELS - 1)];
        let pieces = self.pieces();
        let mut out = Surface::default();
        // Thin roots are drawn thicker than they are, or they'd vanish.
        let thin = [0.0035, 0.007, 0.012, 0.012][level.min(3)];
        let tone = |at: Vec3, radius: f32| {
            let young = smooth(0.012, 0.004, radius);
            vec3(0.62, 0.46, 0.34).lerp(vec3(0.94, 0.86, 0.72), young) * (0.9 + 0.1 * (at.y * 9.0).sin())
        };
        let trunk = self.nodes.iter().find(|n| n.kind == part::SHOOT && n.parent == NONE).map_or(0.0, |n| n.radius);
        for limb in self.limbs(part::ROOT) {
            let first = &self.nodes[limb[0]];
            let mut tube = Tube { wander: 0.05, ..default() };
            let base = first.parent == NONE;
            // The main root starts as wide as the trunk above it.
            let start = if base { trunk.max(first.radius * 1.3) } else { (first.radius * 1.3).min(self.nodes[first.parent as usize].radius) };
            // The shader needs the radius, to keep thin roots visible from afar.
            tube.add(pieces[limb[0]].from, start.max(thin), start.max(thin), 1.0);
            for (k, &i) in limb.iter().enumerate() {
                let n = &self.nodes[i];
                let after = limb.get(k + 1).map(|&j| self.nodes[j].radius);
                let radius = after.map_or(thin * 0.4, |r| ((n.radius + r) * 0.5).max(thin));
                tube.add(pieces[i].to, radius, radius, 1.0);
                if level == 0 && n.radius < 0.006 { hairs(&mut out, n, &pieces[i], detail) }
            }
            tube.build(&mut out, detail, 0.0, self.seed + 1, tone);
        }
        out
    }
}

/// How much further than its start the end of a piece leans in a storm, in metres.
fn bend(n: &Node) -> f32 {
    if n.kind == part::SHOOT { (0.0030 / (n.radius + 0.004)).min(0.20) * n.length } else { 0.0 }
}

/// Lean in the wind at both ends of one of the world's nodes, the same as its mesh has.
pub fn lean_at(nodes: &[Node], index: usize) -> (f32, f32) {
    let (mut start, mut at) = (0.0, nodes[index].parent);
    while at != NONE {
        start += bend(&nodes[at as usize]);
        at = nodes[at as usize].parent;
    }
    (start, start + bend(&nodes[index]))
}

/// A tube with closed ends around a straight piece.
pub fn sleeve(out: &mut Surface, (from, to): (Vec3, Vec3), radius: f32, lean: [f32; 2]) {
    let mut tube = Tube::default();
    let along = (to - from).normalize_or(Vec3::Y) * radius;
    tube.add(from - along, 0.0, lean[0], 1.0);
    tube.add(from, radius, lean[0], 1.0);
    tube.add(to, radius, lean[1], 1.0);
    tube.add(to + along, 0.0, lean[1], 1.0);
    let detail = Detail { sides: (14.0, 14.0, 0.0), rings: 3, ..DETAILS[0] };
    tube.build(out, &detail, 0.0, 0, |_, _| Vec3::ONE);
}

/// Fine feeding roots along a thin one.
fn hairs(out: &mut Surface, n: &Node, p: &Piece, detail: &Detail) {
    let mut dice = Dice::new(n.x.to_bits() ^ n.y.to_bits().rotate_left(13) ^ n.z.to_bits());
    let stem = (p.to - p.from).normalize_or(Vec3::NEG_Y);
    for k in 0..5 {
        let t = (k as f32 + dice.roll()) / 5.0;
        let side = Quat::from_axis_angle(stem, dice.range(0.0, TAU)) * stem.any_orthonormal_vector();
        let dir = (side + stem * 0.6 - Vec3::Y * 0.15).normalize();
        let long = dice.range(0.03, 0.10) * p.grown;
        let from = p.from.lerp(p.to, t);
        let mut tube = Tube { wander: 0.12, ..default() };
        // Told to be a metre thick, so that the shader never widens them.
        tube.add(from, 0.0014, 1.0, 1.0);
        tube.add(from + dir * long * 0.5, 0.0011, 1.0, 1.0);
        tube.add(from + (dir + stem * 0.3).normalize() * long, 0.0004, 1.0, 1.0);
        tube.build(out, &Detail { sides: (3.0, 3.0, 0.0), rings: 1, ..*detail }, 0.0, n.born, |_, _| vec3(0.95, 0.90, 0.80));
    }
}

/// A smooth bead stretched along `axis`, with `size.x` across and `size.y` along it.
pub fn bead(out: &mut Surface, at: Vec3, axis: Vec3, size: Vec2, sides: usize, colour: Vec3, sway: [f32; 2]) {
    let first = out.at.len();
    scaly_bead(out, at, axis, size, sides, colour, sway);
    // The strip below the scales on the leaf sheet is plain.
    out.uv[first..].fill([0.75, 0.98]);
}

/// The same with scales, for cones, catkins and the cups of acorns.
pub fn scaly_bead(out: &mut Surface, at: Vec3, axis: Vec3, size: Vec2, sides: usize, colour: Vec3, sway: [f32; 2]) {
    let x = axis.any_orthonormal_vector();
    let y = axis.cross(x);
    let rows = 5;
    let first = out.at.len() as u32;
    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        let (s, c) = (v * TAU * 0.5).sin_cos();
        for k in 0..=sides {
            let u = k as f32 / sides as f32;
            let (sy, sx) = (u * TAU).sin_cos();
            let round = (x * sx + y * sy) * s;
            let normal = (round / size.x - axis * c / size.y).normalize_or(axis);
            out.push(at + round * size.x - axis * c * size.y, normal, [0.505 + u * 0.49, 0.505 + v * 0.42], sway, colour.extend(0.9));
        }
    }
    let wide = sides as u32 + 1;
    for row in 0..rows as u32 {
        for k in 0..sides as u32 {
            let i = first + row * wide + k;
            out.quad([i, i + 1, i + wide, i + wide + 1]);
        }
    }
}

/// A line of rings to be skinned.
#[derive(Default)]
struct Tube {
    at: Vec<Vec3>,
    radius: Vec<f32>,
    lean: Vec<f32>,
    open: Vec<f32>,
    /// How far it strays from a straight line, as a share of each piece's length.
    wander: f32,
}

impl Tube {
    fn add(&mut self, at: Vec3, radius: f32, lean: f32, open: f32) {
        self.at.push(at);
        self.radius.push(radius);
        self.lean.push(lean);
        self.open.push(open);
    }

    fn build(&self, out: &mut Surface, detail: &Detail, flare: f32, seed: u32, tone: impl Fn(Vec3, f32) -> Vec3) {
        let thick = self.radius.iter().copied().fold(0.0, f32::max);
        let sides = (detail.sides.0 + thick * detail.sides.2).clamp(detail.sides.0, detail.sides.1) as u32;
        // Straight or thin runs far away don't need extra rings.
        let rings = detail.rings;
        let last = self.at.len() - 1;
        let repeats = (TAU * thick / BARK_TILE).round().max(1.0);
        let stretch = (repeats / (TAU * thick.max(0.0005))).min(9.0);
        let (mut side, mut before, mut gone, mut ring_before) = (Vec3::ZERO, Vec3::ZERO, 0.0, None);
        for step in 0..=last * rings {
            let (i, t) = (step / rings, (step % rings) as f32 / rings as f32);
            let point = |k: isize| self.at[(i as isize + k).clamp(0, last as isize) as usize];
            let (a, b, c, d) = (point(-1), point(0), point(1), point(2));
            // Catmull-Rom: a curve through every joint, and its direction.
            let mut at = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            let along = 0.5 * ((c - a) + 2.0 * (2.0 * a - 5.0 * b + 4.0 * c - d) * t + 3.0 * (3.0 * b - a - 3.0 * c + d) * t * t);
            let dir = along.normalize_or((c - a).normalize_or(Vec3::Y));
            let blend = |v: &[f32]| v[i] + (v[(i + 1).min(last)] - v[i]) * t;
            let mut radius = blend(&self.radius);
            if self.wander > 0.0 && t > 0.0 {
                let turn = hash(seed ^ b.x.to_bits(), step as u32) * TAU;
                let x = dir.any_orthonormal_vector();
                at += (x * turn.cos() + dir.cross(x) * turn.sin()) * (c - b).length() * self.wander;
            }
            if step == 0 {
                side = dir.any_orthonormal_vector();
            } else {
                gone += (at - before).length();
                side = (side - dir * side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
            }
            before = at;
            // Old trunks widen into the roots.
            let foot = if flare > 0.0 { (-at.y.max(0.0) / (flare * 3.0)).exp() } else { 0.0 };
            radius *= 1.0 + 0.55 * foot;
            let up = dir.cross(side);
            let colour = tone(at, radius).extend(blend(&self.open));
            let lean = blend(&self.lean);
            let first = out.at.len() as u32;
            for k in 0..=sides {
                let u = k as f32 / sides as f32;
                let (s, c) = (u * TAU).sin_cos();
                let normal = side * c + up * s;
                // Buttresses above the main roots.
                let bulge = 1.0 + foot * 0.22 * (u * TAU * 5.0 + seed as f32).sin();
                out.push(at + normal * radius * bulge, normal, [u * repeats, -gone * stretch], [lean, 0.0], colour);
            }
            if let Some(old) = ring_before {
                for k in 0..sides { out.quad([old + k, old + k + 1, first + k, first + k + 1]) }
            }
            ring_before = Some(first);
        }
    }
}
