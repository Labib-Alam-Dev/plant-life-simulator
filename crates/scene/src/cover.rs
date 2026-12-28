//! Undergrowth near the camera: grass, sedge, moss tufts, ferns, heather, fallen leaves and stones.
//! Patches are made on other threads as the camera comes near, and dropped behind it.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};

use crate::camera::{CameraFocus, SceneCamera};
use crate::land::Land;
use crate::material::Palette;
use crate::stage::Stage;
use crate::texture::{Dice, hash, smooth};
use crate::tree::Surface;

/// Side of a square patch, in metres.
const PATCH: f32 = 8.0;
/// Distance to which patches are dense, and to which they exist at all. `plant.wesl` fades them out before that.
const DENSE: f32 = 10.0;
const REACH: f32 = 46.0;

type Key = (i32, i32);

struct Patch {
    dense: bool,
    entity: Option<Entity>,
    job: Option<Task<Surface>>,
}

#[derive(Resource, Default)]
pub struct Cover {
    patches: HashMap<Key, Patch>,
    land_id: u32,
}

impl Cover {
    pub fn is_ready(&self) -> bool {
        !self.patches.is_empty() && self.patches.values().all(|p| p.job.is_none())
    }
}

pub struct CoverPlugin;

impl Plugin for CoverPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cover>().add_systems(Update, tend.in_set(crate::Draw::World));
    }
}

fn tend(
    stage: Res<Stage>,
    palette: Res<Palette>,
    focus: Res<CameraFocus>,
    camera: Single<&Transform, With<SceneCamera>>,
    mut cover: ResMut<Cover>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    if cover.land_id != stage.land_id {
        cover.land_id = stage.land_id;
        for entity in cover.patches.drain().filter_map(|(_, p)| p.entity) { commands.entity(entity).despawn() }
    }
    let eye = camera.translation;
    let above = (eye.y - stage.land.ground(eye.x, eye.z)).max(0.0);
    let gap = |(x, z): Key| {
        let (x, z) = (x as f32 * PATCH, z as f32 * PATCH);
        let dx = (x - eye.x).max(eye.x - x - PATCH).max(0.0);
        let dz = (z - eye.z).max(eye.z - z - PATCH).max(0.0);
        dx.hypot(dz).hypot(above)
    };
    cover.patches.retain(|&key, patch| {
        let keep = gap(key) < REACH + 4.0;
        if !keep && let Some(entity) = patch.entity { commands.entity(entity).despawn() }
        keep
    });

    let mut uploads = 2;
    for (&(x, z), patch) in &mut cover.patches {
        if uploads == 0 { break }
        let Some(surface) = patch.job.as_mut().and_then(check_ready) else { continue };
        patch.job = None;
        uploads -= 1;
        if let Some(old) = patch.entity.take() { commands.entity(old).despawn() }
        if surface.is_empty() { continue }
        let at = vec3(x as f32 * PATCH, 0.0, z as f32 * PATCH);
        patch.entity = Some(commands.spawn((
            Mesh3d(meshes.add(surface.mesh())),
            MeshMaterial3d(palette.cover.clone()),
            Transform::from_translation(at),
            NotShadowCaster,
        )).id());
    }

    // Start with what is nearest to the middle of the picture.
    let mut jobs = 6usize.saturating_sub(cover.patches.values().filter(|p| p.job.is_some()).count());
    if jobs == 0 { return }
    let reach = (REACH / PATCH) as i32 + 1;
    let home = ((eye.x / PATCH).floor() as i32, (eye.z / PATCH).floor() as i32);
    let mut keys: Vec<(f32, Key)> = (-reach..=reach)
        .flat_map(|dx| (-reach..=reach).map(move |dz| (home.0 + dx, home.1 + dz)))
        .filter(|&key| gap(key) < REACH)
        .map(|key| {
            let middle = vec2((key.0 as f32 + 0.5) * PATCH, (key.1 as f32 + 0.5) * PATCH);
            (gap(key) + middle.distance(focus.focus.xz()) * 0.5, key)
        })
        .collect();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, key) in keys {
        if jobs == 0 { break }
        let old = cover.patches.get(&key);
        let near = gap(key);
        let dense = match old {
            Some(patch) if patch.dense => near < DENSE * 1.3,
            _ => near < DENSE,
        };
        if old.is_some_and(|p| p.dense == dense || p.job.is_some()) { continue }
        jobs -= 1;
        let land = stage.land.clone();
        let entity = old.and_then(|p| p.entity);
        let job = AsyncComputeTaskPool::get().spawn(async move { sow(&land, key, dense) });
        cover.patches.insert(key, Patch { dense, entity, job: Some(job) });
    }
}

/// The same noise as `fbm` in `shaders/ambience.wesl`, so that grass grows where the ground is painted green.
fn fbm(x: f32, y: f32, octaves: u32) -> f32 {
    let hash2 = |x: f32, y: f32| {
        let q = (vec3(x, y, x) * 0.1031).fract_gl();
        let q = q + q.dot(q.yzx() + 33.33);
        ((q.x + q.y) * q.z).fract_gl()
    };
    let (mut sum, mut size, mut p) = (0.0, 0.5, vec2(x, y));
    for _ in 0..octaves {
        let i = p.floor();
        let f = p - i;
        let u = f * f * (3.0 - 2.0 * f);
        let low = hash2(i.x, i.y).lerp(hash2(i.x + 1.0, i.y), u.x);
        let high = hash2(i.x, i.y + 1.0).lerp(hash2(i.x + 1.0, i.y + 1.0), u.x);
        sum += low.lerp(high, u.y) * size;
        p = p * 2.03 + vec2(17.3, 9.1);
        size *= 0.5;
    }
    sum
}

/// Pictures on the cover sheet: its corner and its size.
const FERN: (Vec2, f32) = (vec2(0.0, 0.0), 0.5);
const HEATHER: (Vec2, f32) = (vec2(0.5, 0.0), 0.5);
const SEDGE: (Vec2, f32) = (vec2(0.0, 0.5), 0.5);
const PLAIN: (Vec2, f32) = (vec2(0.5, 0.5), 0.25);
const FALLEN: (Vec2, f32) = (vec2(0.75, 0.5), 0.25);
const STONE: (Vec2, f32) = (vec2(0.5, 0.75), 0.25);
const COTTON: (Vec2, f32) = (vec2(0.75, 0.75), 0.25);

fn sow(land: &Land, (px, pz): Key, dense: bool) -> Surface {
    let mut out = Surface::default();
    let corner = vec2(px as f32, pz as f32) * PATCH;
    let mut dice = Dice::new((hash(px as u32, pz as u32) * 1e7) as u32);
    let spot = |dice: &mut Dice| {
        let at = corner + vec2(dice.roll(), dice.roll()) * PATCH;
        (at, vec3(at.x - corner.x, land.ground(at.x, at.y), at.y - corner.y))
    };
    let area = PATCH * PATCH;
    let tufts = (area * if dense { 34.0 } else { 13.0 }) as usize;
    for _ in 0..tufts {
        let (at, foot) = spot(&mut dice);
        if land.pond_at(at.x, at.y).is_some() { continue }
        let habitat = land.habitat(at.x, at.y);
        let patchy = fbm(at.x * 0.23 + 7.0, at.y * 0.23 + 7.0, 4);
        let fine = fbm(at.x * 1.7 + 31.0, at.y * 1.7 + 31.0, 3);
        let litter = smooth(0.38, 0.58, patchy * 0.75 + fine * 0.32);
        let (lush, tall, tone, dry) = match dice.roll() {
            k if k < habitat.x => (1.0 - litter * 0.88, 0.17, vec3(0.125, 0.235, 0.060), vec3(0.32, 0.29, 0.13)),
            k if k < habitat.x + habitat.y => (0.13 + 0.25 * smooth(0.55, 0.7, patchy), 0.20, vec3(0.23, 0.26, 0.11), vec3(0.48, 0.45, 0.24)),
            _ => (0.42 + 0.3 * litter, 0.21, vec3(0.16, 0.235, 0.060), vec3(0.38, 0.36, 0.16)),
        };
        if dice.roll() > lush { continue }
        let tall = tall * dice.range(0.55, 1.35) * (0.75 + 0.5 * patchy);
        let blades = if dense { 7 } else { 3 };
        for _ in 0..blades {
            let turn = dice.range(0.0, TAU);
            let out_by = dice.range(0.0, 0.05);
            let root = foot + vec3(turn.cos(), 0.0, turn.sin()) * out_by;
            let shade = tone.lerp(dry, dice.roll().powi(3)) * dice.range(0.72, 1.12);
            let long = tall * dice.range(0.6, 1.2);
            let wide = if dense { 0.0032 } else { 0.0085 };
            blade(&mut out, root, turn + dice.range(-0.8, 0.8), long, wide, dice.range(0.15, 0.75), shade, dense);
        }
    }

    let mut each = |rate: f32, f: &mut dyn FnMut(&mut Surface, Vec2, Vec3, Vec3, &mut Dice)| {
        for _ in 0..(area * rate + dice.roll()) as usize {
            let (at, foot) = spot(&mut dice);
            if land.pond_at(at.x, at.y).is_some() { continue }
            f(&mut out, at, foot, land.habitat(at.x, at.y), &mut dice);
        }
    };
    // Ferns stand in the leaf litter under oaks.
    each(0.20, &mut |out, at, foot, habitat, dice| {
        let shady = smooth(0.40, 0.56, fbm(at.x * 0.23 + 7.0, at.y * 0.23 + 7.0, 4));
        if dice.roll() > habitat.x * shady { return }
        let size = dice.range(0.30, 0.62);
        let count = 7;
        for k in 0..count {
            let turn = (k as f32 + dice.range(-0.3, 0.3)) / count as f32 * TAU;
            frond(out, foot, turn, size * dice.range(0.8, 1.15), dice.range(0.75, 1.0));
        }
    });
    each(0.55, &mut |out, _, foot, habitat, dice| {
        if dice.roll() < habitat.y * 0.75 + habitat.z * 0.10 {
            bush(out, foot, HEATHER, dice.range(0.20, 0.40), dice.range(0.75, 1.0), dice);
        }
    });
    each(1.1, &mut |out, _, foot, habitat, dice| {
        if dice.roll() < habitat.z * 0.8 { bush(out, foot, SEDGE, dice.range(0.28, 0.55), dice.range(0.7, 1.0), dice) }
    });
    each(0.5, &mut |out, _, foot, habitat, dice| {
        if dice.roll() < habitat.z * 0.7 { bush(out, foot, COTTON, dice.range(0.25, 0.42), 1.0, dice) }
    });
    each(0.10, &mut |out, _, foot, habitat, dice| {
        let size = dice.range(0.03, 0.13) * (1.0 + habitat.y * dice.roll() * 1.6);
        if dice.roll() < habitat.x * 0.5 + habitat.y { pebble(out, foot, size, dice) }
    });
    if dense {
        each(9.0, &mut |out, at, foot, habitat, dice| {
            if dice.roll() > habitat.x + habitat.y * 0.05 { return }
            let up = land.normal(at.x, at.y);
            let tone = vec3(0.36, 0.20, 0.09).lerp(vec3(0.62, 0.40, 0.19), dice.roll()) * dice.range(0.6, 1.0);
            fallen(out, foot, up, dice.range(0.06, 0.10), tone, dice);
        });
    }
    out
}

fn blade(out: &mut Surface, root: Vec3, turn: f32, long: f32, wide: f32, lean: f32, tone: Vec3, dense: bool) {
    let dir = vec3(turn.cos(), 0.0, turn.sin());
    let side = vec3(-dir.z, 0.0, dir.x) * wide;
    // Pointing the normals up blends the grass with the ground.
    let normal = (Vec3::Y + dir * 0.25).normalize();
    let steps = if dense { 3 } else { 1 };
    let uv = |x: f32| [PLAIN.0.x + 0.125 + x * 0.1, PLAIN.0.y + 0.125];
    let mut last: Option<(u32, u32)> = None;
    for k in 0..steps {
        let t = k as f32 / steps as f32;
        let at = root + dir * long * lean * t * t + Vec3::Y * long * t * (1.0 - 0.3 * lean * t);
        let w = 1.0 - t * 0.5;
        let colour = (tone * (0.42 + 0.58 * t)).extend(0.45 + 0.55 * t);
        let a = out.push(at - side * w, normal, uv(-1.0), [long * t, 0.0], colour);
        let b = out.push(at + side * w, normal, uv(1.0), [long * t, 0.0], colour);
        if let Some((c, d)) = last { out.quad([c, d, a, b]) }
        last = Some((a, b));
    }
    let tip = root + dir * long * lean + Vec3::Y * long * (1.0 - 0.3 * lean);
    let c = out.push(tip, normal, uv(0.0), [long, 0.0], (tone * 1.12).min(Vec3::ONE).extend(1.0));
    let (a, b) = last.expect("a blade has at least one step");
    out.index.extend([a, b, c]);
}

fn uv_in((corner, size): (Vec2, f32), u: f32, v: f32) -> [f32; 2] {
    [corner.x + size * (0.01 + 0.98 * u), corner.y + size * (0.01 + 0.98 * v)]
}

fn frond(out: &mut Surface, foot: Vec3, turn: f32, long: f32, bright: f32) {
    let dir = vec3(turn.cos(), 0.0, turn.sin());
    let side = vec3(-dir.z, 0.0, dir.x) * long * 0.30;
    let mut last = None;
    for k in 0..=4 {
        let t = k as f32 / 4.0;
        // Up, over and down again.
        let rise = long * (t * 1.15 - t * t * 0.95);
        let at = foot + dir * long * (0.10 + 0.80 * t) + Vec3::Y * rise;
        let normal = (Vec3::Y + dir * (t - 0.4)).normalize();
        let colour = (Vec3::splat(bright) * (0.65 + 0.35 * t)).extend(0.45 + 0.5 * t);
        let sway = [rise.max(0.0), 0.0];
        let a = out.push(at - side, normal, uv_in(FERN, 0.0, 1.0 - t), sway, colour);
        let b = out.push(at + side, normal, uv_in(FERN, 1.0, 1.0 - t), sway, colour);
        if let Some((c, d)) = last { out.quad([c, d, a, b]) }
        last = Some((a, b));
    }
}

/// Crossed upright cards.
fn bush(out: &mut Surface, foot: Vec3, tile: (Vec2, f32), size: f32, bright: f32, dice: &mut Dice) {
    let start = dice.range(0.0, TAU);
    for k in 0..3 {
        let turn = start + k as f32 * TAU / 6.0;
        let side = vec3(turn.cos(), 0.0, turn.sin()) * size * 0.55;
        let face = vec3(-side.z, 0.0, side.x).normalize();
        let normal = (Vec3::Y * 1.4 + face * 0.3).normalize();
        let foot = foot - Vec3::Y * 0.015;
        let mut row = |t: f32| {
            let at = foot + Vec3::Y * size * t + face * size * 0.10 * t;
            let colour = (Vec3::splat(bright) * (0.62 + 0.38 * t)).extend(0.4 + 0.6 * t);
            let a = out.push(at - side, normal, uv_in(tile, 0.0, 1.0 - t), [size * t, 0.0], colour);
            let b = out.push(at + side, normal, uv_in(tile, 1.0, 1.0 - t), [size * t, 0.0], colour);
            (a, b)
        };
        let ((a, b), (c, d)) = (row(0.0), row(1.0));
        out.quad([a, b, c, d]);
    }
}

fn fallen(out: &mut Surface, foot: Vec3, up: Vec3, long: f32, tone: Vec3, dice: &mut Dice) {
    let turn = Quat::from_axis_angle(up, dice.range(0.0, TAU));
    let dir = (turn * up.any_orthonormal_vector() + up * dice.range(0.0, 0.35)).normalize();
    let side = dir.cross(up).normalize() * long * 0.45;
    let at = foot + up * 0.008;
    let curl = up * long * dice.range(0.05, 0.22);
    // Dead leaves aren't moved by the wind until a storm picks them up, so they have no sway.
    let sway = [0.004, 0.0];
    let colour = tone.extend(0.9);
    let a = out.push(at - side + curl, up, uv_in(FALLEN, 0.0, 1.0), sway, colour);
    let b = out.push(at + side + curl, up, uv_in(FALLEN, 1.0, 1.0), sway, colour);
    let e = out.push(at + dir * long - side + curl, up, uv_in(FALLEN, 0.0, 0.0), sway, colour);
    let f = out.push(at + dir * long + side + curl, up, uv_in(FALLEN, 1.0, 0.0), sway, colour);
    let c = out.push(at, up, uv_in(FALLEN, 0.5, 1.0), sway, colour);
    let d = out.push(at + dir * long, up, uv_in(FALLEN, 0.5, 0.0), sway, colour);
    out.quad([a, c, e, d]);
    out.quad([c, b, d, f]);
}

/// A lumpy stone, half in the ground.
pub fn pebble(out: &mut Surface, foot: Vec3, size: f32, dice: &mut Dice) {
    let shape = vec3(dice.range(0.8, 1.3), dice.range(0.45, 0.75), dice.range(0.7, 1.1)) * size;
    let grey = Vec3::splat(dice.range(0.55, 0.95)) * vec3(1.0, 0.98, 0.93);
    let bumps: [f32; 5] = std::array::from_fn(|_| dice.range(0.0, TAU));
    let (rows, sides) = (5, 9);
    let first = out.at.len() as u32;
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        // From a little under the ground to the top.
        let (sin, cos) = (-0.5 + v * (0.5 + TAU / 4.0)).sin_cos();
        for k in 0..=sides {
            let u = k as f32 / sides as f32 * TAU;
            let lump = 1.0 + 0.16 * (u * 2.0 + bumps[0] + v * 3.0).sin() + 0.10 * (u * 3.0 + bumps[1]).sin() * (v * 5.0 + bumps[2]).cos();
            let dir = vec3(u.cos() * cos, sin, u.sin() * cos);
            let normal = (dir / shape).normalize();
            let uv = uv_in(STONE, k as f32 / sides as f32, v);
            out.push(foot + dir * shape * lump, normal, uv, [0.004, 0.0], (grey * (0.55 + 0.45 * v)).extend(0.45 + 0.55 * v));
        }
    }
    let wide = sides as u32 + 1;
    for r in 0..rows as u32 {
        for k in 0..sides as u32 {
            let i = first + r * wide + k;
            out.quad([i + 1, i, i + wide + 1, i + wide]);
        }
    }
}
