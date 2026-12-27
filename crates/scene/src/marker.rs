//! Markers on the player's plant, on the picked piece and where the player is steering.

use std::f32::consts::TAU;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use session::{Game, View};
use world::{NONE, part};

use crate::ambience::SharedBuffer;
use crate::camera::CameraFocus;
use crate::land::Land;
use crate::material::GlowMaterial;
use crate::stage::{Stage, player};
use crate::tree::{Surface, bead, lean_at, sleeve};

const GOLD: Vec3 = vec3(1.0, 0.50, 0.05);
const SHOOT_AIM: Vec3 = vec3(0.45, 1.0, 0.40);
const ROOT_AIM: Vec3 = vec3(1.0, 0.55, 0.20);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Ring,
    Pointer,
    Picked,
    ShootAim,
    RootAim,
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
        (Kind::ShootAim, SHOOT_AIM, 1.0, 1.0),
        (Kind::RootAim, ROOT_AIM, 1.1, 1.0),
    ] {
        commands.spawn((
            Marker { kind, mesh: meshes.reserve_handle(), made: None },
            MeshMaterial3d(materials.add(GlowMaterial { shared: shared.0.clone(), colour: colour.extend(strength), outline: Vec4::X * outline })),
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
            let aimed = |bit: u32| (plant.aim & bit != 0).then_some(());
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
                Kind::ShootAim => {
                    aimed(1)?;
                    let top = foot + Vec3::Y * plant.height;
                    let to = vec3(plant.shoot_aim_x, plant.shoot_aim_y, plant.shoot_aim_z);
                    Some([top.x, top.y, top.z, to.x, to.y, to.z, focus.distance.round(), 0.0])
                }
                Kind::RootAim => {
                    aimed(2)?;
                    let to = vec3(plant.root_aim_x, plant.root_aim_y, plant.root_aim_z);
                    // Targets in the ground can only be seen when it is open.
                    if !view.underground { return None }
                    Some([foot.x, foot.y, foot.z, to.x, to.y, to.z, focus.distance.round(), 0.0])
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
            Kind::ShootAim | Kind::RootAim => {
                trail(vec3(plan[0], plan[1], plan[2]), vec3(plan[3], plan[4], plan[5]), (focus.distance * 0.0045).clamp(0.004, 0.10))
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
fn trail(from: Vec3, to: Vec3, size: f32) -> Surface {
    let mut out = Surface::default();
    let long = from.distance(to);
    let count = ((long / (size * 9.0)) as usize).clamp(3, 40);
    for k in 1..count {
        let t = k as f32 / count as f32;
        bead(&mut out, from.lerp(to, t), Vec3::Y, Vec2::splat(size * (0.5 + 0.4 * t)), 6, Vec3::splat(0.35 + 0.45 * t), [0.0; 2]);
    }
    bead(&mut out, to, Vec3::Y, Vec2::splat(size * 3.4), 16, Vec3::ONE, [0.0; 2]);
    bead(&mut out, to, Vec3::Y, Vec2::splat(size * 1.5), 12, Vec3::ONE, [0.0; 2]);
    out
}
