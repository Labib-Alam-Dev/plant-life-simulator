//! The dome of sky around the camera. `shaders/sky.wesl` paints it.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::ambience::SharedBuffer;
use crate::material::SkyMaterial;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |
            shared: Res<SharedBuffer>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<SkyMaterial>>, mut commands: Commands,
        | {
            commands.spawn((
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(4).expect("4 is a valid level"))),
                MeshMaterial3d(materials.add(SkyMaterial { shared: shared.0.clone() })),
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
            ));
        });
    }
}
