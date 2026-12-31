// The tent's opening (note 132): what the eye on the other side sees, dot for dot, and nothing else. src/world/big_tent.rs draws it.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var seen: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var seen_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    return vec4<f32>(textureSampleLevel(seen, seen_sampler, at, 0.0).rgb, 1.0);
}
