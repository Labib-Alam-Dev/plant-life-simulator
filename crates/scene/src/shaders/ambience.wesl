//! What every shader knows about the moment, and the wind. `ambience.rs` fills it in.

struct Ambience {
    /// Direction over the ground, metres a second, and how far the gusts have travelled.
    wind: vec4<f32>,
    /// Seconds, wetness, rain, and night from 0 to 1.
    moment: vec4<f32>,
    /// Towards the sun, and cloud cover.
    sun: vec4<f32>,
    moon: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    /// Colour of direct light.
    shine: vec4<f32>,
    /// Base of the player's plant, and the radius kept clear of grass around it.
    clearing: vec4<f32>,
    /// The soil cut: its normal along x and z, its distance, and 0 while it is closed, or else 1 plus the seconds since the
    /// other plants' roots last began to flash.
    cut: vec4<f32>,
    /// Where the camera is, and 1 in the underground view.
    eye: vec4<f32>,
    /// Time of year from 0 up to 4, how far the leaves have turned, how much the plants sleep, and snow on the ground.
    year: vec4<f32>,
    /// Falling snow, hail, ice on the water, and the light of a lightning flash.
    fall: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> ambience: Ambience;

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x);
    let high = mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x);
    return mix(low, high, u.y);
}

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var size = 0.5;
    var q = p;
    for (var i = 0; i < octaves; i++) {
        sum += noise2(q) * size;
        q = q * 2.03 + vec2(17.3, 9.1);
        size *= 0.5;
    }
    return sum;
}

/// How far the wind moves a point. `flex` is how far it leans in a storm, in metres, and `flutter` is how much it
/// shakes. Gusts are waves that travel over the forest.
fn sway(at: vec3<f32>, flex: f32, flutter: f32) -> vec3<f32> {
    let dir = ambience.wind.xy;
    let side = vec2(-dir.y, dir.x);
    let strength = pow(ambience.wind.z / 18.0, 1.35) + 0.02;
    let t = ambience.moment.x;
    let across = dot(at.xz, side);
    let ahead = dot(at.xz, dir) - ambience.wind.w;
    let gust = 0.5 + 0.5 * sin(ahead * 0.21 + 1.8 * sin(across * 0.07 + ahead * 0.03));
    let lean = strength * (0.30 + 0.75 * gust * gust);
    let rock = sin(t * 1.9 + at.x * 0.35 + at.z * 0.27) * 0.22 * strength;
    let roll = sin(t * 2.6 + at.z * 0.41 - at.x * 0.13) * 0.20 * strength * (0.4 + gust);
    let push = (dir * (lean + rock) + side * roll) * flex;
    let shake = flutter * (0.10 + min(strength * (0.5 + gust), 1.1));
    let quiver = vec3(
        sin(t * 6.1 + at.x * 9.0 + at.y * 5.0),
        sin(t * 7.3 + at.z * 8.0 + at.x * 3.0),
        sin(t * 5.3 + at.y * 7.0 + at.z * 6.0),
    ) * shake;
    return vec3(push.x, -length(push) * 0.18, push.y) + quiver;
}

/// True for ground that the soil cut has taken away.
fn dug_away(at: vec3<f32>) -> bool {
    return ambience.cut.w > 0.5 && dot(at.xz, ambience.cut.xy) > ambience.cut.z;
}

/// Colour of the sky in a direction, without clouds, sun or stars.
fn sky_colour(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    var colour = mix(ambience.horizon.rgb, ambience.zenith.rgb, pow(up, 0.52));
    // The sky glows around a low sun.
    let near = max(dot(dir, ambience.sun.xyz), 0.0);
    let low = smoothstep(0.35, 0.0, abs(ambience.sun.y - 0.02)) * (1.0 - ambience.sun.w * 0.6);
    colour += ambience.shine.rgb * (pow(near, 6.0) * 0.30 * low + pow(near, 40.0) * 0.18 * (1.0 - ambience.moment.w));
    return colour;
}

/// Bends a normal by a slope from a relief texture, without needing tangents.
fn bend_normal(n: vec3<f32>, at: vec3<f32>, uv: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let dpx = dpdx(at);
    let dpy = dpdy(at);
    let dux = dpdx(uv);
    let duy = dpdy(uv);
    let across_y = cross(dpy, n);
    let across_x = cross(n, dpx);
    let t = across_y * dux.x + across_x * duy.x;
    let b = across_y * dux.y + across_x * duy.y;
    let scale = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
    return normalize(n + (t * slope.x + b * slope.y) * scale);
}

/// How much snow lies on a surface that faces this way. `up` is the height of its normal.
fn snow_on(at: vec3<f32>, up: f32) -> f32 {
    let lying = ambience.year.w;
    if lying < 0.01 { return 0.0; }
    let ragged = noise2(at.xz * 3.1 + at.y * 1.7) * 0.6 + noise2(at.xz * 11.0 - at.y * 5.0) * 0.4;
    let edge = 1.15 - lying * 1.05;
    return smoothstep(edge - 0.12, edge + 0.12, up * 0.75 + ragged * 0.45) * min(lying * 4.0, 1.0);
}

const SNOW: vec3<f32> = vec3(0.80, 0.85, 0.92);

/// Green turned to the colour of dead grass.
fn withered(colour: vec3<f32>, by: f32) -> vec3<f32> {
    let light = dot(colour, vec3(0.30, 0.55, 0.15));
    return mix(colour, light * vec3(1.50, 1.12, 0.55), by);
}
