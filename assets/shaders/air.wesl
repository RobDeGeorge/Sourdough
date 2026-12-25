// The sky, and the misty air between you and everything. Every surface uses
// this, so they all agree. `Air` matches the struct in src/world/air.rs, and
// sits at binding 100 of every material that imports this file.

import bevy_pbr::render::mesh_view_bindings::globals;

struct Air {
    sky: array<vec4<f32>, 5>,  // horizon, low, middle, zenith, then the sunset glow
    moon: vec4<f32>,           // xyz towards it
    moon_color: vec4<f32>,
    ground: vec4<f32>,         // light bounced up off the land; w = strength of sky light
    haze: vec4<f32>,           // x thickness, y extra near the sea, z how high that reaches, w lamp glow
    lamps: array<vec4<f32>, 16>,       // xyz, w brightness
    lamp_colors: array<vec4<f32>, 16>, // w: 0 if unused, else 1 + how unsteady its flame is
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> air: Air;

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Smooth value noise, -1..1, one feature per unit.
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x);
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

// The clear sky in a direction. The sun went down towards -z.
fn sky_at(dir: vec3<f32>) -> vec3<f32> {
    let h = clamp(asin(clamp(dir.y, -1.0, 1.0)) / 1.5708, 0.0, 1.0);
    var c = mix(air.sky[0].rgb, air.sky[1].rgb, smoothstep(0.0, 0.13, h));
    c = mix(c, air.sky[2].rgb, smoothstep(0.08, 0.42, h));
    c = mix(c, air.sky[3].rgb, smoothstep(0.35, 0.95, h));
    let west = clamp(-dir.z * 0.5 + 0.5, 0.0, 1.0);
    // Away from the sunset the horizon cools to violet.
    c = mix(c * vec3<f32>(0.42, 0.50, 0.78), c, smoothstep(0.1, 0.9, west));
    c += air.sky[4].rgb * pow(west, 5.0) * pow(1.0 - h, 7.0);
    // The moon lights the air around it.
    let near_moon = max(dot(dir, air.moon.xyz), 0.0);
    c += air.moon_color.rgb * (pow(near_moon, 24.0) * 0.045 + pow(near_moon, 220.0) * 0.10);
    return c;
}

// Light a surface gets from everywhere but the lamps and the moon.
fn sky_light(n: vec3<f32>) -> vec3<f32> {
    let up = n.y * 0.5 + 0.5;
    let above = mix(air.sky[1].rgb, air.sky[2].rgb, 0.5) * 1.25;
    var c = mix(air.ground.rgb, above, up);
    // The bright horizon out to sea reaches whatever faces it.
    c += air.sky[0].rgb * 0.55 * pow(clamp(-n.z * 0.6 + 0.4, 0.0, 1.0), 2.0) * (1.0 - abs(n.y) * 0.5);
    return c * air.ground.w;
}

// The same sum as `unsteady` in src/world/air.rs.
fn unsteady(i: i32) -> f32 {
    let own = f32(i) * 1.73;
    let t = globals.time;
    let wave = sin(t * 3.1 + own) * 0.055 + sin(t * 7.3 + own * 1.9) * 0.05 + sin(t * 13.7 + own * 2.7) * 0.03;
    return 1.0 + wave * (air.lamp_colors[i].w - 1.0);
}

// How much every lamp lights the mist along a line of sight: the exact answer
// for a point light in even fog, so halos stop at whatever stands in front.
fn lamp_glow(eye: vec3<f32>, dir: vec3<f32>, reach: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 16; i++) {
        let tint = air.lamp_colors[i];
        if tint.w == 0.0 { break; }
        let to_lamp = air.lamps[i].xyz - eye;
        let b = dot(to_lamp, dir);
        let off = sqrt(max(dot(to_lamp, to_lamp) - b * b, 0.0) + 0.05);
        let lit = (atan((reach - b) / off) + atan(b / off)) / off;
        c += tint.rgb * (lit * air.lamps[i].w * unsteady(i));
    }
    return c * air.haze.w;
}

// What the air does to a surface seen through it.
fn through_air(color: vec3<f32>, at: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let line = at - eye;
    let dist = max(length(line), 0.001);
    let dir = line / dist;
    // Even haze, plus a layer that hugs the water.
    let tall = air.haze.z;
    let rise = at.y - eye.y;
    let k = clamp(rise / tall, -20.0, 20.0);
    var low = exp(-max(eye.y, 0.0) / tall);
    if abs(k) > 0.001 { low *= (1.0 - exp(-k)) / k; }
    let depth = dist * (air.haze.x + air.haze.y * min(low, 3.0));
    let veil = 1.0 - exp(-pow(depth, 1.25));
    let sky = sky_at(normalize(vec3<f32>(dir.x, max(dir.y, 0.0) + 0.03, dir.z)));
    // The clamp also catches anything that is not a number.
    return clamp(mix(color, sky, veil) + lamp_glow(eye, dir, dist), vec3<f32>(0.0), vec3<f32>(60.0));
}
