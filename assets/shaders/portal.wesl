// An opening onto somewhere else (note 56): what the eye behind the other portal sees, and round it a rim of light
// that never stands still. src/world/see_through.rs draws the picture and lays this sheet on the wall.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::noise2;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rim: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var seen: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var seen_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // 1 at the rim; the sheet is a quarter larger than the opening.
    let p = (in.uv - 0.5) * 2.0 * 1.25;
    let t = globals.time;
    let turn = atan2(p.y, p.x);
    let round = vec2<f32>(cos(turn), sin(turn));
    // Tongues of light run along the rim, two ways at once.
    let licks = noise2(round * 3.0 + vec2<f32>(t * 0.9, -t * 0.7)) * 0.6 + noise2(round * 8.0 - vec2<f32>(t * 1.6, t * 1.1)) * 0.4;
    let r = length(p) + (licks - 0.5) * 0.05;
    let inside = 1.0 - smoothstep(0.955, 0.985, r);
    let band = exp(-pow((r - 0.975) / 0.030, 2.0));
    let glow = exp(-max(r - 0.97, 0.0) / 0.055) * step(0.97, r) * (1.0 - smoothstep(1.08, 1.24, r));

    let at = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let there = textureSampleLevel(seen, seen_sampler, at, 0.0).rgb;
    // Alone it leads nowhere: a slow whirl of its own colour.
    let whirl = noise2(vec2<f32>(turn * 1.3 + r * 4.0 - t * 0.6, r * 5.0 + t * 0.4));
    let alone = rim.rgb * (0.10 + 0.55 * whirl * r * r);
    let light = rim.rgb * (band * (2.6 + 2.0 * licks) + glow * 0.9) + vec3<f32>(1.0) * band * band * 0.8;
    let color = mix(alone, there, rim.w) * inside + light;
    return vec4<f32>(color, clamp(inside + band * 0.8, 0.0, 1.0));
}
