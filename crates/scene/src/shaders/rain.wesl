//! Falling rain, hail and snow, in a box that moves with the camera: thin streaks, small white ones, or flakes.

import package::shaders::ambience::ambience;
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

const BOX: vec3<f32> = vec3(18.0, 11.0, 18.0);

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
    // Each streak keeps a random place in the box, and the box repeats through the world.
    let seed = vertex.position;
    let snows = ambience.fall.x > ambience.moment.z;
    let hail = !snows && ambience.fall.y > 0.3 && fract(seed.y * 9.7) < 0.35;
    let speed = select(8.5 + seed.x * 2.0, 1.1 + seed.x * 0.5, snows);
    let fall = vec3(ambience.wind.x * ambience.wind.z * 0.55, -speed, ambience.wind.y * ambience.wind.z * 0.55);
    let eye = view.world_position;
    let drift = vec3(ambience.wind.x, 0.0, ambience.wind.y) * ambience.wind.w * 0.3;
    var place = seed * BOX + vec3(drift.x, fall.y * ambience.moment.x, drift.z);
    if snows {
        let t = ambience.moment.x;
        place += vec3(sin(t * 0.9 + seed.y * 40.0), 0.0, cos(t * 0.7 + seed.x * 40.0)) * 0.35;
    }
    let at = eye + (fract((place - eye) / BOX + 0.5) - 0.5) * BOX;
    let dir = normalize(fall);
    let side = normalize(cross(dir, at - eye));
    let far = distance(at, eye);
    let long = 0.20 + 0.16 * ambience.moment.z;
    var corner = at + dir * long * (vertex.uv.y - 0.5) + side * (vertex.uv.x - 0.5) * (0.0022 + far * 0.0007);
    if snows || hail {
        // Round, and turned to the camera.
        let ahead = normalize(at - eye);
        let right = normalize(cross(ahead, vec3(0.0, 1.0, 0.0)));
        let size = select(0.010 + far * 0.0016, 0.012 + 0.014 * seed.z + far * 0.0034, snows);
        corner = at + (right * (vertex.uv.x - 0.5) + cross(right, ahead) * (vertex.uv.y - 0.5) * select(2.5, 1.0, snows)) * size;
    }
    out.world_position = vec4(corner, 1.0);
    out.position = position_world_to_clip(corner);
    out.uv = vertex.uv;
    out.world_normal = vec3(0.0, 1.0, 0.0);
    // Fewer streaks in light rain, and none right in front of the lens.
    let shown = step(fract(seed.x * 7.13 + seed.z * 3.7), max(ambience.moment.z, ambience.fall.x) * 1.1);
    out.uv_b = vec2(select(0.0, 1.0, snows || hail), 0.0);
    out.color = vec4(shown * smoothstep(0.4, 1.2, far) * smoothstep(9.5, 6.0, far));
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let soft = (1.0 - abs(in.uv.x * 2.0 - 1.0)) * smoothstep(0.0, 0.35, in.uv.y) * smoothstep(1.0, 0.6, in.uv.y);
    let light = ambience.horizon.rgb * 0.75 + vec3(0.03);
    if in.uv_b.x > 0.5 {
        let round = smoothstep(0.5, 0.15, distance(in.uv, vec2(0.5)));
        return vec4(ambience.horizon.rgb * 1.75 + vec3(0.10), in.color.a * round * 0.95);
    }
    return vec4(light, in.color.a * soft * 0.30);
}
