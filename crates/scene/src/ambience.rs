//! Time of day and weather, turned into light, fog and the numbers that every shader shares.

use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;
use bevy::render::render_resource::{Buffer, BufferInitDescriptor, BufferUsages};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bytemuck::{Pod, Zeroable};
use session::{Clock, View};

use crate::camera::{CameraFocus, SceneCamera};
use crate::stage::Stage;
use crate::under::Cut;

/// What every shader knows about the moment. `shaders/ambience.wesl` mirrors it field for field.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct Uniform {
    /// Direction over the ground, metres a second, and how far the gusts have travelled.
    pub wind: Vec4,
    /// Seconds, wetness, rain, and night from 0 to 1.
    pub moment: Vec4,
    /// Towards the sun, and cloud cover.
    pub sun: Vec4,
    pub moon: Vec4,
    pub zenith: Vec4,
    pub horizon: Vec4,
    /// Colour of the sun, or of the moon at night.
    pub shine: Vec4,
    /// Base of the player's plant, and the radius kept clear of grass around it.
    pub clearing: Vec4,
    /// The soil cut: its normal along x and z, its distance, and 0 while it is closed, or else 1 plus the seconds since the
    /// other plants' roots last began to flash.
    pub cut: Vec4,
    /// Where the camera is.
    pub eye: Vec4,
    /// Time of year from 0 up to 4, how far the leaves have turned, how much the plants sleep, and snow on the ground.
    pub year: Vec4,
    /// Falling snow, hail, ice on the water, and the light of a lightning flash.
    pub fall: Vec4,
}

/// The buffer behind `Uniform`. Materials hold it directly, so that filling it each frame doesn't touch them.
#[derive(Resource, Clone, Deref)]
pub struct SharedBuffer(pub Buffer);

/// The smoothed weather and sky, for everything that isn't a shader.
#[derive(Resource, Default)]
pub struct Ambience {
    pub now: Uniform,
    ready: bool,
    before: Sky,
    after: Sky,
    /// Land and tick that `after` came from.
    seen: (u32, u64),
    /// Mist and thunder, 0 to 1.
    fog: f32,
    thunder: f32,
    flash: f32,
    since_flash: f32,
}

#[derive(Clone, Copy, Default)]
struct Sky {
    sun: Vec3,
    wind: Vec2,
    /// Rain, falling snow, hail and thunder.
    falling: Vec4,
    /// Clouds, fog, snow on the ground and warmth in it.
    air: Vec4,
    season: f32,
    dormant: f32,
}

impl Sky {
    fn of(env: &world::Env) -> Self {
        Self {
            sun: vec3(env.sun_x, env.sun_y, env.sun_z),
            wind: vec2(env.wind_x, env.wind_z) * env.wind,
            falling: vec4(env.rain, env.snow, env.hail, env.thunder),
            air: vec4(env.cloud, env.fog, env.snow_cover, env.ground_heat),
            season: env.season,
            dormant: env.dormant,
        }
    }
}

impl Ambience {
    pub fn wind(&self) -> Vec3 {
        vec3(self.now.wind.x, 0.0, self.now.wind.y) * self.now.wind.z
    }

    /// Rain or snow in the air, 0 to 1.
    pub fn falling(&self) -> f32 {
        self.now.moment.z.max(self.now.fall.x)
    }

    /// How far trees have shed the leaves that they drop in autumn.
    pub fn bare(&self) -> f32 {
        self.now.year.z
    }

    /// How far leaves have turned yellow and brown.
    pub fn turned(&self) -> f32 {
        self.now.year.y
    }

    /// Lights up the sky, but not again within two seconds, however fast time runs: quick flicker can make people ill.
    pub fn flash(&mut self, strength: f32) {
        if self.since_flash < 2.0 { return }
        self.since_flash = 0.0;
        self.flash = strength;
    }
}

#[derive(Component)]
struct Sunlight;

/// Lights the roots and soil from the camera's side in the underground view.
#[derive(Component)]
struct Lamp;

pub struct AmbiencePlugin;

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ambience>()
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .add_systems(PreStartup, make_buffer)
            .add_systems(Startup, spawn_lights)
            .add_systems(PostUpdate, (follow_weather, shine).chain().in_set(crate::Draw::Light));
    }
}

pub fn make_buffer(device: Res<RenderDevice>, mut commands: Commands) {
    commands.insert_resource(SharedBuffer(device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("ambience"),
        contents: bytemuck::bytes_of(&Uniform::default()),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
    })));
}

fn spawn_lights(mut commands: Commands) {
    let cascades = CascadeShadowConfigBuilder {
        num_cascades: 3,
        minimum_distance: 0.05,
        first_cascade_far_bound: 7.0,
        maximum_distance: 75.0,
        overlap_proportion: 0.15,
    };
    commands.spawn((
        Sunlight,
        DirectionalLight { shadow_maps_enabled: true, shadow_normal_bias: 1.2, ..default() },
        cascades.build(),
    ));
    commands.spawn((Lamp, DirectionalLight { illuminance: 0.0, ..default() }, Visibility::Hidden));
}

/// Moves smoothly from what the last tick said to what this one says.
fn follow_weather(
    stage: Res<Stage>,
    clock: Res<Clock>,
    time: Res<Time>,
    cut: Res<Cut>,
    camera: Single<&Transform, With<SceneCamera>>,
    mut ambience: ResMut<Ambience>,
) {
    let env = &stage.env;
    let seen = (stage.land_id, stage.revision);
    if seen.0 != ambience.seen.0 { ambience.ready = false }
    if seen != ambience.seen || !ambience.ready {
        let sky = Sky::of(env);
        ambience.before = if ambience.ready { ambience.after } else { sky };
        ambience.after = sky;
        ambience.seen = seen;
    }
    let part = clock.fraction.clamp(0.0, 1.0);
    let sun = ambience.before.sun.lerp(ambience.after.sun, part).normalize_or(Vec3::Y);
    let wind = ambience.before.wind.lerp(ambience.after.wind, part);
    let falling = ambience.before.falling.lerp(ambience.after.falling, part);
    let air = ambience.before.air.lerp(ambience.after.air, part);
    let rain = falling.x;
    // The year starts again after winter.
    let new_year = ambience.after.season < ambience.before.season;
    let season = if new_year { ambience.after.season } else { ambience.before.season.lerp(ambience.after.season, part) };
    let bare = ambience.before.dormant.lerp(ambience.after.dormant, part);
    // Leaves turn before they fall. The ones that open in spring are green.
    let turned = if season < 3.4 { smooth(1.85, 2.45, season) } else { 0.0 };
    let dt = time.delta_secs();
    ambience.since_flash += dt;
    // Now and then a flash behind the clouds.
    if falling.w > 0.2 && ambience.since_flash > 5.0 && crate::texture::hash((time.elapsed_secs() * 3.0) as u32, 77) < 0.12 * falling.w {
        ambience.flash(0.35);
    }
    ambience.flash *= (-dt.min(0.04) * 5.0).exp();
    // The ground dries far more slowly than it gets wet.
    let old = ambience.now;
    let wet = if ambience.ready { old.moment.y } else { rain };
    let wetness = if rain > wet { wet + (rain - wet) * (dt * 0.5).min(1.0) } else { wet - (wet - rain) * (dt * 0.04).min(1.0) };
    ambience.ready = true;

    let cover = 0.12 + 0.88 * air.x.max(falling.w * 0.9);
    let mut palette = palette(sun.y, overcast(cover), air.y);
    let flash = ambience.flash;
    // Thunderclouds shut out the light.
    let gloom = 1.0 - 0.5 * falling.w;
    palette.zenith *= gloom;
    palette.horizon *= gloom;
    palette.zenith += vec3(0.55, 0.62, 0.85) * flash * 0.3;
    palette.horizon += vec3(0.60, 0.66, 0.85) * flash * 0.3;
    let moon = moon(sun);
    let speed = wind.length();
    let heading = wind.normalize_or(Vec2::X);
    let player = stage.player_at;
    ambience.now = Uniform {
        wind: vec4(heading.x, heading.y, speed, (old.wind.w + (2.5 + speed * 0.8) * dt).rem_euclid(10_000.0)),
        moment: vec4(old.moment.x + dt, wetness, rain, palette.night),
        sun: sun.extend(cover),
        moon: moon.extend(0.0),
        zenith: palette.zenith.extend(1.0),
        horizon: palette.horizon.extend(1.0),
        shine: palette.shine.extend(1.0),
        clearing: player.map_or(Vec4::ZERO, |(at, size)| at.extend((0.12 + size * 0.35).min(0.7))),
        cut: cut.plane(),
        eye: camera.translation.extend(if cut.open { 1.0 } else { 0.0 }),
        year: vec4(season, turned, bare, air.z),
        fall: vec4(falling.y, falling.z, smooth(0.5, -1.5, air.w), flash),
    };
    (ambience.fog, ambience.thunder) = (air.y, falling.w);
}

/// The moon stands opposite the sun, held high enough to light the forest.
fn moon(sun: Vec3) -> Vec3 {
    vec3(-sun.x * 0.8, sun.y.abs() * 0.5 + 0.45, 0.35 - sun.z * 0.5).normalize()
}

struct Palette {
    zenith: Vec3,
    horizon: Vec3,
    /// Colour of direct light.
    shine: Vec3,
    lux: f32,
    ambient: Vec3,
    /// Candela a square metre.
    glow: f32,
    fog: f32,
    night: f32,
}

fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    crate::texture::smooth(lo, hi, v)
}

/// How grey a sky this full of clouds is.
fn overcast(cover: f32) -> f32 {
    smooth(0.35, 0.95, cover)
}

/// Colours of the sky and light for a sun this high, blended between hand-picked moments.
fn palette(up: f32, overcast: f32, mist: f32) -> Palette {
    // Height of the sun; zenith; horizon; direct light; its lux; ambient light; its strength.
    type Key = (f32, [f32; 3], [f32; 3], [f32; 3], f32, [f32; 3], f32);
    const KEYS: [Key; 7] = [
        (-0.30, [0.0035, 0.0075, 0.021], [0.013, 0.023, 0.046], [0.50, 0.66, 1.00], 1700.0, [0.36, 0.52, 1.00], 520.0),
        (-0.14, [0.008, 0.017, 0.050], [0.062, 0.058, 0.090], [0.55, 0.66, 1.00], 460.0, [0.48, 0.56, 1.00], 500.0),
        (-0.02, [0.035, 0.070, 0.17], [0.52, 0.27, 0.17], [1.00, 0.42, 0.18], 60.0, [0.74, 0.68, 0.92], 520.0),
        (0.07, [0.075, 0.15, 0.33], [0.86, 0.48, 0.25], [1.00, 0.50, 0.21], 3000.0, [0.82, 0.76, 0.90], 760.0),
        (0.22, [0.090, 0.21, 0.46], [0.78, 0.66, 0.50], [1.00, 0.73, 0.45], 7000.0, [0.78, 0.87, 1.00], 640.0),
        (0.50, [0.085, 0.22, 0.52], [0.56, 0.68, 0.79], [1.00, 0.90, 0.74], 9500.0, [0.76, 0.87, 1.00], 690.0),
        (1.00, [0.075, 0.21, 0.52], [0.50, 0.66, 0.82], [1.00, 0.95, 0.85], 10500.0, [0.76, 0.87, 1.00], 730.0),
    ];
    let up = up.clamp(KEYS[0].0, 1.0);
    let i = KEYS.iter().rposition(|k| k.0 <= up).unwrap_or(0).min(KEYS.len() - 2);
    let (a, b) = (&KEYS[i], &KEYS[i + 1]);
    let t = smooth(a.0, b.0, up);
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), t);
    let (zenith, horizon) = (mix(a.1, b.1), mix(a.2, b.2));
    // Under rain clouds the whole sky turns to one soft grey, and most of the light arrives from all sides.
    let grey = Vec3::splat(horizon.dot(vec3(0.3, 0.5, 0.2)) * 0.62) * vec3(0.94, 1.0, 1.06);
    Palette {
        zenith: zenith.lerp(grey * 0.72, overcast * 0.92),
        horizon: horizon.lerp(grey, overcast * 0.88),
        shine: mix(a.3, b.3).lerp(vec3(0.9, 0.95, 1.0), overcast * 0.6),
        lux: (a.4 + (b.4 - a.4) * t) * (1.0 - overcast * 0.92) * (1.0 - mist * 0.6),
        ambient: mix(a.5, b.5).lerp(vec3(0.9, 0.96, 1.0), overcast * 0.7),
        glow: (a.6 + (b.6 - a.6) * t) * (1.0 + overcast * 0.35),
        fog: 0.0026 + 0.004 * smooth(0.35, 0.0, up.abs()) + overcast * 0.0030 + mist * 0.030,
        night: smooth(0.0, -0.16, up),
    }
}

fn shine(
    ambience: Res<Ambience>,
    view: Res<View>,
    focus: Res<CameraFocus>,
    camera: Single<(&Transform, &mut DistanceFog), With<SceneCamera>>,
    sun: Single<(&mut Transform, &mut DirectionalLight), (With<Sunlight>, Without<SceneCamera>)>,
    lamp: Single<(&mut Transform, &mut DirectionalLight, &mut Visibility), (With<Lamp>, Without<Sunlight>, Without<SceneCamera>)>,
    mut ambient: ResMut<GlobalAmbientLight>,
    shared: Res<SharedBuffer>,
    queue: Res<RenderQueue>,
) {
    let now = &ambience.now;
    queue.write_buffer(&shared, 0, bytemuck::bytes_of(now));
    let mut palette = palette(now.sun.y, overcast(now.sun.w), ambience.fog);
    // Rain and snow hide what is far away, and snow on the ground throws light back up.
    palette.fog += now.moment.z * 0.004 + now.fall.x * 0.012;
    palette.lux *= 1.0 - 0.5 * ambience.thunder;
    palette.glow = palette.glow * (1.0 - 0.42 * ambience.thunder) * (1.0 + now.year.w * 0.25 * (1.0 - palette.night)) + now.fall.w * 1500.0;

    // One light plays both sun and moon. It is dark when they swap.
    let (mut place, mut light) = sun.into_inner();
    let towards = if now.sun.y > -0.045 { vec3(now.sun.x, now.sun.y.max(0.035), now.sun.z) } else { now.moon.truncate() };
    place.look_to(-towards.normalize(), Vec3::Y);
    let swap = smooth(0.0, 0.03, (now.sun.y + 0.045).abs());
    light.illuminance = palette.lux * swap;
    light.color = LinearRgba::from_vec3(palette.shine).into();
    ambient.color = LinearRgba::from_vec3(palette.ambient).into();
    ambient.brightness = palette.glow;

    let (eye, mut fog) = camera.into_inner();
    fog.color = LinearRgba::from_vec3(now.horizon.truncate() * 0.92).into();
    fog.directional_light_color = LinearRgba::from_vec3(palette.shine).with_alpha(if now.sun.y > 0.0 { 0.09 } else { 0.04 }).into();
    fog.directional_light_exponent = 12.0;
    // Seen from far above, the forest should still be clear.
    fog.falloff = FogFalloff::ExponentialSquared { density: palette.fog / (1.0 + focus.distance * 0.012) };

    let (mut place, mut lamp, mut shown) = lamp.into_inner();
    *shown = if view.underground { Visibility::Inherited } else { Visibility::Hidden };
    place.look_to(eye.forward().as_vec3() + eye.right() * 0.45 - Vec3::Y * 0.5, Vec3::Y);
    // Bright enough to read the roots by at any hour.
    lamp.illuminance = 3400.0 - 2500.0 * smooth(0.0, 0.5, now.sun.y);
}
