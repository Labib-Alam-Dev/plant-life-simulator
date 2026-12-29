//! The ground: soil and plant cover blended by habitat, with rain, puddles and the soil cut.

import package::shaders::ambience::{ambience, dug_away, fbm, noise2, hash2, sky_colour, withered, SNOW};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colours: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var details: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var tiles: sampler;

struct Surface {
    colour: vec3<f32>,
    slope: vec2<f32>,
    rough: f32,
    height: f32,
    weight: f32,
}

struct Spot {
    at: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    /// Swaps between two layouts of each tile so that repeats don't show.
    swap: f32,
}

/// Adds one layer, weighted so that its high parts poke through its neighbours.
fn lay(sum: Surface, layer: i32, weight: f32, spot: Spot) -> Surface {
    if weight < 0.01 { return sum; }
    let size = 1.0 / 1.9;
    let turned = mat2x2(0.62, 0.785, -0.785, 0.62) * 0.71;
    let a = spot.at * size;
    let b = turned * spot.at * size + vec2(0.37, 0.61);
    let ca = textureSampleGrad(colours, tiles, a, layer, spot.dx * size, spot.dy * size);
    let cb = textureSampleGrad(colours, tiles, b, layer, turned * spot.dx * size, turned * spot.dy * size);
    let da = textureSampleGrad(details, tiles, a, layer, spot.dx * size, spot.dy * size);
    let db = textureSampleGrad(details, tiles, b, layer, turned * spot.dx * size, turned * spot.dy * size);
    let k = smoothstep(0.35, 0.65, spot.swap + (cb.a - ca.a) * 0.5);
    let c = mix(ca, cb, k);
    let d = mix(da, vec4((transpose(turned) * (db.xy * 2.0 - 1.0)) * 0.7 + 0.5, db.zw), k);
    let w = weight * weight * (0.12 + c.a * c.a);
    var out = sum;
    out.colour += c.rgb * w;
    out.slope += (d.xy * 2.0 - 1.0) * w;
    out.rough += d.z * w;
    out.height += c.a * w;
    out.weight += w;
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let at = in.world_position.xyz;
    if dug_away(at) { discard; }
    var pbr = pbr_input_from_standard_material(in, is_front);
    let far = distance(at, ambience.eye.xyz);

    // The mesh's colour holds the share of loam, sand and peat, and the depth of standing water.
    let ragged = (fbm(at.xz * 0.9, 4) - 0.47) * 0.55;
    var zone = max(in.color.rgb + in.color.rgb * (1.0 - in.color.rgb) * ragged * vec3(3.0, -3.0, 3.0), vec3(0.0));
    zone /= max(zone.x + zone.y + zone.z, 0.001);
    let patchy = fbm(at.xz * 0.23 + 7.0, 4);
    let fine = fbm(at.xz * 1.7 + 31.0, 3);
    let litter = smoothstep(0.38, 0.58, patchy * 0.75 + fine * 0.32);
    let mossy = smoothstep(0.36, 0.56, patchy * 0.55 + fine * 0.5);

    var spot: Spot;
    spot.at = at.xz;
    spot.dx = dpdx(at.xz);
    spot.dy = dpdy(at.xz);
    spot.swap = noise2(at.xz * 0.8 + 3.7);
    var sum: Surface;
    sum = lay(sum, 0, zone.x * (1.0 - litter), spot);
    sum = lay(sum, 1, zone.x * litter, spot);
    sum = lay(sum, 2, zone.y, spot);
    sum = lay(sum, 3, zone.z * (1.0 - mossy), spot);
    sum = lay(sum, 4, zone.z * mossy + zone.y * smoothstep(0.62, 0.72, patchy + fine * 0.2) * 0.6, spot);
    let scale = 1.0 / max(sum.weight, 0.0001);
    var colour = sum.colour * scale;
    var rough = sum.rough * scale;
    let height = sum.height * scale;
    var slope = sum.slope * scale;

    // Broad patches of lighter and darker ground.
    colour *= 0.72 + 0.56 * fbm(at.xz * 0.11 + 50.0, 3) * 1.15;

    // Beyond the edge the ground turns into wooded hills.
    let wooded = in.uv.x;
    let crowns = fbm(at.xz * 0.16, 4);
    colour = mix(colour, mix(vec3(0.018, 0.040, 0.012), vec3(0.065, 0.105, 0.028), smoothstep(0.3, 0.65, crowns)), wooded);
    slope *= 1.0 - smoothstep(25.0, 60.0, far) * 0.6;

    // Grass and moss wither in autumn, and leaves lie under the trees until snow and rain take them.
    let green = smoothstep(0.0, 0.035, colour.g - max(colour.r, colour.b) * 0.92);
    let asleep = ambience.year.z;
    colour = withered(colour, max(green * 0.85, 0.35 * wooded) * max(ambience.year.y * 0.4, asleep));
    let fallen = smoothstep(2.15, 2.75, ambience.year.x) * smoothstep(3.7, 3.1, ambience.year.x) * (1.0 - wooded) * (1.0 - zone.y * 0.9);
    if fallen > 0.0 {
        let p = at.xz * 13.0 + vec2(noise2(at.xz * 7.0), noise2(at.zx * 7.0 + 5.0)) * 1.4;
        let leaf = hash2(floor(p));
        let shape = smoothstep(0.48, 0.34, distance(fract(p), vec2(0.5)));
        let there = step(leaf, fallen * (0.18 + 0.55 * smoothstep(0.35, 0.65, patchy))) * shape;
        let gold = mix(mix(vec3(0.42, 0.17, 0.035), vec3(0.55, 0.28, 0.05), hash2(floor(p) + 3.0)), vec3(0.52, 0.34, 0.05), zone.z);
        colour = mix(colour, gold * (0.6 + 0.6 * hash2(floor(p) + 8.0)), there * smoothstep(38.0, 14.0, far) * 0.9);
        colour = mix(colour, gold * 0.8, fallen * 0.22 * smoothstep(10.0, 36.0, far));
    }

    // Rain darkens the ground, and water gathers in the low places of the bog.
    let wet = ambience.moment.y;
    let damp = clamp(wet * 0.9 + zone.z * 0.35, 0.0, 1.0);
    colour *= 1.0 - damp * 0.42;
    rough = mix(rough, 0.42, damp * 0.7);
    let hollow = zone.z * zone.z * (0.41 + wet * 0.13) - fbm(at.xz * 0.55 + 90.0, 3) - height * 0.10 + in.color.a;
    let water = smoothstep(0.085, 0.125, hollow) * (1.0 - wooded);

    let n = normalize(in.world_normal);
    var normal = normalize(n + vec3(slope.x, 0.0, slope.y) * 0.85);
    if water > 0.0 {
        let t = ambience.moment.x;
        let ripple = vec2(noise2(at.xz * 9.0 + t * 0.7) - 0.5, noise2(at.zx * 9.0 - t * 0.6) - 0.5)
            * (0.03 + ambience.moment.z * 0.10 + ambience.wind.z * 0.004) * smoothstep(22.0, 4.0, far);
        normal = normalize(mix(normal, vec3(ripple.x, 1.0, ripple.y), water));
        colour = mix(colour, vec3(0.012, 0.010, 0.006), water);
        rough = mix(rough, 0.06, water);
        let mirror = reflect(-pbr.V, normal);
        let shiny = 0.03 + 0.97 * pow(1.0 - max(dot(normal, pbr.V), 0.0), 5.0);
// Low in the sky, the water mirrors dark trees instead.
        let open = mix(0.35, 1.0, smoothstep(0.08, 0.50, abs(mirror.y))) * mix(1.0, 0.7, ambience.sun.w);
        pbr.material.emissive = vec4(sky_colour(vec3(mirror.x, abs(mirror.y), mirror.z)) * min(shiny * 1.8, 0.7) * open * water, 0.0);
    }

    // Ice first, then snow on top of it.
    let ice = water * ambience.fall.z;
    if ice > 0.0 {
        let crack = smoothstep(0.02, 0.0, abs(fbm(at.xz * 2.3 + 11.0, 4) - 0.47));
        colour = mix(colour, vec3(0.30, 0.38, 0.43) + 0.25 * crack, ice * 0.75);
        rough = mix(rough, 0.22, ice);
        normal = normalize(mix(normal, vec3(0.0, 1.0, 0.0), ice));
        pbr.material.emissive *= 1.0 - ice * 0.7;
    }
    let lying = ambience.year.w;
    var snow = 0.0;
    if lying > 0.0 {
        // It gathers in the hollows first and melts from the bumps.
        let deep = lying * 1.45 - 0.30 * height - 0.55 * fbm(at.xz * 0.7 + 60.0, 4) - 0.35 * (1.0 - n.y);
        snow = smoothstep(0.02, 0.22, deep) * (1.0 - water * (1.0 - ambience.fall.z)) * mix(1.0, 0.75, wooded * smoothstep(0.35, 0.6, crowns));
        let soft = fbm(at.xz * 1.6 + 20.0, 3);
        colour = mix(colour, SNOW * (0.93 + 0.12 * soft), snow);
        let dune = vec2(noise2(at.xz * 2.2) - 0.5, noise2(at.zx * 2.2 + 9.0) - 0.5) * 0.22;
        normal = normalize(mix(normal, normalize(n + vec3(dune.x, 0.0, dune.y)), snow));
        rough = mix(rough, 0.72, snow);
        pbr.material.emissive *= 1.0 - snow;
    }

    pbr.N = normal;
    pbr.material.base_color = vec4(colour, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.05, 1.0);
    pbr.material.reflectance = vec3(0.25 + 0.25 * damp);
    // The water already mirrors the sky, so ambient light must not shine on it again.
    pbr.diffuse_occlusion *= mix(0.55 + 0.6 * smoothstep(0.1, 0.7, height), 1.0, snow) * (1.0 - water * (1.0 - max(ambience.fall.z, snow)));
    pbr.specular_occlusion *= 1.0 - water;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
