// Rain: every drop is a card that falls round and round in a box about the eye, and is not
// drawn under anything. src/world/rain.rs says what the mesh holds: a place in the box, and in
// `uv` which corner this is; its y has 10 more for each sort: single drops close by, thinner
// ones behind, strands of several further off, and splashes.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::{air, hash2, noise2};

// `Falling` in src/world/rain.rs.
struct Falling {
    falls: vec4<f32>,             // wind x and z, height of the sea, how much
    blown: vec4<f32>,             // how far the wind had carried it, x and z, and when
    fire: vec4<f32>,              // the camp's fire, which is not among the lamps: where, and how much red it gives
    cover: array<vec4<f32>, 512>, // how high the first thing under the sky stands, spot by spot: half a metre each, then coarser
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Falling;

// The first thing under the sky there: ground, roof or sea.
fn lands_at(p: vec2<f32>, coarse: bool) -> f32 {
    let spot = vec2<i32>(floor(p / select(0.5, 1.75, coarse)));
    let place = ((spot % 32) + 32) % 32;
    let i = place.x + place.y * 32 + select(0, 1024, coarse);
    return max(rain.cover[i / 4][i % 4], rain.falls.z);
}

fn round_the_eye(at: vec3<f32>, eye: vec3<f32>, box: vec3<f32>) -> vec3<f32> {
    let off = at - eye;
    return eye + off - floor(off / box + 0.5) * box;
}

// A drop shows the whole sky, small and upside down; and it lights up by a lamp.
fn shine(p: vec3<f32>) -> vec3<f32> {
    // By night too it is pale, a little blue; only what falls close by a lamp takes its colour.
    var c = (air.sky[0].rgb * 0.50 + air.sky[1].rgb * 0.50) * 1.15 + vec3<f32>(0.010, 0.012, 0.016);
    for (var i = 0; i < 24; i++) {
        let tint = air.lamp_colors[i];
        if tint.w == 0.0 { break; }
        let to = air.lamps[i].xyz - p;
        let d2 = dot(to, to) + 0.6;
        c += tint.rgb * air.lamps[i].w * 0.20 / d2 * (1.0 - smoothstep(4.0, 30.0, d2));
        // By a fire or a strong lamp every drop that falls through its light is a spark.
        c += min(air.lamp_lights[i].rgb * view.exposure * 2.2 / d2, vec3<f32>(1.2)) * (1.0 - smoothstep(2.0, 24.0, d2));
    }
    let to = rain.fire.xyz - p;
    let d2 = dot(to, to) + 0.6;
    c += min(vec3<f32>(1.0, 0.50, 0.17) * rain.fire.w * view.exposure * 2.2 / d2, vec3<f32>(1.2)) * (1.0 - smoothstep(2.0, 24.0, d2));
    return c;
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let eye = view.world_position.xyz;
    let t = globals.time;
    let falls = rain.falls;
    let seed = v.position;
    let sort = i32(floor(v.uv.y / 10.0 + 0.001));
    let up = v.uv.y - f32(sort) * 10.0;
    let luck = fract(seed.x * 91.7 + seed.z * 13.3);
    let own = fract(seed.y * 57.3 + seed.x * 7.9);
    var p = eye;
    var strength = 0.0;
    var shown = false;
    if sort < 3 {
        var box = vec3<f32>(6.0, 7.0, 6.0);
        var near = 0.8; // where they begin and end
        var end = 3.0;
        // How long one is while the eye keeps it, and how thick.
        var long = mix(0.16, 0.42, own * own);
        var thick = 0.0013;
        if sort == 1 { box = vec3<f32>(16.0, 12.0, 16.0); near = 2.2; end = 8.0; long = mix(0.22, 0.50, own); }
        if sort == 2 { box = vec3<f32>(48.0, 24.0, 48.0); near = 6.5; end = 23.5; long = mix(1.1, 2.2, own); thick = mix(0.16, 0.34, luck); }
        // Big drops are quick, and not all fall alike.
        let speed = vec3<f32>(falls.x, -7.4 - 2.2 * fract(seed.y * 37.1), falls.y);
        // The wind changes: wind times the whole of the time would throw every drop about.
        let carried = rain.blown.xy + falls.xy * (t - rain.blown.z);
        let drop = round_the_eye(seed * box + vec3<f32>(carried.x, speed.y * t, carried.y), eye, box);
        let far = distance(drop, eye);
        // It comes down in gusts: curtains that walk with the wind, with thinner rain between them.
        let gust = noise2((drop.xz - carried) * 0.13 + vec2<f32>(t * 0.05, -t * 0.03)) + 0.5 * noise2(drop.xz * 0.05 - vec2<f32>(t * 0.21, t * 0.13));
        shown = luck < falls.w * clamp(0.62 + 0.75 * gust, 0.16, 1.0)
            && drop.y > lands_at(drop.xz, sort == 2) + select(0.0, long * 0.5, sort == 2) && far > near && far < end;
        let way = normalize(speed);
        let across = normalize(cross(way, drop - eye) + vec3<f32>(1e-5, 0.0, 0.0));
        // Never thinner than about a pixel, but fainter instead. Right before the eye it is a blur.
        let wide = max(thick, far * 0.00085) + 0.0016 * (1.0 - smoothstep(0.4, 1.6, far));
        p = drop - way * up * long + across * v.uv.x * wide;
        // A few catch the light, most hardly do.
        let bright = 0.17 + 0.40 * pow(fract(seed.z * 71.9 + seed.y * 3.1), 3.0);
        strength = bright * smoothstep(near, near * 1.5 + 0.5, far) * (1.0 - smoothstep(end * 0.72, end, far));
        if sort < 2 { strength *= min(thick * 1.6 / wide + 0.25, 1.0); } else { strength *= 1.05; }
    } else {
        // Where one strikes: a third of a second, each time somewhere else, and more of them close by.
        let life = t / 0.30 + seed.y * 7.0;
        let turn = floor(life);
        let age = life - turn;
        let a = vec2<f32>(hash2(vec2<f32>(seed.x * 311.0, turn % 977.0)), hash2(vec2<f32>(turn % 991.0, seed.z * 173.0)));
        // Within the same spot of the ground as long as it lasts, though the eye moves on.
        let box = select(9.0, 18.0, luck > 0.55);
        var at = round_the_eye(vec3<f32>(a.x * box, eye.y, a.y * box), eye, vec3<f32>(box));
        at.y = lands_at(at.xz, false) + 0.003;
        let far = distance(at, eye);
        shown = own < falls.w && at.y < eye.y + 3.0 && far < box * 0.5 + 1.0;
        let from_eye = normalize(vec3<f32>(at.x - eye.x, 0.0, at.z - eye.z) + vec3<f32>(1e-5, 0.0, 0.0));
        let across = vec3<f32>(-from_eye.z, 0.0, from_eye.x);
        let size = mix(0.018, 0.045, own / max(falls.w, 0.01) * fract(seed.z * 57.3));
        p = at + across * v.uv.x * size + vec3<f32>(0.0, up * size * 1.5, 0.0);
        strength = 0.55 * (1.0 - age * age) * (1.0 - smoothstep(box * 0.30, box * 0.5, far));
        out.world_position.x = age;
    }
    let age = out.world_position.x;
    out.world_position = vec4<f32>(age, own, luck, strength);
    out.position = position_world_to_clip(p);
    // Out of sight altogether: all four corners in one spot.
    if !shown || strength < 0.004 { out.position = vec4<f32>(0.0, 0.0, -2.0, 1.0); strength = 0.0; }
    out.uv = v.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
    // The colour rides in the normal, for want of any other place.
    out.world_normal = vec3<f32>(0.0);
    if strength > 0.0 { out.world_normal = shine(p); }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let sort = i32(floor(in.uv.y / 10.0 + 0.001));
    let up = in.uv.y - f32(sort) * 10.0;
    let age = in.world_position.x;
    let own = in.world_position.y;
    var a = 0.0;
    if sort < 2 {
        a = (1.0 - in.uv.x * in.uv.x) * smoothstep(0.0, 0.12, up) * smoothstep(1.0, 0.45, up);
    } else if sort == 2 {
        // Five threads on one card, none beside the next at the same height.
        let foot = max(fwidth(in.uv.x), 0.002);
        for (var i = 0; i < 5; i++) {
            let n = f32(i) + floor(own * 97.0) * 5.0;
            let x = (hash2(vec2<f32>(n, 3.1)) * 2.0 - 1.0) * 0.92;
            let y = hash2(vec2<f32>(7.7, n)) * 0.72;
            let long = 0.14 + 0.14 * hash2(vec2<f32>(n, 11.3));
            let along = (up - y) / long;
            if along < 0.0 || along > 1.0 { continue; }
            let thin = max(0.012, foot * 0.75);
            a += max(1.0 - abs(in.uv.x - x) / thin, 0.0) * min(0.020 / thin + 0.25, 1.0) * along * (1.0 - along) * 4.0;
        }
        a = min(a, 1.0);
    } else {
        // Beads thrown up and falling back, each on a bow of its own, out of a low rim of water.
        let at = vec2<f32>(in.uv.x, up);
        for (var i = 0; i < 5; i++) {
            let n = f32(i) + floor(own * 89.0) * 5.0;
            let out = (hash2(vec2<f32>(n, 1.7)) * 2.0 - 1.0) * 0.95;
            let high = 1.6 + 2.0 * hash2(vec2<f32>(n, 5.3));
            let bead = vec2<f32>(out * age, max(high * age - 3.4 * age * age, 0.0));
            a += smoothstep(0.13, 0.04, length((at - bead) * vec2<f32>(1.0, 0.8)));
        }
        let rim = 0.12 + 0.55 * age;
        a += 0.6 * (1.0 - age) * smoothstep(0.10, 0.0, abs(length(at * vec2<f32>(1.0, 2.6)) - rim));
        a = min(a, 1.0);
    }
    a *= in.world_position.w;
    return vec4<f32>(in.world_normal * a, a * 0.75);
}
