//! Trees beyond the edge of the world and behind the menu. They are only scenery: a few made-up trees, drawn many times.

use std::f32::consts::TAU;

use bevy::prelude::*;
use world::{NONE, Node, part};

use crate::ambience::Ambience;
use crate::material::Palette;
use crate::paint::{OAK, PINE};
use crate::stage::{Stage, land_changed};
use crate::texture::Dice;
use crate::tree::Shape;

/// Kinds of tree made for each species.
const VARIANTS: u32 = 2;

#[derive(Component)]
pub struct Backdrop;

/// Leaves of a scenery tree, and whether they fall in autumn.
#[derive(Component)]
struct Sheds(bool);

pub struct BackdropPlugin;

impl Plugin for BackdropPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (plant.run_if(land_changed), shed).in_set(crate::Draw::World));
    }
}

/// Wood and leaves of one tree at one level of detail.
type Look = (Handle<Mesh>, Handle<Mesh>);

fn plant(
    stage: Res<Stage>,
    palette: Res<Palette>,
    old: Query<Entity, With<Backdrop>>,
    mut looks: Local<Vec<Look>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for entity in &old { commands.entity(entity).despawn() }
    const LEVELS: [usize; 3] = [1, 2, 3];
    if looks.is_empty() {
        for species in 0..3 {
            for variant in 0..VARIANTS {
                let shape = tree(species, variant);
                for level in LEVELS {
                    looks.push((meshes.add(shape.wood(level).mesh()), meshes.add(shape.leaves(level).mesh())));
                }
            }
        }
    }
    let land = &stage.land;
    let mut dice = Dice::new(stage.env.seed + 5);
    let reach = 95.0;
    let step = 7.0;
    let mut z = -reach;
    while z < land.long + reach {
        let mut x = -reach;
        while x < land.wide + reach {
            let at = vec2(x + dice.range(-2.8, 2.8), z + dice.range(-2.8, 2.8));
            let (pick, turn, size, variant) = (dice.roll(), dice.range(0.0, TAU), dice.range(0.7, 1.2), dice.roll());
            let thin = dice.roll();
            x += step;
            let far = land.beyond(at.x, at.y);
            // Behind the menu, trees also stand around the clearing in the middle, clear of the camera's circle.
            let middle = at.distance(land.centre().xz());
            if if stage.menu { middle < 17.0 } else { far < 1.5 } { continue }
            // Thinner with distance, where fog hides the gaps.
            if thin < far / 150.0 { continue }
            let habitat = land.habitat(at.x, at.y);
            let species = if pick < habitat.x { 0 } else if pick < habitat.x + habitat.y { 1 } else { 2 };
            let near = if stage.menu { middle - 6.0 } else { far + 12.0 };
            let level = if near < 16.0 { 0 } else if near < 34.0 { 1 } else { 2 };
            let kind = (species * VARIANTS as usize + (variant * VARIANTS as f32) as usize) * LEVELS.len() + level;
            let (wood, leaves) = &looks[kind];
            commands.spawn((
                Backdrop,
                Transform::from_xyz(at.x, land.ground(at.x, at.y) - 0.05, at.y).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size)),
                Visibility::Inherited,
                children![
                    (Mesh3d(wood.clone()), MeshMaterial3d(palette.bark[species].clone())),
                    (Mesh3d(leaves.clone()), MeshMaterial3d(palette.scenery[species].clone()), Sheds(species != PINE)),
                ],
            ));
        }
        z += step;
    }
}

/// The shader thins the leaves out. Once the last are gone, their shadows go too.
fn shed(ambience: Res<Ambience>, mut leaves: Query<(&Sheds, &mut Visibility)>) {
    let bare = ambience.bare() > 0.94;
    for (sheds, mut shown) in &mut leaves {
        shown.set_if_neq(if sheds.0 && bare { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// How a species holds itself.
struct Habit {
    height: f32,
    girth: f32,
    /// Share of the trunk without branches.
    bare: f32,
    branches: u32,
    /// Length of the longest branch.
    reach: f32,
    /// Climb of a branch at its start.
    rise: f32,
    /// How branches bend further out.
    bend: f32,
    leaf: f32,
}

/// A grown tree, made up by rule.
fn tree(species: usize, variant: u32) -> Shape {
    let habit = match species {
        OAK => Habit { height: 10.0, girth: 0.21, bare: 0.24, branches: 17, reach: 4.4, rise: 0.55, bend: 0.03, leaf: 0.46 },
        PINE => Habit { height: 13.0, girth: 0.16, bare: 0.50, branches: 22, reach: 2.7, rise: 0.30, bend: 0.06, leaf: 0.44 },
        _ => Habit { height: 11.0, girth: 0.10, bare: 0.26, branches: 26, reach: 2.3, rise: 1.0, bend: -0.17, leaf: 0.26 },
    };
    let mut dice = Dice::new(species as u32 * 10 + variant);
    let mut nodes: Vec<Node> = Vec::new();
    let step = 0.5;
    let mut add = |parent: u32, from: Vec3, dir: Vec3, order: u32, radius: f32, leaf: f32| {
        let end = from + dir * step;
        nodes.push(Node {
            kind: part::SHOOT, parent, order, radius, length: step, leaf, food: 0.8,
            x: end.x, y: end.y, z: end.z, dx: dir.x, dy: dir.y, dz: dir.z,
            ..default()
        });
        (nodes.len() as u32 - 1, end)
    };
    let count = (habit.height / step) as u32;
    let (mut at, mut dir, mut last) = (Vec3::ZERO, Vec3::Y, NONE);
    let mut trunk = Vec::new();
    for k in 0..count {
        let t = k as f32 / count as f32;
        dir = (dir + vec3(dice.range(-0.10, 0.10), 0.12, dice.range(-0.10, 0.10))).normalize();
        (last, at) = add(last, at, dir, 0, habit.girth * (1.0 - t).powf(0.8) + 0.008, if t > 0.85 { habit.leaf } else { 0.0 });
        trunk.push((last, at));
    }
    for k in 0..habit.branches {
        let t = habit.bare + (1.0 - habit.bare) * (k as f32 + dice.roll() * 0.8) / habit.branches as f32;
        let (mut parent, mut from) = trunk[((t * count as f32) as usize).min(trunk.len() - 1)];
        let turn = k as f32 * 2.4 + dice.range(-0.4, 0.4);
        let mut way = vec3(turn.cos(), habit.rise * dice.range(0.7, 1.3), turn.sin()).normalize();
        // Longest a third of the way up the crown.
        let up = (t - habit.bare) / (1.0 - habit.bare);
        let long = habit.reach * (0.35 + 0.65 * (1.0 - (up - 0.3).abs() * 1.3).max(0.0)) * dice.range(0.8, 1.15);
        let pieces = (long / step).ceil() as u32;
        for i in 0..pieces {
            let s = i as f32 / pieces as f32;
            way = (way + vec3(dice.range(-0.2, 0.2), habit.bend, dice.range(-0.2, 0.2))).normalize();
            let radius = habit.girth * 0.30 * (1.0 - t * 0.6) * (1.0 - s) + 0.007;
            (parent, from) = add(parent, from, way, 1, radius, if s > 0.3 { habit.leaf } else { 0.0 });
            // Side twigs, left and right in turn.
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * if i % 2 == 0 { 1.0 } else { -1.0 };
            let (mut tip, mut end) = (parent, from);
            let mut dir = (way * 0.7 + side + Vec3::Y * 0.2).normalize();
            for _ in 0..if s < 0.75 { 2 } else { 1 } {
                dir = (dir + Vec3::Y * habit.bend + vec3(dice.range(-0.2, 0.2), dice.range(-0.1, 0.2), dice.range(-0.2, 0.2))).normalize();
                (tip, end) = add(tip, end, dir, 2, 0.007, habit.leaf);
            }
        }
    }
    Shape { species, nodes, foot: Vec3::ZERO, dead: false, vigour: 1.0, now: 1.0e6, seed: species as u32 * 7 + variant }
}
