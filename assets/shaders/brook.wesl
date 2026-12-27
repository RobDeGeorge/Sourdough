// Fresh water: a stream, its falls and the pool under them. Used by
// src/world/brook.rs, whose mesh knows how deep the water is, where it is torn
// white, and how many seconds it has been on its way.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::{air, eye_under, open_water, sky_at, through_air, through_sea};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);
    let depth = in.color.r * 2.0;
    let torn = in.color.g;
    let still = in.color.b; // 1 in the pool, 0 where it runs
    let fallen = max(in.color.a, 0.0); // 0 where it does not fall, 1 after ten metres
    let bare = clamp(-in.color.a, 0.0, 1.0); // 1 on the bare hill, with no banks to mirror
    let high = clamp(-in.color.a - 1.0, 0.0, 1.0); // 1 on the pond up on the hill, with nothing round it but sky
    let falling = smoothstep(0.0, 0.1, fallen);
    let clear = max(still, high);

    // Across the stream, and along it in seconds: so a pattern moves as fast as
    // the water, and is drawn out where that falls. In the pool, metres.
    let q = in.uv;
    let e = 0.05 + dist * 0.004;
    var lean = vec2<f32>(0.0);
    let here = ripples(q, t, still);
    lean = vec2<f32>(ripples(q + vec2<f32>(e, 0.0), t, still) - here, ripples(q + vec2<f32>(0.0, e), t, still) - here) / e;
    // Nothing falls into the pond: only the wind stirs it, here more and there less.
    let calm = mix(1.0, 0.22 + 0.5 * smoothstep(-0.2, 0.7, noise2(p.xz * 0.11 + vec2<f32>(t * 0.05, t * 0.03))), high);
    lean *= mix(0.065, 0.05, still) * calm / (1.0 + dist * 0.03);
    // Thin water has no room for waves.
    lean *= mix(1.0, 0.4 + 0.6 * smoothstep(0.03, 0.20, depth), 1.0 - still);
    let flow = in.uv_b;
    let across = vec2<f32>(-flow.y, flow.x);
    let tilt = across * lean.x + flow * lean.y;
    let up = normalize(in.world_normal + vec3<f32>(0.0, 0.0001, 0.0));
    let N = normalize(up - vec3<f32>(tilt.x, 0.0, tilt.y));

    // Seen by somebody who swims in it, from below.
    let deep = eye_under(p);
    if deep > 0.0 && p.y > eye.y && clear > 0.5 { return from_below(p, eye, -V, N, dist, deep); }

    let fresnel = 0.03 + 0.97 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), mix(3.4, 5.0, clear));
    let R = reflect(-V, N);
    // A stream lies between its banks: low down it mirrors those, not the sky.
    let bank = vec3<f32>(0.020, 0.030, 0.014) * air.hour.y;
    // Where it lies thin, out on the shore, there are none.
    let thin = (1.0 - smoothstep(0.07, 0.20, depth)) * (1.0 - falling);
    let open = max(max(smoothstep(0.04, 0.26, R.y), still * 0.6), max(thin, bare));
    let mirror = mix(bank, sky_at(normalize(vec3<f32>(R.x, abs(R.y) + 0.02, R.z))), open);
    // Brown-green over stones, darker where it is deep.
    let body = mix(mix(vec3<f32>(0.042, 0.046, 0.028), vec3<f32>(0.115, 0.135, 0.095), still), mix(vec3<f32>(0.014, 0.022, 0.015), vec3<f32>(0.018, 0.050, 0.046), still), smoothstep(0.05, mix(0.35, 0.9, still), depth)) * air.hour.y;
    var under = body;
    if high > 0.0 {
        // The pond shows its bed, where a look bent by the water meets it: silt and small stones,
        // brown with peat, and further down only the dark.
        let down = refract(-V, up, 0.75);
        let bed = p.xz + down.xz / max(-down.y, 0.3) * max(depth, 0.0);
        let far = 1.0 - smoothstep(5.0, 24.0, dist);
        let ground = bed_of(bed, far) * air.hour.y * (1.0 + 0.35 * here * smoothstep(0.02, 0.25, depth));
        let water = vec3<f32>(0.014, 0.036, 0.032) * air.hour.y;
        // The way down and up again: red goes first.
        let gone = exp(-depth * (1.0 + 1.0 / max(-down.y, 0.3)) * vec3<f32>(1.25, 0.80, 0.95));
        under = mix(body, water + (ground - water) * gone, high);
    }
    var color = mix(under, mirror, fresnel);
    // The sun lies on it in sparks, not in pools: small waves too fine to be seen break it up.
    let half = normalize(air.moon.xyz + V);
    let faces = max(dot(N, half), 0.0);
    if faces > 0.94 {
        let fine = 1.0 - smoothstep(6.0, 20.0, dist);
        let w = vec2<f32>(q.x * 31.0, (q.y - t * (1.0 - still)) * 23.0 + t * 1.6 * still);
        let small = vec2<f32>(noise2(w) + 0.6 * noise2(w * 2.3 + 11.0), noise2(w + 37.0) + 0.6 * noise2(w * 2.3 + 53.0)) * 0.17 * fine;
        let M = normalize(N - vec3<f32>(small.x, 0.0, small.y));
        let glint = pow(max(dot(M, half), 0.0), mix(260.0, 900.0, fine));
        // No edge to a spark, and further off only a sheen.
        color += air.moon_color.rgb * glint * mix(0.12, 0.45, fine);
    }

    // White water: threads that hang together at the lip and come apart below;
    // round the foot of a fall, clumps that wander off and go out.
    let way = q.y - t;
    let threads = some(vec2<f32>(q.x * 4.5, way * 1.6)) * 0.40 + some(vec2<f32>(q.x * 11.0 + 3.0, way * 3.1)) * 0.35
        + some(vec2<f32>(q.x * 27.0, way * 6.0 + 9.0)) * 0.25;
    let boil = some(q * 1.7 + vec2<f32>(t * 0.35, -t * 0.28)) * 0.45 + some(q * 4.6 + vec2<f32>(-t * 0.8, t * 0.9)) * 0.33
        + some(q * 12.0 + vec2<f32>(t * 1.4, t * 1.1)) * 0.22;
    // In a fall they are short, and hang in strands that part further down.
    let strand = some(vec2<f32>(q.x * 2.3 + 7.0, way * 1.9));
    let drops = some(vec2<f32>(q.x * 8.0, way * 6.0)) * 0.55 + some(vec2<f32>(q.x * 21.0 + 3.0, way * 13.0)) * 0.45;
    let grain = mix(mix(threads, strand * 0.45 + drops * 0.55, falling), boil, still);
    // Where it runs over stones that lie shallow: small white water that stays in its place.
    // Bent and turned, or the squares of the noise show.
    let bent = q + 0.30 * vec2<f32>(noise2(q * 2.1 + 3.0), noise2(q * 1.9 + 21.0)) + 0.10 * vec2<f32>(noise2(q * 6.3 + 9.0), noise2(q * 5.7 + 33.0));
    let turned = vec2<f32>(bent.x * 0.80 - bent.y * 0.60, bent.x * 0.60 + bent.y * 0.80);
    let stones = some(turned * 1.2 + 2.0) * 0.65 + some(turned * 3.3 + 7.0) * 0.35;
    // A little only: bent as much as the stones it curls like marbled paper.
    let fray = q + 0.07 * vec2<f32>(noise2(q * 5.3 + 9.0), noise2(q * 4.7 + 33.0));
    let torn_up = some(vec2<f32>(fray.x * 5.0 + fray.y * 0.9, (fray.y - t) * 1.9)) * 0.40 + some(vec2<f32>(fray.x * 12.0 - fray.y * 1.3, (fray.y - t) * 5.0 + 5.0)) * 0.33
        + some(vec2<f32>(fray.x * 29.0, (fray.y - t) * 14.0 + 9.0)) * 0.27;
    let riffle = smoothstep(0.58, 0.84, stones) * smoothstep(0.44, 0.74, torn_up) * (1.0 - still) * (1.0 - falling);
    let foam = max(smoothstep(0.42, 0.95, torn * 1.05 + (grain - 0.5) * 1.1 * smoothstep(0.0, 0.15, torn)) * mix(1.0, 0.45 + 0.55 * smoothstep(0.30, 0.60, grain), falling), riffle * 0.75);
    let sky = air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04;
    let white = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.33))) * vec3<f32>(1.0, 1.0, 1.03), 0.6) * (0.70 + 0.55 * grain);
    color = mix(color, white, foam * 0.9);
    color = through_air(color, p, eye);

    // Gone before the sea begins, whatever the tide.
    let above = smoothstep(-0.03, 0.10, p.y - air.sky[0].w);
    let edge = mix(smoothstep(0.0, 0.045, depth), 1.0, falling);
    // A stream is shallow and brown with peat: it hides more of its bed than a pool so deep would.
    let sheet = clamp(1.0 - exp(-depth * mix(6.0, 1.9, still)) + 0.05 + fresnel * 0.9 + foam, 0.0, 1.0);
    // Falling water has no straight sides, and holes, more of them further down.
    let side = abs(q.x) / 1.27;
    let least = mix(0.10, 0.70, smoothstep(0.30, 1.0, side)) + fallen * 0.16;
    let whole = smoothstep(least - 0.13, least + 0.13, strand * 0.55 + drops * 0.45);
    // The bed is in the colour already, so nothing of the rock below shows but at the very shore.
    let whole_bed = mix(sheet, 1.0, high);
    return vec4<f32>(color, whole_bed * edge * above * mix(1.0, whole * 0.94, falling));
}

// As in ocean.wesl: straight up a window with the whole sky in it, and round that a mirror of the deep.
fn from_below(p: vec3<f32>, eye: vec3<f32>, D: vec3<f32>, N: vec3<f32>, dist: f32, deep: f32) -> vec4<f32> {
    let into = max(dot(D, N), 0.0);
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
        hides = mix(1.0, 0.62, gets_in.g);
    }
    return vec4<f32>(through_sea(color, p, eye, deep), max(hides, 1.0 - exp(-dist * 0.10)));
}

// What lies on the bottom of the pond: silt, darker and lighter in patches, with stones the size of
// a fist or a hand in it, thick in some places and none in others.
fn bed_of(at: vec2<f32>, far: f32) -> vec3<f32> {
    let patches = some(at * 0.45 + 5.0);
    let fine = some(at * 9.0) * 0.5 + some(at * 23.0 + 7.0) * 0.5;
    let silt = mix(vec3<f32>(0.058, 0.050, 0.032), vec3<f32>(0.125, 0.108, 0.072), patches * 0.7 + fine * 0.3 * far);
    let mean = vec3<f32>(0.115, 0.108, 0.092);
    let many = smoothstep(0.30, 0.72, some(at * 0.8 + 31.0));
    var color = mix(silt, mean, many * 0.45);
    if far > 0.0 {
        let large = pebble(at * 3.1 + 0.25 * vec2<f32>(noise2(at * 4.0), noise2(at * 4.0 + 19.0)), 0.25 + 0.65 * many);
        let small = pebble(at * 8.3 + 40.0, 0.25 + 0.70 * many);
        var near = mix(silt * (1.0 - 0.30 * small.y), small.x * vec3<f32>(0.200, 0.185, 0.155), small.z);
        near = mix(near * (1.0 - 0.36 * large.y), large.x * vec3<f32>(0.205, 0.192, 0.165) * (0.7 + 0.6 * fine), large.z);
        // Silt has settled on them too, here more and there less.
        near = mix(near, silt * 1.15, 0.55 * smoothstep(0.35, 0.8, some(at * 1.7 + 13.0) * 0.6 + fine * 0.4));
        color = mix(color, near, far);
    }
    return color;
}

// One layer of stones: how light this one is, the shade beside it, and whether there is one. `share` of the places have one.
fn pebble(at: vec2<f32>, share: f32) -> vec3<f32> {
    let cell = floor(at);
    var best = vec3<f32>(0.0);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let c = cell + vec2<f32>(f32(i), f32(j));
            let a = corner(c + 101.0);
            let b = corner(c + 211.0);
            if corner(c + 307.0) > share {
                continue;
            }
            let off = at - c - 0.2 - 0.6 * vec2<f32>(a, b);
            // Longer than wide, each its own way round.
            let turn = vec2<f32>(cos(a * 6.3), sin(a * 6.3));
            let own = vec2<f32>(dot(off, turn), dot(off, vec2<f32>(-turn.y, turn.x)) * (1.15 + 0.6 * b));
            let size = 0.24 + 0.30 * corner(c + 401.0);
            // Some worn round, some still with corners, none of them even.
            let flat = abs(own);
            let r = mix(length(own), max(max(flat.x, flat.y), (flat.x + flat.y) * 0.74), 0.25 + 0.7 * a) / size
                * (1.0 + 0.20 * noise2(off / size * 1.3 + c * 7.0) + 0.09 * noise2(off / size * 3.7 + c * 5.0));
            let there = 1.0 - smoothstep(0.86, 1.0, r);
            let shade = (1.0 - smoothstep(0.9, 1.28, r)) * (1.0 - there);
            // Round on top, and lit from one side.
            let light = (0.45 + 0.85 * b) * (1.0 - 0.28 * r * r * r - 0.18 * (off.x + off.y) / size) * (0.80 + 0.40 * some(at * 4.7 + c));
            if there > best.z {
                best = vec3<f32>(light, best.y, there);
            }
            best.y = max(best.y, shade);
        }
    }
    return best;
}

// As noise2 in air.wesl, but the numbers of the corners are worked out in whole numbers. There a corner comes
// out a hair different from either side, and what is lit by the slope between two samples shows that as a cut.
fn corner(p: vec2<f32>) -> f32 {
    let i = vec2<u32>(vec2<i32>(p));
    var h = (i.x * 0x9E3779B1u) ^ (i.y * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(corner(i), corner(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(corner(i + vec2<f32>(0.0, 1.0)), corner(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y) * 2.0 - 1.0;
}

// As noise2, from 0 to 1.
fn some(p: vec2<f32>) -> f32 {
    return noise2(p) * 0.5 + 0.5;
}

fn ripples(q: vec2<f32>, t: f32, still: f32) -> f32 {
    if still > 0.5 {
        return noise2(q * 1.3 + vec2<f32>(t * 0.25, t * 0.2)) * 0.5 + noise2(q * 3.4 + vec2<f32>(-t * 0.5, t * 0.45)) * 0.25;
    }
    // Some run with the water; some stand behind the stones that make them.
    return noise2(vec2<f32>(q.x * 2.2, (q.y - t) * 1.3)) * 0.45 + noise2(vec2<f32>(q.x * 5.0, (q.y - t) * 3.0)) * 0.2
        + noise2(vec2<f32>(q.x * 2.6 + 5.0, q.y * 2.4)) * 0.5;
}
