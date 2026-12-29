//! The sky dome: gradient, sun, moon, stars and drifting clouds, drawn behind everything.

import package::shaders::ambience::{ambience, fbm, hash2, sky_colour};
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
    let at = view.world_position + vertex.position * 100.0;
    out.world_position = vec4(at, 1.0);
    out.position = position_world_to_clip(at);
    // Depth runs backwards, so this is the farthest there is.
    out.position.z = out.position.w * 1e-9;
@if(VERTEX_NORMALS)
    out.world_normal = vertex.normal;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

fn stars(dir: vec3<f32>) -> f32 {
    // Two views of the dome, so that stars don't bunch up overhead.
    let p = dir.xz / (1.0 + abs(dir.y)) * 170.0;
    let cell = floor(p);
    let chance = hash2(cell);
    let spot = vec2(hash2(cell + 11.0), hash2(cell + 27.0)) * 0.7 + 0.15;
    let glow = smoothstep(0.16, 0.0, distance(fract(p), spot));
    let twinkle = 0.75 + 0.25 * sin(ambience.moment.x * (1.5 + chance * 3.0) + chance * 60.0);
    return glow * step(0.955, chance) * (0.35 + 9.0 * pow(hash2(cell + 5.0), 5.0)) * twinkle;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let night = ambience.moment.w;
    let cover = ambience.sun.w;
    if dir.y < -0.02 && ambience.eye.w > 0.5 {
        // Looking down past the soil cut there is only darkness.
        return vec4(vec3(0.012, 0.010, 0.009), 1.0);
    }
    var colour = sky_colour(dir);

    let to_sun = dot(dir, ambience.sun.xyz);
    let disc = smoothstep(0.99985, 0.99993, to_sun) * 28.0 + pow(max(to_sun, 0.0), 900.0) * 1.8;
    var beyond = ambience.shine.rgb * disc * (1.0 - night) * smoothstep(-0.06, 0.02, ambience.sun.y);
    let to_moon = dot(dir, ambience.moon.xyz);
    let face = smoothstep(0.99972, 0.99980, to_moon);
    let spots = 0.65 + 0.5 * fbm(dir.xz * 120.0, 3);
    beyond += (vec3(0.95, 0.96, 0.90) * face * spots * 1.9 + vec3(0.32, 0.42, 0.62) * pow(max(to_moon, 0.0), 260.0) * 0.12) * night;
    if dir.y > 0.0 && night > 0.0 {
        beyond += vec3(0.80, 0.88, 1.0) * stars(dir) * night * 0.8 * smoothstep(0.0, 0.25, dir.y) * (1.0 - face);
    }

    // Clouds lie on a flat sheet high above.
    let fade = smoothstep(0.015, 0.22, dir.y);
    var cloud = 0.0;
    if fade > 0.0 {
        let flat = dir.xz / (dir.y + 0.09);
        let drift = ambience.wind.xy * ambience.wind.w * 0.0035 + ambience.moment.x * 0.0012;
        let p = flat * 1.15 - drift;
        let wisp = fbm(p + 0.35 * fbm(p * 2.7 + 5.0, 3), 5);
        let edge = mix(0.60, 0.05, cover);
        cloud = smoothstep(edge, edge + 0.30, wisp) * fade;
        // Thicker towards the sun means darker: a second sample stands in for real depth.
        let thick = fbm(p + ambience.sun.xz * 0.12 + 0.35 * fbm(p * 2.7 + 5.0, 3), 4);
        let lit = clamp(0.62 + (wisp - thick) * 3.2, 0.12, 1.0);
        let day = 1.0 - night;
        let bright = ambience.horizon.rgb * 0.62 + ambience.shine.rgb * lit * 0.62 * day * (1.0 - smoothstep(0.35, 1.0, cover) * 0.72)
            * smoothstep(-0.12, 0.25, ambience.sun.y + 0.06);
        let rim = pow(max(to_sun, 0.0), 8.0) * (1.0 - cloud) * 0.9 * day;
        // Thunderclouds are dark below, and light up from inside.
        let storm = 1.0 - 0.45 * smoothstep(0.86, 1.0, cover) * step(ambience.fall.x, 0.05);
        let flash = vec3(0.75, 0.82, 1.0) * ambience.fall.w * (0.5 + wisp);
        colour = mix(colour + beyond, flash + storm * bright * mix(1.0, 0.75 + 0.35 * wisp, cover) + ambience.shine.rgb * rim, cloud * 0.93);
    } else {
        colour += beyond;
    }
    return vec4(colour, 1.0);
}
