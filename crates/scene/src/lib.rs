//! Draws the world in 3D. It only reads the game: the simulation is in `world`, and the controls are in `hud`.

// Bevy hands systems what they need as arguments, so they have many, with long types.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod ambience;
mod backdrop;
mod boulders;
mod camera;
mod cover;
mod drift;
mod forest;
mod land;
mod marker;
mod material;
mod paint;
mod pick;
mod sky;
mod stage;
mod texture;
mod tree;
mod under;

use bevy::prelude::*;

pub use camera::{CameraFocus, FARTHEST, NEAREST, PointerOnPanel, SceneCamera};
pub use cover::Cover;
pub use forest::Forest;
pub use pick::{PickFilter, grid_cell, ground_point, nearest_cell, nearest_joint, nearest_node};
pub use under::Cut;

/// The order of drawing work within a frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Draw {
    /// Finds out which world is on show.
    Stage,
    Camera,
    World,
    /// Runs last, once everything has moved.
    Light,
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, (Draw::Stage, Draw::Camera, Draw::World).chain())
            .insert_resource(ClearColor(Color::BLACK))
            .init_resource::<GlobalAmbientLight>()
            .add_plugins((
                material::SurfacePlugin,
                ambience::AmbiencePlugin,
                stage::StagePlugin,
                sky::SkyPlugin,
                camera::CameraPlugin,
                land::LandPlugin,
                backdrop::BackdropPlugin,
                forest::ForestPlugin,
                cover::CoverPlugin,
                under::UnderPlugin,
                boulders::BouldersPlugin,
                marker::MarkerPlugin,
                drift::DriftPlugin,
            ));
    }
}
