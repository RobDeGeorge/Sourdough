// An old looking glass: what the eye behind it sees, a little dull, and blind round the edge. src/world/mirror.rs.

import bevy_pbr::render::forward_io::VertexOutput;
import super::air::noise2;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pane: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var seen: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var seen_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * pane.xy;
    // Poured by hand: it is not quite flat.
    let bent = vec2<f32>(noise2(p * 9.0), noise2(p * 9.0 + 31.0)) * 0.0022;
    // The eye behind it sees the pane from the other side.
    let at = vec2<f32>(1.0 - in.uv.x, in.uv.y) + bent;
    let there = textureSampleLevel(seen, seen_sampler, at, 0.0).rgb;
    let side = pane.xy * 0.5 - abs(p);
    let edge = min(side.x, side.y);
    // Damp has crept in from the frame.
    let crept = 0.006 + 0.007 * noise2(p * 38.0) + 0.005 * noise2(p * 120.0);
    let blind = 1.0 - smoothstep(crept - 0.006, crept + 0.012, edge);
    let color = there * vec3<f32>(0.84, 0.885, 0.865) * (1.0 - 0.72 * blind);
    return vec4<f32>(color, pane.z);
}
