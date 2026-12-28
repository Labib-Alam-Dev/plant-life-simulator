//! The boulders that stand on the surface: every point of rock above the ground.

use std::f32::consts::TAU;

use bevy::prelude::*;
use session::Game;
use world::soil;

use crate::cover::pebble;
use crate::material::Palette;
use crate::stage::land_changed;
use crate::texture::Dice;
use crate::tree::Surface;

#[derive(Component)]
struct Boulders;

pub struct BouldersPlugin;

impl Plugin for BouldersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_boulders.run_if(land_changed).in_set(crate::Draw::World));
    }
}

/// Puts a stone on every point of rock above the ground.
fn set_boulders(
    game: Option<Res<Game>>, palette: Res<Palette>, old: Query<Entity, With<Boulders>>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands,
) {
    for entity in &old { commands.entity(entity).despawn() }
    let Some(game) = game else { return };
    let sim = &game.world;
    let (nx, nz, cell) = (sim.env.nx as usize, sim.env.nz as usize, sim.env.cell);
    let mut out = Surface::default();
    for (i, _) in sim.kind.iter().enumerate().filter(|(_, k)| **k == soil::ROCK) {
        let (x, z, y) = (i % nx, i / nx % nz, i / nx / nz);
        let at = vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) * cell;
        if at.y < sim.height[x + z * nx] { continue }
        let mut dice = Dice::new(i as u32 * 7 + 1);
        let turn = dice.range(0.0, TAU);
        pebble(&mut out, at + vec3(turn.cos() * 0.06, -cell * 0.35, turn.sin() * 0.06), dice.range(0.50, 0.62), &mut dice);
    }
    if out.is_empty() { return }
    commands.spawn((Boulders, Mesh3d(meshes.add(out.mesh())), MeshMaterial3d(palette.cover.clone()), Transform::default()));
}
