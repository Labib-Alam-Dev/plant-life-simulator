//! Menus, controls, information panels and sound.

mod actions;
mod canvas;
mod facts;
mod feed;
mod finish;
mod ground;
mod growth;
mod guide;
mod inspect;
mod link;
mod menu;
mod pages;
mod pick;
mod play;
mod settings;
mod shape;
mod sound;
mod style;
mod words;

use bevy::prelude::*;

pub use actions::Action;
pub use pages::Page;
pub use style::BOLD;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<facts::Facts>()
            .init_resource::<facts::Story>()
            .add_plugins((
                settings::SettingsPlugin,
                style::StylePlugin,
                actions::ActionsPlugin,
                pages::PagesPlugin,
                menu::MenuPlugin,
                play::PlayPlugin,
                growth::GrowthPlugin,
                ground::GroundPlugin,
                inspect::InspectPlugin,
                pick::PickPlugin,
                guide::GuidePlugin,
                feed::FeedPlugin,
                finish::FinishPlugin,
                sound::SoundPlugin,
            ))
            .add_systems(Update, (facts::gather.after(actions::Acting), growth::show_offers).chain())
            .add_systems(PostUpdate, ensure_camera.before(bevy::ui::UiSystems::Prepare));
    }
}

/// Draws the interface while the scene has no camera, such as in the menu.
#[derive(Component)]
struct SpareCamera;

fn ensure_camera(cameras: Query<&Camera, Without<SpareCamera>>, spare: Query<Entity, With<SpareCamera>>, mut commands: Commands) {
    let needed = !cameras.iter().any(|camera| camera.is_active);
    match (needed, spare.single()) {
        (true, Err(_)) => { commands.spawn((SpareCamera, Camera2d)); }
        (false, Ok(spare)) => commands.entity(spare).despawn(),
        _ => {}
    }
}
