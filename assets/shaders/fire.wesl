// Flames on a flat card that turns to face you. Used by src/world/fire.rs.
// Made to match reference/campfire and the owner's own fire by the lake: one
// narrow column of small curling sheets, with holes, torn to scraps at the top.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::no_sea_between;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fire: vec4<f32>; // x: its own beat, y: brightness, z: 1 for a lamp wick, else minus its height in metres, w: its width

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if no_sea_between(in.world_position.xyz, view.world_position.xyz) == 0.0 { discard; }
    let t = globals.time + fire.x;
    let up = 1.0 - in.uv.y;
    let x = (in.uv.x - 0.5) * 2.0;
    if fire.z > 0.5 {
        // A lamp flame hardly moves: a bright leaf over a dark wick, blue at the root.
        let sway = (noise(vec2<f32>(t * 1.3, fire.x)) - 0.5) * 0.30 * up;
        let tall = 0.90 + (noise(vec2<f32>(t * 2.7, fire.x + 9.0)) - 0.5) * 0.12;
        let h = up / tall;
        let wide = 0.62 * pow(max(h, 0.0), 0.42) * pow(max(1.0 - h, 0.0), 0.72) * 1.45;
        let d = abs(x + sway) / max(wide, 0.001);
        let a = (1.0 - smoothstep(0.72, 1.0, d)) * step(h, 1.0);
        if a < 0.004 { discard; }
        let core = 1.0 - smoothstep(0.0, 0.9, d);
        var c = mix(vec3<f32>(3.2, 1.05, 0.16), vec3<f32>(5.6, 3.9, 1.7), core * smoothstep(0.10, 0.40, h));
        c = mix(vec3<f32>(0.25, 0.35, 1.1), c, smoothstep(0.04, 0.24, h));
        return vec4<f32>(c * a, a * 0.8);
    }
    // In metres from here on, so big flames and small ones have the same grain.
    let wide = fire.w;
    let tall = -fire.z;
    let b = fire.x;
    let at = vec2<f32>(x * wide, up * tall) * 1.4;
    // The gas climbs in slow curls, and those in quick small ones.
    let slow = vec2<f32>(noise(vec2<f32>(at.x * 2.2 + b, at.y * 2.0 - t * 1.7)), noise(vec2<f32>(at.x * 2.4 - b + 7.0, at.y * 2.2 - t * 2.1))) - 0.5;
    let p = at + slow * vec2<f32>(0.80 * smoothstep(0.0, 0.7, up), 0.44);
    let quick = vec2<f32>(noise(vec2<f32>(p.x * 6.5 + b, p.y * 4.6 - t * 3.6)), noise(vec2<f32>(p.x * 6.0 - b + 3.0, p.y * 5.0 - t * 3.9))) - 0.5;
    let q = p + quick * vec2<f32>(0.26 * smoothstep(0.0, 0.25, up), 0.24);
    // Flame is a sheet: it burns where gas meets air, and is clear between.
    let r = 1.0 - abs(2.0 * noise(vec2<f32>(q.x * 5.2 + b * 3.0, q.y * 2.3 - t * 3.0)) - 1.0);
    let r2 = 1.0 - abs(2.0 * noise(vec2<f32>(q.x * 11.0 + b, q.y * 4.6 - t * 4.6)) - 1.0);
    // Wide over the wood, drawn together above it, leaning a little downwind.
    let girth = (1.0 - 0.62 * smoothstep(0.02, 0.55, up)) * wide * 1.12;
    let body = 1.0 - abs(p.x + up * up * 0.14) / max(girth, 0.02);
    let fuel = min(body, 0.55) * 1.15 - 0.06 - up * 0.50 - 0.85 * smoothstep(0.62, 1.0, up);
    let f = fuel + (r - 0.66) * 1.15 + (r2 - 0.6) * 0.75;
    // Crisp at the edge; out of the wood it comes without a hem.
    let a = smoothstep(0.0, 0.10, f) * (1.0 - 0.75 * smoothstep(0.08, 0.45, f) * (1.0 - r * r2))
        * smoothstep(0.0, 0.16, up + (r2 - 0.5) * 0.10 - x * x * 0.06) * smoothstep(1.0, 0.93, up) * smoothstep(1.0, 0.92, abs(x));
    if a < 0.004 { discard; }
    let heat = clamp(f, 0.0, 1.0);
    var c = mix(vec3<f32>(1.25, 0.15, 0.008), vec3<f32>(2.1, 0.58, 0.035), smoothstep(0.02, 0.34, heat));
    c = mix(c, vec3<f32>(2.9, 1.50, 0.24), smoothstep(0.36, 1.0, heat + (r2 - 0.5) * 0.45));
    // Burning gas mostly adds light; only the thick heart hides what is behind.
    return vec4<f32>(c * fire.y * a, a * 0.35);
}
