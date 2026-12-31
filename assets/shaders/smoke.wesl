// Puffs, sparks and drops, all on cards. Used by src/world/smoke.rs, which
// says what the UVs and colours hold.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::over_the_sea;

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
    // Light in rgb, how much it hides in a: both go together.
    let seen = over_the_sea(in.world_position.xyz, view.world_position.xyz);
    if seen <= 0.0 { discard; }
    let color = in.color * vec4<f32>(1.0, 1.0, 1.0, seen);
    if what < 0.5 {
        // Billows: lumps within lumps, folded over, turning slowly as they go.
        let turn = own * 0.7 + globals.time * (hash(vec2<f32>(own, 3.0)) - 0.5) * 0.5;
        let c = cos(turn);
        let s = sin(turn);
        let w = vec2<f32>(q.x * c - q.y * s, q.x * s + q.y * c) + own * 7.3;
        let fold = vec2<f32>(noise(w * 1.3 + globals.time * 0.11), noise(w * 1.3 + 31.0 - globals.time * 0.09)) - 0.5;
        let v = w + fold * 0.9;
        let lump = noise(v * 1.7) * 0.55 + noise(v * 3.9) * 0.28;
        let n = lump + noise(v * 9.0) * 0.17;
        let body = smoothstep(1.0, 0.15, r + (n - 0.5) * 1.1) * smoothstep(1.0, 0.75, r);
        // Tops of the lumps catch the sky.
        let shade = 0.72 + 0.30 * q.y + 0.55 * (lump - 0.41);
        // Do not fill the whole view when you walk into it.
        let near = smoothstep(0.3, 1.6, distance(in.world_position.xyz, view.world_position.xyz));
        var a = body * color.a * near * (0.6 + 0.8 * n);
        @if(VERTEX_UVS_B) {
            // Mist over a pond thins out down to the water. From below the water it is not seen.
            a *= smoothstep(0.02, 0.38, in.world_position.y - in.uv_b.x + (n - 0.5) * 0.25) * step(in.uv_b.x, view.world_position.y);
        }
        return vec4<f32>(color.rgb * max(shade, 0.35) * a, a);
    }
    if what > 4.5 {
        // Foam lies on the water: it stays where it is while the line it belongs to moves on, and thins by tearing.
        let place = in.world_position.xz;
        let side = in.uv.x * 2.0 - 1.0;
        // Its edges are torn: they wander in and out by up to half its width.
        let ragged = abs(side) + (noise(place * 3.3 + 9.0) - 0.5) * 0.7 + (noise(place * 11.0) - 0.5) * 0.45;
        let much = color.a * (1.0 - smoothstep(0.15, 0.85, ragged)) * (1.0 - smoothstep(0.8, 1.0, abs(side)));
        let clumps = noise(place * 2.3) * 0.38 + noise(place * 6.1 + 4.0) * 0.32 + noise(place * 17.0) * 0.18 + noise(place * 41.0) * 0.12;
        let hole = 0.68 - 0.36 * much;
        let a = smoothstep(hole, hole + 0.17, clumps) * min(much * 2.5, 1.0) * 0.62;
        return vec4<f32>(color.rgb * (0.80 + 0.35 * clumps) * a, a);
    }
    if what > 3.5 {
        // Droplets by the hundred, torn along their way: threads and specks, and no rim to be seen.
        let w = q * vec2<f32>(3.4, 1.5) + own * 7.3;
        let shred = noise(w) * 0.45 + noise(w * vec2<f32>(2.9, 1.9) + 11.0) * 0.33 + noise(w * vec2<f32>(7.0, 4.6)) * 0.22;
        let soft = max(1.0 - r * r, 0.0);
        let a = smoothstep(0.42, 0.72, shred + 0.20 * soft - 0.10) * soft * color.a;
        return vec4<f32>(color.rgb * a, a);
    }
    let dot_shape = smoothstep(1.0, 0.2, r);
    if what < 1.5 { return vec4<f32>(color.rgb * dot_shape * seen, 0.0); }
    if what > 2.5 {
        // A firefly: a hot point in a soft halo.
        let halo = max(1.0 - r, 0.0);
        return vec4<f32>(color.rgb * (halo * halo * 0.35 + 5.0 * smoothstep(0.26, 0.08, r)) * seen, 0.0);
    }
    return vec4<f32>(color.rgb * dot_shape * color.a, dot_shape * color.a * 0.6);
}
