//! Choices that last between games: the volume, and whether the guide was seen.

use std::path::PathBuf;

use bevy::prelude::*;

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Settings {
    /// 0 to 1.
    pub volume: f32,
    pub muted: bool,
    pub guide_seen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 0.7, muted: false, guide_seen: false }
    }
}

fn path() -> PathBuf {
    session::save_path().with_file_name("settings.txt")
}

impl Settings {
    /// Anything missing or unreadable keeps its default.
    fn read(text: &str) -> Self {
        let mut found = Self::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match name {
                "volume" => if let Ok(v) = value.parse::<f32>() && v.is_finite() { found.volume = v.clamp(0.0, 1.0) },
                "muted" => found.muted = value == "true",
                "guide_seen" => found.guide_seen = value == "true",
                _ => {}
            }
        }
        found
    }

    fn write(&self) -> String {
        format!("volume={}\nmuted={}\nguide_seen={}\n", self.volume, self.muted, self.guide_seen)
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let saved = std::fs::read_to_string(path()).map(|t| Settings::read(&t)).unwrap_or_default();
        app.insert_resource(saved).add_systems(Update, store);
    }
}

/// Saves a second after the last change, because a slider changes many times.
fn store(settings: Res<Settings>, time: Res<Time<Real>>, mut wait: Local<Option<f32>>) {
    if settings.is_changed() && !settings.is_added() { *wait = Some(1.0) }
    let Some(left) = wait.as_mut() else { return };
    *left -= time.delta_secs();
    if *left > 0.0 { return }
    *wait = None;
    let path = path();
    let folder = path.parent().map(std::fs::create_dir_all);
    if folder.is_some_and(|made| made.is_err()) || std::fs::write(&path, settings.write()).is_err() {
        warn!("couldn't save settings to {}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip_and_nonsense() {
        let set = Settings { volume: 0.25, muted: true, guide_seen: true };
        assert_eq!(Settings::read(&set.write()), set);
        assert_eq!(Settings::read("volume=NaN\nhello\nmuted="), Settings::default());
    }
}
