// The mist lit up by lamps and by lit windows, once for every point of the picture, when all that is solid has been painted:
// src/world/glow.rs. In the paint itself it was worked out for every blade and leaf, also for those that others then hide.
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, eye_under, lamp_glow, window_shafts};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var depth: texture_depth_2d;

// What `small` has worked out, for `over` only: the light, and how far off what stands there is; 0 where there is none.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var half_size: texture_2d<f32>;

fn place(at: vec2<f32>, near: f32) -> vec3<f32> {
    let across = (at - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let far = view.world_from_clip * vec4<f32>(across, near, 1.0);
    return far.xyz / far.w;
}

fn lit_air(p: vec3<f32>) -> vec3<f32> {
    let eye = view.world_position.xyz;
    let line = p - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    // Against the sky, whose dome and moons stand at 240 m and more (`WIDER` in sky.rs), shafts are seen in fog only.
    let sky = mix(240.0, 1000.0, air.origin.w);
    let shafts = mix(1.0, smoothstep(0.0, 0.1, air.weather.w), smoothstep(sky * 0.7, sky * 0.97, dist));
    let reach = min(dist, 400.0);
    return clamp(lamp_glow(eye, dir, reach) + window_shafts(eye, dir, reach) * shafts, vec3<f32>(0.0), vec3<f32>(60.0));
}

@fragment
fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let near = textureLoad(depth, vec2<i32>(at.xy), 0);
    if near <= 0.0 { discard; }
    let p = place(at.xy, near);
    // An eye in the sea sees water there and no mist, as in `through_air`.
    if eye_under(p) > 0.0 { discard; }
    return vec4<f32>(lit_air(p), 0.0);
}

// One point for four. In turns, as on a chessboard, it goes by the nearest of them and by the farthest, so that at an edge both are there.
@fragment
fn small(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(depth)) - 1;
    var nearest = 0.0;
    var farthest = 2.0;
    for (var i = 0; i < 4; i++) {
        let near = textureLoad(depth, min(cell * 2 + vec2<i32>(i % 2, i / 2), last), 0);
        if near <= 0.0 { continue; }
        nearest = max(nearest, near);
        farthest = min(farthest, near);
    }
    if nearest <= 0.0 { discard; }
    let p = place(vec2<f32>(cell * 2 + 1), select(nearest, farthest, ((cell.x + cell.y) & 1) == 1));
    if eye_under(p) > 0.0 { discard; }
    return vec4<f32>(lit_air(p), max(distance(p, view.world_position.xyz), 0.001));
}

@fragment
fn over(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let near = textureLoad(depth, vec2<i32>(at.xy), 0);
    if near <= 0.0 { discard; }
    let p = place(at.xy, near);
    if eye_under(p) > 0.0 { discard; }
    let dist = distance(p, view.world_position.xyz);
    // So much nearer or farther may it be. Ground seen at a slant goes far from one point to the next, the more the farther off it is.
    let wide = 0.1 + dist * (0.05 + dist * 0.001);
    let back = at.xy * 0.5 - 0.5;
    let cell = floor(back);
    let part = back - cell;
    let last = vec2<i32>(textureDimensions(half_size)) - 1;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let beside = vec2<i32>(i % 2, i / 2);
        let its = textureLoad(half_size, clamp(vec2<i32>(cell) + beside, vec2<i32>(0), last), 0);
        if its.a <= 0.0 { continue; }
        let share = mix(1.0 - part, part, vec2<f32>(beside));
        sum += vec4<f32>(its.rgb, 1.0) * (share.x * share.y * max(1.0 - abs(its.a - dist) / wide, 0.0));
    }
    // None of them stands where this one does: a blade, an edge.
    if sum.a < 0.02 { return vec4<f32>(lit_air(p), 0.0); }
    return vec4<f32>(sum.rgb / sum.a, 0.0);
}
