//! The camera that circles a point of interest, and the controls for it.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use session::{Screen, View};

use crate::stage::{Stage, land_changed};

/// Nearest and farthest the camera can be from what it looks at, in metres.
pub const NEAREST: f32 = 0.3;
pub const FARTHEST: f32 = 60.0;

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
}

impl Default for CameraFocus {
    fn default() -> Self {
        let (focus, yaw, pitch, distance) = (Vec3::ZERO, 0.6, 0.3, 6.0);
        Self { focus, yaw, pitch, distance, to_focus: focus, to_yaw: yaw, to_pitch: pitch, to_distance: distance }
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
        self.fly_to(foot + Vec3::Y * (height * 0.5).max(0.06), height * 1.7 + 0.6);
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
            .add_systems(Update, (arrive.run_if(land_changed), steer.run_if(in_state(Screen::Playing)), idle, place)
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
        Projection::from(PerspectiveProjection { fov: 0.82, near: 0.03, far: 900.0, ..default() }),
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
        focus.to_yaw -= moved.x * 0.0055;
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
        let walk = forward * (held(KeyCode::KeyW) - held(KeyCode::KeyS)) + right * (held(KeyCode::KeyD) - held(KeyCode::KeyA));
        shift += walk * (0.8 + reach * 0.9) * dt;
        focus.to_distance *= ((held(KeyCode::KeyQ) - held(KeyCode::KeyE)) * dt * 1.6).exp();
        if keys.just_pressed(KeyCode::KeyF) && let Some((foot, height)) = stage.player_at { focus.frame_plant(foot, height) }
    }
    if shift != Vec3::ZERO {
        let land = &stage.land;
        let above = focus.to_focus.y - land.ground(focus.to_focus.x, focus.to_focus.z);
        let mut to = focus.to_focus + shift;
        to.x = to.x.clamp(0.0, land.wide);
        to.z = to.z.clamp(0.0, land.long);
        // Stay as far above the ground while moving over it.
        to.y = if view.underground { to.y } else { land.ground(to.x, to.z) + above };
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
