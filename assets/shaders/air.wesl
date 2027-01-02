// The sky, and the misty air between you and everything. Every surface uses
// this, so they all agree. `Air` matches the struct in src/world/air.rs, and
// sits at binding 100 of every material that imports this file.

import bevy_pbr::render::mesh_view_bindings::{globals, view};

struct Air {
    sky: array<vec4<f32>, 5>,  // horizon, low, middle, zenith, then the sunset glow; w of the first the tide, of the second how high the sand is wet, of the third how much further details are seen, of the fifth 1 if turf has tussocks from afar
    moon: vec4<f32>,           // xyz towards whichever lights the world, sun or moon; w 1 if the fire waits its turn for moving shadows
    moon_color: vec4<f32>,
    sun: vec4<f32>,            // xyz towards it, w how lopsided it makes the sky
    hour: vec4<f32>,           // x: the side the sun is on, 1 sea, -1 land; y brightness of the sea; z how far lamps are lit; w the sun's disc
    ground: vec4<f32>,         // light bounced up off the land; w = strength of sky light
    haze: vec4<f32>,           // x thickness, y extra near the sea, z how high that reaches, w lamp glow
    lamps: array<vec4<f32>, 24>,       // xyz, w brightness
    lamp_colors: array<vec4<f32>, 24>, // w: 0 if unused, else 1 + how unsteady its flame is
    lamp_lights: array<vec4<f32>, 24>, // for lamps that stay put: light given, w reach, +100 swings, +200 only from afar
    windows: array<vec4<f32>, 6>,      // the middle, w half the width
    window_faces: array<vec4<f32>, 6>, // xz out of the room, y half the height, w brightness
    screens: array<vec4<f32>, 4>,      // what stands in that light: the middle, w reach sideways
    screens_tall: vec4<f32>,           // the reach upwards of each, 0 if unused
    house: vec4<f32>,                  // its middle x and z, then cos and sin of its turn
    house_up: vec4<f32>,               // floor, ceiling, how many rooms; w: the cellar, `cellar_says`, and 16 more if nothing is to be drawn first though it could be: painted_depth.wesl
    rooms: array<vec4<f32>, 6>,        // west, east, south, north side, from the middle
    room_light: array<vec4<f32>, 6>,   // what wanders about in each
    lamp_rooms: array<vec4<f32>, 6>,   // which room each lamp is in, -1 outdoors
    reached: vec4<f32>,                // the ground in squares: the corner, then squares to a metre
    reached_by: array<vec4<u32>, 64>,  // which lamps light each square; from bit 24 on, which windows
    reached_all: vec4<u32>,            // x: lamps put down by somebody, asked for everywhere; y: the lamps that burn, a bit for each; z: how strong a lamp must be for its shadows, `lamp_light`; w: what stands before which window, four bits each
    lamp_lit: array<vec4<f32>, 6>,     // how far each is lit, for its glass
    tower: array<vec4<f32>, 3>,        // its middle x and z, cos and sin of the way its door looks; floor, ceiling, radius, top of the way in; the room in front: from, to, half its width, top
    origin: vec4<f32>,                 // xz: add to a drawn position for the place patterns go by; zero in the cove. w 1 on a large land, in tiles
    weather: vec4<f32>,                // how wet the rain has made everything, how hard it rains, how many times as hard as usual it blows, how much fog
    dry: array<vec4<f32>, 12>,         // what lies dry under a roof: middle and half its size; floor, ceiling, which way it is turned
    heaven: vec4<f32>,                 // the richer sky: x 1 if it is on, y what sort of evening it is, 0 clear and golden to 1 rose and violet
                                       // z how much rose the land takes from the dawn, w the frost on what is low (`low_frost`)
    hall: array<vec4<f32>, 2>,         // the laboratory's hall in the world: its middle, w 1 if it lights what is in it; half its size x and z, cos and sin of its turn
    tent: array<vec4<f32>, 2>,         // the tent's hall, in places of the land: its least corner, w 1 if there is one; its largest
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> air: Air;

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// The number at a corner of the noise. What is lit by its slope from one pixel to the next must get the very
// same one from either side, which hash2 does not promise: that drew rows of dashes over stone. On large land
// it is worked out in whole numbers. The cove keeps its pattern: edges.rs and the bake know it.
@if(LARGE)
fn corner(p: vec2<f32>) -> f32 {
    let i = vec2<u32>(vec2<i32>(p));
    var h = (i.x * 0x9E3779B1u) ^ (i.y * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}
@if(!LARGE)
fn corner(p: vec2<f32>) -> f32 { return hash2(p); }

// The same numbers from a picture made at the start, `corners` in src/world/painted.rs: at each point the four corners of
// the square that begins there. It repeats after 2048 squares, `AGAIN` there; up to 1024 from the middle they are the very numbers of `corner`.
@if(CORNER_MAP) @group(constants::MATERIAL_BIND_GROUP) @binding(105) var corner_map: texture_2d<f32>;
@if(CORNER_MAP)
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let four = textureLoad(corner_map, vec2<i32>(i) & vec2<i32>(2047), 0);
    let two = mix(four.xz, four.yw, u.x);
    return mix(two.x, two.y, u.y) * 2.0 - 1.0;
}

// Smooth value noise, -1..1, one feature per unit.
@if(!CORNER_MAP)
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(corner(i), corner(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(corner(i + vec2<f32>(0.0, 1.0)), corner(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y) * 2.0 - 1.0;
}

fn fbm2(p: vec2<f32>) -> f32 {
    return noise2(p) * 0.55 + noise2(p * 2.03 + 17.1) * 0.28 + noise2(p * 4.1 + 5.7) * 0.17;
}

// Distance to the walls between scattered cells, 0 on a wall. Foam and the
// light under waves both draw themselves in nets like this.
fn walls2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var first = 9.0;
    var second = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i + vec2<f32>(f32(x), f32(y));
            let h = hash2(c);
            let at = c + vec2<f32>(h, fract(h * 57.31)) - p;
            let d = dot(at, at);
            if d < first { second = first; first = d; } else if d < second { second = d; }
        }
    }
    return sqrt(second) - sqrt(first);
}

// How far a direction is towards the side of the sky the sun is on, 0..1.
fn sunward(z: f32) -> f32 {
    return clamp(-z * air.hour.x * 0.5 + 0.5, 0.0, 1.0);
}

// How much of twilight there is: nothing by day and at night, most from just before the sun is down until it is well under.
fn twilight() -> f32 {
    let up = air.sun.y;
    return smoothstep(-0.50, -0.24, up) * (1.0 - smoothstep(0.06, 0.30, up));
}

// Nothing for the plain sky, else 1; and what sort of evening it is, 0 clear and golden to 1 rose and violet.
// TRIAL: fixed until the program sends them.
fn richer() -> f32 { return air.heaven.x; }
fn evening() -> f32 { return air.heaven.y; }

// The bands of a twilight sky, laid over what the hour has: only the hue is theirs, the light stays what it was, so the
// sea, the fog and the land go along. `h` 0 at the horizon to 1 overhead. Towards the sun orange, gold, a breath of
// green and turquoise, then the purple light; opposite the shadow of the world, blue-grey, under a belt of rose.
fn banded(c: vec3<f32>, dir: vec3<f32>, h: f32) -> vec3<f32> {
    let much = twilight() * richer();
    if much <= 0.0 { return c; }
    let light = dot(c, vec3<f32>(0.30, 0.55, 0.15));
    let sun = air.sun.xyz;
    let flat = dir.xz / max(length(dir.xz), 0.05);
    let to = dot(flat, sun.xz / max(length(sun.xz), 0.05)) * min(length(dir.xz) * 3.0, 1.0);
    let sunk = clamp(-sun.y / 0.36, 0.0, 1.0);
    let mood = evening();
    // Towards the sun. Every hue has about the same light. In the morning, with mist about, the lowest band is paler: the mist takes
    // its colour, and all the land lay in orange.
    let pale = select(0.0, 0.55, air.hour.x < 0.0);
    var hue = mix(vec3<f32>(2.30, 0.62, 0.13), vec3<f32>(1.95, 0.80, 0.16), smoothstep(0.0, 0.05, h));
    hue = mix(hue, vec3<f32>(1.42, 0.84, 0.78), pale);
    hue = mix(hue, mix(vec3<f32>(1.45, 0.98, 0.52), vec3<f32>(1.75, 0.76, 0.66), mood), smoothstep(0.05, 0.13, h));
    hue = mix(hue, mix(vec3<f32>(0.40, 1.26, 1.22), vec3<f32>(1.05, 0.92, 1.22), mood), smoothstep(0.12, 0.22, h));
    hue = mix(hue, mix(vec3<f32>(0.80, 0.94, 1.75), vec3<f32>(1.22, 0.70, 1.80), max(mood, sunk * 0.7)), smoothstep(0.22, 0.36, h));
    hue = mix(hue, vec3<f32>(0.55, 0.92, 2.30), smoothstep(0.40, 0.75, h));
    // Opposite: the shadow climbs as the sun goes under.
    let edge = 0.015 + 0.13 * sunk;
    var back = mix(vec3<f32>(0.62, 0.95, 1.95), mix(vec3<f32>(1.52, 0.72, 1.18), vec3<f32>(0.92, 0.82, 1.72), smoothstep(0.10, 0.50, sunk)), smoothstep(edge - 0.025, edge + 0.045, h));
    // Late the belt is gone: in rose the holes in dark cloud were wine red.
    back = mix(back, mix(vec3<f32>(1.02, 0.86, 1.50), vec3<f32>(0.74, 0.88, 1.90), smoothstep(0.10, 0.50, sunk)), smoothstep(edge + 0.06, edge + 0.16, h));
    back = mix(back, vec3<f32>(0.55, 0.92, 2.30), smoothstep(0.30, 0.65, h));
    let side = smoothstep(-0.55, 0.60, to);
    let strong = much * mix(0.85, 0.90, side) * (1.0 - 0.45 * smoothstep(0.45, 0.95, h));
    return mix(c, mix(back, hue, side) * light * mix(1.12, 1.10, side), strong);
}

// The clear sky in a direction.
fn sky_at(dir: vec3<f32>) -> vec3<f32> { return sky_with(dir, 1.0); }

// The same with so much of the evening's bands: they are dear, and where little of the sky is seen in a thing nobody can tell.
fn sky_with(dir: vec3<f32>, bands: f32) -> vec3<f32> {
    let h = clamp(asin(clamp(dir.y, -1.0, 1.0)) / 1.5708, 0.0, 1.0);
    var c = mix(air.sky[0].rgb, air.sky[1].rgb, smoothstep(0.0, 0.13, h));
    c = mix(c, air.sky[2].rgb, smoothstep(0.08, 0.42, h));
    c = mix(c, air.sky[3].rgb, smoothstep(0.35, 0.95, h));
    let west = sunward(dir.z);
    // Away from the sunset the horizon cools to violet.
    c = mix(c * vec3<f32>(0.42, 0.50, 0.78), c, mix(1.0, smoothstep(0.1, 0.9, west), air.sun.w));
    c += air.sky[4].rgb * pow(west, 5.0) * pow(1.0 - h, 7.0);
    if bands > 0.0 { c = mix(c, banded(c, dir, h), bands); }
    // The moon lights the air around it.
    let near_moon = max(dot(dir, air.moon.xyz), 0.0);
    c += air.moon_color.rgb * (pow(near_moon, 24.0) * 0.045 + pow(near_moon, 220.0) * 0.10);
    return c;
}

// Light a surface gets from everywhere but the lamps and the moon.
fn sky_light(n: vec3<f32>) -> vec3<f32> {
    let up = n.y * 0.5 + 0.5;
    // Whatever the moon does not reach still has the whole blue dome over it.
    var above = mix(air.sky[1].rgb, air.sky[2].rgb, 0.5) * 1.25 + air.sky[2].rgb * 1.5;
    // At dawn half the sky is rose, and the land has some of it. A little brighter too: without its frost the meadow was nearly black at six.
    if air.heaven.z > 0.0 { above = mix(above, vec3<f32>(1.55, 0.86, 1.10) * dot(above, vec3<f32>(0.2126, 0.7152, 0.0722)), air.heaven.z) * (1.0 + 0.7 * air.heaven.z); }
    var c = mix(air.ground.rgb, above, up);
    // The bright horizon out to sea reaches whatever faces it.
    c += air.sky[0].rgb * 0.55 * pow(clamp(-n.z * air.hour.x * air.sun.w * 0.6 + 0.4, 0.0, 1.0), 2.0) * (1.0 - abs(n.y) * 0.5);
    return c * air.ground.w;
}

// The same sum as `unsteady` in src/world/air.rs.
fn unsteady(i: i32) -> f32 {
    let own = f32(i) * 1.73;
    let t = globals.time;
    let wave = sin(t * 3.1 + own) * 0.055 + sin(t * 7.3 + own * 1.9) * 0.05 + sin(t * 13.7 + own * 2.7) * 0.03;
    return 1.0 + wave * (air.lamp_colors[i].w - 1.0);
}

// `TowerDef::holds` in src/world/indoors.rs.
fn in_tower(drawn: vec3<f32>) -> bool {
    let p = drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z);
    let up = air.tower[1];
    if p.y < up.x || p.y > up.y { return false; }
    let off = vec2<f32>(p.x - air.tower[0].x, air.tower[0].y - p.z);
    let far = dot(off, off);
    if far > 49.0 { return false; }
    if far < up.z * up.z { return true; }
    let out = off.x * air.tower[0].z + off.y * air.tower[0].w;
    let aside = abs(off.y * air.tower[0].z - off.x * air.tower[0].w);
    let front = air.tower[2];
    // The wall leans: `girth` in blender/station.py. The windows are cut deep into it,
    // and low down its outer side is a wall of the oil room, up to that room's roof.
    let wall = 3.70 - 0.0635 * (p.y - 7.10);
    if p.y > 9.1 && far < (wall - 0.30) * (wall - 0.30) { return true; }
    if out > 0.0 && out < front.x && far > (wall - 0.06) * (wall - 0.06) { return aside < front.z && p.y < front.w - 0.1 - 0.75 * aside; }
    if out > front.x { return out < front.y && aside < front.z && p.y < front.w; }
    return out > 0.0 && aside < 0.43 && p.y < up.w;
}

// The cellar under the tower, seen from the middle of the tower's floor: `BOX` in src/world/cellar.rs.
const CELLAR: array<vec3<f32>, 2> = array<vec3<f32>, 2>(vec3<f32>(-5.0, -4.3, -3.0), vec3<f32>(5.8, -0.1, 12.4));
// Where the rock comes higher than -1, x and z: `HIGH` there. Beside that lies open land.
const CELLAR_HIGH: vec4<f32> = vec4<f32>(-2.1, -1.2, 4.7, 8.2);
// 0 with nobody looking into the cellar, else 1, how many thirds its hatch is open, and behind the point its lamp: `Bounce` in src/world/cellar.rs.
fn cellar_says() -> f32 { return air.house_up.w - select(0.0, 16.0, air.house_up.w >= 16.0); }

fn from_hatch(drawn: vec3<f32>) -> vec3<f32> {
    return drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z) - vec3<f32>(air.tower[0].x, air.tower[1].x + 0.1, air.tower[0].y);
}

// The hall in the tent: src/world/big_tent.rs.
fn in_tent(drawn: vec3<f32>) -> bool {
    if air.tent[0].w == 0.0 { return false; }
    let p = drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z);
    return all(p > air.tent[0].xyz) && all(p < air.tent[1].xyz);
}

fn in_cellar(drawn: vec3<f32>) -> bool {
    if cellar_says() == 0.0 { return false; }
    let p = from_hatch(drawn);
    // At the hatch the undersides of its lid and collar, 4 to 12 cm under the floor, are the cellar's too.
    if p.y > -0.2 && p.y < -0.05 && dot(p.xz, p.xz) < 0.36 { return true; }
    return all(p > CELLAR[0]) && all(p < CELLAR[1]) && (p.y < -1.0 || (all(p.xz > CELLAR_HIGH.xy) && all(p.xz < CELLAR_HIGH.zw)));
}

// Which room a place is in, or -1 outdoors: `room_at` in src/world/indoors.rs.
fn room_of(drawn: vec3<f32>) -> i32 {
    if in_tower(drawn) { return 5; }
    let p = drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z);
    if air.house_up.z == 0.0 || p.y < air.house_up.x || p.y > air.house_up.y { return -1; }
    let off = vec2<f32>(p.x - air.house.x, air.house.y - p.z);
    if dot(off, off) > 100.0 { return -1; }
    let at = vec2<f32>(off.x * air.house.z + off.y * air.house.w, off.y * air.house.z - off.x * air.house.w);
    for (var i = 0; i < 6; i++) {
        let r = air.rooms[i];
        if at.x > r.x && at.x < r.y && at.y > r.z && at.y < r.w { return i; }
    }
    return -1;
}

// The crystal in the laboratory (src/world/crystal.rs): how it breathes, its colours from blue-green to violet, and the light it
// throws on what stands round it, by a sum alone. It is there if `hall[0].w` is 2. GEM is seen from the middle of the hall.
const GEM: vec3<f32> = vec3<f32>(-1.95, 0.32, 4.4);
fn gem_breath() -> f32 {
    let s = 0.5 + 0.5 * sin(globals.time * 0.62);
    return 0.42 + 0.58 * s * s * (3.0 - 2.0 * s);
}
fn gem_colour(shift: f32) -> vec3<f32> {
    let s = clamp(shift, 0.0, 1.0);
    return mix(vec3<f32>(0.10, 0.78, 0.92), mix(vec3<f32>(0.16, 0.42, 1.0), vec3<f32>(0.52, 0.26, 1.0), smoothstep(0.55, 1.0, s)), smoothstep(0.0, 0.6, s));
}
fn gem_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if air.hall[0].w < 1.5 { return vec3<f32>(0.0); }
    let turn = air.hall[1].zw;
    let at = air.hall[0].xyz - vec3<f32>(air.origin.x, 0.0, air.origin.z) + vec3<f32>(turn.x * GEM.x + turn.y * GEM.z, GEM.y, turn.x * GEM.z - turn.y * GEM.x);
    let to = at - p;
    let d2 = dot(to, to);
    if d2 > 81.0 { return vec3<f32>(0.0); }
    let ends = 1.0 - d2 * d2 / 6561.0;
    let round = atan2(to.z, to.x);
    // What stands on the floor by it stands in the way of a little of it: its four claws.
    let claws = 1.0 - 0.30 * smoothstep(0.45, 1.0, sin((round + 0.5236) * 4.0)) * smoothstep(-0.6, -1.1, p.y - at.y) * exp(-d2 * 0.12);
    // Its faces throw flecks that wander as it turns.
    let s = round + globals.time * 0.10;
    let flecks = 1.0 + 0.32 * sin(s * 7.0 + p.y * 3.1) * sin(s * 11.0 - sqrt(d2) * 1.7);
    let falls = max(dot(n, to) / sqrt(d2 + 0.0001), 0.0) / (d2 + 0.5);
    return gem_colour(0.5 + 0.5 * sin(round * 2.0)) * falls * ends * ends * claws * flecks * gem_breath() * 1.5;
}

// What the hall shows a mirror: a dark floor, gray walls, and tubes along the ceiling.
fn hall_at(dir: vec3<f32>) -> vec3<f32> {
    let up = dir.y;
    var c = mix(vec3<f32>(0.055, 0.060, 0.066), vec3<f32>(0.20, 0.215, 0.22), smoothstep(-0.25, 0.30, up));
    if up > 0.05 {
        let at = dir.xz / up;
        let tubes = 1.0 - smoothstep(0.05, 0.20, abs(fract(at.x * 0.55 + at.y * 0.31) - 0.5));
        c += vec3<f32>(1.5, 1.75, 1.85) * tubes * smoothstep(0.10, 0.45, up);
    }
    return c;
}

// What the brass of the crystal's holder mirrors: the hall, and the stone over it. Nothing two steps from there.
fn gem_mirror(p: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    if air.hall[0].w < 1.5 { return vec3<f32>(0.0); }
    let turn = air.hall[1].zw;
    let to = air.hall[0].xyz - vec3<f32>(air.origin.x, 0.0, air.origin.z) + vec3<f32>(turn.x * GEM.x + turn.y * GEM.z, GEM.y, turn.x * GEM.z - turn.y * GEM.x) - p;
    let d2 = dot(to, to);
    if d2 > 3.2 { return vec3<f32>(0.0); }
    let stone = smoothstep(0.70, 0.97, dot(dir, to) * inverseSqrt(d2 + 0.0001));
    return hall_at(dir) + gem_colour(0.5 + 0.5 * sin(atan2(to.z, to.x) * 2.0)) * stone * gem_breath() * 1.2;
}

// How far within the laboratory's hall a place is, 0 outside to 1 a step inside its door; y: how near the front
// with its glass, 0 at the back wall to 1. Its height is that of the ceiling both ways, or its roof would be in it.
fn in_hall(drawn: vec3<f32>) -> vec2<f32> {
    if air.hall[0].w == 0.0 { return vec2<f32>(0.0); }
    let off = drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z) - air.hall[0].xyz;
    if dot(off.xz, off.xz) > 130.0 || abs(off.y) > 1.7 { return vec2<f32>(0.0); }
    let turn = air.hall[1].zw;
    let at = vec2<f32>(off.x * turn.x - off.z * turn.y, off.x * turn.y + off.z * turn.x);
    // Walls stand on three sides; only through the front does one see it end, so there it ends softly.
    if at.x < -air.hall[1].x - 0.1 || abs(at.y) > air.hall[1].y + 0.1 { return vec2<f32>(0.0); }
    // Its light reaches two steps out of the door, and only as wide as that is.
    let out = at.x - air.hall[1].x;
    let beside = select(1.0, 1.0 - smoothstep(1.3, 2.2, abs(at.y)), out > 0.3);
    return vec2<f32>((1.0 - smoothstep(-0.9, 1.8, out)) * beside, clamp(at.x / air.hall[1].x * 0.5 + 0.5, 0.0, 1.0));
}

// How far the rain gets there: 0 well under a roof, 1 in the open. It blows in a little way at the edge.
fn rained_on(drawn: vec3<f32>) -> f32 {
    var gets = 1.0;
    for (var i = 0; i < 12; i += 2) {
        let r = air.dry[i];
        if r.z == 0.0 { break; }
        let up = air.dry[i + 1];
        if drawn.y < up.x || drawn.y > up.y { continue; }
        let off = drawn.xz - r.xy;
        let at = abs(vec2<f32>(off.x * up.z + off.y * up.w, off.y * up.z - off.x * up.w));
        let within = min(r.z - at.x, r.w - at.y);
        if within > -0.2 { gets = min(gets, 1.0 - smoothstep(-0.05, 0.45, within + 0.14 * noise2(drawn.xz * 3.7))); }
    }
    return gets;
}

// Rings where drops strike still water, or a puddle: which way its face leans there. `p` in metres, two drops to a spot by turns.
fn rain_rings(p: vec2<f32>, t: f32, dist: f32) -> vec2<f32> {
    let hard = air.weather.y;
    var lean = vec2<f32>(0.0);
    if hard <= 0.0 || dist > 15.0 { return lean; }
    for (var k = 0; k < 3; k++) {
        // Big ones and small ones, and none at the corners of a grid.
        let size = 2.1 + 1.3 * f32(k);
        let q = vec2<f32>(p.x * 0.88 + p.y * 0.47, p.y * 0.88 - p.x * 0.47) * size + f32(k) * vec2<f32>(5.37, 2.71);
        let cell = floor(q);
        let life = t * (1.25 + 0.25 * f32(k)) + hash2(cell + f32(k) * 9.0) * 7.0;
        let turn = floor(life) % 911.0;
        let age = fract(life);
        if hash2(cell + turn * 0.71) > hard { continue; }
        let luck = vec2<f32>(hash2(cell + turn * 0.37 + 1.3), hash2(cell - turn * 0.53 + 4.9));
        let off = q - cell - 0.30 - 0.40 * luck;
        let r = max(length(off), 0.001);
        let wave = sin(clamp((r - age * 0.29) * 48.0, -4.7, 3.1416)) * (1.0 - age) * (1.0 - age) * smoothstep(0.30, 0.24, r);
        lean += off / r * wave;
    }
    let turned = vec2<f32>(lean.x * 0.88 - lean.y * 0.47, lean.y * 0.88 + lean.x * 0.47);
    return turned * hard * (1.0 - smoothstep(6.0, 15.0, dist));
}

// Which lamps can light a place, one bit each, and from bit 24 on which windows: `map_reach` in src/world/air.rs.
fn reaching(p: vec3<f32>) -> u32 {
    let at = (p.xz - air.reached.xy) * air.reached.zw;
    if any(at < vec2<f32>(0.0)) || any(at >= vec2<f32>(16.0)) { return air.reached_all.x; }
    let n = u32(at.y) * 16u + u32(at.x);
    return air.reached_by[n / 4u][n % 4u] | air.reached_all.x;
}

// How much every lamp lights the mist along a line of sight: the exact answer
// for a point light in even fog, so halos stop at whatever stands in front.
fn lamp_glow(eye: vec3<f32>, dir: vec3<f32>, reach: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    // A wall stands between a lamp in another room and the air here.
    let here = f32(room_of(eye));
    // Fog swallows the far ones: how much a metre of it takes.
    let takes = air.weather.w * air.weather.w * 0.09;
    // Those that are out are not even asked, for this goes on for every pixel there is.
    for (var left = air.reached_all.y; left != 0u; left &= left - 1u) {
        let i = i32(firstTrailingBit(left));
        let tint = air.lamp_colors[i];
        let its = air.lamp_rooms[i / 4][i % 4];
        if its != here && (its >= 0.0 || i > 0) && (its >= 0.0 || here >= 0.0) { continue; }
        let to_lamp = air.lamps[i].xyz - eye;
        let b = dot(to_lamp, dir);
        let off = sqrt(max(dot(to_lamp, to_lamp) - b * b, 0.0) + 0.05);
        let lit = (atan((reach - b) / off) + atan(b / off)) / off;
        c += tint.rgb * (lit * air.lamps[i].w * unsteady(i) / (1.0 + max(b, 0.0) * takes));
    }
    return c * air.haze.w;
}

const WINDOW_TINT: vec3<f32> = vec3<f32>(1.0, 0.60, 0.26);
// The lamp in each lit room hangs this far behind the glass, and above its middle.
const ROOM_DEEP: f32 = 1.0;
const ROOM_HIGH: f32 = 0.55;

fn screened(lamp: vec3<f32>, p: vec3<f32>, which: u32) -> f32 {
    var lit = 1.0;
    for (var i = 0; i < 4; i++) {
        let tall = air.screens_tall[i];
        if ((which >> u32(i)) & 1u) == 0u { continue; }
        let s = air.screens[i];
        // Where it is a ball of radius 1, how close does the light pass?
        let size = 1.0 / vec3<f32>(s.w, tall, s.w);
        let from_ball = (lamp - s.xyz) * size;
        let line = (p - lamp) * size;
        let t = clamp(-dot(from_ball, line) / max(dot(line, line), 1e-4), 0.0, 1.0);
        let gap = length(from_ball + line * t);
        // Softer the further the shadow falls, and nothing shades itself.
        let soft = 0.06 + 0.35 * (1.0 - t);
        let own = smoothstep(1.05, 1.5, length((p - s.xyz) * size));
        lit *= 1.0 - (1.0 - smoothstep(1.0 - soft, 1.0 + soft, gap)) * own;
    }
    return lit;
}

// Lamplight falling out of windows on to a surface, with the shadow of the
// glazing bars, and of whatever `window_screens` in area.json lists.
fn window_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if air.reached_all.z == 0u { return window_light_was(p, n); } // TRIAL
    var sum = 0.0;
    var left = reaching(p) >> 24u;
    while left != 0u {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let face = air.window_faces[i];
        let w = air.windows[i];
        let out = vec3<f32>(face.x, 0.0, face.z);
        let lamp = w.xyz - out * ROOM_DEEP + vec3<f32>(0.0, ROOM_HIGH, 0.0);
        let to = p - lamp;
        let ahead = dot(to, out);
        if ahead < ROOM_DEEP + 0.02 { continue; }
        // Most places look away from it, lie beside the beam or above it, or so far off that nobody sees it there. They are done here, without a word about bars, blur and what stands between.
        let facing = -dot(n, to);
        if facing <= 0.0 || abs(to.x * face.z - to.z * face.x) * ROOM_DEEP > (w.w + 0.05) * ahead { continue; }
        if abs(ROOM_HIGH * ahead + to.y * ROOM_DEEP) > (face.y + 0.05) * ahead { continue; }
        let d2 = dot(to, to);
        let gives = face.w * facing / (d2 * sqrt(d2));
        if gives < 0.0002 { continue; }
        // Where the light crossed the glass, -1..1 each way.
        let cross_at = lamp + to * (ROOM_DEEP / ahead) - w.xyz;
        let at = vec2<f32>(dot(cross_at, vec3<f32>(face.z, 0.0, -face.x)) / w.w, cross_at.y / face.y);
        // A flame has some size, so edges soften with distance.
        let blur = clamp(0.05 * (ahead - ROOM_DEEP) / ahead, 0.004, 0.05) * vec2<f32>(1.0 / w.w, 1.0 / face.y);
        var lit = smoothstep(1.0 + blur.x, 1.0 - blur.x, abs(at.x)) * smoothstep(1.0 + blur.y, 1.0 - blur.y, abs(at.y));
        if face.y > 0.3 {
            // Two panes across, three up.
            let bar = 0.030 / vec2<f32>(w.w, face.y);
            lit *= mix(1.0, smoothstep(bar.x - blur.x, bar.x + blur.x, abs(at.x)), 0.9);
            lit *= mix(1.0, smoothstep(bar.y - blur.y, bar.y + blur.y, abs(abs(at.y) - 0.333)), 0.9);
        } else {
            lit = smoothstep(1.0 + blur.x, 1.0 - blur.x, length(at));
        }
        if lit <= 0.0 { continue; }
        // Two or three things stand before one window or other, and before most of them nothing.
        let before = (air.reached_all.w >> (i * 4u)) & 15u;
        if before != 0u { lit *= screened(lamp, p, before); }
        sum += lit * gives;
    }
    return WINDOW_TINT * sum;
}

// The same light caught in the mist: the exact part of the view inside each
// shaft, which is a pyramid with its point at the lamp.
fn window_shafts(eye: vec3<f32>, dir: vec3<f32>, reach: f32) -> vec3<f32> {
    var sum = 0.0;
    for (var i = 0; i < 6; i++) {
        let face = air.window_faces[i];
        if face.w == 0.0 { break; }
        let w = air.windows[i];
        let out = vec3<f32>(face.x, 0.0, face.z);
        let side = vec3<f32>(face.z, 0.0, -face.x);
        let from_lamp = eye - (w.xyz - out * ROOM_DEEP + vec3<f32>(0.0, ROOM_HIGH, 0.0));
        let a = vec3<f32>(dot(from_lamp, side), from_lamp.y, dot(from_lamp, out));
        let b = vec3<f32>(dot(dir, side), dir.y, dot(dir, out));
        // Each edge of the shaft is a line start + rate * t that must stay above 0.
        let wide = w.w / ROOM_DEEP;
        let top = (face.y - ROOM_HIGH) / ROOM_DEEP;
        let low = (-face.y - ROOM_HIGH) / ROOM_DEEP;
        let start = array<f32, 5>(a.z - ROOM_DEEP, wide * a.z - a.x, wide * a.z + a.x, top * a.z - a.y, a.y - low * a.z);
        let rate = array<f32, 5>(b.z, wide * b.z - b.x, wide * b.z + b.x, top * b.z - b.y, b.y - low * b.z);
        var near = 0.0;
        var far = reach;
        for (var k = 0; k < 5; k++) {
            let r = select(rate[k], 0.00001, abs(rate[k]) < 0.00001);
            let t = -start[k] / r;
            if r > 0.0 { near = max(near, t); } else { far = min(far, t); }
        }
        if far <= near { continue; }
        let along = -dot(from_lamp, dir);
        let off = sqrt(max(dot(from_lamp, from_lamp) - along * along, 0.0) + 0.05);
        // Thin edges fade by themselves: little of the view is inside them.
        sum += face.w * (atan((far - along) / off) - atan((near - along) / off)) / off;
    }
    return WINDOW_TINT * sum * air.haze.w * 0.9;
}

// How far the eye is under the sea, waves and all; below zero above it. `wet_eye` in
// src/world/water.rs hides it in a number of the camera's that sharpens textures, far too small to
// be seen there. So all surfaces learn of it in the same frame; what `Air` holds they learn in turns.
//
// With the eye right at the surface part of the picture looks out above it and part below, so
// it is asked for the place on the glass, 10 cm ahead (`near` in camera.rs), that a thing at `at`
// is seen through. Small waves lap at the glass, always over the straight edge where the
// sea is cut off there: up from it if that is below the eye, down from it if above.
fn eye_under(at: vec3<f32>) -> f32 {
    let deep = view.mip_bias * 10000.0;
    if abs(deep) > 0.25 { return deep; }
    let line = at - view.world_position.xyz;
    let glass = line * (0.1 / max(-dot(line, view.world_from_view[2].xyz), 0.001));
    let across = dot(glass, view.world_from_view[0].xyz);
    let lap = 0.0045 * sin(across * 47.0 + globals.time * 2.3) + 0.0025 * sin(across * 113.0 - globals.time * 3.7) + 0.007 * clamp(-glass.y * 100.0, -1.0, 1.0);
    return deep - glass.y + lap;
}

// How much of a flame or a glow above the sea reaches an eye under it: only what stands in the
// window overhead. They are drawn after the surface, which cannot hide them.
fn over_the_sea(at: vec3<f32>, eye: vec3<f32>) -> f32 {
    let deep = eye_under(at);
    let line = at - eye;
    if deep <= 0.0 || line.y < deep { return 1.0; }
    return smoothstep(0.64, 0.72, line.y / max(length(line), 0.001));
}

// The colour of water without end, from an eye that is `deep` metres down.
fn open_water(dir: vec3<f32>, deep: f32) -> vec3<f32> {
    let up = smoothstep(-0.8, 1.0, dir.y);
    let left = exp(-vec3<f32>(0.22, 0.075, 0.055) * max(deep - dir.y * 3.0, 0.0));
    // The sun or moon makes a bright place in it, softly, where its light comes from.
    let bent = normalize(vec3<f32>(air.moon.x / 1.333, sqrt(max(1.0 - dot(air.moon.xz, air.moon.xz) / 1.777, 0.1)), air.moon.z / 1.333));
    let near = pow(max(dot(dir, bent), 0.0), 5.0);
    return (mix(vec3<f32>(0.008, 0.040, 0.058), vec3<f32>(0.034, 0.135, 0.150), up) * air.hour.y
        + min(air.moon_color.rgb, vec3<f32>(1.5)) * vec3<f32>(0.05, 0.11, 0.10) * near) * left;
}

// The pattern of the light shafts. The sky is not told LARGE as sea and ground are, so by `noise2` it had other
// shafts than they: a hard band between the end of the bed and the surface. This is the same for all of them.
fn shafts_at(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y) * 2.0 - 1.0;
}

// What the sea does to a thing seen from under water, and the light that comes down in it.
fn through_sea(color: vec3<f32>, at: vec3<f32>, eye: vec3<f32>, deep: f32) -> vec3<f32> {
    let line = at - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    // Only as far as the surface, if the thing is above it.
    let wet = min(dist, deep / max(dir.y, 0.0001));
    let kept = exp(-wet * 0.10);
    var c = mix(open_water(dir, deep), color, kept);
    // Shafts of light: where the waves gather it, seen on four curtains, each further off.
    if air.moon.y > 0.05 {
        let bent = air.moon.xz / 1.333;
        let lean = bent / sqrt(max(1.0 - dot(bent, bent), 0.1));
        // The sun does this. A moon leaves a gleam that one has to look for.
        let by_sun = mix(0.05, 1.0, smoothstep(0.02, 0.25, air.sun.y));
        var shafts = 0.0;
        for (var i = 0; i < 4; i++) {
            let far = 1.2 + f32(i) * (1.3 + f32(i) * 0.5);
            if far > wet { break; }
            let q = eye + dir * far;
            let down = max(deep - dir.y * far, 0.0);
            let top = q.xz + lean * down;
            let n = shafts_at(top * 1.3 + globals.time * 0.13) * 0.6 + shafts_at(top * 3.1 - globals.time * 0.17) * 0.4;
            // Softly where the curtain meets a thing.
            shafts += smoothstep(0.12, 0.75, n) * exp(-down * 0.28 - far * 0.10) * smoothstep(0.0, 1.2, wet - far);
        }
        c += min(air.moon_color.rgb, vec3<f32>(1.5)) * vec3<f32>(0.6, 1.0, 0.95) * shafts * 0.045 * smoothstep(0.05, 0.35, air.moon.y) * by_sun;
    }
    // By night the eye gets used to the dark down there, or posts, weed and bottom would be lost in it.
    c *= 1.0 + 1.4 * (1.0 - smoothstep(0.45, 1.0, air.hour.y));
    return clamp(c, vec3<f32>(0.0), vec3<f32>(60.0));
}

// What the air does to a surface seen through it; or the sea, if the eye is in it.
fn through_air(color: vec3<f32>, at: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    return min(through_haze(color, at, eye) + lamps_between(at, eye), vec3<f32>(60.0));
}

// The light of lamps and windows in the mist between the eye and there. It goes through all the lamps: who has several
// colours at one place asks for it once and adds it to `through_haze` of each.
fn lamps_between(at: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    if eye_under(at) > 0.0 { return vec3<f32>(0.0); }
    let line = at - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    let lamps = lamp_glow(eye, dir, dist);
    // Water that is "simple" leaves out the thin shafts from lit windows.
    @if(LESS) { return lamps; }
    @if(!LESS) { return lamps + window_shafts(eye, dir, dist); }
}

// The same without the light of lamps in the mist, for what is solid: that gets it from glow.wesl.
fn through_haze(color: vec3<f32>, at: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let deep = eye_under(at);
    if deep > 0.0 { return through_sea(color, at, eye, deep); }
    return hazed_by(color, haze_between(at, eye));
}

// The clamp also catches anything that is not a number.
fn hazed_by(color: vec3<f32>, haze: vec4<f32>) -> vec3<f32> {
    return clamp(mix(color, haze.rgb, haze.a), vec3<f32>(0.0), vec3<f32>(60.0));
}

// The haze between the eye, above the water, and there: its colour, and how much of it one sees.
fn haze_between(at: vec3<f32>, eye: vec3<f32>) -> vec4<f32> {
    let line = at - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    // Even haze, plus a layer that hugs the water.
    let tall = air.haze.z;
    let rise = at.y - eye.y;
    let k = clamp(rise / tall, -20.0, 20.0);
    var low = exp(-max(eye.y, 0.0) / tall);
    if abs(k) > 0.001 { low *= (1.0 - exp(-k)) / k; }
    // Over a large land the haze itself thins out high up.
    // Painted surfaces of a small one say SMALL, and are spared the sum.
    var haze = air.haze.x;
    @if(!SMALL) {
    let high = max(vec3<f32>(eye.y, (eye.y + at.y) * 0.5, at.y) - 60.0, vec3<f32>(0.0));
    let thin = mix(1.0, dot(exp(-high / 160.0), vec3<f32>(0.25, 0.5, 0.25)), air.origin.w);
    haze *= thin;
    }
    let depth = dist * (haze + air.haze.y * min(low, 3.0));
    // The sea ends 330 m out. From the ground that is the horizon; from the air
    // it would be a rim, so there the last of it goes into the haze.
    // Round a large land the sea goes on.
    var rim = smoothstep(150.0, 310.0, max(abs(at.x), abs(at.z))) * (1.0 - smoothstep(1.0, 5.0, at.y)) * smoothstep(9.0, 30.0, eye.y);
    @if(!SMALL) { rim *= 1.0 - air.origin.w; }
    var veil = max(1.0 - exp(-pow(depth, 1.25)), rim);
    @if(LESS) { veil = max(veil - 0.015, 0.0) / 0.985; }
    // Close by there is no haze to be seen, and the sky behind it is dear.
    if veil < 0.002 { return vec4<f32>(0.0); }
    let sky = sky_with(normalize(vec3<f32>(dir.x, max(dir.y, 0.0) + 0.03, dir.z)), smoothstep(0.06, 0.20, veil));
    return vec4<f32>(sky, veil);
}

// TRIAL: as it was.
fn screened_was(lamp: vec3<f32>, p: vec3<f32>) -> f32 {
    var lit = 1.0;
    for (var i = 0; i < 4; i++) {
        let tall = air.screens_tall[i];
        if tall == 0.0 { break; }
        let s = air.screens[i];
        // Where it is a ball of radius 1, how close does the light pass?
        let size = 1.0 / vec3<f32>(s.w, tall, s.w);
        let from_ball = (lamp - s.xyz) * size;
        let line = (p - lamp) * size;
        let t = clamp(-dot(from_ball, line) / max(dot(line, line), 1e-4), 0.0, 1.0);
        let gap = length(from_ball + line * t);
        // Softer the further the shadow falls, and nothing shades itself.
        let soft = 0.06 + 0.35 * (1.0 - t);
        let own = smoothstep(1.05, 1.5, length((p - s.xyz) * size));
        lit *= 1.0 - (1.0 - smoothstep(1.0 - soft, 1.0 + soft, gap)) * own;
    }
    return lit;
}

fn window_light_was(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = 0.0;
    var left = reaching(p) >> 24u;
    while left != 0u {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let face = air.window_faces[i];
        let w = air.windows[i];
        let out = vec3<f32>(face.x, 0.0, face.z);
        let lamp = w.xyz - out * ROOM_DEEP + vec3<f32>(0.0, ROOM_HIGH, 0.0);
        let to = p - lamp;
        let ahead = dot(to, out);
        if ahead < ROOM_DEEP + 0.02 { continue; }
        // Where the light crossed the glass, -1..1 each way.
        let cross_at = lamp + to * (ROOM_DEEP / ahead) - w.xyz;
        let at = vec2<f32>(dot(cross_at, vec3<f32>(face.z, 0.0, -face.x)) / w.w, cross_at.y / face.y);
        // A flame has some size, so edges soften with distance.
        let blur = clamp(0.05 * (ahead - ROOM_DEEP) / ahead, 0.004, 0.05) * vec2<f32>(1.0 / w.w, 1.0 / face.y);
        var lit = smoothstep(1.0 + blur.x, 1.0 - blur.x, abs(at.x)) * smoothstep(1.0 + blur.y, 1.0 - blur.y, abs(at.y));
        if face.y > 0.3 {
            // Two panes across, three up.
            let bar = 0.030 / vec2<f32>(w.w, face.y);
            lit *= mix(1.0, smoothstep(bar.x - blur.x, bar.x + blur.x, abs(at.x)), 0.9);
            lit *= mix(1.0, smoothstep(bar.y - blur.y, bar.y + blur.y, abs(abs(at.y) - 0.333)), 0.9);
        } else {
            lit = smoothstep(1.0 + blur.x, 1.0 - blur.x, length(at));
        }
        let d2 = dot(to, to);
        if lit <= 0.0 { continue; }
        sum += lit * screened_was(lamp, p) * face.w * max(dot(n, -to), 0.0) / (d2 * sqrt(d2));
    }
    return WINDOW_TINT * sum;
}
