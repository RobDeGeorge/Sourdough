// Stars, all in one mesh, a card each. A star is far smaller than a pixel, so
// each is drawn as a soft dot of at least a pixel and a half, dimmer to match:
// drawn at its true size it would blink on and off with every turn of the head.
// Used by src/world/sky.rs, which says what the mesh holds.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::eye_under;
import super::cloud::{on_the_sheet, sharp_at, thickness, hides};

struct Star {
    color: vec4<f32>,  // w how much they twinkle, times the usual
    clouds: vec4<f32>, // as in sky.wesl
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> star: Star;

// Around 1. Three slow waves that never line up, at each star's own pace.
fn flicker(t: f32, own: f32) -> f32 {
    // Those that twinkle more do it quicker too.
    let pace = (0.7 + 0.9 * fract(own * 7.31)) * mix(1.0, 1.4, smoothstep(1.2, 4.0, star.color.w));
    let p = own * 6.2832;
    return 0.46 * sin(t * 1.27 * pace + p * 3.0) + 0.33 * sin(t * 2.93 * pace + p * 11.0) + 0.21 * sin(t * 6.1 * pace + p * 29.0);
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    let dir = normalize(out.world_position.xyz - view.world_position.xyz);
    out.world_normal = -dir;
    out.position = position_world_to_clip(out.world_position.xyz);

    let wide = v.uv_b.x; // radius, as an angle
    let own = v.uv_b.y;
    let pixels = wide * view.clip_from_view[1][1] * 0.5 * view.viewport.w;
    let drawn = max(pixels * 0.6, 0.72);
    // The same light, however many pixels it falls on.
    let dim = min(0.5 * pixels * pixels / (drawn * drawn), 1.0);

    // Low stars shine through more air, and tremble and colour more.
    let low = 1.0 - smoothstep(0.05, 0.75, dir.y);
    let deep = min(mix(0.13, 0.40, low) * (0.35 + 0.65 * fract(own * 13.7)) * star.color.w, 0.95);
    let t = globals.time;
    let shine = max(1.0 + deep * flicker(t, own), 0.0);
    let hue = deep * 0.35 * sin(t * 2.1 * (0.6 + own) + own * 40.0);
    out.color = vec4<f32>(v.color.rgb * vec3<f32>(1.0 + hue, 1.0, 1.0 - hue) * star.color.rgb * dim * shine, 1.0);

    out.uv = v.uv;
    let corner = v.uv * drawn * 2.6;
    out.position = vec4<f32>(out.position.xy + corner * 2.0 / view.viewport.zw * out.position.w, out.position.zw);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    if dir.y <= 0.0 || eye_under(in.world_position.xyz) > 0.0 { discard; }
    // Fades to nothing exactly at the edge of the card.
    let r = dot(in.uv, in.uv);
    let spot = exp(-3.4 * r) * smoothstep(1.0, 0.6, r);
    let cloud = hides(thickness(on_the_sheet(dir, star.clouds), sharp_at(dir)), dir, star.clouds) / 0.88;
    let through = (1.0 - cloud) * (1.0 - cloud);
    // Zero alpha adds to what is behind.
    return vec4<f32>(in.color.rgb * spot * through, 0.0);
}
