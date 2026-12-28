//! Keeps a mesh for every plant, rebuilt on other threads as it grows, a few at a time and the most needed first.

use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use session::{Clock, Game, View};
use world::{NONE, Node, Plant, cause, part, stage};

use crate::camera::SceneCamera;
use crate::material::{Palette, PlantMaterial, XrayMaterial};
use crate::stage::Stage;
use crate::tree::{Shape, Surface, bead, scaly_bead};
use crate::under::Cut;

/// Seconds between rounds of handing out work.
const ROUND: f32 = 0.08;
const JOBS: usize = 14;
/// Finished meshes sent to the graphics card in one frame.
const UPLOADS: usize = 4;
/// Distance at which each coarser level of detail starts, in metres.
const LEVEL_FROM: [f32; 3] = [9.0, 24.0, 52.0];

struct Made {
    tops: Option<(Surface, Surface)>,
    roots: Option<Surface>,
    growing: bool,
}

/// What a mesh was built from, to tell when it is out of date.
#[derive(Clone, Copy, PartialEq)]
struct Print {
    stage: u32,
    pieces: u32,
    leaf: f32,
    wood: f32,
    level: usize,
}

#[derive(Default)]
struct Part {
    print: Option<Print>,
    /// When it was last built, in seconds.
    when: f32,
    /// World time it was built for, in ticks.
    tick: f32,
    triangles: usize,
}

struct Slot {
    born: u32,
    species: u32,
    stem: Entity,
    wood: (Entity, Handle<Mesh>),
    leaves: (Entity, Handle<Mesh>),
    roots: (Entity, Handle<Mesh>),
    /// The same roots again, seen through the soil.
    xray: Entity,
    tops: Part,
    below: Part,
    growing: bool,
    /// Which way it falls if the wind kills it.
    fall: Vec3,
    job: Option<(Task<Made>, Option<Print>, Option<Print>)>,
}

/// The drawn plants, by slot in the world.
#[derive(Resource, Default)]
pub struct Forest {
    slots: Vec<Option<Slot>>,
    since_round: f32,
}

impl Forest {
    /// True once every plant has been drawn at least once.
    pub fn is_ready(&self) -> bool {
        self.slots.iter().flatten().all(|s| s.tops.print.is_some() && s.job.is_none())
    }

    /// Triangles in all plant meshes: above and below ground.
    pub fn triangles(&self) -> (usize, usize) {
        self.slots.iter().flatten().fold((0, 0), |(a, b), s| (a + s.tops.triangles, b + s.below.triangles))
    }
}

pub struct ForestPlugin;

impl Plugin for ForestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Forest>()
            .add_systems(Update, (match_slots, collect, hand_out, pose).chain().in_set(crate::Draw::World));
    }
}

/// Spawns and removes entities so that there is one for each plant.
fn match_slots(
    game: Option<Res<Game>>,
    stage: Res<Stage>,
    palette: Res<Palette>,
    ambience: Res<crate::ambience::Ambience>,
    mut forest: ResMut<Forest>,
    meshes: ResMut<Assets<Mesh>>,
    mut land: Local<u32>,
    mut commands: Commands,
) {
    if *land != stage.land_id {
        *land = stage.land_id;
        for slot in forest.slots.drain(..).flatten() { slot.despawn(&mut commands) }
    }
    let Some(game) = game else { return };
    forest.slots.resize_with(game.world.plants.len(), || None);
    for (plant, slot) in game.world.plants.iter().zip(&mut forest.slots) {
        let gone = |s: &Slot| plant.stage == stage::EMPTY || s.born != plant.born || s.species != plant.species;
        if slot.as_ref().is_some_and(gone) {
            slot.take().expect("just checked").despawn(&mut commands);
        }
        if plant.stage == stage::EMPTY || slot.is_some() { continue }
        let species = plant.species as usize;
        let at = Transform::from_xyz(plant.x, plant.y, plant.z);
        let mut part = |material: &Handle<_>| {
            let mesh = meshes.reserve_handle();
            (commands.spawn((Transform::default(), Visibility::Hidden, MeshMaterial3d(material.clone()))).id(), mesh)
        };
        let (wood, leaves, roots) = (part(&palette.bark[species]), part(&palette.leaves[species]), part(&palette.roots));
        commands.entity(roots.0).insert(at);
        let xray = commands.spawn((at, Visibility::Hidden, MeshMaterial3d(palette.xray.clone()), NotShadowCaster, NotShadowReceiver)).id();
        let stem = commands.spawn((at, Visibility::Inherited)).add_children(&[wood.0, leaves.0]).id();
        *slot = Some(Slot {
            born: plant.born,
            species: plant.species,
            stem,
            wood,
            leaves,
            roots,
            xray,
            tops: Part::default(),
            below: Part::default(),
            growing: false,
            fall: ambience.wind().normalize_or(Vec3::X),
            job: None,
        });
    }
}

impl Slot {
    fn despawn(self, commands: &mut Commands) {
        commands.entity(self.stem).despawn();
        commands.entity(self.roots.0).despawn();
        commands.entity(self.xray).despawn();
    }
}

/// Puts finished meshes on show.
fn collect(mut forest: ResMut<Forest>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    let mut left = UPLOADS;
    for slot in forest.slots.iter_mut().flatten() {
        if left == 0 { break }
        let Some((task, tops, below)) = &mut slot.job else { continue };
        let Some(made) = check_ready(task) else { continue };
        let (tops, below) = (*tops, *below);
        slot.job = None;
        slot.growing = made.growing;
        left -= 1;
        let mut show = |(entity, handle): &(Entity, Handle<Mesh>), surface: Surface| {
            let triangles = surface.triangles();
            // An empty mesh can't be drawn, so its entity hides. It keeps its old mesh, because one that loses its mesh
            // is not drawn when it gets it back: a seed that opened would never show its leaves.
            if surface.is_empty() {
                commands.entity(*entity).insert(Visibility::Hidden);
            } else {
                meshes.insert(handle.id(), surface.mesh()).expect("the handle was reserved for this mesh");
                commands.entity(*entity).insert((Mesh3d(handle.clone()), Visibility::Inherited));
            }
            triangles
        };
        if let Some((wood, leaves)) = made.tops {
            slot.tops.triangles = show(&slot.wood, wood) + show(&slot.leaves, leaves);
            slot.tops.print = tops;
        }
        if let Some(roots) = made.roots {
            slot.below.triangles = show(&slot.roots, roots);
            if slot.below.triangles > 0 { commands.entity(slot.xray).insert(Mesh3d(slot.roots.1.clone())); }
            slot.below.print = below;
        }
    }
}

fn level_for(far: f32, old: Option<usize>) -> usize {
    let at = |slack: f32| LEVEL_FROM.iter().filter(|&&from| far > from * slack).count();
    // A little slack stops plants on the border from switching back and forth.
    match old {
        Some(old) if (at(1.12)..=at(0.90)).contains(&old) => old,
        _ => at(1.0),
    }
}

#[derive(SystemParam)]
struct Watching<'w, 's> {
    clock: Res<'w, Clock>,
    time: Res<'w, Time>,
    view: Res<'w, View>,
    camera: Single<'w, 's, &'static Transform, With<SceneCamera>>,
}

/// Starts work on the plants that need it most.
fn hand_out(game: Option<Res<Game>>, watching: Watching, mut forest: ResMut<Forest>, mut lists: Local<(Option<u64>, Vec<Vec<u32>>)>) {
    let Some(game) = game else {
        lists.0 = None;
        return;
    };
    forest.since_round += watching.time.delta_secs();
    if forest.since_round < ROUND { return }
    forest.since_round = 0.0;
    let busy = forest.slots.iter().flatten().filter(|s| s.job.is_some()).count();
    if busy >= JOBS { return }

    let now = watching.time.elapsed_secs();
    let eye = watching.camera.translation;
    let sim = &game.world;
    let tick = sim.env.tick as f32 + watching.clock.fraction;
    let mut wanted: Vec<(f32, usize, Option<Print>, Option<Print>)> = Vec::new();
    for (i, slot) in forest.slots.iter().enumerate() {
        let Some(slot) = slot else { continue };
        if slot.job.is_some() { continue }
        let plant = &sim.plants[i];
        let foot = vec3(plant.x, plant.y, plant.z);
        let far = (eye - foot - Vec3::Y * (plant.height * 0.5)).length() - plant.spread * 0.5;
        let mine = i as u32 == sim.env.player;
        let watched = mine || watching.view.inspected == Some(i as u32);
        // How long a change may wait: a blink for the player's plant, seconds for a distant tree.
        let patience = if watched { 0.10 } else { 0.7 + far.max(0.0) * 0.10 };
        let need = |part: &Part, pieces: u32, leaf: f32| {
            let print = Print { stage: plant.stage, pieces, leaf, wood: plant.wood, level: level_for(far, part.print.map(|p| p.level)) };
            let Some(old) = part.print else { return Some((1000.0 - far, print)) };
            let waited = (now - part.when) / patience;
            let changed = old != print || (slot.growing && tick != part.tick);
            let turned = old.level != print.level || old.stage != print.stage;
            ((changed && waited > 1.0) || turned).then_some((waited + if turned { 20.0 } else { 0.0 } - far * 0.05, print))
        };
        let tops = need(&slot.tops, plant.shoots, plant.leaf_area);
        let below = if watching.view.underground && (watched || far < 38.0) { need(&slot.below, plant.roots, 0.0) } else { None };
        let score = tops.map_or(f32::MIN, |t| t.0).max(below.map_or(f32::MIN, |b| b.0));
        if tops.is_some() || below.is_some() {
            wanted.push((score, i, tops.map(|t| t.1), below.map(|b| b.1)));
        }
    }
    if wanted.is_empty() { return }
    wanted.sort_by(|a, b| b.0.total_cmp(&a.0));

    let (revision, lists) = &mut *lists;
    if *revision != Some(game.revision) {
        *revision = Some(game.revision);
        lists.resize_with(sim.plants.len(), Vec::new);
        for list in lists.iter_mut() { list.clear() }
        for (i, n) in sim.live_nodes().iter().enumerate() {
            if n.kind != part::REMOVED && let Some(list) = lists.get_mut(n.plant as usize) { list.push(i as u32) }
        }
    }
    for (_, i, tops, below) in wanted.into_iter().take(JOBS - busy) {
        let shape = shape_of(sim.live_nodes(), &lists[i], &sim.plants[i], i, tick);
        let seed = sim.plants[i].stage == stage::SEED;
        let task = AsyncComputeTaskPool::get().spawn(async move {
            Made {
                growing: shape.is_growing(),
                tops: tops.map(|p| if seed { (Surface::default(), seed_mesh(&shape)) } else { (shape.wood(p.level), shape.leaves(p.level)) }),
                roots: below.map(|p| shape.roots(p.level)),
            }
        });
        let slot = forest.slots[i].as_mut().expect("only drawn plants are wanted");
        if tops.is_some() { (slot.tops.when, slot.tops.tick) = (now, tick) }
        if below.is_some() { (slot.below.when, slot.below.tick) = (now, tick) }
        slot.job = Some((task, tops, below));
    }
}

/// Copies one plant's pieces out of the world, so a thread can work on them while the world moves on.
fn shape_of(nodes: &[Node], list: &[u32], plant: &Plant, index: usize, now: f32) -> Shape {
    // Pieces and where they were, in order, so a parent's new place can be searched for.
    let (mut kept, mut from): (Vec<Node>, Vec<u32>) = (Vec::with_capacity(list.len()), Vec::with_capacity(list.len()));
    for &i in list {
        let mut node = nodes[i as usize];
        if node.parent != NONE {
            // What hung from a piece that broke off is falling, not floating.
            let Ok(parent) = from.binary_search(&node.parent) else { continue };
            node.parent = parent as u32;
        }
        kept.push(node);
        from.push(i);
    }
    Shape {
        species: plant.species as usize,
        nodes: kept,
        foot: vec3(plant.x, plant.y, plant.z),
        dead: plant.stage == stage::DEAD,
        vigour: plant.health.min(0.4 + plant.nitrogen_ok * 0.6),
        now,
        seed: plant.born.wrapping_mul(31).wrapping_add(index as u32),
    }
}

/// A seed lying on the ground: acorn, pine seed or birch seed.
fn seed_mesh(shape: &Shape) -> Surface {
    let mut out = Surface::default();
    let (size, colour) = [
        (vec2(0.011, 0.018), vec3(0.62, 0.40, 0.17)),
        (vec2(0.007, 0.012), vec3(0.42, 0.28, 0.16)),
        (vec2(0.006, 0.010), vec3(0.66, 0.50, 0.26)),
    ][shape.species];
    let axis = vec3(0.9, 0.25, 0.35).normalize();
    bead(&mut out, Vec3::Y * size.x * 0.8, axis, size, 12, colour, [0.0; 2]);
    if shape.species == 0 {
        scaly_bead(&mut out, Vec3::Y * size.x * 0.8 - axis * size.y * 0.55, axis, vec2(0.0135, 0.0095), 12, vec3(0.38, 0.31, 0.19), [0.0; 2]);
    }
    out
}

/// Leans falling trees, swaps materials and hides what the soil cut has opened up.
fn pose(
    game: Option<Res<Game>>,
    clock: Res<Clock>,
    view: Res<View>,
    cut: Res<Cut>,
    palette: Res<Palette>,
    forest: Res<Forest>,
    mut stems: Query<(&mut Transform, &mut Visibility), (With<Children>, Without<MeshMaterial3d<PlantMaterial>>)>,
    mut parts: Query<(&mut MeshMaterial3d<PlantMaterial>, &mut Visibility)>,
    mut xrays: Query<(&mut MeshMaterial3d<XrayMaterial>, &mut Visibility), (Without<MeshMaterial3d<PlantMaterial>>, Without<Children>)>,
) {
    let Some(game) = game else { return };
    let now = game.world.env.tick as f32 + clock.fraction;
    for (i, slot) in forest.slots.iter().enumerate() {
        let Some(slot) = slot else { continue };
        let plant = &game.world.plants[i];
        let mine = i as u32 == game.world.env.player;
        let inspected = view.inspected == Some(i as u32);
        // Trees standing on ground that was dug away would block the view, and their roots would hang in the air.
        let hidden = cut.open && !mine && !inspected && cut.dug(plant.x, plant.z);
        if let Ok((mut place, mut shown)) = stems.get_mut(slot.stem) {
            let turn = if plant.stage == stage::DEAD && plant.cause == cause::WIND {
                let t = ((now - plant.died as f32) / 3.0).clamp(0.0, 1.0);
                Quat::from_axis_angle(Vec3::Y.cross(slot.fall).normalize_or(Vec3::X), t * t * 1.42)
            } else {
                Quat::IDENTITY
            };
            if place.rotation != turn { place.rotation = turn }
            shown.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
        }
        let mut paint = |entity: Entity, material: &Handle<_>, show: Option<bool>| {
            let Ok((mut old, mut shown)) = parts.get_mut(entity) else { return };
            if old.0 != *material { old.0 = material.clone() }
            if let Some(show) = show { shown.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden }); }
        };
        let species = slot.species as usize;
        paint(slot.wood.0, if plant.stage == stage::DEAD { &palette.deadwood } else { &palette.bark[species] }, None);
        let roots = if mine { &palette.own_roots } else { &palette.roots };
        paint(slot.roots.0, roots, Some(view.underground && !hidden && slot.below.triangles > 0));
        if let Ok((mut old, mut shown)) = xrays.get_mut(slot.xray) {
            let look = if mine { &palette.own_xray } else if hidden { &palette.dug_xray } else { &palette.xray };
            if old.0 != *look { old.0 = look.clone() }
            let show = cut.open && slot.below.triangles > 0 && plant.is_alive() && (mine || cut.is_flashing());
            shown.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}
