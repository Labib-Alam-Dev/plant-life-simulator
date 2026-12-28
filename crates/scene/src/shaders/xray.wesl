//! Roots seen through the soil, as an X-ray would show them.

import package::shaders::ambience::ambience;
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

/// The colour, and how strong it is.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> colour: vec4<f32>;
/// The least radius roots are drawn with, as a share of their distance, 1 for roots that flash, and 1 for roots that show
/// on both sides of the cut.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> traits: vec4<f32>;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, packed.instance_index);
    var at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0)).xyz;
    at += out.world_normal * max(traits.x * distance(at, ambience.eye.xyz) - vertex.uv_b.x, 0.0);
    out.world_position = vec4(at, 1.0);
    out.position = position_world_to_clip(at);
    // Pulled in front of the soil and everything else.
    out.position.z = out.position.w * (0.5 + 0.4 * out.position.z / out.position.w);
    out.uv = vertex.uv;
    out.uv_b = vertex.uv_b;
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in.world_position.xyz;
    // What the cut has laid bare looks like itself.
    let behind = ambience.cut.z - dot(at.xz, ambience.cut.xy);
    let hidden = max(smoothstep(0.0, 0.06, behind), traits.z);
    let far = distance(at, view.world_position);
    // A flash in every beat of the cut's clock, which starts at 1.
    let beat = ambience.cut.w - 1.0;
    let flash = smoothstep(0.0, 0.2, beat) * smoothstep(1.7, 0.9, beat);
    // Only the area being looked at, or a crowded forest would fill the screen. It is centred on the cut, in front of the
    // camera, and reaches further behind the cut than before it.
    let along = abs(dot(at.xz - ambience.eye.xz, vec2(ambience.cut.y, -ambience.cut.x)));
    let area = smoothstep(11.0, 5.0, length(vec2(along, max(behind * 1.6, -behind * 3.0)))) * smoothstep(1.0, 3.0, far);
    let strength = colour.a * hidden * mix(1.0, flash * area, traits.y);
    if strength < 0.01 { discard; }
    // Bright at the edges and hollow in the middle.
    let rim = 1.0 - abs(dot(normalize(in.world_normal), normalize(view.world_position - at)));
    let light = 0.25 + 0.9 * rim * rim;
    return vec4(colour.rgb * light * strength, strength * (0.35 + 0.45 * rim));
}
