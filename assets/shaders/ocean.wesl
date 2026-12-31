// The sea. Used by src/world/water.rs. The mesh knows its own depth and how far
// the shore is: see `sea_mesh` in blender/make_land.py.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, eye_under, open_water, through_sea, sky_at, through_air, noise2, hash2, fbm2, walls2, rain_rings};
import super::sea_life::{came_in, ring_light, ring_wave, rings_capped, rings_gather, rings_tinted, RINGS_IN_WATER, RINGS_REFLECT};

struct Ocean {
    deep: vec4<f32>,
    shallow: vec4<f32>,
    foam: vec4<f32>,   // w how high the tide stands
    other: vec4<f32>, // xyz towards the moon that is not lighting the world, w how bright it is. Below 0 it is lightning that way, so strong
    beam: vec4<f32>,  // where the ship's lamp is, w how strong: as bright as it should be this far off, squared. 0 is out
    beam_way: vec4<f32>, // which way it shines, w cosine of how wide
    beam_color: vec4<f32>, // w how far it gets before rock stops it
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ocean: Ocean;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> pool: vec4<f32>; // corner x and z, width, in use
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var slopes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var slopes_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> rings: array<vec4<f32>, 16>; // sea_life.wesl: ring_wave

// How rough the wind makes the sea: `gale` in wind.rs is the same.
fn gale() -> f32 { return clamp((air.weather.z - 1.0) / 1.4, 0.0, 1.0); }

// `swell` in water.rs is the same sum, so that boats ride what is drawn.
fn swell(p: vec2<f32>, t: f32) -> f32 {
    return sin(p.y * 0.21 + t * 0.55 + p.x * 0.05) * 0.5 + sin(p.x * 0.13 - p.y * 0.11 + t * 0.41) * 0.3
        + sin(p.x * 0.33 + p.y * 0.27 + t * 0.8) * 0.2;
}

// One wave after another, from the open sea to the sand. `late` is how long they
// take to get here, `open` how much of the sea gets here: surf.rs works them out,
// and its `wave` is the same sum.
struct Wave {
    lift: f32,
    /// How fast the water is rising.
    rate: f32,
    /// Seconds since the crest went by; below zero it is still coming.
    since: f32,
    /// 0 a smooth swell, 1 falling over.
    broken: f32,
    /// How long before the crest its face begins.
    face: f32,
    size: f32,
}

fn wave(p: vec2<f32>, deep: f32, late: f32, open: f32, t: f32) -> Wave {
    var w: Wave;
    let beat = (t - late) / 7.5;
    let n = floor(beat + 0.5);
    let u = (beat - n) * 7.5;
    w.size = (0.80 + 0.14 * sin(n * 1.7) + 0.12 * sin(n * 4.1 + 1.0)) * (0.86 + 0.14 * sin(p.x * 0.23 + n * 2.1) * sin(p.y * 0.19 - n * 1.3)) * open;
    let want = 0.32 * w.size * pow(8.0 / clamp(deep, 0.4, 8.0), 0.25);
    let strain = min(want / max(0.62 * max(deep, 0.0), 0.001), 1000.0);
    let tall = want / sqrt(sqrt(1.0 + strain * strain * strain * strain));
    let steep = smoothstep(0.45, 1.0, strain);
    w.face = mix(1.5, 0.30, steep);
    let wide = select(mix(1.5, 1.15, steep), w.face, u < 0.0);
    let q = abs(u) / wide;
    let c = cosh(q);
    let hump = 1.0 / (c * c);
    w.lift = tall * (hump - 0.2);
    w.rate = tall * -2.0 * hump * tanh(q) * sign(u) / wide;
    w.since = u;
    w.broken = smoothstep(0.75, 1.2, strain);
    return w;
}

// The sheet of water that each wave sends up the beach, and that drains away.
fn swash(p: vec2<f32>, depth: f32, w: Wave) -> f32 {
    if depth >= 1.2 { return 0.0; }
    // Up quickly, back slowly.
    let run = select(exp(-w.since / 1.7), exp(-w.since * w.since / 0.2), w.since < 0.0);
    return (-0.02 + 0.165 * w.size * run + 0.03 * noise2(p * 0.45)) * (1.0 - smoothstep(0.15, 1.2, depth));
}

// From high above, rows of waves round a large land would make a pattern: they flatten out far off.
fn seen_from(dist: f32) -> f32 {
    return 1.0 - 0.85 * smoothstep(120.0, 400.0, dist) * air.origin.w;
}

// How far swell and waves lift the open water. `late` as at `p`: out here it is a sum, `afar` in surf.rs.
fn bent(p: vec2<f32>) -> f32 {
    return p.y / 8.854 + 0.55 * sin(p.x * 0.11 + p.y * 0.07 + 1.0) + 0.35 * sin(p.x * 0.23 - p.y * 0.05);
}
fn lifted(q: vec2<f32>, p: vec2<f32>, deep: f32, late: f32, open: f32) -> f32 {
    return swell(q, globals.time) * 0.08 * (1.0 + 2.0 * gale()) * smoothstep(0.0, 4.0, deep) + wave(q, deep, late + bent(q) - bent(p), open, globals.time).lift;
}

// Two pieces of sea with more and with fewer points stood apart along their edge, and one saw through (note 140). So along every
// edge the water goes straight from one place to the next, 8 m on, the same places for both. Near by both are equally fine
// (`SPLIT` in tiles.rs) and nothing is changed, but at the end of the land the open sea begins, coarse at any distance.
// Blue in the mesh: 1 the edge runs along z, 0.5 along x; alpha 0: the land ends there.
const EVERY: f32 = 8.0;
fn along_the_edge(p: vec2<f32>, edge: vec2<f32>, dist: f32, deep: f32, late: f32, open: f32, here: f32) -> f32 {
    let even = select(smoothstep(60.0, 90.0, dist), 1.0, edge.y < 0.5);
    if edge.x < 0.25 || even <= 0.0 { return here; }
    let way = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), edge.x > 0.75);
    let on = dot(p, way) / EVERY;
    let a = p + way * (floor(on) - on) * EVERY;
    let straight = mix(lifted(a, p, deep, late, open), lifted(a + way * EVERY, p, deep, late, open), fract(on));
    return mix(here, straight, even);
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.color = v.color;
    let p = out.world_position.xz + air.origin.xz;
    // Swell dies away in the shallows. The mesh knows the depth at the middle
    // of the tide, up to a metre above it.
    let deep = v.color.r * 9.0 - 1.0 + ocean.foam.w;
    let dist = distance(out.world_position.xyz, view.world_position.xyz);
    let open = v.uv.y * seen_from(dist);
    let w = wave(p, deep, v.uv.x, open, globals.time);
    let here = swell(p, globals.time) * 0.08 * (1.0 + 2.0 * gale()) * smoothstep(0.0, 4.0, deep) + w.lift;
    out.world_position.y += along_the_edge(p, v.color.ba, dist, deep, v.uv.x, open, here) - 0.01 + swash(p, deep, w) + ocean.foam.w;
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

fn height(p: vec2<f32>, t: f32) -> f32 {
    return noise2(p * vec2<f32>(0.55, 0.9) + vec2<f32>(t * 0.22, t * 0.31)) * 0.5
        + noise2(p * vec2<f32>(1.3, 1.9) + vec2<f32>(-t * 0.38, t * 0.42)) * 0.28
        + noise2(p * vec2<f32>(3.1, 4.3) + vec2<f32>(t * 0.6, t * 0.5)) * 0.11;
}

// The surface from below. Straight up it is a window: the whole sky, drawn together into a
// round hole overhead. Beyond the edge of that no light gets in, and it mirrors the deep.
fn from_below(p: vec3<f32>, eye: vec3<f32>, D: vec3<f32>, N: vec3<f32>, dist: f32, deep: f32) -> vec4<f32> {
    let into = max(dot(D, N), 0.0);
    // Water bends blue more than red, so the edge has a thin band of colour.
    let k = 1.0 - vec3<f32>(1.745, 1.777, 1.822) * (1.0 - into * into);
    let back = reflect(D, N);
    let mirror = open_water(vec3<f32>(back.x, -abs(back.y), back.z), deep) * 1.15;
    var color = mirror;
    var hides = 1.0;
    if k.r > 0.0 {
        let out = sqrt(max(k, vec3<f32>(0.0)));
        let T = normalize(D * 1.333 + N * (out.g - 1.333 * into));
        let sun = max(dot(T, air.moon.xyz), 0.0);
        let sky = sky_at(normalize(vec3<f32>(T.x, abs(T.y) + 0.02, T.z)))
            + min(air.moon_color.rgb, vec3<f32>(1.5)) * (pow(sun, 700.0) * 5.0 + pow(sun, 40.0) * 0.35);
        let gets_in = (0.98 - 0.98 * pow(1.0 - out, vec3<f32>(5.0))) * smoothstep(vec3<f32>(0.0), vec3<f32>(0.16), k);
        color = mix(mirror, sky * vec3<f32>(0.80, 0.97, 1.0), gets_in);
        // What stands above shows through as a shade, where it is and not where it should be bent to.
        hides = mix(1.0, 0.62, gets_in.g);
    }
    return vec4<f32>(through_sea(color, p, eye, deep), max(hides, 1.0 - exp(-dist * 0.10)));
}

// The light that rings and wakes gather lies on the bed, and painted.wesl draws it there. But from
// a metre down hardly a third of the bed is seen, the rest is the colour of the water. The
// light goes through that as well, so it carries the same rings, where the eye meets them.
fn lit_by_rings(p: vec2<f32>, V: vec3<f32>, depth: f32) -> f32 {
    if pool.w <= 0.0 || depth <= 0.02 { return 1.0; }
    let down = -V.xz / 1.333;
    let under = min(depth, 2.5);
    let entry = came_in(p + down / sqrt(max(1.0 - dot(down, down), 0.1)) * under, under);
    let at = (entry - pool.xy) / max(pool.z, 0.001);
    let rim = min(min(at.x, at.y), min(1.0 - at.x, 1.0 - at.y));
    if rim <= 0.0 { return 1.0; }
    // The deeper it falls, the softer: four places around, or the grid of the ripples shows.
    let wide = (0.02 + 0.07 * under * under) / max(pool.z, 0.001);
    let curved = 0.25 * (textureSampleLevel(slopes, slopes_sampler, at + vec2<f32>(wide, wide * 0.4), 0.0).w
        + textureSampleLevel(slopes, slopes_sampler, at + vec2<f32>(-wide * 0.4, wide), 0.0).w
        + textureSampleLevel(slopes, slopes_sampler, at - vec2<f32>(wide, wide * 0.4), 0.0).w
        + textureSampleLevel(slopes, slopes_sampler, at + vec2<f32>(wide * 0.4, -wide), 0.0).w);
    var narrow = 0.0;
    for (var i = 0; i < 16; i++) {
        if rings[i].w <= 0.0 { break; }
        narrow += ring_wave(entry, rings[i], 3.0).z;
    }
    let some = smoothstep(0.0, 0.06, rim) * smoothstep(0.04, 0.35, air.moon.y) * (1.0 - smoothstep(1.4, 3.8, depth));
    return mix(1.0, rings_capped(rings_gather(curved, under, RINGS_IN_WATER) * ring_light(narrow, under)), some);
}

// What the flakes of a road of light come to when they are too small to be seen one by one: the share of the water
// that is as steep as it takes to throw the light here. `half_way` lies between the light and the eye. The further
// off, the more `height` is evened out, so the road grows narrower and closes. Measured with `height` itself, then made
// wider and brighter for the eye. The swell breaks it into bands that glide, each many dots of the picture wide.
fn flakes_together(half_way: vec3<f32>, dist: f32, up: f32, place: vec2<f32>, t: f32) -> f32 {
    let steep = half_way.xz / max(half_way.y, 0.02);
    let rough = 1.0 / (4.2 + 0.0352 * dist);
    let uneven = rough * rough;
    // How much of the sea one dot of the picture covers, away from the eye. A band thinner than that would flicker.
    let covers = dist * dist * 0.0012 / max(up, 1.0);
    let swell = noise2(place * vec2<f32>(0.19, 0.37) - vec2<f32>(t * 0.13, t * 0.07)) * 0.50 * (1.0 - smoothstep(1.2, 2.8, covers))
        + noise2(place * vec2<f32>(0.085, 0.16) + vec2<f32>(t * 0.05, t * 0.11)) * 0.65 * (1.0 - smoothstep(3.0, 6.5, covers))
        + noise2(place * vec2<f32>(0.045, 0.055) + vec2<f32>(t * 0.016, t * 0.035)) * 0.65 * smoothstep(1.2, 4.0, covers) * (1.0 - smoothstep(9.0, 18.0, covers))
        + noise2(place * vec2<f32>(0.020, 0.021) + vec2<f32>(t * 0.006, t * 0.014)) * 0.65 * smoothstep(5.0, 11.0, covers);
    let bands = mix(1.0, 0.30 + 1.6 * smoothstep(-0.25, 0.65, swell), 1.0 - smoothstep(22.0, 45.0, covers));
    return 2.8 * 0.0034 / (0.0034 + uneven) * exp(-dot(steep, steep) / (2.0 * (uneven + 0.0045))) * bands;
}

/// The ship's lamp shining down into the water: a shaft of green, slanting on from the patch on top and lost some way down.
fn lamp_going_down(p: vec3<f32>, V: vec3<f32>, depth: f32) -> vec3<f32> {
    let way = ocean.beam_way.xyz;
    let high = ocean.beam.y - p.y;
    if way.y > -0.08 || high < 0.5 || depth < 0.5 { return vec3<f32>(0.0); }
    let far = high / -way.y;
    // Nothing comes in more than 14 m from here. By the cone itself: a circle round the middle cut the far end off along a line,
    // for light that comes in slanting reaches much further there (note 147).
    let off = p - ocean.beam.xyz;
    let away = max(length(off), 0.5);
    let more = min(14.0 / away, 1.0);
    let slack = more * (sqrt(max(1.0 - ocean.beam_way.w * ocean.beam_way.w, 0.0)) + 0.5 * more);
    if dot(off, way) < (ocean.beam_way.w - slack) * away { return vec3<f32>(0.0); }
    let look = refract(-V, vec3<f32>(0.0, 1.0, 0.0), 0.75);
    let down = refract(way, vec3<f32>(0.0, 1.0, 0.0), 0.75);
    let long = min(depth, 14.0) / max(-look.y, 0.2);
    var sum = 0.0;
    for (var i = 0; i < 6; i++) {
        // Closer together near the top, where it is bright.
        let part = (f32(i) + 0.5) / 6.0;
        let on = long * part * part;
        let sunk = -look.y * on;
        // Where the light that is here came in.
        let along = sunk / max(-down.y, 0.2);
        let came = p.xz + look.xz * on - down.xz * along;
        let to = vec3<f32>(came.x, p.y, came.y) - ocean.beam.xyz;
        let to2 = max(dot(to, to), 1.0);
        let inside = clamp((dot(to, way) * inverseSqrt(to2) - ocean.beam_way.w) / max(1.0 - ocean.beam_way.w, 0.0001), 0.0, 1.0);
        // Beyond the middle it dims as the patch on top does, and is gone where the lamp's light ends: over the last half of the way, or the far end is a box.
        let ends = min(far * far / to2, 1.0) * (1.0 - smoothstep(0.45, 1.0, sqrt(to2) / max(ocean.beam_color.w, 1.0)));
        sum += ends * inside * inside * exp(-0.16 * (on + along)) * long * part / 3.0;
    }
    let strong = min(ocean.beam.w / max(far * far, 60.0), 7.0);
    // As the lamp is lifted to the horizon it goes softly, not all at once.
    return ocean.beam_color.rgb * (ocean.shallow.rgb * 0.9 + vec3<f32>(0.0, 0.03, 0.025)) * sum * strong * 0.16 * smoothstep(0.08, 0.098, -way.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) above: bool) -> @location(0) vec4<f32> {
    // Both sides are drawn, for the eye under water; from above the backs of the waves are not wanted.
    let deep_eye = eye_under(in.world_position.xyz);
    let below = deep_eye > 0.0;
    if above == below && deep_eye < 0.25 { return vec4<f32>(0.0); }
    let t = globals.time;
    let p = in.world_position.xyz;
    let place = p.xz + air.origin.xz; // what waves and patterns go by
    let eye = view.world_position.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);

    // Ripples, fading with distance before they turn to sparkle.
    let e = 0.06 + dist * 0.004;
    let h0 = height(place, t);
    let grad = vec2<f32>(height(place + vec2<f32>(e, 0.0), t) - h0, height(place + vec2<f32>(0.0, e), t) - h0) / e;
    let rough = 0.17 / (1.0 + dist * 0.022);
    // The simulated water around the player, laid over the open sea.
    let in_pool = (p.xz - pool.xy) / max(pool.z, 0.001);
    let rim = min(min(in_pool.x, in_pool.y), min(1.0 - in_pool.x, 1.0 - in_pool.y));
    let answer = textureSampleLevel(slopes, slopes_sampler, in_pool, 0.0).xyz * pool.w * smoothstep(0.0, 0.06, rim);
    var stirred = answer.xy;
    var narrow = vec2<f32>(0.0);
    if pool.w > 0.0 {
        for (var i = 0; i < 16; i++) {
            if rings[i].w <= 0.0 { break; }
            narrow += ring_wave(p.xz, rings[i], dist).xy * RINGS_REFLECT;
        }
        stirred += narrow;
    }
    // Where the rain strikes it.
    if air.weather.y > 0.0 && dist < 15.0 { stirred += rain_rings(place, t, dist) * 0.18; }
    let still = in.color.r * 9.0 - 1.0 + ocean.foam.w;
    let w = wave(place, still, in.uv.x, in.uv.y * seen_from(dist), t);
    // The way the sea itself leans: down ahead of a crest, down behind it.
    let slope = -w.rate * in.uv_b;
    // Wind sea: short steep waves that run before the wind, and white where the highest of them topple.
    let blown = gale() * smoothstep(0.6, 3.5, still);
    var chop = vec2<f32>(0.0);
    var caps = 0.0;
    if blown > 0.01 && !below {
        let run = vec2<f32>(place.x * 0.944 + place.y * 0.330, place.y * 0.944 - place.x * 0.330);
        let bent = run.x + 1.7 * noise2(run * vec2<f32>(0.05, 0.11) + t * 0.05) + 0.5 * noise2(run * 0.31);
        // Each set of waves is high in some places and low in others.
        let sets = noise2(vec2<f32>(run.x - t * 1.5, run.y * 1.4) * 0.07);
        let one = bent * 1.15 - t * 3.3;
        let two = bent * 0.52 - run.y * 0.10 - t * 2.2;
        let high = 0.55 + 0.75 * sets;
        let push = (cos(one) * 0.13 * (1.0 - smoothstep(60.0, 160.0, dist)) + cos(two) * 0.10 * (1.0 - smoothstep(140.0, 380.0, dist))) * high;
        chop = vec2<f32>(0.944, 0.330) * push * blown;
        // Here and there one topples: a thin white line along the crest, torn, that is lace behind and gone in three seconds.
        // reference: whitecaps off Ios, small and far apart.
        let size = vec2<f32>(8.0, 10.0);
        let q = vec2<f32>(run.x - t * 2.4, run.y + 5.0 * floor((run.x - t * 2.4) / size.x));
        let cell = floor(q / size);
        let life = t * 0.33 + hash2(cell) * 7.0;
        let turn = floor(life) % 911.0;
        let age = life - floor(life);
        let luck = vec2<f32>(hash2(cell + turn * 0.37 + 1.3), hash2(cell - turn * 0.53 + 4.9));
        if hash2(cell + turn * 0.71) < 0.40 * blown * clamp(0.75 + 1.3 * sets, 0.15, 1.3) {
            let long = mix(0.7, 2.3, luck.x * luck.x);
            let off = q - (cell + vec2<f32>(0.62, 0.35 + 0.30 * luck.y)) * size;
            let along = off.y / long;
            let bow = off.x + 0.30 * along * along + 0.28 * noise2(vec2<f32>(q.y * 0.8, turn)) + 0.10 * noise2(q * 2.9);
            let foot = dist * 0.0035;
            let front = smoothstep(0.10 + foot, 0.0, bow) * smoothstep(-0.16 - foot - 0.25 * luck.y, -0.03, bow);
            let lace = smoothstep(0.10, 0.0, bow) * smoothstep(-0.5 - 1.9 * age, 0.0, bow) * smoothstep(0.05, 0.55, noise2(q * vec2<f32>(2.3, 3.4)) + 0.5 * noise2(q * 7.7)) * (1.0 - smoothstep(30.0, 90.0, dist));
            let torn = smoothstep(-0.55, 0.15, noise2(q * vec2<f32>(1.7, 2.6) + turn) + 0.45 * noise2(q * 6.1) + 0.35 * (1.0 - age));
            caps = max(front * torn * (1.0 - smoothstep(0.45, 0.9, age)), lace * 0.65)
                * smoothstep(0.0, 0.10, age) * (1.0 - smoothstep(0.55, 1.0, age)) * (1.0 - smoothstep(0.6, 1.0, abs(along))) * (1.0 - smoothstep(250.0, 600.0, dist));
        }
    }
    let lean = vec2<f32>(grad.x, grad.y) * rough * (1.0 + 0.9 * blown) + chop + stirred * 1.6 + slope;
    let N = normalize(vec3<f32>(-lean.x, 1.0, -lean.y));

    if below {
        // The finest ripples break up the edge of the window. Near by only: further off they would sparkle.
        let q = p.xz * 11.0 + vec2<f32>(t * 0.9, -t * 0.7);
        let r = p.zx * 27.0 + vec2<f32>(-t * 1.3, t * 1.1);
        let fine = vec2<f32>(noise2(q) + 0.55 * noise2(r), noise2(q + 37.0) + 0.55 * noise2(r + 19.0)) * 0.085 * exp(-dist * 0.22);
        let tilt = lean * 0.8 + fine;
        return from_below(p, eye, -V, normalize(vec3<f32>(-tilt.x, 1.0, -tilt.y)), dist, deep_eye);
    }

    let fresnel = 0.03 + 0.97 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 5.0);
    let R = reflect(-V, N);
    let up = normalize(vec3<f32>(R.x, abs(R.y) + 0.02, R.z));
    var mirror = sky_at(up);
    // For that moment the clouds themselves are bright, most of all where it strikes.
    let flash = max(-ocean.other.w, 0.0);
    if flash > 0.0 {
        let near_it = max(dot(up, ocean.other.xyz), 0.0);
        mirror += vec3<f32>(0.78, 0.86, 1.10) * flash * (0.05 + 0.30 * pow(near_it, 5.0) + 0.9 * pow(near_it, 40.0));
    }

    // How much water is really over the sand here, swash and all.
    let sheet = still + w.lift + swash(place, still, w) - 0.012 * (noise2(place * 1.6) + 1.0) - 0.007 * (noise2(place * 5.0) + 1.0);
    let depth = max(sheet, 0.0);
    // The beach falls about a metre in five.
    let shore = (in.color.g - 0.25) * 40.0 + ocean.foam.w * 5.0;
    // Under a grey sky the sea is grey-green: no sun goes down into it.
    let own = mix(ocean.shallow.rgb, ocean.deep.rgb, smoothstep(0.1, 3.5, depth));
    let sunless = mix(own, vec3<f32>(dot(own, vec3<f32>(0.2126, 0.7152, 0.0722))) * vec3<f32>(0.80, 0.98, 0.96), 0.62 * air.origin.y) * (1.0 - 0.25 * air.origin.y);
    let body = rings_tinted(sunless * air.hour.y, lit_by_rings(p.xz, V, depth));
    // A crest about to fall is thin, and the light comes through it.
    let thin = clamp(w.lift * 2.6, 0.0, 1.0) * smoothstep(-w.face * 1.8, -w.face * 0.3, w.since) * (1.0 - smoothstep(0.0, 0.6, w.since))
        // Out where it is deep a swell is a smooth hill, and nothing shines through that.
        * (1.0 - smoothstep(2.0, 5.0, still));
    var color = mix(mix(body, ocean.shallow.rgb * 1.5 * air.hour.y, thin * 0.6), mirror, fresnel);

    // Each ripple has a side towards the bright horizon and a side away from it.
    let broad = stirred - narrow;
    color *= 1.0 + clamp(broad.y * 3.2 - broad.x * 0.8, -0.55, 1.6);
    let side = narrow.y * 3.2 - narrow.x * 0.8;
    color = rings_tinted(color, 1.0 + 0.45 * side / (0.45 + abs(side)));

    // A road of moonlight, broken by the ripples into flakes.
    // Close by, finer ripples break it into sparks; without them each flake
    // would lie there like a scrap of white paper.
    var fine = stirred * 0.6;
    let by = 1.0 - smoothstep(7.0, 22.0, dist);
    if by > 0.0 {
        let q = place + grad * 0.02;
        fine += by * (vec2<f32>(noise2(q * 9.0 + t * 1.3), noise2(q * 9.0 + 31.0 - t * 1.1)) * 0.075);
        @if(!LESS) {
        fine += by * vec2<f32>(noise2(q * 23.0 - t * 2.1), noise2(q * 23.0 + 17.0 + t * 1.9)) * 0.085;
        }
    }
    let road_n = normalize(vec3<f32>(-grad.x * 0.30 - fine.x, 1.0, -grad.y * 0.30 - fine.y));
    let luma = pow(max(dot(road_n, normalize(air.moon.xyz + V)), 0.0), 420.0);
    let other = pow(max(dot(road_n, normalize(ocean.other.xyz + V)), 0.0), 500.0);
    // From a hill the far flakes are as small as a dot of the picture, and stood over the trees like a cloud of
    // white dots. There they are evened out to the sheen that they make together. From the beach they stay flakes.
    let even = smoothstep(70.0, 200.0, dist) * smoothstep(8.0, 25.0, eye.y);
    var sheen = 0.0;
    var other_sheen = 0.0;
    if even > 0.0 {
        sheen = flakes_together(air.moon.xyz + V, dist, to_eye.y, place, t);
        if ocean.other.w != 0.0 { other_sheen = flakes_together(ocean.other.xyz + V, dist, to_eye.y, place, t); }
    }
    color += air.moon_color.rgb * mix(smoothstep(0.12, 0.55, luma), sheen, even) * 0.85
        + vec3<f32>(0.55, 0.72, 1.0) * mix(smoothstep(0.2, 0.6, other), other_sheen, even) * 0.35 * max(ocean.other.w, 9.0 * flash);

    // Steep little crests catch the light and froth.
    // Where water was broken the bubbles stay a while, in shreds.
    // It thins by opening holes, not by fading all over.
    let broken = clamp(answer.z + 0.7 * smoothstep(0.32, 0.9, length(stirred)), 0.0, 1.0);
    var froth = 0.0;
    if broken > 0.01 {
        let drift = place + stirred * 0.25;
        let clumps = noise2(drift * 3.1) * 0.42 + noise2(drift * 8.3 + 4.0) * 0.30 + noise2(drift * 21.0) * 0.18 + noise2(drift * 47.0) * 0.10;
        froth = smoothstep(0.50, 0.95, broken + clumps * 0.75 + 0.12) * (0.55 + 0.45 * smoothstep(-0.4, 0.5, clumps));
    }

    // Lamps draw long wavering streaks towards you.
    for (var left = air.reached_all.y; left != 0u; left &= left - 1u) {
        let i = i32(firstTrailingBit(left));
        let tint = air.lamp_colors[i];
        let to_lamp = air.lamps[i].xyz - p;
        let d2 = dot(to_lamp, to_lamp);
        let H = normalize(to_lamp / sqrt(d2) + V);
        let streak = pow(max(dot(N, H), 0.0), 240.0);
        color += tint.rgb * air.lamps[i].w * (streak * 6.0 / (d2 * 0.12 + 14.0) + 0.10 / (d2 + 6.0));
    }

    // The ship's lamp comes in low: the sides of the waves turned to it are lit, and between them it stays dark.
    var lamp = vec3<f32>(0.0);
    if ocean.beam.w > 0.0 {
        let from_lamp = p - ocean.beam.xyz;
        let far2 = max(dot(from_lamp, from_lamp), 1.0);
        let way = from_lamp / sqrt(far2);
        // Brightest in the middle and gone well before the rim: with an even middle it lay on the sea like a box.
        let inside = clamp((dot(way, ocean.beam_way.xyz) - ocean.beam_way.w) / max(1.0 - ocean.beam_way.w, 0.0001), 0.0, 1.0);
        let into = inside * inside;
        if into > 0.0 {
            lamp = ocean.beam_color.rgb * into * min(ocean.beam.w / max(far2, 60.0), 7.0) * (1.0 - smoothstep(0.75, 1.0, sqrt(far2) / max(ocean.beam_color.w, 1.0)));
            // Far off the ripples are smaller than a dot of the picture: what they do is evened out.
            let side = vec3<f32>(-lean.x * 1.6 - fine.x, 1.0, -lean.y * 1.6 - fine.y);
            let turned = max(dot(normalize(side), -way), 0.0);
            let glint = pow(max(dot(normalize(side), normalize(V - way)), 0.0), 60.0);
            // Mostly the lamp's own warm colour: times the green of the sea alone it was a green patch.
            let body = ocean.shallow.rgb * 1.3 + 0.03;
            let pale = mix(body, vec3<f32>(dot(body, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.75);
            color += lamp * (pale * (0.10 + 1.7 * turned) + 0.9 * glint * (1.0 - smoothstep(80.0, 260.0, dist)));
            // Little steep facets throw it straight back, here and there and never long. Each is some dots of the
            // picture wide however far off it is, or they would flicker; the steps between the sizes are blended.
            let size = log2(max(dist * 0.012, 0.25));
            let fineness = exp2(-floor(size));
            let a = noise2(place * fineness + vec2<f32>(t * 0.9, -t * 0.6)) * noise2(place * fineness * 1.7 - vec2<f32>(t * 0.7, t * 1.1));
            let b = noise2(place * fineness * 0.5 + vec2<f32>(t * 0.9, -t * 0.6)) * noise2(place * fineness * 0.85 - vec2<f32>(t * 0.7, t * 1.1));
            let sparks = smoothstep(0.10, 0.32, mix(a, b, fract(size)));
            color += lamp * sparks * (0.10 + 0.5 * turned);
        }
        color += lamp_going_down(p, V, depth);
    }

    // Foam: thin lines that run in, tear into lace and are gone, then the
    // bright edge of the water itself. See reference/shore.
    let ragged = fbm2(place * 0.9 + vec2<f32>(t * 0.05, 0.0)) * 0.9 + noise2(place * 3.1) * 0.3;
    // White water tumbles down the face, and what it leaves tears into lace.
    let since = w.since + ragged * 0.22;
    let tumble = w.broken * smoothstep(-w.face * 1.7, -w.face * 0.7, since) * (1.0 - smoothstep(0.05, 0.55, since));
    // Curds of foam, rolling down and over: sharp creases between soft lumps.
    // Not turned to face the wave: that would comb it into hair.
    let roll = place - vec2<f32>(0.0, t * 0.9);
    var curd = 0.0;
    var front = 0.0;
    if tumble > 0.01 {
        let bend = vec2<f32>(noise2(roll * 2.3), noise2(roll * 2.3 + 9.0)) * 0.35;
        let lumps = (1.0 - abs(noise2((roll + bend) * 2.9))) * 0.45 + (1.0 - abs(noise2((roll + bend) * 8.0 + 5.0))) * 0.33
            + (1.0 - abs(noise2((roll + bend * 0.5) * 24.0))) * 0.22 / (1.0 + dist * 0.06);
        curd = lumps - 0.62;
        front = smoothstep(0.30, 0.52, tumble * 0.95 + curd * 1.5) * smoothstep(0.0, 0.25, tumble);
    }
    let trail = w.broken * smoothstep(-0.1, 0.3, since) * exp(-max(since, 0.0) / 1.9);
    var web = 0.0;
    if (shore < 11.0 && dist < 70.0) {
        var warp = vec2<f32>(noise2(place * 1.3 + t * 0.07), noise2(place * 1.3 + 7.0 - t * 0.06)) * 0.7;
        @if(!LESS) {
        warp += vec2<f32>(noise2(place * 5.3 + 3.0), noise2(place * 5.3 - 11.0)) * 0.16;
        }
        // Bubbles gather in nets, big holes among small, torn where they thin.
        let torn = noise2(place * 0.9 - t * 0.04) * 0.5 + 0.5;
        web = 1.0 - smoothstep(0.02, 0.05 + 0.17 * torn, walls2(place * 2.1 + warp));
        // The line "Water" on the page "graphics": LESS is "simple" (`Detail` in water.rs).
        @if(!LESS) {
        web = max(web, (1.0 - smoothstep(0.02, 0.24 * torn + 0.03, walls2(place * 6.5 - warp * 2.0))) * 0.75);
        }
    }
    let near = 1.0 - smoothstep(1.5, 9.0, shore);
    // The edge of the sheet carries a thin bright line of bubbles.
    let edge = sheet + noise2(place * 3.0) * 0.006;
    var lip = smoothstep(0.0, 0.006, edge) * (1.0 - smoothstep(0.008, 0.040 + 0.02 * noise2(place * 1.1), edge));
    // Bubbles come from waves: none where hardly any get in, in a tide pool, a still lagoon or in the lee of the island.
    lip *= smoothstep(0.30, 0.60, in.uv.y);
    let foam = clamp(front * 0.95 + trail * web * 0.75 * near + lip * (0.55 + 0.4 * web) + froth * 0.9 + caps * 0.85, 0.0, 1.0);
    let foam_light = ocean.foam.rgb * (air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04 + lamp * 0.55);
    // Foam is white; the evening only tints it.
    let white = mix(foam_light, vec3<f32>(dot(foam_light, vec3<f32>(0.33))) * vec3<f32>(1.06, 0.99, 1.0), 0.6);
    // Tumbling water has a light and a dark side of its own.
    color = mix(color, white * mix(1.0, 1.12 + 1.5 * curd + 0.25 * clamp(w.lift * 2.0, -0.4, 0.8), front), foam * 0.88);

    color = through_air(color, p, eye);
    // Clear at the very edge, so the sand shows through.
    let alpha = clamp(1.0 - exp(-max(depth, 0.0) * 1.15) + 0.06 + fresnel * 0.9 + foam, 0.0, 1.0) * smoothstep(0.0, 0.022, sheet);
    return vec4<f32>(color, alpha);
}
