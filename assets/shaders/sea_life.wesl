// Weeds, shells and the rest of src/world/sea_life.rs: how the sea carries them
// and what they look like. Used by painted.wesl for surface kinds 16 (plants
// that live in the water, drawn after it) and 17 (everything that lies still).
import bevy_pbr::render::mesh_view_bindings::globals;
import super::air::{air, eye_under, hash2, noise2, walls2};

// The same sums as `swell` and `swash` in ocean.wesl.
fn swell(p: vec2<f32>, t: f32) -> f32 {
    return sin(p.y * 0.21 + t * 0.55 + p.x * 0.05) * 0.5 + sin(p.x * 0.13 - p.y * 0.11 + t * 0.41) * 0.3
        + sin(p.x * 0.33 + p.y * 0.27 + t * 0.8) * 0.2;
}

fn swash(p: vec2<f32>, depth: f32) -> f32 {
    let beat = globals.time * 0.8 + noise2(p * 0.07) * 5.0;
    let run = sin(beat - 0.45 * sin(beat));
    return (0.055 + 0.075 * run + 0.03 * noise2(p * 0.45)) * (1.0 - smoothstep(0.15, 1.2, depth));
}

// From how far off something begins to sink away, and where it is gone: well
// inside the distance at which `Layer::reach` stops drawing it.
fn gone(what: f32) -> vec2<f32> {
    if what == 2.0 { return vec2<f32>(5.5, 10.0); }
    if what == 3.0 || what == 4.0 { return vec2<f32>(22.0, 30.0); }
    if what < 12.0 { return vec2<f32>(14.0, 21.5); }
    if what == 25.0 || what == 26.0 || what == 27.0 { return vec2<f32>(6.0, 9.0); }
    return vec2<f32>(8.0, 12.0);
}

struct Carried {
    at: vec3<f32>,
    level: f32, // the height of the water over its foot
}

// Water holds a weed up. As it leaves, the weed comes down with the surface,
// its tips trailing on it, and in the end it lies where it fell.
fn carried(stands: vec3<f32>, lies: vec4<f32>, color: vec4<f32>, foot: vec2<f32>, sea: f32, eye: vec3<f32>) -> Carried {
    let place = stands.xz + air.origin.xz;
    let still = sea + air.sky[0].w;
    let depth = still - foot.x;
    let t = globals.time;
    let level = still - 0.01 + swell(place, t) * 0.14 * smoothstep(0.0, 4.0, depth) + swash(place, depth);
    let far = gone(floor(color.b));
    let sink = smoothstep(far.x, far.y, distance(stands, eye));
    if lies.w == 0.0 && dot(lies.xyz, lies.xyz) == 0.0 {
        return Carried(stands - vec3<f32>(0.0, sink * max(foot.y * 1.5, 0.03), 0.0), level);
    }
    // All of it is up once the water is about as deep as it is long; a film of
    // water running up the sand lifts nothing.
    let up = smoothstep(0.12, 1.0, (level - 0.03 - foot.x) / max(foot.y * 0.95, 0.02));
    // In shallow water most of it trails.
    var at = stands + lies.xyz * (1.0 - vec3<f32>(up * up, up, up * up));
    // The swell draws it to and fro, the tip after the root; small eddies shiver it.
    let late = color.r * foot.y * 1.6;
    let surge = swell(place * vec2<f32>(1.6, 1.6), t * 1.5 - late) + 0.35 * sin(t * 1.9 - late * 2.2 + place.x * 0.9 + place.y * 0.6);
    let eddy = vec2<f32>(sin(t * 1.3 + place.x * 2.3 - late * 2.0), sin(t * 1.7 + place.y * 2.9 - late * 2.0 + color.g * 3.0));
    let push = (vec2<f32>(0.30, 0.95) * surge + eddy * 0.16) * lies.w * up;
    at.x += push.x;
    at.z += push.y;
    at.y -= dot(push, push) / max(foot.y, 0.1) * 0.55 * smoothstep(0.0, 0.4, color.r);
    // What reaches the surface lies along it.
    at.y = min(at.y, max(level - 0.02 - 0.02 * color.g, stands.y + lies.y));
    at.y -= sink * foot.y;
    return Carried(at, level);
}

// --- Light under rings and wakes. Change a number, reload the page: this file is not compiled in.
const RINGS_ON_BED: f32 = 1.2;    // on the sand and stones: 1 is what lenses of water do, 0 is off
const RINGS_IN_WATER: f32 = 1.1;  // in the water between, which hides most of the bed from a metre down
const RINGS_DARKEST: f32 = 0.55;  // the least light a trough leaves, however steep
const RINGS_BRIGHTEST: f32 = 2.0; // the most a crest gathers

// How much light there is `under` metres below water that is `curved` so (`Pool::slopes`).
// A ray is bent by a quarter of the slope (1 - 1/1.333). ocean.wesl draws these waves 1.6 times
// as steep as they are. Where rays land closer together it is brighter by as much as their
// patch has shrunk: crests gather, troughs scatter, and a ring draws a ring.
fn rings_gather(curved: f32, under: f32, strong: f32) -> f32 {
    let spread = 0.25 * 1.6 * under * strong * curved;
    // Towards either end more and more slowly: a hard stop would lie there like a painted patch.
    if spread < 0.0 { return 1.0 + (RINGS_BRIGHTEST - 1.0) * (1.0 - exp(spread / (RINGS_BRIGHTEST - 1.0))); }
    return RINGS_DARKEST + (1.0 - RINGS_DARKEST) * exp(-spread / (1.0 - RINGS_DARKEST));
}

// The narrow rings that spread from a stone, a step or a bow. src/world/ripples.rs counts them.
// On water a long wave runs faster than a short one, so one plop turns into a train of rings: the
// wide ones hurry ahead, the fine ones follow, and there are ever more of them. `r` metres from the
// middle and `t` seconds after, the waves are k = g t^2 / 4 r^2 close, and the phase is k r.
const RINGS_CLOSE: f32 = 11.0;    // which waves a stone makes most of: 2 pi over their length in metres
const RINGS_REFLECT: f32 = 2.4;   // how steep they are for the eye above
const RINGS_LIGHT: f32 = 2.2;     // how much they gather the light below: 1 is what lenses of water do
const RINGS_BEND: f32 = 2.5;      // how far they push the net of light aside; 1 is true

// `ring`: its middle, then g t^2 / 4, then how high it is in metres. Gives the slope, x and z, and the
// curve as `Pool::slopes` has it. `far`: metres to the eye; what is finer than the picture is left out.
fn ring_wave(p: vec2<f32>, ring: vec4<f32>, far: f32) -> vec3<f32> {
    let off = p - ring.xy;
    let r2 = max(dot(off, off), 0.0009);
    let k = ring.z / r2;
    let x = k / RINGS_CLOSE;
    if x > 4.5 || x < 0.06 { return vec3<f32>(0.0); }
    let r = sqrt(r2);
    let high = ring.w * x * x * exp(2.0 - 2.0 * x) / (1.0 + 0.6 * r) * (1.0 - smoothstep(0.4, 1.4, k * far * 0.004));
    let turn = k * r;
    return vec3<f32>(off / r * (high * k * sin(turn)), -high * k * k * cos(turn));
}

// The light under the narrow rings: a thin bright line below each crest and a broad dimmer
// band between, as under a lens. The patch the rays fall on shrinks towards nothing there.
fn ring_light(curved: f32, under: f32) -> f32 {
    // By the depth alone nothing would be left knee deep, where one stands and looks.
    let spread = 0.25 * 1.2 * smoothstep(0.02, 0.45, under) * RINGS_LIGHT * curved;
    return 1.0 / clamp(1.0 + spread, 0.30, 2.2);
}

// The most that all of them together add, where several cross; 1 is as much again as lies there anyway.
const RINGS_CROSSED: f32 = 0.9;
// What they gather is sunlight on pale sand, not the blue-green of the water, or it glows like neon.
const RINGS_PALE: vec3<f32> = vec3<f32>(1.18, 1.0, 0.72);

fn rings_capped(light: f32) -> f32 {
    if light <= 1.0 { return max(light, 0.45); }
    return 1.0 + RINGS_CROSSED * (1.0 - exp((1.0 - light) / RINGS_CROSSED));
}

// `color` under so much light, 1 as it is: what is more than that comes in the colour of the sand.
fn rings_tinted(color: vec3<f32>, light: f32) -> vec3<f32> {
    return color * min(light, 1.0) + max(light - 1.0, 0.0) * mix(color, RINGS_PALE * dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.8);
}

// Where on the surface the light came in that falls on a place `under` metres down.
fn came_in(at: vec2<f32>, under: f32) -> vec2<f32> {
    let bent = air.moon.xz / 1.333;
    return at + bent / sqrt(max(1.0 - dot(bent, bent), 0.1)) * under;
}

// How much of the light from the sun or moon the waves send to a place `under` metres
// down, where it came in at `p`: 1 on the whole, more along bright lines and less between them.
// https://www.cemyuksel.com/research/heightfield_caustics/ follows light down from
// each wave; this goes back up from the place to where its light came in, so the
// net lies aslant when the sun is low, and runs up a post as it runs over sand.
fn light_net(p: vec2<f32>, under: f32) -> f32 {
    let t = globals.time;
    let w = p * 1.9 + vec2<f32>(noise2(p * 0.9 + t * 0.34), noise2(p * 0.9 - t * 0.29 + 9.0)) * 0.5; // more, and it combs the net into ferns
    // Out of focus right under the surface and again far down.
    let wide = 0.34 + 0.26 * (1.0 - smoothstep(0.0, 0.5, under)) + 0.30 * smoothstep(1.2, 4.0, under);
    let net = pow(1.0 - smoothstep(0.0, wide, walls2(w * 0.8 + t * 0.10)), 2.0) + pow(1.0 - smoothstep(0.0, wide * 1.2, walls2(w * 1.1 - t * 0.13)), 2.0) * 0.5;
    let some = smoothstep(0.01, 0.32, under) * (1.0 - smoothstep(2.0, 4.5, under)) * smoothstep(0.04, 0.35, air.moon.y);
    // What the net comes to on the whole, measured: it moves light, and makes none.
    let mean = wide * (1.50 - 0.47 * wide);
    return max(1.0 + some * 1.5 * (net - mean), 0.0);
}

struct Thing {
    color: vec3<f32>,
    rough: f32,
    shine: f32,   // how much of the sky it mirrors when wet
    relief: f32,  // height of small bumps, in metres
    through: f32, // how much light comes through it from behind
    alpha: f32,
}

// `wet` is how high the tide has wetted everything; `side` 1 facing up at the eye.
fn thing(p: vec3<f32>, color: vec4<f32>, uv: vec2<f32>, wet_to: f32, eye: vec3<f32>, plant: bool) -> Thing {
    let along = color.r;
    let place = p.xz + air.origin.xz;
    let own = color.g;
    let what = floor(color.b + 0.01);
    let inside = color.b - what > 0.3;
    let across = color.a;
    let level = uv.x;
    let from_eye = distance(p, eye);
    let near = 1.0 - smoothstep(2.0, 7.0, from_eye);
    let under = level - p.y;
    // Not dry the moment the wave has gone, but dry above the last tide.
    let wet = 1.0 - smoothstep(-0.02, 0.06, p.y - wet_to);
    var out = Thing(vec3<f32>(0.1), 0.6, wet * 0.5, 0.0, 0.0, 1.0);
    let hue = fract(own * 7.3);
    let metre = along * uv.y;

    if what <= 2.0 {
        // Eelgrass: bright and clean where it is young, furred brown at the tips.
        let old = smoothstep(0.25, 1.0, along + (fract(own * 13.7) - 0.45) * 1.1);
        var c = mix(vec3<f32>(0.026, 0.074, 0.018), vec3<f32>(0.074, 0.150, 0.026), hue * hue);
        c = mix(c, vec3<f32>(0.085, 0.078, 0.036), old * 0.85);
        c = mix(c, vec3<f32>(0.026, 0.020, 0.015), step(0.90, own));
        c *= 1.0 + 0.16 * noise2(vec2<f32>(across * 3.0 + own * 40.0, metre * 60.0)) * near - 0.18 * (1.0 - smoothstep(0.0, 0.25, abs(across))) * near;
        out.color = c * (0.35 + 0.65 * smoothstep(0.0, 0.5, along));
        out.rough = 0.42;
        out.through = 0.55;
        out.relief = 0.0009 * (1.0 - across * across);
    } else if what == 3.0 || what == 4.0 {
        var c = mix(vec3<f32>(0.115, 0.058, 0.012), vec3<f32>(0.200, 0.110, 0.020), hue);
        // Thin and golden at the edges, frayed pale at the ends.
        c = mix(c, vec3<f32>(0.235, 0.150, 0.035), smoothstep(0.55, 1.0, abs(across)) * 0.5 + smoothstep(0.8, 1.0, along) * 0.35);
        c *= 1.0 + 0.14 * noise2(vec2<f32>(across * 1.7 + own * 30.0, metre * 11.0));
        if what == 4.0 { c = vec3<f32>(0.120, 0.050, 0.022); }
        out.color = c * (0.45 + 0.55 * smoothstep(0.1, 0.6, along));
        out.rough = 0.22;
        out.shine = wet * 0.9;
        out.through = 0.8;
        out.relief = 0.004 * (1.0 - across * across) + 0.0016 * noise2(vec2<f32>(across * 2.0 + own * 9.0, metre * 25.0));
    } else if what == 5.0 || what == 11.0 {
        // Bladderwrack: olive, golden at the growing tips, a raised rib, and
        // bladders in pairs either side of it.
        var c = mix(vec3<f32>(0.040, 0.034, 0.011), vec3<f32>(0.080, 0.062, 0.015), hue);
        c = mix(c, vec3<f32>(0.165, 0.122, 0.022), smoothstep(0.45, 1.0, along) * (0.45 + 0.5 * fract(own * 5.1)));
        let rib = 1.0 - smoothstep(0.08, 0.24, abs(across));
        let cell = metre / 0.036 + own * 7.0;
        let q = vec2<f32>((abs(across) - 0.52) / 0.40, (fract(cell) - 0.5) / 0.30);
        let luck = hash2(vec2<f32>(floor(cell), own * 91.0));
        let ball = sqrt(max(1.0 - dot(q, q), 0.0)) * step(0.50, luck) * step(along, 0.86) * step(0.1, along);
        c = mix(c, c * 1.35 + vec3<f32>(0.012, 0.010, 0.002), ball * near);
        c *= 1.0 - rib * 0.22;
        // Further off its many small highlights would only sparkle.
        // Out of the water it lies in dark wet heaps.
        c *= mix(1.0, 0.55, smoothstep(-0.05, 0.02, -under));
        out.rough = mix(0.62, 0.38, near);
        out.shine = wet * mix(0.25, 0.55, near);
        out.through = 0.35;
        if what == 11.0 {
            // Cast up it goes black and then brittle brown.
            c = mix(vec3<f32>(0.016, 0.011, 0.009), vec3<f32>(0.056, 0.036, 0.020), hue) * (1.0 + ball * 0.5 + smoothstep(0.6, 1.0, along) * 0.6);
            out.rough = mix(0.75, 0.35, wet);
            out.shine = wet * 0.35;
            out.through = 0.1;
        }
        out.color = c * (0.40 + 0.60 * smoothstep(0.0, 0.45, along));
        out.relief = (rib * 0.0010 + ball * 0.0022) * near + 0.0010 * (1.0 - across * across);
    } else if what == 6.0 {
        out.color = mix(vec3<f32>(0.070, 0.190, 0.016), vec3<f32>(0.140, 0.290, 0.030), hue) * (0.55 + 0.45 * along);
        out.rough = 0.45;
        out.shine = wet * 0.6;
        out.through = 0.8;
    } else if what == 10.0 {
        // Dead eelgrass: black when fresh, tan and papery when old, a few still green.
        var c = mix(vec3<f32>(0.022, 0.016, 0.012), vec3<f32>(0.105, 0.070, 0.038), hue * hue);
        c = mix(c, vec3<f32>(0.270, 0.205, 0.125), step(0.90, own));
        c = mix(c, vec3<f32>(0.062, 0.088, 0.022), step(own, 0.08));
        out.color = c * (1.0 + 0.2 * noise2(vec2<f32>(along * 17.0, own * 50.0)) * near) * mix(0.38, 1.15, smoothstep(0.0, 0.028, uv.y));
        out.rough = mix(0.85, 0.45, wet);
        out.shine = wet * 0.25;
    } else if what == 20.0 || what == 22.0 {
        // Growth rings across, ribs along: cockles have about two dozen.
        let ribs = select(24.0, 17.0, what == 22.0);
        let rib = cos(across * 3.14159 * ribs) * smoothstep(0.12, 0.5, along);
        let years = noise2(vec2<f32>(along * 9.0 + own * 40.0, 0.5)) + 0.5 * noise2(vec2<f32>(along * 26.0, own * 30.0));
        var c = mix(vec3<f32>(0.50, 0.43, 0.33), vec3<f32>(0.62, 0.58, 0.52), hue);
        // Some orange, some gone slate blue from lying in black mud.
        let kin = fract(own * 3.7);
        c = mix(c, vec3<f32>(0.46, 0.215, 0.085), smoothstep(-0.1, 0.5, years) * step(0.45, kin) * 0.75);
        c = mix(c, vec3<f32>(0.115, 0.130, 0.155), step(0.82, kin) * (0.75 + 0.3 * years));
        if what == 22.0 { c = mix(c, mix(vec3<f32>(0.42, 0.120, 0.075), vec3<f32>(0.40, 0.210, 0.165), hue), 0.55 + 0.35 * years); }
        c *= (1.0 + rib * 0.17 * near) * (1.0 + years * 0.12);
        out.relief = (rib * 0.022 + years * 0.006) * uv.y * near;
        if inside {
            c = mix(vec3<f32>(0.60, 0.55, 0.48), vec3<f32>(0.30, 0.19, 0.22), smoothstep(0.35, 0.0, along) * step(0.4, kin));
            out.relief = rib * 0.006 * uv.y * near * smoothstep(0.75, 1.0, along);
        }
        // Dark along the rim, where it meets the sand.
        if !inside { c *= mix(1.0, 0.55, smoothstep(0.86, 1.0, along)); }
        out.color = c * mix(1.0, 0.62, wet);
        out.rough = mix(0.68, 0.30, max(wet, f32(inside) * 0.5));
    } else if what == 21.0 {
        let years = noise2(vec2<f32>(along * 14.0 + own * 40.0, 0.5));
        var c = mix(vec3<f32>(0.018, 0.022, 0.042), vec3<f32>(0.052, 0.050, 0.092), hue) * (1.0 + years * 0.5);
        // Worn to lilac and white at the beak.
        c = mix(c, vec3<f32>(0.36, 0.33, 0.40), smoothstep(0.42, 0.10, along + years * 0.08));
        if inside { c = mix(vec3<f32>(0.46, 0.49, 0.55), vec3<f32>(0.075, 0.085, 0.150), smoothstep(0.62, 0.95, along)); }
        out.color = c;
        out.rough = 0.28;
        out.shine = 0.12 + wet * 0.4;
        out.relief = years * 0.005 * uv.y * near;
    } else if what == 23.0 {
        let years = noise2(vec2<f32>(along * 22.0 + own * 40.0, across * 1.5));
        out.color = mix(vec3<f32>(0.50, 0.44, 0.33), vec3<f32>(0.235, 0.165, 0.090), smoothstep(-0.2, 0.5, years + hue * 0.4 - 0.2)) * mix(1.0, 0.65, wet);
        out.rough = 0.35;
        out.shine = 0.06 + wet * 0.4;
    } else if what == 24.0 {
        // Bands run round with the whorls.
        let band = noise2(vec2<f32>(across * 7.0, own * 60.0)) * 0.7 + 0.5 * noise2(vec2<f32>(along * 60.0, across * 2.0));
        var c = mix(vec3<f32>(0.155, 0.110, 0.072), vec3<f32>(0.42, 0.335, 0.225), smoothstep(-0.4, 0.5, band + hue * 0.8 - 0.4));
        c = mix(c, vec3<f32>(0.43, 0.235, 0.035), step(0.86, fract(own * 5.3)) * 0.85);
        out.color = c * mix(1.0, 0.6, wet) * (0.55 + 0.45 * smoothstep(1.0, 0.6, abs(across)));
        out.rough = 0.42;
        out.shine = wet * 0.45;
        out.relief = band * 0.02 * uv.y * near;
    } else if what == 25.0 {
        var c = mix(vec3<f32>(0.40, 0.35, 0.28), vec3<f32>(0.64, 0.60, 0.55), hue);
        c = mix(c, vec3<f32>(0.060, 0.064, 0.105), step(0.84, own));
        c = mix(c, vec3<f32>(0.42, 0.225, 0.120), step(own, 0.10));
        out.color = c * mix(1.0, 0.65, wet) * (1.0 + 0.12 * cos(across * 14.0 + along * 5.0));
        out.rough = 0.5;
    } else if what == 26.0 {
        let ray = noise2(vec2<f32>(across * 13.0, own * 40.0));
        out.color = mix(vec3<f32>(0.155, 0.130, 0.095), vec3<f32>(0.37, 0.33, 0.26), clamp(0.4 + ray * 0.6 + (1.0 - along) * 0.1, 0.0, 1.0)) * mix(1.0, 0.7, wet);
        out.relief = ray * 0.0008 * near;
        out.rough = 0.8;
        out.shine = wet * 0.15;
    } else if what == 27.0 {
        // Six pale plates round a dark mouth.
        let plate = smoothstep(0.0, 0.25, abs(fract(across * 3.0) - 0.5) * 2.0);
        out.color = mix(vec3<f32>(0.47, 0.44, 0.39) * (0.75 + 0.4 * hue) * (0.7 + 0.3 * plate), vec3<f32>(0.045, 0.040, 0.036), smoothstep(0.58, 0.85, along)) * mix(1.0, 0.75, wet);
        out.rough = 0.85;
        out.shine = wet * 0.1;
    } else if what == 30.0 {
        let knob = smoothstep(0.25, 0.75, noise2(place * 210.0) + 0.45 * (1.0 - smoothstep(0.0, 0.18, abs(across))));
        var c = mix(vec3<f32>(0.42, 0.125, 0.035), vec3<f32>(0.33, 0.085, 0.110), step(0.6, own));
        out.color = mix(c * (0.8 + 0.3 * noise2(place * 60.0)), c * 1.2 + vec3<f32>(0.14, 0.10, 0.07), knob * near);
        out.relief = knob * 0.0014 * near;
        out.rough = 0.6;
    } else {
        // An urchin: violet, its spines paler at the tips.
        out.color = mix(vec3<f32>(0.060, 0.020, 0.060), mix(vec3<f32>(0.26, 0.13, 0.27), vec3<f32>(0.24, 0.22, 0.13), hue), along);
        out.rough = 0.5;
    }

    if under > 0.0 {
        // No sky to mirror down there.
        out.shine *= 1.0 - smoothstep(0.0, 0.015, under);
        if plant && eye_under(p) > 0.0 {
            // Seen from in the water a weed is solid and dark; the light comes through its edges.
            let thin = smoothstep(0.35, 1.0, abs(across));
            out.color *= mix(0.34, 0.74, thin);
            out.through *= 0.15 + 0.50 * thin;
        } else if plant {
            // Drawn over a sea that is there already: let through as much of
            // that as lies between this and the eye, and the sky on top of it.
            let v = clamp((eye.y - p.y) / max(from_eye, 0.001), 0.0, 1.0);
            let sky = 0.03 + 0.97 * pow(1.0 - v, 5.0);
            out.alpha = mix(1.0, exp(-under * 0.85) * (1.0 - sky) * 0.94, smoothstep(0.0, 0.02, under));
        }
    }
    return out;
}
