// The mist lit up by lamps and by lit windows, once for every point of the picture, when all that is solid has been painted:
// src/world/glow.rs. In the paint itself it was worked out for every blade and leaf, also for those that others then hide.
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, eye_under, lamp_glow, window_shafts};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var depth: texture_depth_2d;

@fragment
fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let near = textureLoad(depth, vec2<i32>(at.xy), 0);
    if near <= 0.0 { discard; }
    let across = (at.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let far = view.world_from_clip * vec4<f32>(across, near, 1.0);
    let p = far.xyz / far.w;
    // An eye in the sea sees water there and no mist, as in `through_air`.
    if eye_under(p) > 0.0 { discard; }
    let eye = view.world_position.xyz;
    let line = p - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    // Against the sky, whose dome and moons stand at 240 m and more (`WIDER` in sky.rs), shafts are seen in fog only.
    let sky = mix(240.0, 1000.0, air.origin.w);
    let shafts = mix(1.0, smoothstep(0.0, 0.1, air.weather.w), smoothstep(sky * 0.7, sky * 0.97, dist));
    let reach = min(dist, 400.0);
    return vec4<f32>(clamp(lamp_glow(eye, dir, reach) + window_shafts(eye, dir, reach) * shafts, vec3<f32>(0.0), vec3<f32>(60.0)), 0.0);
}
