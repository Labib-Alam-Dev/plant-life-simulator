//! Paints every texture in the game at startup: bark, leaves, ground and undergrowth.

use bevy::prelude::*;

use crate::texture::{Canvas, Dice, Use, cells, cloud, image, image_array, noise, smooth};

/// Order of species in `data/species.toml`.
pub const OAK: usize = 0;
pub const PINE: usize = 1;

const GROUND: usize = 1024;
const BARK: usize = 512;
const LEAF: usize = 512;

/// Layers of the ground texture. The ground shader and the soil wall use the same numbers.
const GROUND_LAYERS: usize = 6;

/// Colour textures come with a second one for relief: slope in two channels, roughness, height.
pub struct Relief {
    pub colour: Image,
    pub detail: Image,
}

pub struct Pictures {
    /// One for each species.
    pub bark: Vec<Relief>,
    /// One for each species: two leafy twigs above, then a single leaf and a plain patch for fruit.
    pub leaves: Vec<Image>,
    pub ground: Relief,
    /// Undergrowth. `cover_sheet` says what is where.
    pub cover: Image,
}

type Job = Box<dyn FnOnce() -> (Vec<u8>, Vec<u8>) + Send>;

/// Paints everything, using every core.
pub fn paint() -> Pictures {
    let mut jobs: Vec<Job> = Vec::new();
    for species in 0..3 {
        jobs.push(Box::new(move || bark(species)));
        jobs.push(Box::new(move || (leaf_sheet(species), Vec::new())));
    }
    for layer in 0..GROUND_LAYERS {
        jobs.push(Box::new(move || ground(layer)));
    }
    jobs.push(Box::new(|| (cover_sheet(), Vec::new())));
    let mut done: Vec<(Vec<u8>, Vec<u8>)> = std::thread::scope(|scope| {
        let threads: Vec<_> = jobs.into_iter().map(|job| scope.spawn(job)).collect();
        threads.into_iter().map(|t| t.join().expect("painting doesn't fail")).collect()
    });
    let cover = image(done.pop().expect("the cover sheet is painted last").0, LEAF * 2, Use::Cutout);
    let (colours, details): (Vec<_>, Vec<_>) = done.split_off(6).into_iter().unzip();
    let (mut barks, mut leaves) = (Vec::new(), Vec::new());
    for (i, (colour, detail)) in done.into_iter().enumerate() {
        if i % 2 == 0 {
            barks.push(Relief { colour: image(colour, BARK, Use::Colour), detail: image(detail, BARK, Use::Data) });
        } else {
            leaves.push(image(colour, LEAF * 2, Use::Cutout));
        }
    }
    Pictures {
        bark: barks,
        leaves,
        ground: Relief { colour: image_array(colours, GROUND, Use::Colour), detail: image_array(details, GROUND, Use::Data) },
        cover,
    }
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn bark(species: usize) -> (Vec<u8>, Vec<u8>) {
    match species {
        // Deep furrows between long ridges.
        OAK => Canvas::paint(BARK, |u, v| {
            let bend = (cloud(u, v, 6, 5, 5) - 0.5) * 0.17;
            let (edge, id) = cells(u + bend, v + bend * 1.4, 15, 5, 3);
            let grain = cloud(u, v * 0.25, 48, 4, 9);
            let rough = cloud(u, v, 20, 4, 13);
            // Ridges are cracked across, and their sides crumble.
            let split = smooth(0.0, 0.10, (cloud(u, v, 11, 3, 21) - 0.5).abs());
            let ridge = smooth(0.02, 0.50, edge + (rough - 0.5) * 0.35) * (0.72 + 0.28 * split);
            let height = ridge * (0.62 + id * 0.2) + grain * 0.16 + rough * 0.18;
            let moss = smooth(0.58, 0.76, cloud(u, v, 5, 4, 77)) * ridge;
            let wood = mix(vec3(0.075, 0.058, 0.045), vec3(0.235, 0.200, 0.165), ridge * (0.35 + grain * 0.5 + rough * 0.4));
            (mix(wood, vec3(0.15, 0.18, 0.08), moss * 0.45), height)
        }).solid(7.0, |h| 0.98 - h * 0.12),
        // Flaking plates. The orange of the upper trunk comes from the mesh's colours.
        PINE => Canvas::paint(BARK, |u, v| {
            let bend = (cloud(u, v, 7, 4, 15) - 0.5) * 0.20;
            let (edge, id) = cells(u + bend, v - bend * 0.8, 10, 6, 8);
            let plate = smooth(0.0, 0.24, edge + (cloud(u, v, 24, 3, 27) - 0.5) * 0.12);
            let flake = (cloud(u, v, 14, 4, 19) * 5.0).fract();
            let height = plate * (0.62 + id * 0.22) + flake * 0.12;
            let tone = mix(vec3(0.50, 0.36, 0.27), vec3(0.72, 0.52, 0.38), id * 0.6 + flake * 0.4);
            (mix(vec3(0.20, 0.115, 0.075), tone, plate), height)
        }).solid(5.0, |h| 0.95 - h * 0.15),
        // Papery white with dark dashes and a few black scars.
        _ => Canvas::paint(BARK, |u, v| {
            let sheet = cloud(u, v, 6, 5, 25);
            let mut color = mix(vec3(0.58, 0.55, 0.50), vec3(0.84, 0.82, 0.78), sheet * 1.2);
            let peel = smooth(0.62, 0.70, noise(u * 3.0, v * 40.0, 120, 31)) * smooth(0.45, 0.6, cloud(u, v, 5, 2, 33));
            color = mix(color, vec3(0.62, 0.47, 0.36), peel * 0.55);
            let dash = smooth(0.70, 0.76, noise(u * 9.0, v * 63.0, 63 * 9, 35)) * smooth(0.40, 0.55, noise(u * 9.0, v * 16.0, 144, 37));
            let (edge, id) = cells(u, v, 3, 3, 41);
            let scar = if id > 0.62 { smooth(0.55, 0.95, edge + cloud(u, v, 16, 3, 43) * 0.3) } else { 0.0 };
            let dark = (dash * 0.85).max(scar);
            (mix(color, vec3(0.045, 0.04, 0.038), dark), 0.6 + sheet * 0.15 + peel * 0.1 - dark * 0.35)
        }).solid(2.2, |h| 0.86 - h * 0.25),
    }
}

/// Half the width of a leaf at `t` from its stalk to its tip, for a leaf one long.
fn leaf_width(species: usize, t: f32) -> f32 {
    if !(0.0..=1.0).contains(&t) { return -1.0 }
    if species == OAK {
        let body = smooth(0.0, 0.62, t).powf(0.8) * (1.0 - smooth(0.70, 1.02, t)).sqrt();
        // Round lobes with narrow gaps between them.
        let lobe = (t * 4.5 * std::f32::consts::PI).sin().abs().sqrt();
        0.30 * body * (0.48 + 0.52 * lobe) + 0.012
    } else {
        let teeth = 1.0 - 0.07 * (t * 22.0).fract();
        0.62 * t.powf(0.55) * (1.0 - t).powf(0.95) * teeth + 0.006
    }
}

/// Stamps one leaf with its stalk at `base`, its veins and a soft shadow on what lies below it.
fn leaf(c: &mut Canvas, species: usize, base: Vec2, angle: f32, long: f32, color: Vec3, vein: Vec3, wrap: bool) {
    let dir = Vec2::from_angle(angle);
    let side = dir.perp();
    let stalk = 0.12;
    c.visit(base + dir * long * 0.5, long * 0.62, wrap, |c, i, d| {
        let p = d + dir * long * 0.5;
        let (along, off) = (p.dot(dir) / long, p.dot(side) / long);
        let t = (along - stalk) / (1.0 - stalk);
        let half = leaf_width(species, t);
        let inside = (half - off.abs()) * long;
        if inside > -5.0 && inside < 0.0 && half > 0.0 {
            c.color[i] *= 1.0 - 0.12 * (5.0 + inside);
        }
        if along > 0.0 && along < 0.9 {
            c.blend(i, vein * 0.8, 1.2 - off.abs() * long);
        }
        if half > 0.0 {
            let across = off / half.max(0.01);
            let ribs = ((t * 7.0 - across.abs() * 1.1).fract() - 0.5).abs();
            let mut tone = color * (0.86 + 0.2 * across + 0.12 * t);
            tone = mix(tone, vein, smooth(0.10, 0.0, ribs) * 0.30);
            tone = mix(tone, vein, smooth(1.6, 0.4, off.abs() * long) * 0.75);
            c.blend(i, tone, inside + 0.5);
            c.height[i] = c.height[i].max(smooth(0.0, 5.0, inside) * (0.6 + 0.4 * across.abs()));
        }
    });
}

/// A straight blade or needle, thickest a third of the way up.
fn needle(c: &mut Canvas, base: Vec2, angle: f32, long: f32, half: f32, color: Vec3, wrap: bool) {
    let dir = Vec2::from_angle(angle);
    c.visit(base + dir * long * 0.5, long * 0.5 + 1.0, wrap, |c, i, d| {
        let p = d + dir * long * 0.5;
        let t = p.dot(dir) / long;
        let off = p.dot(dir.perp());
        if (0.0..=1.0).contains(&t) {
            let w = half * (1.0 - t * t);
            c.blend(i, color * (0.75 + 0.35 * t + 0.15 * off / half), w - off.abs() + 0.5);
            if w > off.abs() { c.height[i] = c.height[i].max(0.45 + 0.5 * (1.0 - off.abs() / half)) }
        }
    });
}

fn leaf_tone(species: usize, dice: &mut Dice) -> (Vec3, Vec3) {
    let k = dice.roll();
    let tone = match species {
        OAK => mix(vec3(0.034, 0.088, 0.012), vec3(0.125, 0.225, 0.036), k),
        PINE => mix(vec3(0.028, 0.072, 0.030), vec3(0.095, 0.170, 0.062), k),
        _ => mix(vec3(0.055, 0.125, 0.018), vec3(0.170, 0.285, 0.044), k),
    };
    (tone, tone * 1.5 + vec3(0.05, 0.06, 0.01))
}

/// A twig with leaves, growing up from the middle of the bottom edge.
fn twig(species: usize, seed: u32) -> Canvas {
    use std::f32::consts::{FRAC_PI_2, PI};
    let n = LEAF as f32;
    let up = -FRAC_PI_2;
    let mut dice = Dice::new(seed);
    let mut c = Canvas::new(LEAF, Vec3::ZERO, 0.0);
    let wood = [vec3(0.12, 0.09, 0.05), vec3(0.22, 0.13, 0.06), vec3(0.13, 0.07, 0.045)][species];
    let root = vec2(n * 0.5, n * 0.99);
    if species == PINE {
        // Three shoots like bottle brushes.
        let fork = root + vec2(0.0, -n * 0.30);
        c.stroke(root, fork, 5.0, 4.0, wood);
        for (lean, long) in [(-0.62, 0.42), (0.58, 0.44), (0.03, 0.60)] {
            let dir = Vec2::from_angle(up + lean);
            let start = if lean.abs() > 0.1 { fork } else { root + vec2(0.0, -n * 0.12) };
            c.stroke(start, start + dir * n * long, 4.0, 2.0, wood);
            for i in 0..84 {
                let t = i as f32 / 84.0;
                let side = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
                let spread = dice.range(0.25, 1.05) * (1.0 - t * 0.45) * side;
                let (tone, _) = leaf_tone(species, &mut dice);
                needle(&mut c, start + dir * n * long * t, up + lean + spread, n * dice.range(0.15, 0.23), 1.5, tone, false);
            }
        }
    } else {
        let (count, long, arms) = if species == OAK { (16, 0.25, 5) } else { (38, 0.115, 9) };
        let mut ends = Vec::new();
        let top = root + vec2(0.0, -n * 0.72);
        c.stroke(root, top, 4.0, 1.6, wood);
        for i in 0..arms {
            let t = 0.18 + 0.75 * i as f32 / arms as f32;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let from = root.lerp(top, t);
            let lean = up + side * dice.range(0.7, 1.1);
            let to = from + Vec2::from_angle(lean) * n * dice.range(0.20, 0.32) * (1.15 - t * 0.5);
            c.stroke(from, to, 2.4, 1.2, wood);
            ends.push((from, to));
        }
        ends.push((root, top));
        for i in 0..count {
            let (from, to) = ends[i % ends.len()];
            // The first round fills the twig ends, and the rest sit along the twigs.
            let t = if i < ends.len() { 1.0 } else { dice.range(0.3, 1.0) };
            let along = (to - from).to_angle();
            let turn = if i < ends.len() { dice.range(-0.3, 0.3) } else { dice.range(0.5, 1.2) * if i % 2 == 0 { 1.0 } else { -1.0 } };
            let (tone, vein) = leaf_tone(species, &mut dice);
            let size = n * long * dice.range(0.78, 1.08);
            // Keep whole leaves on the sheet.
            let base = from.lerp(to, t);
            let mut angle = along + turn;
            for _ in 0..12 {
                let tip = base + Vec2::from_angle(angle) * size;
                if tip.x > n * 0.03 && tip.x < n * 0.97 && tip.y > n * 0.03 && tip.y < n * 0.97 { break }
                angle += PI / 6.0;
            }
            leaf(&mut c, species, base, angle, size, tone, vein, false);
        }
    }
    c
}

/// One leaf, or a tuft of needles, filling a tile from bottom to top.
fn single(species: usize) -> Canvas {
    let n = LEAF as f32;
    let up = -std::f32::consts::FRAC_PI_2;
    let mut c = Canvas::new(LEAF, Vec3::ZERO, 0.0);
    let mut dice = Dice::new(90 + species as u32);
    if species == PINE {
        for i in 0..26 {
            let (tone, _) = leaf_tone(species, &mut dice);
            let lean = (i as f32 / 25.0 - 0.5) * 1.9 + dice.range(-0.1, 0.1);
            needle(&mut c, vec2(n * 0.5, n * 0.98), up + lean, n * dice.range(0.75, 0.93) * (1.0 - lean.abs() * 0.22), 5.0, tone, false);
        }
    } else {
        let (tone, vein) = leaf_tone(species, &mut dice);
        leaf(&mut c, species, vec2(n * 0.5, n * 0.99), up, n * 0.97, tone * 1.1, vein, false);
    }
    c
}

/// Lays four tiles out as a square.
fn sheet(mut tiles: Vec<Canvas>) -> Canvas {
    let small = tiles[0].size;
    let mut c = Canvas::new(small * 2, Vec3::ZERO, 0.0);
    for (k, tile) in tiles.drain(..).enumerate() {
        let (ox, oy) = (k % 2 * small, k / 2 * small);
        for y in 0..small {
            for x in 0..small {
                let (to, from) = (ox + x + (oy + y) * small * 2, x + y * small);
                c.color[to] = tile.color[from];
                c.alpha[to] = tile.alpha[from];
            }
        }
    }
    c
}

fn leaf_sheet(species: usize) -> Vec<u8> {
    // Scales for cones and catkins, tinted by the mesh, above a plain strip for smooth nuts.
    let mut scales = Canvas::paint(LEAF, |u, v| {
        if v > 0.88 { return (Vec3::splat(0.85), 0.0) }
        let (edge, _) = cells(u, v, 7, 9, 3);
        (Vec3::splat(0.35 + 0.65 * smooth(0.0, 0.35, edge)), 0.0)
    });
    scales.alpha.fill(1.0);
    let mut c = sheet(vec![twig(species, 11 + species as u32), twig(species, 47 + species as u32), single(species), scales]);
    c.bleed(leaf_tone(species, &mut Dice::new(5)).0 * 0.8);
    c.cutout()
}

/// Fern, heather and sedge, then a quarter with four small tiles: plain, fallen leaf, stone and cotton grass.
fn cover_sheet() -> Vec<u8> {
    use std::f32::consts::FRAC_PI_2;
    let mut dice = Dice::new(300);
    let n = LEAF as f32;
    let blank = |size| Canvas::new(size, Vec3::ZERO, 0.0);
    let foot = vec2(n * 0.5, n * 0.99);

    let mut fern = blank(LEAF);
    let top = vec2(n * 0.5, n * 0.03);
    fern.stroke(foot, top, 4.0, 1.4, vec3(0.16, 0.22, 0.05));
    for i in 0..26 {
        let t = i as f32 / 26.0;
        let wide = n * 0.44 * smooth(-0.05, 0.28, t) * (1.0 - t).powf(0.8) + 5.0;
        let at = foot.lerp(top, 0.10 + t * 0.9);
        for side in [-1.0, 1.0] {
            let tone = mix(vec3(0.09, 0.20, 0.03), vec3(0.17, 0.33, 0.05), dice.roll());
            let angle = -FRAC_PI_2 + side * (1.25 - t * 0.35);
            needle(&mut fern, at, angle, wide, 2.0, tone, false);
            // Leaflets along each arm.
            for k in 1..13 {
                let p = at + Vec2::from_angle(angle) * wide * k as f32 / 13.0;
                let size = (1.0 - k as f32 / 14.0) * wide * 0.10 + 2.0;
                needle(&mut fern, p, angle - 0.95, size, 1.9, tone, false);
                needle(&mut fern, p, angle + 0.95, size, 1.9, tone, false);
            }
        }
    }

    let mut heather = blank(LEAF);
    for i in 0..13 {
        let lean = -FRAC_PI_2 + (i as f32 / 12.0 - 0.5) * 1.4;
        let tip = foot + Vec2::from_angle(lean) * n * dice.range(0.62, 0.92);
        heather.stroke(foot, tip, 2.6, 1.2, vec3(0.10, 0.06, 0.04));
        for k in 0..60 {
            let t = 0.2 + 0.8 * k as f32 / 60.0;
            let bloom = t > 0.6;
            let (dull, bright) = if bloom {
                (vec3(0.30, 0.11, 0.23), vec3(0.50, 0.25, 0.41))
            } else {
                (vec3(0.07, 0.12, 0.04), vec3(0.12, 0.17, 0.06))
            };
            let tone = mix(dull, bright, dice.roll());
            let half = if bloom { 3.6 } else { 2.4 };
            needle(&mut heather, foot.lerp(tip, t), lean + dice.range(-1.2, 1.2), n * 0.04, half, tone, false);
        }
    }

    let mut sedge = blank(LEAF);
    for _ in 0..24 {
        let lean = dice.range(-0.8, 0.8);
        let tone = mix(vec3(0.13, 0.20, 0.05), vec3(0.34, 0.33, 0.13), dice.roll());
        let from = foot + vec2(lean * n * 0.18, 0.0);
        needle(&mut sedge, from, -FRAC_PI_2 + lean * 0.75, n * dice.range(0.5, 0.92), 2.4, tone, false);
    }

    let small = LEAF / 2;
    let foot = foot * 0.5;
    let half = n * 0.5;
    let mut plain = Canvas::paint(small, |u, v| (Vec3::splat(0.72 + 0.28 * noise(u * 24.0, v * 2.0, 48, 5)), 0.0));
    plain.alpha.fill(1.0);
    let mut fallen = blank(small);
    leaf(&mut fallen, OAK, foot, -FRAC_PI_2, half * 0.97, Vec3::splat(0.62), Vec3::splat(0.9), false);
    let mut stone = Canvas::paint(small, |u, v| {
        (mix(vec3(0.30, 0.29, 0.27), vec3(0.62, 0.60, 0.56), cloud(u, v, 5, 5, 71) * 1.3 - 0.1), 0.0)
    });
    stone.alpha.fill(1.0);
    let mut cotton = blank(small);
    for lean in [-0.22, 0.05, 0.27] {
        let tip = foot + Vec2::from_angle(-FRAC_PI_2 + lean) * half * dice.range(0.74, 0.84);
        cotton.stroke(foot, tip, 1.5, 1.0, vec3(0.16, 0.20, 0.07));
        for _ in 0..90 {
            let white = Vec3::splat(dice.range(0.62, 0.86));
            needle(&mut cotton, tip, dice.range(-2.9, 1.0), half * dice.range(0.05, 0.12), 1.1, white, false);
        }
    }

    let mut c = sheet(vec![fern, heather, sedge, sheet(vec![plain, fallen, stone, cotton])]);
    c.bleed(vec3(0.12, 0.18, 0.05));
    c.cutout()
}

/// Scatters stamps evenly over a tiling canvas.
fn scatter(count: usize, seed: u32, mut f: impl FnMut(Vec2, f32, &mut Dice)) {
    let mut dice = Dice::new(seed);
    for _ in 0..count {
        let at = vec2(dice.roll(), dice.roll()) * GROUND as f32;
        let turn = dice.range(0.0, std::f32::consts::TAU);
        f(at, turn, &mut dice);
    }
}

/// Fine crumbs for bare soil.
fn crumbs(u: f32, v: f32, seed: u32) -> (f32, f32) {
    let (edge, id) = cells(u, v, 90, 90, seed);
    let lumps = cloud(u, v, 8, 5, seed + 3);
    (smooth(0.0, 0.5, edge) * (0.4 + id * 0.6), lumps)
}

fn ground(layer: usize) -> (Vec<u8>, Vec<u8>) {
    match layer {
        // Short grass and clover over dark loam.
        0 => {
            let mut c = Canvas::paint(GROUND, |u, v| {
                let (crumb, lumps) = crumbs(u, v, 1);
                (mix(vec3(0.045, 0.032, 0.018), vec3(0.11, 0.082, 0.045), lumps * 0.7 + crumb * 0.4), crumb * 0.15 + lumps * 0.15)
            });
            scatter(15000, 2, |at, turn, dice| {
                let tone = mix(vec3(0.028, 0.064, 0.016), vec3(0.078, 0.135, 0.036), dice.roll());
                let tone = if dice.roll() < 0.08 { vec3(0.30, 0.26, 0.11) } else { tone };
                needle(&mut c, at, turn, dice.range(22.0, 60.0), dice.range(1.6, 3.0), tone, true);
            });
            c.solid(3.0, |h| 0.95 - h * 0.1)
        }
        // Fallen leaves in layers.
        1 => {
            let mut c = Canvas::paint(GROUND, |u, v| {
                let (crumb, lumps) = crumbs(u, v, 4);
                (mix(vec3(0.035, 0.024, 0.014), vec3(0.10, 0.068, 0.038), lumps * 0.7 + crumb * 0.4), crumb * 0.1)
            });
            scatter(1500, 6, |at, turn, dice| {
                let tone = mix(vec3(0.085, 0.046, 0.022), vec3(0.225, 0.130, 0.062), dice.roll());
                let tone = if dice.roll() < 0.35 { tone * 0.55 } else { tone };
                leaf(&mut c, OAK, at, turn, dice.range(36.0, 66.0), tone, tone * 1.35, true);
            });
            scatter(500, 8, |at, turn, dice| {
                needle(&mut c, at, turn, dice.range(30.0, 90.0), 2.0, vec3(0.13, 0.09, 0.055), true);
            });
            c.solid(3.5, |h| 0.92 - h * 0.12)
        }
        // Pale sand under pine needles.
        2 => {
            let mut c = Canvas::paint(GROUND, |u, v| {
                let lumps = cloud(u, v, 6, 6, 11);
                let grain = noise(u * 512.0, v * 512.0, 512, 12);
                (mix(vec3(0.21, 0.150, 0.088), vec3(0.42, 0.325, 0.205), lumps * 0.8 + grain * 0.3), lumps * 0.3 + grain * 0.06)
            });
            scatter(5200, 13, |at, turn, dice| {
                let tone = mix(vec3(0.17, 0.085, 0.035), vec3(0.36, 0.20, 0.09), dice.roll());
                needle(&mut c, at, turn, dice.range(28.0, 58.0), dice.range(1.0, 1.7), tone, true);
            });
            c.solid(2.5, |h| 0.93 - h * 0.05)
        }
        // Black, fibrous peat.
        3 => {
            let mut c = Canvas::paint(GROUND, |u, v| {
                let (crumb, lumps) = crumbs(u, v, 15);
                (mix(vec3(0.016, 0.011, 0.007), vec3(0.075, 0.048, 0.028), lumps * 0.9 + crumb * 0.25), lumps * 0.7 + crumb * 0.1)
            });
            scatter(3800, 16, |at, turn, dice| {
                let tone = mix(vec3(0.04, 0.026, 0.014), vec3(0.15, 0.095, 0.045), dice.roll());
                needle(&mut c, at, turn, dice.range(20.0, 70.0), dice.range(0.9, 1.8), tone, true);
            });
            c.solid(3.0, |h| 0.75 + h * 0.2)
        }
        // Cushions of bog moss.
        4 => Canvas::paint(GROUND, |u, v| {
            let (edge, id) = cells(u, v, 44, 44, 22);
            let (tuft, _) = cells(u, v, 130, 130, 23);
            let lumps = cloud(u, v, 5, 4, 24);
            let star = smooth(0.0, 0.7, edge) * (0.55 + 0.45 * smooth(0.0, 0.4, tuft));
            let green = mix(vec3(0.024, 0.046, 0.012), vec3(0.100, 0.150, 0.040), star * 0.8 + lumps * 0.35);
            let red = mix(vec3(0.050, 0.026, 0.010), vec3(0.200, 0.105, 0.042), star);
            (mix(green, red, smooth(0.6, 0.8, lumps * 0.6 + id * 0.4)), star * 0.55 + lumps * 0.45)
        }).solid(5.0, |_| 0.95),
        // Broken rock.
        _ => Canvas::paint(GROUND, |u, v| {
            let bend = (cloud(u, v, 5, 4, 31) - 0.5) * 0.15;
            let (edge, id) = cells(u + bend, v + bend, 5, 8, 32);
            let grain = cloud(u, v, 24, 5, 33);
            let crack = smooth(0.0, 0.07, edge);
            let tone = mix(vec3(0.15, 0.145, 0.14), vec3(0.40, 0.385, 0.36), id * 0.5 + grain * 0.6);
            (tone * (0.35 + 0.65 * crack), crack * (0.5 + id * 0.3) + grain * 0.2)
        }).solid(4.0, |h| 0.9 - h * 0.15),
    }
}
