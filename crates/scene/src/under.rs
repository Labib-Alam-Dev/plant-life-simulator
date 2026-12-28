//! The underground view: cuts the soil open behind the roots being looked at and shows what is in it.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use session::{Game, Overlay, View};
use world::{NONE, World as Sim, soil};

use crate::ambience::SharedBuffer;
use crate::backdrop::Backdrop;
use crate::camera::CameraFocus;
use crate::land::Land;
use crate::material::{Palette, SoilMaterial};
use crate::stage::{Stage, land_changed};

/// Layers of the soil grid copied each frame, so that refreshing it never causes a hitch.
const SLICES: usize = 8;

/// The vertical plane where the soil is cut. Everything on the camera's side of it is dug away.
#[derive(Resource, Default)]
pub struct Cut {
    pub open: bool,
    /// Towards the camera, along the ground.
    normal: Vec2,
    /// Distance of the plane from the origin along `normal`.
    offset: f32,
    /// How far behind the focus it is.
    behind: f32,
}

impl Cut {
    pub fn plane(&self) -> Vec4 {
        vec4(self.normal.x, self.normal.y, self.offset, if self.open { 1.0 } else { 0.0 })
    }

    pub fn dug(&self, x: f32, z: f32) -> bool {
        self.open && vec2(x, z).dot(self.normal) > self.offset
    }
}

#[derive(Resource)]
struct Wall {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<SoilMaterial>,
    grid: Handle<Image>,
    laid: Vec4,
}

pub struct UnderPlugin;

impl Plugin for UnderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cut>()
            .add_systems(Update, (build_wall.run_if(land_changed), aim_cut, refresh_grid, hide_backdrop).chain().in_set(crate::Draw::World));
    }
}

/// Makes the wall and its pictures of the soil for a new world.
fn build_wall(
    stage: Res<Stage>,
    game: Option<Res<Game>>,
    shared: Res<SharedBuffer>,
    palette: Res<Palette>,
    old: Option<Res<Wall>>,
    meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SoilMaterial>>,
    mut commands: Commands,
) {
    if let Some(old) = old {
        commands.entity(old.entity).despawn();
        commands.remove_resource::<Wall>();
    }
    let Some(game) = game else { return };
    let land = &stage.land;
    let flat = Extent3d { width: land.nx as u32, height: land.nz as u32, depth_or_array_layers: 1 };
    let columns = (0..land.nx * land.nz).flat_map(|i| [land.height[i], land.table[i], land.rock[i], 0.0]).flat_map(f32::to_le_bytes).collect();
    let habitats = land.habitat.iter().flat_map(|h| [h.x, h.y, h.z, 1.0].map(|v| (v * 255.0) as u8)).collect();
    let clamp = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    let mut habitats = Image::new(flat, TextureDimension::D2, habitats, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    habitats.sampler = clamp;
    let mut data = vec![0; land.nx * land.nz * game.world.env.ny as usize * 4];
    for z in 0..land.nz { copy_slice(&game.world, z, &mut data) }
    let grid = images.add(grid_image(&game.world, data));
    let material = materials.add(SoilMaterial {
        shared: shared.0.clone(),
        grid: grid.clone(),
        columns: images.add(Image::new(flat, TextureDimension::D2, columns, TextureFormat::Rgba32Float, RenderAssetUsages::RENDER_WORLD)),
        habitats: images.add(habitats),
        colours: palette.ground_colours.clone(),
        lumps: images.add(lumps_image(&game.world)),
        shown: Vec4::ZERO,
        shown_tall: Vec4::ZERO,
        extent: vec4(land.wide, game.world.env.ny as f32 * land.cell, land.long, 0.0),
    });
    let mesh = meshes.reserve_handle();
    let entity = commands.spawn((MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver)).id();
    commands.insert_resource(Wall { entity, mesh, material, grid, laid: Vec4::ZERO });
}

/// Turns the cut to face the camera, far enough back that the roots of the player's plant and of the inspected one
/// stand clear in front of it.
fn aim_cut(
    stage: Res<Stage>,
    view: Res<View>,
    game: Option<Res<Game>>,
    focus: Res<CameraFocus>,
    time: Res<Time>,
    mut cut: ResMut<Cut>,
    wall: Option<ResMut<Wall>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let (Some(game), Some(mut wall)) = (game, wall) else {
        cut.open = false;
        return;
    };
    let was_open = cut.open;
    cut.open = view.underground;
    if cut.open != was_open {
        commands.entity(wall.entity).insert(if cut.open { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !cut.open { return }

    let normal = (-focus.forward().xz()).normalize_or(Vec2::Y);
    let at = focus.focus.xz();
    let mut behind: f32 = 0.35;
    for id in [Some(game.world.env.player), view.inspected].into_iter().flatten().filter(|&id| id != NONE) {
        let Some(plant) = game.world.plants.get(id as usize) else { continue };
        let foot = vec2(plant.x, plant.z);
        if foot.distance(at) < 16.0 { behind = behind.max((at - foot).dot(normal) + plant.root_spread * 0.95 + 0.25) }
    }
    // The wall must not hide points that can be chosen.
    if let Some(aim) = &view.aim {
        for (cell, _) in &aim.points {
            let [x, _, z] = game.world.middle(*cell);
            behind = behind.max((at - vec2(x, z)).dot(normal) + 0.4);
        }
    }
    let behind = behind.min(12.0);
    cut.behind = if was_open { cut.behind + (behind - cut.behind) * (1.0 - (-time.delta_secs() * 5.0).exp()) } else { behind };
    cut.normal = normal;
    cut.offset = at.dot(normal) - cut.behind;
    let plane = cut.plane();
    if plane.distance_squared(wall.laid) > 1e-7 {
        wall.laid = plane;
        meshes.insert(wall.mesh.id(), wall_mesh(&stage.land, &cut, at)).expect("the handle was reserved for this mesh");
        commands.entity(wall.entity).insert(Mesh3d(wall.mesh.clone()));
    }
}

/// A strip from the ground down to the bottom of the world, finest near the focus.
fn wall_mesh(land: &Land, cut: &Cut, focus: Vec2) -> Mesh {
    let along = vec2(cut.normal.y, -cut.normal.x);
    let home = cut.normal * cut.offset + along * focus.dot(along);
    let mut spots = vec![0.0];
    let (mut at, mut step) = (0.0, 0.25);
    while at < 220.0 {
        at += step;
        if at > 24.0 { step *= 1.12 }
        spots.extend([at, -at]);
    }
    spots.sort_by(f32::total_cmp);
    let (mut places, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, &s) in spots.iter().enumerate() {
        let p = home + along * s;
        let top = land.ground(p.x, p.y) + 0.005;
        for (y, depth) in [(top, 0.0), (0.0, top)] {
            places.push([p.x, y, p.y]);
            normals.push([cut.normal.x, 0.0, cut.normal.y]);
            uvs.push([p.dot(along), depth]);
        }
        if i > 0 {
            let k = i as u32 * 2;
            indices.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Copies one slice of the soil grid into a picture: water, nitrogen, phosphorus and potassium, each squeezed into 0 to 1.
fn copy_slice(sim: &Sim, z: usize, data: &mut [u8]) {
    let (nx, ny, nz) = (sim.env.nx as usize, sim.env.ny as usize, sim.env.nz as usize);
    for x in 0..nx {
        let mut colour = [0; 4];
        // Up from the bottom, so that air just above the ground repeats the topsoil instead of fading to nothing.
        for y in 0..ny {
            let i = x + nx * (z + nz * y);
            if sim.kind[i] != soil::AIR {
                let squeeze = |v: f32| 1.0 - (-v * 1.1).exp();
                colour = [sim.water[i], squeeze(sim.nitrogen[i]), squeeze(sim.phosphorus[i]), squeeze(sim.potassium[i])].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            }
            let to = (x + nx * (y + ny * z)) * 4;
            data[to..to + 4].copy_from_slice(&colour);
        }
    }
}

fn grid_image(sim: &Sim, data: Vec<u8>) -> Image {
    let size = Extent3d { width: sim.env.nx, height: sim.env.ny, depth_or_array_layers: sim.env.nz };
    let mut image = Image::new(size, TextureDimension::D3, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}

/// The materials that lie in lenses, as shares of clay, gravel and open water. They never change.
fn lumps_image(sim: &Sim) -> Image {
    let (nx, ny, nz) = (sim.env.nx as usize, sim.env.ny as usize, sim.env.nz as usize);
    let mut data = vec![0; nx * ny * nz * 4];
    for (i, kind) in sim.kind.iter().enumerate() {
        let (x, z, y) = (i % nx, i / nx % nz, i / nx / nz);
        let to = (x + nx * (y + ny * z)) * 4;
        match *kind {
            soil::CLAY => data[to] = 255,
            soil::GRAVEL => data[to + 1] = 255,
            soil::WATER => data[to + 2] = 255,
            _ => {}
        }
    }
    grid_image(sim, data)
}

/// How the shaders know an overlay.
fn overlay_number(overlay: Overlay) -> f32 {
    match overlay {
        Overlay::Soil => 0.0,
        Overlay::Water => 1.0,
        Overlay::Nitrogen => 2.0,
        Overlay::Phosphorus => 3.0,
        Overlay::Potassium => 4.0,
    }
}

/// Keeps the soil picture up to date while it can be seen, a few slices a frame.
fn refresh_grid(
    game: Option<Res<Game>>,
    view: Res<View>,
    wall: Option<Res<Wall>>,
    mut progress: Local<(Vec<u8>, usize, u64)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SoilMaterial>>,
) {
    let (Some(game), Some(wall)) = (game, wall) else { return };
    if !view.underground { return }
    let overlay = overlay_number(view.overlay);
    let patch = view.pointed.and_then(|cell| (game.world.patch[cell] as usize).checked_sub(1)).map(|i| game.world.patches[i]);
    let shown = patch.map_or(Vec4::ZERO, |p| vec4(p.x, p.y, p.z, p.wide));
    if materials.get(&wall.material).is_some_and(|m| m.extent.w != overlay || m.shown != shown)
        && let Some(mut material) = materials.get_mut(&wall.material) {
        material.extent.w = overlay;
        material.shown = shown;
        material.shown_tall = Vec4::splat(patch.map_or(0.0, |p| p.tall));
    }

    let sim = &game.world;
    let (data, next, shown) = &mut *progress;
    let size = sim.kind.len() * 4;
    if data.len() != size { (*data, *next) = (vec![0; size], 0) }
    if *next == 0 && *shown == game.revision { return }
    let nz = sim.env.nz as usize;
    for z in *next..(*next + SLICES).min(nz) { copy_slice(sim, z, data) }
    *next += SLICES;
    if *next >= nz {
        *next = 0;
        *shown = game.revision;
        images.insert(wall.grid.id(), grid_image(sim, data.clone())).expect("the picture exists as long as the wall");
        // Materials hold on to the old picture until they change themselves.
        if let Some(mut material) = materials.get_mut(&wall.material) { material.extent.w = overlay }
    }
}

/// Distant trees on the camera's side of the cut would float in the air.
fn hide_backdrop(cut: Res<Cut>, mut trees: Query<(&Transform, &mut Visibility), With<Backdrop>>) {
    for (place, mut shown) in &mut trees {
        let hide = cut.dug(place.translation.x, place.translation.z);
        shown.set_if_neq(if hide { Visibility::Hidden } else { Visibility::Inherited });
    }
}
