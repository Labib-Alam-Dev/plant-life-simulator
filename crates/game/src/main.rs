#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "Plant Life Simulator".into(), ..default() }),
            ..default()
        }))
        .add_plugins((session::SessionPlugin, scene::ScenePlugin, hud::HudPlugin))
        .run();
}
