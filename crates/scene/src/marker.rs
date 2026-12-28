//! Markers on the player's plant: its nodes, the picked one, and where the next move would grow.

use std::f32::consts::TAU;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use session::{Aim, Game, View};
use world::{Move, NONE, part, soil};

use crate::ambience::SharedBuffer;
use crate::camera::CameraFocus;
use crate::land::Land;
use crate::material::GlowMaterial;
use crate::stage::{Stage, player};
use crate::tree::{Surface, bead, lean_at, sleeve};

const GOLD: Vec3 = vec3(1.0, 0.50, 0.05);
const YES: Vec3 = vec3(0.40, 1.0, 0.35);
const NO: Vec3 = vec3(1.0, 0.16, 0.08);
/// Most nodes that are marked.
const MARKED: usize = 900;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Ring,
    Pointer,
    Picked,
    Nodes,
    /// Where a move would grow that can be made now, and one that can't.
    Plan,
    Refused,
    /// Points of the grid that new growth can go to.
    Reach,
    /// The point of the grid under the mouse.
    Point,
}

/// One marker, and what its mesh was made from.
#[derive(Component)]
struct Marker {
    kind: Kind,
    mesh: Handle<Mesh>,
    made: Option<[f32; 8]>,
}

pub struct MarkerPlugin;

impl Plugin for MarkerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, update.in_set(crate::Draw::World));
    }
}

fn spawn(shared: Res<SharedBuffer>, meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<GlowMaterial>>, mut commands: Commands) {
    for (kind, colour, strength, outline) in [
        (Kind::Ring, GOLD, 1.0, 0.0),
        (Kind::Pointer, GOLD, 1.4, 0.4),
        (Kind::Picked, vec3(1.0, 0.90, 0.55), 1.5, 1.0),
        (Kind::Nodes, vec3(1.0, 0.78, 0.30), 0.9, 1.0),
        (Kind::Plan, YES, 1.2, 1.0),
        (Kind::Refused, NO, 1.1, 1.0),
        (Kind::Reach, Vec3::ONE, 1.7, 0.6),
        (Kind::Point, vec3(0.9, 0.95, 1.0), 0.9, 1.0),
    ] {
        commands.spawn((
            Marker { kind, mesh: meshes.reserve_handle(), made: None },
            MeshMaterial3d(materials.add(GlowMaterial { shared: shared.0.clone(), colour: colour.extend(strength), outline: vec4(outline, match kind { Kind::Ring | Kind::Pointer => 0.0, Kind::Nodes => 1.0, _ => 2.0 }, 0.0, 0.0) })),
            Transform::default(),
            Visibility::Hidden,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

fn update(
    game: Option<Res<Game>>,
    stage: Res<Stage>,
    view: Res<View>,
    focus: Res<CameraFocus>,
    time: Res<Time>,
    mut markers: Query<(Entity, &mut Marker, &mut Transform, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, mut marker, mut place, mut shown) in &mut markers {
        let plan = game.as_ref().and_then(|game| {
            let sim = &game.world;
            let plant = player(sim)?;
            let foot = vec3(plant.x, plant.y, plant.z);
            match marker.kind {
                Kind::Ring => {
                    // Grows with the plant, and with distance so that it can still be seen. Steps of a tenth save rebuilding.
                    let size = (0.13 + plant.height * 0.16).max(focus.distance * 0.032).min(2.2);
                    let size = 1.1f32.powf((size.ln() / 1.1f32.ln()).round());
                    Some([foot.x, foot.y, foot.z, size, stage.land_id as f32, 0.0, 0.0, 0.0])
                }
                Kind::Pointer => {
                    let size = (focus.distance * 0.011).clamp(0.006, 0.40);
                    let bob = (time.elapsed_secs() * 1.6).sin() * 0.35;
                    *place = Transform::from_translation(foot + Vec3::Y * (plant.height.max(0.02) + size * (4.2 + bob)))
                        .with_scale(Vec3::splat(size))
                        .with_rotation(Quat::from_rotation_y(time.elapsed_secs() * 0.8));
                    Some([1.0; 8])
                }
                Kind::Picked => {
                    let index = view.picked?;
                    let n = sim.live_nodes().get(index).filter(|n| n.kind != part::REMOVED)?;
                    Some([index as f32, n.x, n.y, n.z, n.radius, n.length, focus.distance.round(), 0.0])
                }
                Kind::Nodes => Some([game.revision as f32, focus.distance.ln().mul_add(8.0, 0.0).round(), view.underground as u8 as f32, stage.land_id as f32, 0.0, 0.0, 0.0, 0.0]),
                Kind::Plan | Kind::Refused => {
                    let (node, what) = (view.picked?, view.plan?);
                    if sim.check(node, what).is_ok() != (marker.kind == Kind::Plan) { return None }
                    let to = match what {
                        Move::Extend { angle, turn } => [0.0, angle, turn],
                        Move::Split { angle, turn } => [1.0, angle, turn],
                        Move::Reach { .. } => {
                            let aim = view.aim.as_ref()?;
                            [2.0, aim.version as f32, aim.over.map_or(-1.0, |cell| cell as f32)]
                        }
                        Move::Upgrade => return None,
                    };
                    Some([node as f32, to[0], to[1], to[2], focus.distance.round(), sim.nodes[node].level as f32, game.revision as f32, 0.0])
                }
                Kind::Reach => {
                    let aim = view.aim.as_ref()?;
                    Some([aim.version as f32, view.picked? as f32, focus.distance.round(), stage.land_id as f32, 0.0, 0.0, 0.0, 0.0])
                }
                Kind::Point => {
                    let (i, size) = match &view.aim {
                        Some(aim) => (aim.over?, 0.14 * (focus.distance / 6.0).clamp(0.5, 2.5)),
                        None => (view.pointed?, 0.27),
                    };
                    let [x, y, z] = sim.middle(i);
                    Some([x, y, z, size, 0.0, 0.0, 0.0, 0.0])
                }
            }
        });
        shown.set_if_neq(if plan.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let (Some(plan), Some(game)) = (plan, &game) else { continue };
        if marker.made == Some(plan) { continue }
        marker.made = Some(plan);
        let surface = match marker.kind {
            Kind::Ring => ring(&stage.land, vec3(plan[0], plan[1], plan[2]), plan[3]),
            Kind::Pointer => pointer(),
            Kind::Picked => picked(&game.world, plan[0] as usize, focus.distance),
            Kind::Nodes => joints(&game.world, focus.distance, view.underground),
            Kind::Plan | Kind::Refused => {
                let mut out = Surface::default();
                if let (Some(node), Some(what)) = (view.picked, view.plan) {
                    let n = game.world.nodes[node];
                    let size = (focus.distance * 0.0055).clamp(0.007, 0.06);
                    for route in game.world.routes(node, what) {
                        // An arm with no room is still shown, as far as it would go.
                        let to = route.ends.last().map_or_else(|| vec3(n.x, n.y, n.z) + Vec3::from_array(route.dir) * 0.3, |&at| Vec3::from_array(at));
                        trail(&mut out, vec3(n.x, n.y, n.z), to, size);
                    }
                }
                out
            }
            Kind::Reach => view.aim.as_ref().map(|aim| reach(&game.world, aim, focus.distance)).unwrap_or_default(),
            Kind::Point => {
                let mut out = Surface::default();
                bead(&mut out, vec3(plan[0], plan[1], plan[2]), Vec3::Y, Vec2::splat(plan[3]), 16, Vec3::ONE, [0.0; 2]);
                out
            }
        };
        meshes.insert(marker.mesh.id(), surface.mesh()).expect("the handle was reserved for this mesh");
        commands.entity(entity).insert(Mesh3d(marker.mesh.clone()));
    }
}

/// A soft ring of light lying on the ground.
fn ring(land: &Land, foot: Vec3, size: f32) -> Surface {
    let mut out = Surface::default();
    let sides = 72;
    // Radius and strength: a thin bright line inside a wide faint glow.
    let rows = [(0.70, 0.0), (0.93, 0.22), (0.98, 1.0), (1.02, 1.0), (1.07, 0.22), (1.35, 0.0)];
    for k in 0..=sides {
        let turn = k as f32 / sides as f32 * TAU;
        for (far, strength) in rows {
            let (x, z) = (foot.x + turn.cos() * size * far, foot.z + turn.sin() * size * far);
            let at = vec3(x, land.ground(x, z) + 0.012 + size * 0.025, z);
            out.push(at, Vec3::Y, [0.0; 2], [0.0; 2], Vec4::new(1.0, 1.0, 1.0, strength));
        }
    }
    let wide = rows.len() as u32;
    for k in 0..sides as u32 {
        for r in 0..wide - 1 {
            let i = k * wide + r;
            out.quad([i, i + 1, i + wide, i + wide + 1]);
        }
    }
    out
}

/// A slim drop that points down at the plant.
fn pointer() -> Surface {
    let mut out = Surface::default();
    bead(&mut out, Vec3::ZERO, Vec3::NEG_Y, vec2(0.75, 1.7), 4, Vec3::ONE, [0.0; 2]);
    out
}

fn picked(sim: &world::World, index: usize, distance: f32) -> Surface {
    let nodes = sim.live_nodes();
    let n = &nodes[index];
    let to = vec3(n.x, n.y, n.z);
    let from = if n.parent == NONE {
        to - vec3(n.dx, n.dy, n.dz) * n.length
    } else {
        let up = &nodes[n.parent as usize];
        vec3(up.x, up.y, up.z)
    };
    let mut out = Surface::default();
    let (a, b) = lean_at(nodes, index);
    sleeve(&mut out, (from, to), n.radius * 1.35 + 0.002 + distance * 0.0022, [a, b]);
    out
}

/// A dotted line to a glowing point.
fn trail(out: &mut Surface, from: Vec3, to: Vec3, size: f32) {
    let long = from.distance(to);
    let count = ((long / (size * 9.0)) as usize).clamp(3, 40);
    for k in 1..count {
        let t = k as f32 / count as f32;
        bead(out, from.lerp(to, t), Vec3::Y, Vec2::splat(size * (0.8 + 0.4 * t)), 6, Vec3::splat(0.75 + 0.25 * t), [0.0; 2]);
    }
    bead(out, to, Vec3::Y, Vec2::splat(size * 3.0), 12, Vec3::ONE, [0.0; 2]);
    bead(out, to, Vec3::Y, Vec2::splat(size * 1.5), 12, Vec3::ONE, [0.0; 2]);
}

/// A bead on every point that can be chosen, in the colour of what a root would find there. Points that cost too much
/// are small and red.
fn reach(sim: &world::World, aim: &Aim, distance: f32) -> Surface {
    let mut out = Surface::default();
    for &(cell, affordable) in &aim.points {
        let (colour, size) = if aim.chosen.contains(&cell) {
            (Vec3::ONE, 0.12)
        } else if !affordable {
            (vec3(0.75, 0.10, 0.06), 0.028)
        } else {
            match sim.kind[cell] {
                soil::NITRATE => (vec3(0.80, 1.0, 0.22), 0.085),
                soil::PHOSPHATE => (vec3(1.0, 0.42, 0.08), 0.085),
                soil::POTASH => (vec3(1.0, 0.36, 0.75), 0.085),
                soil::WATER => (vec3(0.15, 0.60, 1.0), 0.085),
                _ => (vec3(0.45, 1.0, 0.45), 0.05),
            }
        };
        let size = size * (distance / 6.0).clamp(0.6, 2.5);
        bead(&mut out, Vec3::from_array(sim.middle(cell)), Vec3::Y, Vec2::splat(size), 8, colour, [0.0; 2]);
    }
    out
}

/// A bead on every node of the player's plant, larger and paler with each upgrade.
fn joints(sim: &world::World, distance: f32, underground: bool) -> Surface {
    let mut out = Surface::default();
    let nodes = sim.live_nodes();
    let mine = nodes.iter().enumerate().filter(|(_, n)| n.plant == sim.env.player && (n.kind == part::SHOOT || underground && n.kind == part::ROOT));
    for (i, n) in mine.take(MARKED) {
        let size = (n.radius * 1.5).max(distance * 0.0042) * (1.0 + 0.4 * n.level as f32);
        let colour = vec3(1.0, 1.0, 1.0).lerp(vec3(0.75, 0.75, 0.75), 1.0 - n.level as f32 / world::MOST_LEVEL as f32);
        bead(&mut out, vec3(n.x, n.y, n.z), Vec3::Y, Vec2::splat(size), 8, colour, [lean_at(nodes, i).1, if n.kind == part::ROOT { 1.0 } else { 0.0 }]);
    }
    out
}
