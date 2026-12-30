// The world as one hears it: black, and what a sound passes over shows for a moment. `src/world/by_ear.rs`
// The finished picture is not looked at, only how far away everything in it is.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// `Told` in by_ear.rs.
struct Wave {
    at: vec4<f32>,  // where, and when it set out
    how: vec4<f32>, // how loud, how far it reaches, which of the maps, how much of it is an echo
}
struct Told {
    world_from_clip: mat4x4<f32>,
    eye: vec4<f32>,  // where, and the time
    sea: vec4<f32>,  // how high it stands, how loud it is, metres a second that sound is shown to go, how many waves
    rain: vec4<f32>, // how much; the wind; how many that never stop; how much of all this is seen, 1 all
    drawn: vec4<f32>, // how much of the picture of depths is filled, across and down: less than 1 where the world is drawn smaller; and how many of its dots one dot of this picture goes
    waves: array<Wave, 32>,
    // Falling and running water. `at`: where, how loud. `how`: half as loud so far off, how high it is, which of the maps, whether it falls
    steady: array<Wave, 5>,
}
@group(0) @binding(0) var depth: texture_2d<f32>;
@group(0) @binding(1) var<uniform> told: Told;
@group(0) @binding(2) var<storage, read> maps: array<f32>;  // how far it is to the first thing, 32 x 32 ways round each
@group(0) @binding(3) var<storage, read> cover: array<f32>; // the rain's: how high the first thing under the sky stands
@group(0) @binding(4) var plain: texture_2d<f32>;           // the world as the eye sees it

const SIDE: i32 = 32;

fn hash(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

fn soft_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(vec3<f32>(i, 1.0)).x;
    let b = hash(vec3<f32>(i + vec2<f32>(1.0, 0.0), 1.0)).x;
    let c = hash(vec3<f32>(i + vec2<f32>(0.0, 1.0), 1.0)).x;
    let d = hash(vec3<f32>(i + 1.0, 1.0)).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn place(at: vec2<i32>, size: vec2<f32>) -> vec4<f32> {
    let far = textureLoad(depth, clamp(at, vec2<i32>(0), vec2<i32>(size) - 1), 0).x;
    let uv = (vec2<f32>(at) + 0.5) / size;
    let p = told.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(far, 1e-7), 1.0);
    return vec4<f32>(p.xyz / p.w, far);
}

// A way as a place in the map, `way_of` in by_ear.rs the other way round.
fn on_map(way: vec3<f32>) -> vec2<f32> {
    let n = way / max(abs(way.x) + abs(way.y) + abs(way.z), 1e-5);
    let folded = (1.0 - abs(n.zx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xz >= vec2<f32>(0.0));
    return select(folded, n.xz, n.y >= 0.0) * 0.5 + 0.5;
}

// Whether sound from there gets here straight: 0 behind a wall, soft at its edge.
fn reaches(map: i32, way: vec3<f32>, far: f32) -> f32 {
    if map < 0 { return 1.0; }
    let at = on_map(way) * f32(SIDE) - 0.5;
    let low = vec2<i32>(floor(at));
    let part = at - floor(at);
    var gets = 0.0;
    for (var i = 0; i < 4; i++) {
        let step = vec2<i32>(i & 1, i >> 1u);
        let cell = clamp(low + step, vec2<i32>(0), vec2<i32>(SIDE - 1));
        let first = maps[map * SIDE * SIDE + cell.y * SIDE + cell.x];
        let share = mix(1.0 - part, part, vec2<f32>(step));
        gets += share.x * share.y * smoothstep(first * 1.16 + 0.8, first * 1.06 + 0.25, far);
    }
    return smoothstep(0.05, 0.6, gets);
}

// Under the open sky?
fn open_there(p: vec3<f32>, from_eye: f32) -> f32 {
    let coarse = from_eye > 7.0;
    if from_eye > 27.0 { return 1.0; }
    let spot = vec2<i32>(floor(p.xz / select(0.5, 1.75, coarse)));
    let at = ((spot % 32) + 32) % 32;
    return select(0.0, 1.0, cover[at.x + at.y * 32 + select(0, 1024, coarse)] < p.y + select(0.45, 1.2, coarse));
}

// Rings where drops fall, one in every square of the ground at a time.
fn rings(p: vec2<f32>, square: f32, t: f32, pixel: f32) -> f32 {
    let cell = floor(p / square);
    let luck = hash(vec3<f32>(cell, square * 7.0));
    let turn = t / 0.62 + luck.x;
    let fell = hash(vec3<f32>(cell, floor(turn) % 512.0 + square * 31.0));
    let age = fract(turn);
    let off = p / square - cell - (0.3 + 0.4 * fell.xy);
    let wide = 0.05 + pixel / square;
    let ring = smoothstep(wide, 0.0, abs(length(off) - 0.02 - age * 0.27));
    // What is too small to be seen as a ring still gives as much light.
    return mix(ring, 0.16, smoothstep(0.06, 0.25, pixel / square)) * (1.0 - age) * (1.0 - age) * 2.0;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let heard = by_ear(in);
    if told.rain.w >= 1.0 { return heard; }
    return mix(textureLoad(plain, vec2<i32>(in.position.xy), 0), heard, told.rain.w);
}

fn by_ear(in: FullscreenVertexOutput) -> vec4<f32> {
    let size = floor(vec2<f32>(textureDimensions(depth)) * told.drawn.xy + 0.5);
    let at = vec2<i32>(in.position.xy * told.drawn.zw);
    let here = place(at, size);
    let eye = told.eye.xyz;
    let t = told.eye.w;
    let way = normalize(here.xyz - eye + vec3<f32>(0.0, 1e-5, 0.0));
    let sky = here.w <= 0.0;
    var p = here.xyz;
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    var edge = 0.0;
    var busy = 0.0;
    var deep = 1000.0;
    // The sea has no depth of its own: it lies where the look meets its height.
    let to_sea = (told.sea.x - eye.y) / min(way.y, -1e-4);
    let wet = way.y < -1e-3 && eye.y > told.sea.x && (sky || p.y < told.sea.x - 0.02) && to_sea < 400.0;
    if wet {
        deep = select(told.sea.x - p.y, 1000.0, sky);
        p = eye + way * to_sea;
    } else if sky {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    } else {
        let left = place(at + vec2<i32>(-1, 0), size);
        let right = place(at + vec2<i32>(1, 0), size);
        let up = place(at + vec2<i32>(0, -1), size);
        let down = place(at + vec2<i32>(0, 1), size);
        // The nearer neighbour on either side lies on the same thing.
        let dx = select(p - left.xyz, right.xyz - p, abs(right.w - here.w) < abs(left.w - here.w));
        let dy = select(p - up.xyz, down.xyz - p, abs(down.w - here.w) < abs(up.w - here.w));
        let n = cross(dy, dx);
        normal = n / max(length(n), 1e-9);
        normal = select(normal, -normal, dot(normal, way) > 0.0);
        // The flat faces that rock is made of are not to be seen close by.
        let close = 0.45 * smoothstep(5.0, 1.0, distance(p, eye));
        normal = normalize(mix(normal, -way, close));
        // Where it jumps in depth or bends, there is an edge.
        let bend = abs(left.w + right.w - 2.0 * here.w) + abs(up.w + down.w - 2.0 * here.w);
        edge = smoothstep(0.004, 0.07, bend / max(here.w, 1e-7));
        // Leaves and blades are edges all over. A line stands out only where it is quiet beside it.
        for (var i = 0; i < 4; i++) {
            let to = vec2<i32>(select(-4, 4, (i & 1) == 0), select(-3, 3, i < 2));
            let one = place(at + to, size).w;
            let two = place(at + to * 2, size).w;
            busy += smoothstep(0.02, 0.10, abs(one - two) / max(min(one, two), 1e-7)) * 0.25;
        }
        edge *= 1.0 - 0.72 * busy * smoothstep(2.0, 14.0, distance(p, eye));
    }
    let far = distance(p, eye);
    let pixel = far * 0.0011;
    let rim = pow(1.0 - abs(dot(normal, way)), 3.0);
    let shape = 0.10 + 0.45 * rim * exp(-far * 0.02) + 1.25 * edge * (0.22 + 0.78 * exp(-far * 0.05));

    var glow = 0.0;
    var front = 0.0;
    var back = 0.0;
    for (var i = 0; i < i32(told.sea.w); i++) {
        let wave = told.waves[i];
        let off = p - wave.at.xyz;
        let d = length(off);
        if d > wave.how.y { continue; }
        let age = t - wave.at.w - d / told.sea.z;
        if age < 0.0 || age > 6.0 { continue; }
        let near = 1.0 - d / wave.how.y;
        let turned = 0.35 + 0.65 * max(dot(normal, -off / max(d, 1e-3)), 0.0);
        let loud = wave.how.x * near * near * reaches(i32(wave.how.z), off / max(d, 1e-3), d);
        // A bright front, then what it showed fades.
        // An echo has a colour of its own, a little towards violet.
        let fresh = loud * turned * exp(-age * mix(48.0, 16.0, smoothstep(2.0, 14.0, d))) * smoothstep(0.0, 0.035, age);
        front += fresh * (1.0 - wave.how.w) * (1.0 + wave.how.x);
        back += fresh * wave.how.w;
        // What was loud stays longer.
        glow += loud * turned * smoothstep(0.0, 0.05, age) * (0.62 * exp(-age * 0.75 / (0.35 + wave.how.x)) + 0.6 * exp(-age * 5.0));
    }
    // One's own breath and clothes are always there, and the air is never quite still: enough to find the way by.
    glow += 0.06 * exp(-far * 0.16) + 0.028 * exp(-far * 0.02);
    // Out, and more softly in again, every four seconds: it wanders off two or three metres and lights them dimly.
    let breath = fract((t - far * 0.10) / 4.0);
    let puff = smoothstep(0.0, 0.10, breath) * smoothstep(0.50, 0.14, breath) + 0.4 * smoothstep(0.55, 0.68, breath) * smoothstep(0.98, 0.74, breath);
    glow += 0.85 * puff * exp(-far * far * 0.16) * (0.5 + 0.5 * abs(dot(normal, way)));
    // Water that falls and runs lights what is round it, and never holds still.
    for (var i = 0; i < i32(told.rain.z); i++) {
        let water = told.steady[i];
        let lies = p - water.at.xyz;
        let off = lies - vec3<f32>(0.0, clamp(lies.y, 0.0, water.how.y), 0.0);
        let d = length(off);
        let wide = water.how.x;
        if d > wide * 7.0 { continue; }
        let long = length(lies);
        // Close to it the rock behind flickers downwards, further off the light trembles outwards.
        let across = (lies.x - 0.6 * lies.z) / max(long, 0.1) * 2.5;
        let falling = soft_noise(vec2<f32>((lies.x + lies.z) * 2.3, lies.y * 0.7 + t * 5.0));
        let outward = soft_noise(vec2<f32>(across + 40.0, d * 0.9 - t * 2.6));
        let stirs = 0.45 + 1.1 * mix(outward, falling, water.how.w * smoothstep(5.0, 2.0, d));
        let turned = 0.35 + 0.65 * max(dot(normal, -off / max(d, 1e-3)), 0.0);
        glow += water.at.w * stirs * turned * (1.0 - d / (wide * 7.0)) / (1.0 + d * d / (wide * wide)) * reaches(i32(water.how.z), lies / max(long, 1e-3), long);
    }
    // The sea is never quiet: it breaks along its edge, now here, now there.
    let rush = pow(soft_noise(p.xz * 0.11 + vec2<f32>(t * 0.23, -t * 0.17)), 2.0) * 1.6;
    let by_sea = told.sea.y * rush * exp(-far * 0.012);
    if wet {
        let wander = soft_noise(p.xz * vec2<f32>(0.9, 0.35) + t * 0.5) + soft_noise(p.xz * vec2<f32>(0.4, 1.3) - t * 0.4);
        let line = smoothstep(0.10 + pixel, 0.0, abs(wander - 1.0)) * exp(-far * 0.03);
        glow += by_sea * (0.30 * line + 1.6 * exp(-deep * 1.6));
        glow *= 0.4 + line;
    } else {
        glow += by_sea * exp(-abs(p.y - told.sea.x) * 1.1) * 1.5;
    }
    // The wind goes through leaves and grass, now here, now there: whatever is edges all over rustles.
    let gust = soft_noise(p.xz * 0.13 - vec2<f32>(t * 0.9, t * 0.5)) * soft_noise(p.xz * 0.45 - vec2<f32>(t * 2.1, -t * 0.8));
    glow += busy * told.rain.y * smoothstep(0.12, 0.62, gust) * exp(-far * 0.028) * 1.3;
    // Rain draws everything, drop by drop.
    var drizzle = 0.0;
    var drops_shine = 0.0;
    if told.rain.x > 0.01 {
        let open = open_there(p + normal * 0.2, far);
        let flat = smoothstep(0.35, 0.75, normal.y);
        let drops = rings(p.xz, 0.34, t, pixel) + rings(p.xz + 17.3, 0.61, t, pixel);
        // On what stands upright it only glitters.
        let spot = hash(floor(p * 7.0) + floor(t * 9.0 + hash(floor(p * 7.0)).x) % 256.0);
        let off_spot = length(fract(p * 7.0) - 0.3 - 0.4 * spot.yzx) + pixel * 7.0;
        let glitter = step(0.80, spot.x) * smoothstep(0.34, 0.10, off_spot) * exp(-far * 0.05);
        let falls = told.rain.x * exp(-far * 0.016);
        drops_shine = falls * open * (flat * drops * 1.5 + (1.0 - flat) * glitter * 0.9);
        // It lights what it falls on more than its outlines, and flickers.
        let flickers = 0.45 + 1.1 * soft_noise(p.xz * 1.7 + vec2<f32>(t * 2.3, -t * 1.9)) * soft_noise(p.zx * 0.31 - t * 0.7);
        drizzle = falls * (0.10 + 0.9 * open) * flickers * ((0.05 + 0.13 * max(normal.y, 0.0)) * (1.0 - 0.4 * busy) + 0.22 * edge * exp(-far * 0.07));
    }
    let cold = vec3<f32>(0.20, 0.43, 0.86);
    let white = vec3<f32>(0.72, 0.88, 1.0);
    // Close by, the front draws outlines; bare rock would be nothing but its facets.
    let drawn = mix(0.10 + shape, 0.05 + 1.3 * edge, smoothstep(9.0, 2.0, far));
    let light = cold * ((glow * 1.1 + 0.006) * shape + drizzle) * 1.7 + (white * front + vec3<f32>(0.60, 0.50, 1.0) * back * 1.4) * drawn * 1.1 + white * drops_shine * (0.10 + shape) * 1.1;
    return vec4<f32>(light, 1.0);
}
