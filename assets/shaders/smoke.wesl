// Puffs, sparks and drops, all on cards. Used by src/world/smoke.rs, which
// says what the UVs and colours hold.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> unused: vec4<f32>;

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
    let own = floor(in.uv.x * 0.5);
    let what = floor(in.uv.y * 0.5 + 0.001);
    let q = vec2<f32>(in.uv.x - own * 2.0, in.uv.y - what * 2.0) * 2.0 - 1.0;
    let r = length(q);
    let color = in.color;
    if what < 0.5 {
        // Billows: a ball of air with ragged, curling edges.
        let n = noise(q * 1.6 + own * 7.3) * 0.6 + noise(q * 3.7 + own * 3.1) * 0.28 + noise(q * 8.0 - own) * 0.12;
        let body = smoothstep(1.0, 0.15, r + (n - 0.5) * 0.9) * smoothstep(1.0, 0.75, r);
        // Do not fill the whole view when you walk into it.
        let near = smoothstep(0.3, 1.6, distance(in.world_position.xyz, view.world_position.xyz));
        let a = body * color.a * near * (0.6 + 0.8 * n);
        return vec4<f32>(color.rgb * (0.75 + 0.5 * n) * a, a);
    }
    let dot_shape = smoothstep(1.0, 0.2, r);
    if what < 1.5 { return vec4<f32>(color.rgb * dot_shape, 0.0); }
    if what > 2.5 {
        // A firefly: a hot point in a soft halo.
        let halo = max(1.0 - r, 0.0);
        return vec4<f32>(color.rgb * (halo * halo * 0.35 + 5.0 * smoothstep(0.26, 0.08, r)), 0.0);
    }
    return vec4<f32>(color.rgb * dot_shape * color.a, dot_shape * color.a * 0.6);
}
