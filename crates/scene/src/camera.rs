//! The camera that circles a point of interest, and the controls for it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use session::{Game, Screen, View};
use world::NONE;

use crate::stage::{Stage, land_changed};

/// Nearest and farthest the camera can be from what it looks at, in metres.
pub const NEAREST: f32 = 0.3;
pub const FARTHEST: f32 = 60.0;
/// How far up and down the camera sees, in radians.
const FIELD_OF_VIEW: f32 = 1.13;
/// Metres back for each metre of plant, to see all of it.
const FRAMING: f32 = 1.35;

/// Set by the interface: true while the mouse is over a panel, so that dragging and scrolling there don't move the
/// camera.
#[derive(Resource, Default)]
pub struct PointerOnPanel(pub bool);

/// What the camera looks at. Set the `to_` fields to fly somewhere; the others follow smoothly.
#[derive(Resource, Clone, Debug)]
pub struct CameraFocus {
    pub focus: Vec3,
    /// Radians around the vertical axis.
    pub yaw: f32,
    /// Radians above the horizon that the camera looks down from.
    pub pitch: f32,
    /// Metres from the camera to the focus.
    pub distance: f32,
    pub to_focus: Vec3,
    pub to_yaw: f32,
    pub to_pitch: f32,
    pub to_distance: f32,
    /// Foot of the plant that the underground view cuts through.
    pub core: Vec3,
}

impl Default for CameraFocus {
    fn default() -> Self {
        let (focus, yaw, pitch, distance) = (Vec3::ZERO, 0.6, 0.3, 6.0);
        Self { focus, yaw, pitch, distance, to_focus: focus, to_yaw: yaw, to_pitch: pitch, to_distance: distance, core: focus }
    }
}

impl CameraFocus {
    /// Flies to look at a point from a distance, keeping the angle.
    pub fn fly_to(&mut self, focus: Vec3, distance: f32) {
        self.to_focus = focus;
        self.to_distance = distance.clamp(NEAREST, FARTHEST);
    }

    /// Flies to see a whole plant that stands at `foot`.
    pub fn frame_plant(&mut self, foot: Vec3, height: f32) {
        self.core = foot;
        self.fly_to(foot + Vec3::Y * (height * 0.5).max(0.06), height * FRAMING + 0.6);
    }

    /// Turns the view, and with it the cut through the ground, around the plant it goes through.
    pub fn turn_cut(&mut self, by: f32) {
        self.to_yaw += by;
        let out = self.to_focus.xz() - self.core.xz();
        let turned = Vec2::from_angle(-by).rotate(out);
        (self.to_focus.x, self.to_focus.z) = (self.core.x + turned.x, self.core.z + turned.y);
    }

    /// Flies to a root of the plant that stands at `foot`, and turns the cut so that it runs through that root.
    pub fn show_root(&mut self, foot: Vec3, at: Vec3, distance: f32) {
        self.core = foot;
        self.fly_to(at, distance);
        let out = at.xz() - foot.xz();
        if out.length() < 0.1 { return }
        // Of the two sides that the cut can be seen from, the one that takes less turning.
        let side = out.x.atan2(out.y) + FRAC_PI_2;
        let turn = (side - self.to_yaw + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
        self.to_yaw += turn;
    }

    /// Goes straight to where it was flying.
    pub fn jump(&mut self) {
        (self.focus, self.yaw, self.pitch, self.distance) = (self.to_focus, self.to_yaw, self.to_pitch, self.to_distance);
    }

    /// The way the camera looks, along the ground.
    pub fn forward(&self) -> Vec3 {
        -vec3(self.yaw.sin(), 0.0, self.yaw.cos())
    }
}

/// Marks the one camera that shows the world.
#[derive(Component)]
pub struct SceneCamera;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraFocus>()
            .init_resource::<PointerOnPanel>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (arrive.run_if(land_changed), change_level, steer.run_if(in_state(Screen::Playing)), idle, place)
                .chain().in_set(crate::Draw::Camera));
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        SceneCamera,
        Camera3d::default(),
        Hdr,
        // Leaves need this much smoothing to look soft instead of ragged.
        Msaa::Sample4,
        Projection::from(PerspectiveProjection { fov: FIELD_OF_VIEW, near: 0.03, far: 900.0, ..default() }),
        Exposure::BLENDER,
        Tonemapping::AgX,
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 1.34, exposure: 0.12, ..default() },
            midtones: ColorGradingSection { contrast: 1.2, ..default() },
            ..default()
        },
        Bloom { intensity: 0.09, ..Bloom::NATURAL },
        DistanceFog::default(),
    ));
}

/// Looks at the player's plant when a new world comes on show.
fn arrive(stage: Res<Stage>, mut focus: ResMut<CameraFocus>) {
    match stage.player_at {
        Some((foot, height)) => {
            (focus.to_yaw, focus.to_pitch) = (0.6, 0.42);
            focus.frame_plant(foot, height.max(0.8));
        }
        None => {
            (focus.to_yaw, focus.to_pitch) = (2.1, 0.09);
            focus.fly_to(stage.land.centre() + Vec3::Y * 2.6, 13.0);
        }
    }
    focus.jump();
}

/// Looks at the roots on the way underground, and back at the plant on the way up. What was in view on the other side of
/// the ground is out of sight now.
fn change_level(stage: Res<Stage>, view: Res<View>, game: Option<Res<Game>>, mut was_under: Local<bool>, mut focus: ResMut<CameraFocus>) {
    let Some(game) = game else {
        *was_under = false;
        return;
    };
    if view.underground == *was_under { return }
    *was_under = view.underground;
    let plants = &game.world.plants;
    let known = [Some(game.world.env.player), view.inspected].into_iter().flatten().filter(|&id| id != NONE).filter_map(|id| plants.get(id as usize));
    let place = focus.to_focus.xz();
    let Some(plant) = known.min_by(|a, b| place.distance(vec2(a.x, a.z)).total_cmp(&place.distance(vec2(b.x, b.z)))) else { return };
    let foot = vec3(plant.x, plant.y, plant.z);
    if !view.underground {
        focus.frame_plant(foot, plant.height.max(0.4));
        focus.to_pitch = focus.to_pitch.max(0.3);
    } else if focus.to_focus.y > stage.land.ground(place.x, place.y) - 0.05 {
        // Something else may have sent the camera to a root already.
        focus.core = foot;
        focus.fly_to(foot - Vec3::Y * (plant.root_depth * 0.5).max(0.45), ((plant.root_depth * 1.6).max(plant.root_spread * 1.2) + 1.6).min(9.0));
        focus.to_pitch = 0.12;
    }
}

/// Turns slowly behind the menu.
fn idle(stage: Res<Stage>, time: Res<Time>, mut focus: ResMut<CameraFocus>) {
    if stage.menu {
        focus.to_yaw += time.delta_secs() * 0.022;
        focus.yaw = focus.to_yaw;
    }
}

fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    on_panel: Res<PointerOnPanel>,
    stage: Res<Stage>,
    view: Res<View>,
    time: Res<Time>,
    // A drag that began over the world goes on over a panel, and the other way round.
    mut dragging: Local<bool>,
    mut focus: ResMut<CameraFocus>,
) {
    let dt = time.delta_secs();
    if buttons.any_just_pressed([MouseButton::Right, MouseButton::Middle]) { *dragging = !on_panel.0 }
    let moved = motion.delta;
    let forward = focus.forward();
    let right = forward.cross(Vec3::Y);
    if *dragging && buttons.pressed(MouseButton::Right) {
        if view.underground { focus.turn_cut(-moved.x * 0.0055) } else { focus.to_yaw -= moved.x * 0.0055 }
        focus.to_pitch += moved.y * 0.0045;
    }
    let reach = focus.to_distance;
    let mut shift = Vec3::ZERO;
    if *dragging && buttons.pressed(MouseButton::Middle) {
        shift += (-right * moved.x + if view.underground { Vec3::Y } else { forward } * moved.y) * reach * 0.0014;
    }
    let held = |key: KeyCode| if keys.pressed(key) { 1.0 } else { 0.0 };
    // Shortcuts such as Ctrl+S aren't meant for the camera.
    if !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]) {
        // Underground there is a wall ahead, so forward goes up it.
        let walk = if view.underground { Vec3::Y } else { forward } * (held(KeyCode::KeyW) - held(KeyCode::KeyS)) + right * (held(KeyCode::KeyD) - held(KeyCode::KeyA));
        shift += walk * (0.8 + reach * 0.9) * dt;
        focus.to_distance *= ((held(KeyCode::KeyQ) - held(KeyCode::KeyE)) * dt * 1.6).exp();
        if keys.just_pressed(KeyCode::KeyF) && let Some((foot, height)) = stage.player_at {
            focus.frame_plant(foot, height);
            if view.underground { focus.to_focus.y = foot.y - 0.4 }
        }
    }
    if shift != Vec3::ZERO {
        let land = &stage.land;
        let above = focus.to_focus.y - land.ground(focus.to_focus.x, focus.to_focus.z);
        let mut to = focus.to_focus + shift;
        to.x = to.x.clamp(0.0, land.wide);
        to.z = to.z.clamp(0.0, land.long);
        // Stay as far above the ground while moving over it.
        let ground = land.ground(to.x, to.z);
        to.y = if view.underground { to.y.clamp(0.0, ground + 3.0) } else { ground + above.max(0.0) };
        focus.to_focus = to;
    }
    if !on_panel.0 && scroll.delta.y != 0.0 {
        let lines = if scroll.unit == MouseScrollUnit::Line { scroll.delta.y } else { scroll.delta.y / 40.0 };
        focus.to_distance *= (-lines * 0.14).exp();
    }
    focus.to_distance = focus.to_distance.clamp(NEAREST, FARTHEST);
}

/// Glides towards the targets and keeps the camera out of the ground.
fn place(
    time: Res<Time>, stage: Res<Stage>, view: Res<View>, mut focus: ResMut<CameraFocus>,
    mut camera: Single<&mut Transform, With<SceneCamera>>,
) {
    let lowest = if view.underground { -0.9 } else { -0.25 };
    focus.to_pitch = focus.to_pitch.clamp(lowest, FRAC_PI_2 - 0.03);
    let ease = 1.0 - (-time.delta_secs() * 7.0).exp();
    let target = focus.clone();
    focus.focus = target.focus.lerp(target.to_focus, ease);
    // Turn the short way round.
    let turn = (target.to_yaw - target.yaw + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
    focus.yaw += turn * ease;
    focus.pitch += (target.to_pitch - target.pitch) * ease;
    // Zoom by equal ratios, so that it feels as fast near a seedling as over the forest.
    focus.distance = target.distance * (target.to_distance / target.distance).powf(ease);

    let (sin, cos) = focus.pitch.sin_cos();
    let mut eye = focus.focus - focus.forward() * cos * focus.distance + Vec3::Y * sin * focus.distance;
    if !view.underground {
        let clear = (focus.distance * 0.12).clamp(0.05, 0.4);
        eye.y = eye.y.max(stage.land.ground(eye.x, eye.z) + clear);
    }
    **camera = Transform::from_translation(eye).looking_at(focus.focus, Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a place is from the plane that the camera cuts the ground along.
    fn off_plane(focus: &CameraFocus, at: Vec3) -> f32 {
        (at - focus.core).dot(-vec3(-focus.to_yaw.sin(), 0.0, -focus.to_yaw.cos()))
    }

    #[test]
    fn the_cut_turns_to_run_through_a_root() {
        for yaw in [0.6, 3.0, -7.0] {
            for at in [vec3(3.0, -1.0, 0.5), vec3(-0.4, -2.0, 2.0)] {
                let mut focus = CameraFocus { to_yaw: yaw, ..default() };
                focus.show_root(Vec3::ZERO, at, 3.0);
                assert!(off_plane(&focus, at).abs() < 1e-4);
                assert!((focus.to_yaw - yaw).abs() < FRAC_PI_2 + 1e-4);
                // Turning on keeps what is looked at on the plane.
                focus.turn_cut(0.7);
                assert!(off_plane(&focus, focus.to_focus).abs() < 1e-4);
            }
        }
    }
}
