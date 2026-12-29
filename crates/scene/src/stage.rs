//! What is on show: the game's world, or a small scene behind the menu.

use std::sync::Arc;

use bevy::prelude::*;
use session::Game;
use world::{Env, NONE, Plant, Size, World as Sim, stage};

use crate::land::Land;

/// The parts of the shown world that most systems need. Plants and soil are read from `Game`.
#[derive(Resource)]
pub struct Stage {
    pub env: Env,
    pub land: Arc<Land>,
    /// Goes up with every tick.
    pub revision: u64,
    /// Goes up whenever a different world comes on show.
    pub land_id: u32,
    /// Where the player's plant stands and how tall it is.
    pub player_at: Option<(Vec3, f32)>,
    /// True behind the menu, where there is no game.
    pub menu: bool,
    fresh: bool,
}

impl FromWorld for Stage {
    fn from_world(_: &mut World) -> Self {
        Self::menu(0)
    }
}

impl Stage {
    /// Low sun over a small clearing, in early summer.
    fn menu(land_id: u32) -> Self {
        let sim = Sim::new(4, Size::SMALL);
        let mut env = sim.env;
        let sun = vec3(0.78, 0.17, 0.42).normalize();
        (env.sun_x, env.sun_y, env.sun_z) = (sun.x, sun.y, sun.z);
        (env.wind_x, env.wind_z, env.wind) = (0.8, 0.6, 4.0);
        (env.season, env.dormant, env.temperature, env.cloud) = (0.9, 0.0, 16.0, 0.15);
        (env.rain, env.snow, env.fog, env.thunder, env.hail) = (0.0, 0.0, 0.0, 0.0, 0.0);
        Self { env, land: Arc::new(Land::new(&sim)), revision: 0, land_id, player_at: None, menu: true, fresh: true }
    }
}

/// True in the frame that a different world comes on show.
pub fn land_changed(stage: Res<Stage>) -> bool {
    stage.fresh
}

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stage>().add_systems(Update, follow_game.in_set(crate::Draw::Stage));
    }
}

/// The player's plant, if there is one in the ground.
pub fn player(sim: &Sim) -> Option<&Plant> {
    if sim.env.player == NONE { return None }
    sim.player().filter(|p| p.stage != stage::EMPTY)
}

fn follow_game(game: Option<Res<Game>>, mut stage: ResMut<Stage>, mut started: Local<bool>) {
    if !*started {
        // The menu's land has yet to be laid in the first frame.
        *started = true;
        if game.is_none() { return }
    }
    stage.fresh = false;
    match game {
        Some(game) => {
            if stage.menu || game.is_added() {
                stage.land = Arc::new(Land::new(&game.world));
                stage.land_id += 1;
                stage.menu = false;
                stage.fresh = true;
            }
            stage.env = game.world.env;
            stage.revision = game.revision;
            stage.player_at = player(&game.world).map(|p| (vec3(p.x, p.y, p.z), p.height));
        }
        None if !stage.menu => *stage = Stage::menu(stage.land_id + 1),
        None => {}
    }
}
