//! The face of the soil cut: real layers, bedrock and water from the world's grid, coloured by the chosen overlay.

import package::shaders::ambience::{ambience, fbm, hash2, noise2};
import bevy_pbr::render::forward_io::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grid: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grid_sampler: sampler;
/// For each column: height of the ground, the water table and bedrock, in metres.
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var columns: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var habitats: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var colours: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var tiles: sampler;
/// Size of the grid in metres, and the overlay: 0 soil, 1 water, 2 nitrogen, 3 phosphorus.
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var<uniform> extent: vec4<f32>;

fn column(at: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(columns));
    let p = clamp(at / extent.xz * size - 0.5, vec2(0.0), size - 1.001);
    let i = vec2<i32>(p);
    let f = p - floor(p);
    let low = mix(textureLoad(columns, i, 0), textureLoad(columns, i + vec2(1, 0), 0), f.x);
    let high = mix(textureLoad(columns, i + vec2(0, 1), 0), textureLoad(columns, i + vec2(1, 1), 0), f.x);
    return mix(low, high, f.y).xyz;
}

/// Pebbles: brightness of the nearest one, or 0.
fn pebbles(p: vec2<f32>, chance: f32) -> f32 {
    let cell = floor(p);
    let pick = hash2(cell);
    if pick > chance { return 0.0; }
    let spot = vec2(hash2(cell + 3.0), hash2(cell + 9.0)) * 0.5 + 0.25;
    let d = (fract(p) - spot) * vec2(1.0, 1.4 + pick);
    let size = 0.10 + 0.20 * hash2(cell + 21.0);
    return smoothstep(size, size * 0.8, length(d)) * (0.75 + d.y * 1.6);
}

fn ramp(v: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let t = clamp(v, 0.0, 1.0) * 3.0;
    return mix(mix(mix(a, b, clamp(t, 0.0, 1.0)), c, clamp(t - 1.0, 0.0, 1.0)), d, clamp(t - 2.0, 0.0, 1.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in.world_position.xyz;
    let here = column(at.xz);
    // The wall's top follows the ground, so depth comes from the mesh and holds beyond the edge of the grid too.
    let depth = in.uv.y;
    let face = vec2(in.uv.x, at.y);
    let table = here.y;
    let ragged = (fbm(face * 1.3, 4) - 0.47);
    let rock = here.z + ragged * 0.35;
    let zone = textureSample(habitats, grid_sampler, at.xz / extent.xz).rgb;
    let soil = textureSample(grid, grid_sampler, at / extent.xyz).rgb;

    let grain = fbm(face * 9.0, 4);
    let speck = noise2(face * 130.0);
    let wavy = depth + ragged * 0.30;

    var loam = mix(vec3(0.050, 0.031, 0.017), vec3(0.185, 0.110, 0.055), smoothstep(0.18, 0.62, wavy));
    loam = mix(loam, vec3(0.30, 0.195, 0.105), smoothstep(1.2, 3.2, wavy));
    let stone = pebbles(face * 5.0, 0.16 + 0.10 * smoothstep(0.6, 3.0, depth)) + pebbles(face * 13.0 + 40.0, 0.20) * 0.8;
    loam = mix(loam * (0.70 + 0.6 * grain), vec3(0.36, 0.32, 0.27) * stone, step(0.01, stone) * smoothstep(0.1, 0.3, depth));

    let band = fbm(vec2(face.x * 0.7, (face.y + ragged * 0.4) * 9.0), 3);
    var sand = mix(vec3(0.36, 0.255, 0.145), vec3(0.62, 0.49, 0.32), band * 1.1) * (0.82 + 0.34 * speck);
    sand = mix(vec3(0.13, 0.09, 0.055), sand, smoothstep(0.03, 0.22, wavy));

    let fibre = fbm(vec2(face.x * 2.2, face.y * 26.0), 4);
    var peat = mix(vec3(0.022, 0.013, 0.008), vec3(0.105, 0.062, 0.031), fibre * 0.95) * (0.8 + 0.4 * speck);
    peat = mix(vec3(0.075, 0.070, 0.022), peat, smoothstep(0.03, 0.16, wavy));

    var colour = loam * zone.x + sand * zone.y + peat * zone.z;
    let slab = textureSampleGrad(colours, tiles, face * 0.45, 5, dpdx(face) * 0.45, dpdy(face) * 0.45).rgb;
    let solid = smoothstep(0.03, -0.03, at.y - rock);
    colour = mix(colour, slab * vec3(0.62, 0.60, 0.60), solid);
    colour *= 1.0 - 0.55 * smoothstep(0.10, 0.0, abs(at.y - rock)) * (1.0 - solid);

    // Water fills the ground below the table, under a bright waterline.
    let under = table - at.y + (noise2(vec2(face.x * 3.0, ambience.moment.x * 0.25)) - 0.5) * 0.05;
    let flooded = smoothstep(-0.02, 0.02, under);
    let line = smoothstep(0.035, 0.008, abs(under));
    colour *= 1.0 - 0.35 * clamp(soil.x * 1.4 - 0.3, 0.0, 1.0);
    colour = mix(colour, colour * vec3(0.42, 0.62, 0.78) + vec3(0.006, 0.030, 0.052), flooded * (1.0 - solid * 0.6));

    let overlay = i32(extent.w + 0.5);
    if overlay > 0 {
        var amount = 0.0;
        var tint = vec3(0.0);
        if overlay == 1 {
            amount = soil.x;
            tint = ramp(amount, vec3(0.44, 0.25, 0.09), vec3(0.42, 0.40, 0.24), vec3(0.06, 0.34, 0.47), vec3(0.015, 0.11, 0.46));
        } else if overlay == 2 {
            amount = soil.y;
            tint = ramp(amount, vec3(0.055, 0.045, 0.075), vec3(0.06, 0.20, 0.17), vec3(0.20, 0.47, 0.10), vec3(0.88, 0.86, 0.20));
        } else {
            amount = soil.z;
            tint = ramp(amount, vec3(0.045, 0.040, 0.085), vec3(0.24, 0.07, 0.30), vec3(0.72, 0.17, 0.20), vec3(1.0, 0.66, 0.22));
        }
        // Thin contour lines, and the soil's own texture faintly beneath.
        let level = amount * 8.0;
        let contour = smoothstep(1.4, 0.4, abs(fract(level + 0.5) - 0.5) / max(fwidth(level), 0.0001)) * step(0.4, level);
        let grit = dot(colour, vec3(0.3, 0.5, 0.2)) / 0.14;
        tint *= 0.72 + 0.28 * clamp(grit, 0.0, 1.8);
        tint = tint * (1.0 + 0.45 * contour);
        colour = mix(tint, vec3(0.055, 0.055, 0.060) * (0.6 + 1.2 * dot(slab, vec3(0.6))), solid);
    }
    colour += vec3(0.16, 0.38, 0.50) * line * (1.0 - solid) * 0.55;

    // A dark lip just under the turf.
    colour *= 0.62 + 0.38 * smoothstep(0.0, 0.10, depth);
    return vec4(colour * mix(1.25, 0.95, ambience.moment.w), 1.0);
}
