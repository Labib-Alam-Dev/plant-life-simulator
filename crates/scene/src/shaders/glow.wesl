//! Soft light for markers. It sways with the plants.

import package::shaders::ambience::{ambience, sway, fbm};
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> colour: vec4<f32>;
/// 1 to light the outline of a solid shape, 0 to use the mesh's own fading. The second is 2 for what shows through soil, and
/// 1 where the mesh's second coordinate says so.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> outline: vec4<f32>;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    out.world_position = vec4(at.xyz + sway(at.xyz, vertex.uv_b.x, 0.0), 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, packed.instance_index);
    out.uv = vertex.uv;
    out.uv_b = vertex.uv_b;
    out.color = vertex.color;
    if outline.y + vertex.uv_b.y > 1.5 && ambience.eye.w > 0.5 {
        // Pulled in front of everything, and dimmer where soil lies before it.
        out.position.z = out.position.w * (0.5 + 0.4 * out.position.z / out.position.w);
        if dot(at.xz, ambience.cut.xy) < ambience.cut.z - 0.12 { out.color.a *= 0.45; }
    }
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let pulse = 0.82 + 0.18 * sin(ambience.moment.x * 2.2);
    let v = normalize(view.world_position - in.world_position.xyz);
    let rim = pow(1.0 - abs(dot(normalize(in.world_normal), v)), 1.6) * 0.85 + 0.15;
    let strength = colour.a * clamp(in.color.a, 0.0, 1.0) * mix(1.0, rim, outline.x) * pulse;
    // Dimmer in the dark, where any light stands out.
    let day = smoothstep(0.0, 0.35, ambience.sun.y) * (1.0 - ambience.sun.w * 0.5);
    let shown = colour.rgb * clamp(in.color.rgb, vec3(0.0), vec3(1.0)) * strength * mix(0.45, 1.0, day);
    // By day, light alone would drown in the bright ground, so markers also cover what is behind them.
    return vec4(shown, clamp(strength * 0.9, 0.0, 0.92) * day);
}
