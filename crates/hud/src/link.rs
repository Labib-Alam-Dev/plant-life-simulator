//! Everything the interface needs from the 3D scene.

use bevy::prelude::*;
use session::{Game, Overlay};

pub use scene::{CameraFocus, Cut, PointerOnPanel, SceneCamera, grid_cell};
use scene::{PickFilter, nearest_joint, nearest_node};

/// The piece under a ray that the player most likely means. Their own plant wins over what stands around it.
pub fn piece_at(game: &Game, ray: Ray3d, underground: bool) -> Option<usize> {
    let find = |plant, roots| nearest_node(game, ray, PickFilter { plant, roots });
    let mine = Some(game.world.env.player);
    if let Some(joint) = nearest_joint(game, ray, underground) { return Some(joint) }
    if underground { find(mine, true).or_else(|| find(mine, false)).or_else(|| find(None, true)).or_else(|| find(None, false)) }
    else { find(mine, false).or_else(|| find(None, false)) }
}

/// Colours of the underground view from little to much, for the legend. They are the ones in `scene/src/shaders/soil.wesl`.
pub fn overlay_colors(overlay: Overlay) -> [Color; 4] {
    match overlay {
        Overlay::Soil | Overlay::Water => [[0.44, 0.25, 0.09], [0.42, 0.40, 0.24], [0.06, 0.34, 0.47], [0.015, 0.11, 0.46]],
        Overlay::Nitrogen => [[0.055, 0.045, 0.075], [0.06, 0.20, 0.17], [0.20, 0.47, 0.10], [0.88, 0.86, 0.20]],
        Overlay::Phosphorus => [[0.045, 0.040, 0.085], [0.24, 0.07, 0.30], [0.72, 0.17, 0.20], [1.0, 0.66, 0.22]],
        Overlay::Potassium => [[0.040, 0.040, 0.080], [0.10, 0.14, 0.42], [0.45, 0.20, 0.72], [1.0, 0.62, 0.95]],
    }.map(|[r, g, b]| Color::linear_rgb(r, g, b))
}

/// Colours of the materials and patches, for the legend. The scene draws the points of the grid in the same ones.
pub const SOIL_COLORS: [(&str, Color); 10] = [
    ("Loam", Color::linear_rgb(0.185, 0.110, 0.055)),
    ("Sand", Color::linear_rgb(0.55, 0.43, 0.27)),
    ("Peat", Color::linear_rgb(0.05, 0.03, 0.016)),
    ("Clay", Color::linear_rgb(0.58, 0.24, 0.12)),
    ("Gravel", Color::linear_rgb(0.45, 0.44, 0.41)),
    ("Rock", Color::linear_rgb(0.20, 0.20, 0.22)),
    ("Spring", Color::linear_rgb(0.05, 0.36, 0.85)),
    ("Nitrogen", Color::linear_rgb(0.45, 0.85, 0.16)),
    ("Phosphorus", Color::linear_rgb(1.0, 0.36, 0.07)),
    ("Potassium", Color::linear_rgb(0.72, 0.16, 0.80)),
];
