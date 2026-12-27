#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bevy::prelude::*;

/// A windowed program has no console, so a crash leaves its reason in a file beside the save.
fn keep_crash_reports() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |crash| {
        let path = session::save_path().with_file_name("crash.txt");
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(path, crash.to_string());
        usual(crash);
    }));
}

fn main() {
    keep_crash_reports();
    if let Err(reason) = world::check_simulation() { panic!("{reason}") }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "Plant Life Simulator".into(), ..default() }),
            ..default()
        }))
        .add_plugins((session::SessionPlugin, scene::ScenePlugin, hud::HudPlugin))
        .run();
}
