// Flames on a flat card that turns to face you. Used by src/world/fire.rs.
// Made to match reference/campfire: ragged tongues that tear off at the top.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fire: vec4<f32>; // x: its own beat, y: brightness, z: 1 for a lamp wick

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
    let t = globals.time + fire.x;
    let up = 1.0 - in.uv.y;
    var x = (in.uv.x - 0.5) * 2.0;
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
    // Hot gas curls as it climbs, and leans a little downwind.
    let curl = noise(vec2<f32>(x * 1.7 + fire.x, up * 2.3 - t * 1.9)) - 0.5;
    x += curl * 0.75 * up - up * up * 0.12;
    let y = up + (noise(vec2<f32>(x * 3.1 - fire.x, up * 2.0 - t * 1.4)) - 0.5) * 0.22;

    let n = noise(vec2<f32>(x * 2.7 + fire.x * 3.0, y * 1.7 - t * 2.1)) * 0.56
        + noise(vec2<f32>(x * 6.1 - fire.x, y * 3.6 - t * 3.9)) * 0.30
        + noise(vec2<f32>(x * 13.0, y * 7.5 - t * 6.3)) * 0.14;
    // Fuel runs out upwards and towards the sides.
    let heat = n * 1.55 + 0.16 - pow(max(up, 0.0), 0.8) * 1.18 - x * x * (0.75 + up * 0.9);
    let edge = smoothstep(0.0, 0.10, in.uv.x) * smoothstep(1.0, 0.90, in.uv.x) * smoothstep(1.0, 0.86, up)
        // Rises out of the wood: no hard hem.
        * smoothstep(0.0, 0.34, up - x * x * 0.30 + n * 0.10);
    let a = smoothstep(0.02, 0.30, heat) * edge;
    if a < 0.004 { discard; }
    var c = mix(vec3<f32>(0.95, 0.10, 0.012), vec3<f32>(2.2, 0.62, 0.07), smoothstep(0.05, 0.34, heat));
    c = mix(c, vec3<f32>(3.1, 1.75, 0.55), smoothstep(0.36, 0.78, heat));
    // Burning gas mostly adds light; only the thick heart hides what is behind.
    return vec4<f32>(c * fire.y * a, a * 0.35);
}
