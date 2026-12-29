//! The materials behind every surface. Their shaders are in `shaders/`.

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Buffer, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::{ShaderRef, load_shader_library};

use crate::ambience::SharedBuffer;
use crate::paint::{self, OAK, PINE};

pub type PlantMaterial = ExtendedMaterial<StandardMaterial, Plantlike>;
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, Ground>;

const PLANT: &str = "embedded://scene/shaders/plant.wesl";
const GROUND: &str = "embedded://scene/shaders/ground.wesl";
const SOIL: &str = "embedded://scene/shaders/soil.wesl";
const SKY: &str = "embedded://scene/shaders/sky.wesl";
const GLOW: &str = "embedded://scene/shaders/glow.wesl";
const XRAY: &str = "embedded://scene/shaders/xray.wesl";
const RAIN: &str = "embedded://scene/shaders/rain.wesl";

/// Sways in the wind and is lit softly from the sky.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Plantlike {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
    #[texture(101)]
    #[sampler(102)]
    pub detail: Handle<Image>,
    /// How deep the bark is, 1 for leaves, 1 for undergrowth, and how much of its own light it gives off.
    /// Leaves that turn in autumn have 2 (oak) or 3 (birch) as their second, and 4 more on scenery.
    /// For roots the third is minus the least radius they are drawn with, as a share of their distance.
    #[uniform(103)]
    pub traits: Vec4,
}

impl MaterialExtension for Plantlike {
    fn vertex_shader() -> ShaderRef { PLANT.into() }
    fn prepass_vertex_shader() -> ShaderRef { PLANT.into() }
    fn fragment_shader() -> ShaderRef { PLANT.into() }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Ground {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
    #[texture(101, dimension = "2d_array")]
    pub colours: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub details: Handle<Image>,
}

impl MaterialExtension for Ground {
    fn fragment_shader() -> ShaderRef { GROUND.into() }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SoilMaterial {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    pub grid: Handle<Image>,
    #[texture(103, sample_type = "float", filterable = false)]
    pub columns: Handle<Image>,
    #[texture(104)]
    pub habitats: Handle<Image>,
    #[texture(105, dimension = "2d_array")]
    #[sampler(106)]
    pub colours: Handle<Image>,
    /// Size of the grid in metres, and which overlay to show.
    #[uniform(107)]
    pub extent: Vec4,
    /// Shares of clay, gravel and open water at each point.
    #[texture(108, dimension = "3d")]
    pub lumps: Handle<Image>,
    /// The patch being pointed at: its middle and half its width.
    #[uniform(109)]
    pub shown: Vec4,
    /// Half the height of that patch.
    #[uniform(110)]
    pub shown_tall: Vec4,
    /// For the layers in front, which let the ones behind them show.
    pub see_through: bool,
}

impl Material for SoilMaterial {
    fn fragment_shader() -> ShaderRef { SOIL.into() }
    fn alpha_mode(&self) -> AlphaMode { if self.see_through { AlphaMode::Blend } else { AlphaMode::Opaque } }
    /// Drawn before everything else that is see-through, so that markers and X-rays lie on top.
    fn depth_bias(&self) -> f32 { -10_000.0 }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SkyMaterial {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef { SKY.into() }
    fn fragment_shader() -> ShaderRef { SKY.into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }

    fn specialize(
        _: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The camera is inside the dome.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct GlowMaterial {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
    #[uniform(101)]
    pub colour: Vec4,
    /// 1 to light the outline of a solid shape, 0 to use the mesh's own fading. The second is 2 for what shows through soil,
    /// and 1 where the mesh's second coordinate says so.
    #[uniform(102)]
    pub outline: Vec4,
}

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef { GLOW.into() }
    fn fragment_shader() -> ShaderRef { GLOW.into() }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Add }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }

    fn specialize(
        _: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Roots seen through the soil.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct XrayMaterial {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
    /// The colour, and how strong it is.
    #[uniform(101)]
    pub colour: Vec4,
    /// The least radius they are drawn with, as a share of their distance, 1 to flash, and 1 to show on both sides of the cut.
    #[uniform(102)]
    pub traits: Vec4,
}

impl Material for XrayMaterial {
    fn vertex_shader() -> ShaderRef { XRAY.into() }
    fn fragment_shader() -> ShaderRef { XRAY.into() }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Add }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct RainMaterial {
    #[storage(100, read_only, buffer)]
    pub shared: Buffer,
}

impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef { RAIN.into() }
    fn fragment_shader() -> ShaderRef { RAIN.into() }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Blend }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }

    fn specialize(
        _: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Every plant material, made once at startup.
#[derive(Resource)]
pub struct Palette {
    /// One for each species.
    pub bark: Vec<Handle<PlantMaterial>>,
    pub leaves: Vec<Handle<PlantMaterial>>,
    /// The same for trees that are only scenery, which shed their leaves in the shader.
    pub scenery: Vec<Handle<PlantMaterial>>,
    pub deadwood: Handle<PlantMaterial>,
    pub roots: Handle<PlantMaterial>,
    /// Roots of the player's plant.
    pub own_roots: Handle<PlantMaterial>,
    /// The player's own hidden roots, everyone else's, and those of plants on ground that was dug away.
    pub own_xray: Handle<XrayMaterial>,
    pub xray: Handle<XrayMaterial>,
    pub dug_xray: Handle<XrayMaterial>,
    pub cover: Handle<PlantMaterial>,
    pub ground: Handle<GroundMaterial>,
    pub ground_colours: Handle<Image>,
}

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "shaders/ambience.wesl");
        load_shader_library!(app, "shaders/plant.wesl");
        load_shader_library!(app, "shaders/ground.wesl");
        load_shader_library!(app, "shaders/soil.wesl");
        load_shader_library!(app, "shaders/sky.wesl");
        load_shader_library!(app, "shaders/glow.wesl");
        load_shader_library!(app, "shaders/xray.wesl");
        load_shader_library!(app, "shaders/rain.wesl");
        app.add_plugins((
            MaterialPlugin::<PlantMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
            MaterialPlugin::<SoilMaterial>::default(),
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<GlowMaterial>::default(),
            MaterialPlugin::<XrayMaterial>::default(),
            MaterialPlugin::<RainMaterial>::default(),
        ))
        .add_systems(PreStartup, make_palette.after(crate::ambience::make_buffer));
    }
}

fn make_palette(
    shared: Res<SharedBuffer>,
    mut images: ResMut<Assets<Image>>,
    mut plants: ResMut<Assets<PlantMaterial>>,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    mut xrays: ResMut<Assets<XrayMaterial>>,
    mut commands: Commands,
) {
    let pictures = paint::paint();
    let shared = shared.0.clone();
    let mut wood = |colour: Option<Handle<Image>>, tint: Color, detail: Handle<Image>, traits: Vec4| {
        plants.add(PlantMaterial {
            base: StandardMaterial {
                base_color: tint,
                base_color_texture: colour,
                perceptual_roughness: 0.9,
                reflectance: 0.25,
                ..default()
            },
            extension: Plantlike { shared: shared.clone(), detail, traits },
        })
    };
    let mut bark = Vec::new();
    let mut skins = Vec::new();
    for relief in pictures.bark {
        let (colour, detail) = (images.add(relief.colour), images.add(relief.detail));
        bark.push(wood(Some(colour.clone()), Color::WHITE, detail.clone(), vec4(1.0, 0.0, 0.0, 0.0)));
        skins.push((colour, detail));
    }
    let (oak, pine) = (skins[OAK].clone(), skins[PINE].clone());
    let deadwood = wood(Some(oak.0.clone()), Color::linear_rgb(1.35, 1.35, 1.35), oak.1, vec4(1.3, 0.0, 0.0, 0.0));
    let roots = wood(Some(pine.0.clone()), Color::linear_rgb(0.95, 0.90, 0.82), pine.1.clone(), vec4(0.6, 0.0, -0.0006, 0.05));
    // Paler, as young roots are, so that they stand out without an unnatural colour.
    let own_roots = wood(Some(pine.0), Color::linear_rgb(1.75, 1.45, 1.0), pine.1, vec4(0.6, 0.0, -0.0019, 0.30));

    let leafy = |sheet: Handle<Image>, transmission: f32, traits: Vec4| PlantMaterial {
        base: StandardMaterial {
            base_color_texture: Some(sheet.clone()),
            alpha_mode: AlphaMode::AlphaToCoverage,
            cull_mode: None,
            double_sided: true,
            perceptual_roughness: 0.62,
            reflectance: 0.28,
            diffuse_transmission: transmission,
            ..default()
        },
        extension: Plantlike { shared: shared.clone(), detail: sheet, traits },
    };
    let (leaves, scenery) = pictures.leaves.into_iter().enumerate().map(|(species, sheet)| {
        // Needles let less light through than broad leaves.
        let (sheet, transmission) = (images.add(sheet), if species == PINE { 0.14 } else { 0.34 });
        let turns = if species == PINE { 1.0 } else if species == OAK { 2.0 } else { 3.0 };
        let mut make = |turns| plants.add(leafy(sheet.clone(), transmission, vec4(0.0, turns, 0.0, 0.0)));
        (make(turns), if species == PINE { make(1.0) } else { make(turns + 4.0) })
    }).unzip();
    let cover = plants.add(leafy(images.add(pictures.cover), 0.35, vec4(0.0, 1.0, 1.0, 0.0)));

    let ground_colours = images.add(pictures.ground.colour);
    let ground = grounds.add(GroundMaterial {
        base: StandardMaterial::default(),
        extension: Ground {
            shared: shared.clone(),
            colours: ground_colours.clone(),
            details: images.add(pictures.ground.detail),
        },
    });
    let mut xray = |colour: Vec4, traits: Vec4| xrays.add(XrayMaterial { shared: shared.clone(), colour, traits });
    let own_xray = xray(vec4(0.45, 1.0, 1.0, 0.9), vec4(0.0019, 0.0, 0.0, 0.0));
    let rival = vec4(1.0, 0.30, 0.42, 0.75);
    let (xray, dug_xray) = (xray(rival, vec4(0.0013, 1.0, 0.0, 0.0)), xray(rival, vec4(0.0013, 1.0, 1.0, 0.0)));
    commands.insert_resource(Palette { bark, leaves, scenery, deadwood, roots, own_roots, own_xray, xray, dug_xray, cover, ground, ground_colours });
}
