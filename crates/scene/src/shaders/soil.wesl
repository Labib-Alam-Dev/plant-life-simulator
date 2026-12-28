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
/// Shares of clay, gravel and open water.
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var lumps: texture_3d<f32>;
/// The patch being pointed at: its middle, half its width, and half its height.
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var<uniform> shown: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<uniform> shown_tall: vec4<f32>;
/// Size of the grid in metres, and the overlay: 0 soil, 1 water, 2 nitrogen, 3 phosphorus, 4 potassium.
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

/// Earth that holds minerals. `share` says how much nitrogen, phosphorus, potassium and open water, 0 to 1 each. The
/// alpha is how much of the plain soil it covers.
fn mineral_earth(share: vec4<f32>, face: vec2<f32>, wet: f32) -> vec4<f32> {
    let grain = fbm(face * 7.0, 3);
    let speck = noise2(face * 74.0);
    // Pale green salts that bloom in crusts.
    let crust = smoothstep(0.44, 0.60, grain + (speck - 0.5) * 0.25);
    let nitrate = mix(vec3(0.19, 0.185, 0.070), vec3(0.45, 0.47, 0.27), crust);
    // Rusty nodules in reddish earth.
    let nodule = smoothstep(0.52, 0.66, noise2(face * 11.0) * 0.75 + speck * 0.25);
    let phosphate = mix(vec3(0.22, 0.095, 0.042), vec3(0.50, 0.225, 0.080), nodule) * (0.85 + 0.3 * speck);
    // Pink and violet veins that follow the bedding.
    let vein = smoothstep(0.50, 0.62, fbm(vec2(face.x * 2.4 + grain * 1.6, face.y * 11.0), 3));
    let potash = mix(vec3(0.165, 0.090, 0.105), vec3(0.45, 0.27, 0.33), vein) * (0.85 + 0.3 * speck);
    // Soaked earth with water standing in its pores.
    let glint = smoothstep(0.50, 0.80, fbm(face * vec2(9.0, 26.0) + vec2(ambience.moment.x * 0.10, ambience.moment.x * 0.35), 3));
    let spring = mix(vec3(0.030, 0.058, 0.078), vec3(0.13, 0.27, 0.36), glint * 0.6);
    // Higher shares fill the soil from the grains outwards.
    let cover = clamp(share * 1.25 - (1.0 - smoothstep(0.25, 0.70, grain)) * 0.35 * (1.0 - share), vec4(0.0), vec4(1.0));
    let total = cover.x + cover.y + cover.z + cover.w;
    if total < 0.002 { return vec4(0.0); }
    var colour = (nitrate * cover.x + phosphate * cover.y + potash * cover.z + spring * cover.w) / total;
    colour *= 1.0 - 0.35 * wet * (1.0 - cover.w / total);
    return vec4(colour, min(total, 1.0) * 0.85);
}

/// How far inside the patch being pointed at a place is: 1 in the middle, 0 at its edge.
fn within_shown(at: vec3<f32>) -> f32 {
    if shown.w <= 0.0 { return 0.0; }
    let d = (at - shown.xyz) / vec3(shown.w * 1.1, shown_tall.x * 1.25, shown.w * 1.1);
    return max(1.0 - dot(d, d), 0.0);
}

/// The stain that patches in front of the cut leave on it, as seen from the eye. Its grain is the wall's own, so it
/// looks like part of the soil. Roots always stay in view.
fn standing_earth(wall: vec3<f32>, at: vec3<f32>, pixel: vec2<f32>, face: vec2<f32>) -> vec3<f32> {
    let to_eye = ambience.eye.xyz - at;
    let far = length(to_eye);
    let dir = to_eye / far;
    let steps = 20;
    let step = min(far * 0.72, 11.0) / f32(steps);
    var p = at + dir * step * hash2(pixel);
    var met = vec4(0.0);
    var lit = 0.0;
    var wet = 0.0;
    for (var i = 0; i < steps; i++) {
        let place = p / extent.xyz;
        let held = textureSampleLevel(grid, grid_sampler, place, 0.0);
        let lump = textureSampleLevel(lumps, grid_sampler, place, 0.0);
        let share = vec4(smoothstep(vec3(0.60), vec3(0.97), held.yzw), smoothstep(0.30, 1.0, lump.z));
        if max(max(share.x, share.y), max(share.z, share.w)) > 0.01 && p.y < column(p.xz).x - 0.04 {
            met += share * step;
            wet = max(wet, held.x);
            lit = max(lit, within_shown(p));
        }
        p += dir * step;
    }
    let earth = mineral_earth(1.0 - exp(-met * 1.3), face, wet);
    // Stones and grains of the wall show through.
    let shade = clamp(dot(wall, vec3(0.3, 0.6, 0.1)) / 0.16, 0.55, 1.5);
    let stained = mix(wall, earth.rgb * mix(1.0, shade, 0.5), earth.a);
    return stained * (1.0 + smoothstep(0.0, 0.25, lit) * (0.75 + 0.25 * sin(ambience.moment.x * 4.0)));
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
    let soil = textureSample(grid, grid_sampler, at / extent.xyz);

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
    let lump = textureSample(lumps, grid_sampler, at / extent.xyz);
    // Clay is smooth, red and cracked. Gravel is mostly stones.
    let crack = smoothstep(0.05, 0.0, abs(fbm(face * 3.2, 3) - 0.46)) * 0.5;
    let clay = mix(vec3(0.27, 0.105, 0.052), vec3(0.37, 0.165, 0.085), fbm(face * 1.6, 3)) * (1.0 - crack) * (0.92 + 0.12 * speck);
    let shingle = pebbles(face * 7.0 + 11.0, 0.95) + pebbles(face * 16.0 + 5.0, 0.9) * 0.6;
    let gravel = mix(vec3(0.11, 0.090, 0.070), vec3(0.40, 0.38, 0.34), clamp(shingle, 0.0, 1.0));
    colour = mix(colour, clay, smoothstep(0.25 + ragged * 0.5, 0.75 + ragged * 0.5, lump.x));
    colour = mix(colour, gravel, smoothstep(0.25 + ragged * 0.5, 0.75 + ragged * 0.5, lump.y));
    // The more of a mineral a point holds, the more it stains the soil.
    let held = clamp(soil.yzw, vec3(0.0), vec3(1.0));
    let stained = mineral_earth(vec4(held * held * held, smoothstep(0.3, 0.9, lump.z)), face, soil.x);
    colour = mix(colour, stained.rgb, stained.a);
    colour *= 1.0 + smoothstep(0.0, 0.25, within_shown(at)) * (0.55 + 0.20 * sin(ambience.moment.x * 4.0));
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
        } else if overlay == 4 {
            amount = soil.w;
            tint = ramp(amount, vec3(0.040, 0.040, 0.080), vec3(0.10, 0.14, 0.42), vec3(0.45, 0.20, 0.72), vec3(1.0, 0.62, 0.95));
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
    if overlay == 0 { colour = standing_earth(colour, at, in.position.xy, face); }
    return vec4(colour * mix(1.25, 0.95, ambience.moment.w), 1.0);
}
