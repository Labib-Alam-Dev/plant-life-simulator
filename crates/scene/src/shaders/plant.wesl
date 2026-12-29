//! Wood, leaves, roots and undergrowth: swayed by the wind, lit softly from the sky.

import package::shaders::ambience::{ambience, sway, dug_away, bend_normal, snow_on, withered, hash2, noise2, SNOW};
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var detail_sampler: sampler;
/// How deep the bark is, 1 for leaves, 1 for undergrowth, and how much of its own light it gives off.
/// Leaves that turn in autumn have 2 (oak) or 3 (birch) as their second, and 4 more on scenery, which sheds them here.
/// For roots the third is minus the least radius they are drawn with, as a share of their distance.
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> traits: vec4<f32>;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    let flex = vertex.uv_b.x;

    if traits.z > 0.5 {
        // For undergrowth `flex` is the height above the ground. It sinks away around the player's plant, and far off.
        let clear = ambience.clearing;
        let near = distance(at.xz, clear.xz);
        let far = distance(at.xyz, ambience.eye.xyz);
        let keep = smoothstep(clear.w * 0.6, clear.w * 1.7, near) * smoothstep(46.0, 34.0, far);
        // Snow buries the lower part of it.
        at.y -= flex * (1.0 - keep * (1.0 - 0.72 * ambience.year.w)) + 0.06 * step(keep, 0.02);
        at = vec4(at.xyz + sway(at.xyz, flex * 0.8, 0.0), 1.0);
    } else if traits.z < 0.0 {
        // For roots `flex` is the radius. Shadow passes have no normals, and roots need no wider shadows.
@if(!PREPASS_PIPELINE) {
        let least = -traits.z * distance(at.xyz, ambience.eye.xyz);
        at += vec4(mesh_functions::mesh_normal_local_to_world(vertex.normal, packed.instance_index) * max(least - flex, 0.0), 0.0);
}
    } else {
        at = vec4(at.xyz + sway(at.xyz, flex, vertex.uv_b.y), 1.0);
    }

    out.world_position = at;
    out.position = position_world_to_clip(at.xyz);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(!PREPASS_PIPELINE && VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, packed.instance_index);
    return out;
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(vertex: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex;
    if traits.z > 0.5 && dug_away(in.world_position.xyz) { discard; }
    // The alpha of the mesh's colour is how open the place is to the sky.
    let open = in.color.a;
    in.color.a = 1.0;
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);

    let place = in.world_position.xyz;
    let kind = traits.y - 4.0 * step(3.5, traits.y);
    if traits.y > 3.5 && hash2(floor(place.xz * 3.0) + floor(place.y * 3.0) * 7.0) < ambience.year.z * 1.05 { discard; }
    var skin = pbr.material.base_color.rgb;
    if traits.z > 0.5 {
        skin = withered(skin, max(ambience.year.y * 0.45, ambience.year.z * 0.80));
    } else if kind > 1.5 {
        // Every tree, and every twig on it, turns in its own time.
        let own = 0.55 * noise2(place.xz * 0.16 + 9.0) + 0.45 * hash2(floor(place.xz * 2.5) + floor(place.y * 2.5) * 5.0);
        let turned = smoothstep(own * 0.6, own * 0.6 + 0.4, ambience.year.y);
        let light = dot(skin, vec3(0.30, 0.60, 0.10));
        let gold = select(mix(vec3(2.7, 1.25, 0.22), vec3(1.9, 0.72, 0.20), own), mix(vec3(3.0, 2.15, 0.16), vec3(2.8, 1.65, 0.14), own), kind > 2.5);
        skin = mix(skin, light * gold, turned);
        // Young leaves are bright.
        let young = smoothstep(3.6, 3.8, ambience.year.x) + smoothstep(0.7, 0.1, ambience.year.x);
        skin = mix(skin, skin * vec3(1.35, 1.28, 0.75), min(young, 1.0) * 0.7);
    }

    let bump = textureSample(detail, detail_sampler, in.uv);
    let wet = ambience.moment.y;
    if traits.y > 0.5 {
        // Leaves are lit as one soft crown instead of as separate flat cards.
        pbr.world_normal = normalize(in.world_normal);
        pbr.N = pbr.world_normal;
        pbr.material.perceptual_roughness -= wet * 0.12;
        let high = select(0.45 + 0.4 * pbr.N.y, 0.35 + 0.5 * clamp(in.uv_b.x * 5.0, 0.0, 1.0), traits.z > 0.5);
        skin = mix(skin, SNOW * 0.9, snow_on(place, high) * 0.85);
        pbr.material.base_color = vec4(skin, pbr.material.base_color.a);
    } else {
        pbr.N = bend_normal(pbr.N, in.world_position.xyz, in.uv, (bump.xy * 2.0 - 1.0) * traits.x);
        pbr.material.perceptual_roughness = mix(0.95, bump.z, min(traits.x, 1.0)) - wet * 0.35;
        let snowy = select(snow_on(place, pbr.N.y) , 0.0, traits.z < 0.0 || pbr.N.y < 0.1);
        pbr.material.base_color = vec4(mix(skin * (1.0 - wet * 0.35), SNOW, snowy), pbr.material.base_color.a);
    }
    // More light comes from the sky than from the ground.
    pbr.diffuse_occlusion *= open * (0.72 + 0.28 * pbr.N.y);
    pbr.specular_occlusion *= open * open;
    pbr.material.emissive = vec4(pbr.material.base_color.rgb * traits.w, 0.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
