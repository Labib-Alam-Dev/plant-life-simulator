//! The shape of the land, inside the world's grid and out to the hills beyond it.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use world::{World as Sim, soil};

use crate::material::Palette;
use crate::stage::Stage;
use crate::texture::{hash, smooth};

/// How far the hills reach past the edge of the world, in metres.
const HILLS: f32 = 420.0;

/// A copy of the land's shape. It never changes during a game, so other threads can share it.
pub struct Land {
    pub wide: f32,
    pub long: f32,
    pub cell: f32,
    pub nx: usize,
    pub nz: usize,
    pub height: Vec<f32>,
    pub table: Vec<f32>,
    pub rock: Vec<f32>,
    /// Height of the open water in each column, where there is any.
    pond: Vec<Option<f32>>,
    /// Shares of loam, sand and peat, blurred so that habitats blend.
    pub habitat: Vec<Vec3>,
    middle: f32,
    seed: u32,
}

impl Land {
    pub fn new(sim: &Sim) -> Self {
        let (nx, nz) = (sim.env.nx as usize, sim.env.nz as usize);
        let mut habitat: Vec<Vec3> = sim.zone.iter().map(|&z| Vec3::from_array(std::array::from_fn(|i| if i == z as usize { 1.0 } else { 0.0 }))).collect();
        for _ in 0..2 {
            let old = habitat.clone();
            for z in 0..nz {
                for x in 0..nx {
                    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                    for dz in z.saturating_sub(2)..(z + 3).min(nz) {
                        for dx in x.saturating_sub(2)..(x + 3).min(nx) {
                            sum += old[dx + dz * nx];
                            count += 1.0;
                        }
                    }
                    habitat[x + z * nx] = sum / count;
                }
            }
        }
        Self {
            wide: sim.width(),
            long: sim.length(),
            cell: sim.env.cell,
            nx,
            nz,
            height: sim.height.clone(),
            table: sim.table.clone(),
            rock: sim.rock.clone(),
            pond: (0..nx * nz).map(|c| {
                let top = (0..sim.env.ny as usize).rev().find(|y| sim.kind[c + nx * nz * y] == soil::WATER)?;
                let level = (top as f32 + 1.0) * sim.env.cell - 0.12;
                (top as f32 * sim.env.cell > sim.height[c] - 0.3).then_some(level.max(sim.height[c] + 0.1))
            }).collect(),
            habitat,
            middle: sim.height.iter().sum::<f32>() / sim.height.len() as f32,
            seed: sim.env.seed,
        }
    }

    /// The four columns around a point, and how much each counts.
    fn around(&self, x: f32, z: f32) -> [(usize, f32); 4] {
        let fx = (x / self.cell - 0.5).clamp(0.0, self.nx as f32 - 1.001);
        let fz = (z / self.cell - 0.5).clamp(0.0, self.nz as f32 - 1.001);
        let (ix, iz) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let i = ix + iz * self.nx;
        [(i, (1.0 - tx) * (1.0 - tz)), (i + 1, tx * (1.0 - tz)), (i + self.nx, (1.0 - tx) * tz), (i + self.nx + 1, tx * tz)]
    }

    /// Height of the open water at a place, if there is any.
    pub fn pond_at(&self, x: f32, z: f32) -> Option<f32> {
        if self.beyond(x, z) > 0.0 { return None }
        self.around(x, z).iter().filter_map(|&(i, _)| self.pond[i]).reduce(f32::min).filter(|level| *level > self.ground(x, z))
    }

    /// Metres past the edge of the world, 0 inside it.
    pub fn beyond(&self, x: f32, z: f32) -> f32 {
        let dx = (-x).max(x - self.wide).max(0.0);
        let dz = (-z).max(z - self.long).max(0.0);
        dx.hypot(dz)
    }

    /// Height of the ground anywhere, also past the edge.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        let here: f32 = self.around(x, z).iter().map(|&(i, w)| self.height[i] * w).sum();
        let far = self.beyond(x, z);
        if far == 0.0 { return here }
        let roll = self.swell(x * 0.045, z * 0.045) * 2.4 * smooth(0.0, 14.0, far);
        let hill = (self.swell(x * 0.0085, z * 0.0085) + 0.42) * 34.0 * smooth(20.0, 260.0, far);
        here + (self.middle - here) * smooth(0.0, 30.0, far) + roll + hill
    }

    /// Smooth noise from about -1 to 1.
    fn swell(&self, x: f32, z: f32) -> f32 {
        let (mut sum, mut size, mut x, mut z) = (0.0, 0.62, x + 500.0, z + 500.0);
        for i in 0..3 {
            let (fx, fz) = (x.floor(), z.floor());
            let at = |dx: u32, dz: u32| hash(fx as u32 + dx + self.seed * 31 + i, fz as u32 + dz);
            let (tx, tz) = (smooth(0.0, 1.0, x - fx), smooth(0.0, 1.0, z - fz));
            let low = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
            let high = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
            sum += ((low + (high - low) * tz) * 2.0 - 1.0) * size;
            size *= 0.45;
            x *= 2.1;
            z *= 2.1;
        }
        sum
    }

    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let d = 0.4;
        let slope = |a: (f32, f32), b: (f32, f32)| self.ground(a.0, a.1) - self.ground(b.0, b.1);
        vec3(slope((x - d, z), (x + d, z)), 2.0 * d, slope((x, z - d), (x, z + d))).normalize()
    }

    pub fn habitat(&self, x: f32, z: f32) -> Vec3 {
        self.around(x, z).iter().map(|&(i, w)| self.habitat[i] * w).sum()
    }

    pub fn centre(&self) -> Vec3 {
        let (x, z) = (self.wide * 0.5, self.long * 0.5);
        vec3(x, self.ground(x, z), z)
    }
}

#[derive(Component)]
pub struct GroundMesh;

pub struct LandPlugin;

impl Plugin for LandPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, lay_ground.run_if(crate::stage::land_changed).in_set(crate::Draw::World));
    }
}

fn lay_ground(
    stage: Res<Stage>,
    palette: Res<Palette>,
    old: Query<Entity, With<GroundMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for entity in &old { commands.entity(entity).despawn() }
    commands.spawn((
        GroundMesh,
        Mesh3d(meshes.add(ground_mesh(&stage.land))),
        MeshMaterial3d(palette.ground.clone()),
        NotShadowCaster,
    ));
}

/// Rows of the grid: every half metre inside the world, then ever wider steps out to the hills.
fn rows(long: f32, cell: f32) -> Vec<f32> {
    let mut outside = Vec::new();
    let (mut at, mut step) = (0.0, cell);
    while at < HILLS {
        at += step;
        step *= 1.15;
        outside.push(at);
    }
    let count = (long / cell) as usize;
    let inside = (0..=count).map(|i| i as f32 * cell);
    outside.iter().rev().map(|d| -d).chain(inside).chain(outside.iter().map(|d| long + d)).collect()
}

fn ground_mesh(land: &Arc<Land>) -> Mesh {
    let (xs, zs) = (rows(land.wide, land.cell), rows(land.long, land.cell));
    let (mut at, mut normals, mut colours, mut uvs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for &z in &zs {
        for &x in &xs {
            let pond = land.pond_at(x, z);
            let y = pond.unwrap_or_else(|| land.ground(x, z));
            at.push([x, y, z]);
            normals.push(if pond.is_some() { Vec3::Y } else { land.normal(x, z) }.to_array());
            let far = land.beyond(x, z);
            let pool: f32 = land.around(x, z).iter().map(|&(i, w)| (land.table[i] - land.height[i]).clamp(-1.0, 1.0) * w).sum();
            let habitat = land.habitat(x, z);
            let depth = if pond.is_some() { 2.0 } else if far > 0.0 { 0.0 } else { pool.max(0.0) };
            colours.push([habitat.x, habitat.y, habitat.z, depth]);
            uvs.push([smooth(35.0, 110.0, far), 0.0]);
        }
    }
    let wide = xs.len() as u32;
    let mut indices = Vec::new();
    for z in 0..zs.len() as u32 - 1 {
        for x in 0..wide - 1 {
            let i = x + z * wide;
            indices.extend([i, i + wide, i + 1, i + 1, i + wide, i + wide + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
