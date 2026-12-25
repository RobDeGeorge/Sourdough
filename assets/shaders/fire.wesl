// A flame on a flat card that turns to face you. Used by src/world/fire.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fire: vec4<f32>; // x: its own beat, y: brightness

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
    let t = globals.time * 1.15 + fire.x;
    let up = 1.0 - in.uv.y;
    var x = (in.uv.x - 0.5) * 2.0;
    // Tongues climb, swaying more the higher they get, blown a little downwind.
    x += (noise(vec2<f32>(up * 2.2 - t * 1.6, t * 0.4)) - 0.5) * 0.9 * up - up * up * 0.16;
    let lick = noise(vec2<f32>(x * 2.6 + fire.x, up * 2.4 - t * 2.3)) * 0.65
        + noise(vec2<f32>(x * 5.5, up * 5.0 - t * 3.7)) * 0.35;
    // Broad at the root, drawn to points above.
    let body = (1.0 - abs(x) * (1.05 + up * 1.5)) * smoothstep(0.0, 0.10, up + 0.05);
    let heat = body - up * 0.80 + (lick - 0.45) * (0.45 + up * 1.15);

    // Three flat tones, like cut paper: ember red, orange, pale heart.
    let outer = smoothstep(0.02, 0.07, heat);
    let middle = smoothstep(0.24, 0.29, heat);
    let heart = smoothstep(0.50, 0.55, heat);
    var c = vec3<f32>(1.30, 0.20, 0.035);
    c = mix(c, vec3<f32>(2.30, 0.72, 0.10), middle);
    c = mix(c, vec3<f32>(3.00, 1.75, 0.62), heart);
    let a = outer * (0.60 + 0.35 * middle);
    if a < 0.004 { discard; }
    // Mostly laid over, partly added: it glows but is never see-through grey.
    return vec4<f32>(c * fire.y * a, a * 0.55);
}
