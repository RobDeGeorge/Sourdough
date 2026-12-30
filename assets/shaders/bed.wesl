// The bottom of fresh water, silt and stones, and the noise that goes with it: seen through the
// water (brook.wesl), and on the ground itself by whoever dives there (painted.wesl).

// What lies on the bottom of the pond: silt, darker and lighter in patches, with stones the size of
// a fist or a hand in it, thick in some places and none in others.
fn bed_of(at: vec2<f32>, far: f32) -> vec3<f32> { return bed_from(bed_parts(at), at, far); }

// The same with its dear part given: `bed_parts`, worked out here or read from the picture of it.
fn bed_from(parts: vec4<f32>, at: vec2<f32>, far: f32) -> vec3<f32> {
    let patches = some(at * 0.45 + 5.0);
    let silt = mix(vec3<f32>(0.058, 0.050, 0.032), vec3<f32>(0.125, 0.108, 0.072), patches * 0.7 + parts.z * 0.3 * far);
    let plain = mix(silt, vec3<f32>(0.115, 0.108, 0.092), parts.w * 0.45);
    return mix(plain, silt * parts.x * 1.15 + parts.y * 2.0 * vec3<f32>(0.203, 0.189, 0.160), far);
}

// How much of the silt shows, how light the stones are, the fine grain, and how many stones there are. It comes again
// after 12 m each way, and only the patches of `bed_from` do not. src/world/bed.rs makes a picture of the very same: change both.
fn bed_parts(at: vec2<f32>) -> vec4<f32> {
    let q = at / 12.0;
    let fine = some_in(q * 108.0, 108) * 0.5 + some_in(q * 276.0, 276) * 0.5;
    let many = smoothstep(0.30, 0.72, some_in(q * 10.0, 10));
    let push = vec2<f32>(some_in(q * 48.0, 48), some_in(q * 48.0 + 19.0, 48)) * 0.5 - 0.25;
    let large = pebble(q * 37.0 + push, 37, 0.25 + 0.65 * many);
    let small = pebble(q * 100.0, 100, 0.25 + 0.70 * many);
    var silt = 1.0 - 0.30 * small.y;
    var stone = 0.0;
    silt *= 1.0 - small.z;
    stone = small.x * small.z;
    silt *= (1.0 - 0.36 * large.y) * (1.0 - large.z);
    stone = mix(stone * (1.0 - 0.36 * large.y), large.x * (0.7 + 0.6 * fine), large.z);
    // Silt has settled on them too, here more and there less.
    let lies = 0.55 * smoothstep(0.35, 0.8, some_in(q * 20.0 + 13.0, 20) * 0.6 + fine * 0.4);
    return vec4<f32>(mix(silt / 1.15, 1.0, lies), stone * (1.0 - lies) * 0.5, fine, many);
}

// One layer of stones: how light this one is, the shade beside it, and whether there is one. `share` of the places have one.
fn pebble(at: vec2<f32>, again: i32, share: f32) -> vec3<f32> {
    let cell = floor(at);
    var best = vec3<f32>(0.0);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let c = cell + vec2<f32>(f32(i), f32(j));
            let k = within(c, again);
            if corner(k + 307.0) > share { continue; }
            let a = corner(k + 101.0);
            let b = corner(k + 211.0);
            let off = at - c - 0.2 - 0.6 * vec2<f32>(a, b);
            // Longer than wide, each its own way round.
            let turn = vec2<f32>(cos(a * 6.3), sin(a * 6.3));
            let own = vec2<f32>(dot(off, turn), dot(off, vec2<f32>(-turn.y, turn.x)) * (1.15 + 0.6 * b));
            let size = 0.24 + 0.30 * corner(k + 401.0);
            // Some worn round, some still with corners, none of them even.
            let flat = abs(own);
            let plain = mix(length(own), max(max(flat.x, flat.y), (flat.x + flat.y) * 0.74), 0.25 + 0.7 * a) / size;
            // Too far off to be seen here, however uneven it is.
            if plain * 0.71 >= 1.28 { continue; }
            let r = plain * (1.0 + 0.20 * noise2(off / size * 1.3 + k * 7.0) + 0.09 * noise2(off / size * 3.7 + k * 5.0));
            let there = 1.0 - smoothstep(0.86, 1.0, r);
            if there > best.z {
                // Round on top, and lit from one side.
                let light = (0.45 + 0.85 * b) * (1.0 - 0.28 * r * r * r - 0.18 * (off.x + off.y) / size) * (0.80 + 0.40 * some(off * 4.7 + k * 3.0));
                best = vec3<f32>(light, best.y, there);
            }
            best.y = max(best.y, (1.0 - smoothstep(0.9, 1.28, r)) * (1.0 - there));
        }
    }
    return best;
}

// The corner of the noise that stands for this one, where it all comes again after so many.
fn within(c: vec2<f32>, again: i32) -> vec2<f32> {
    let n = f32(again);
    return c - floor(c / n) * n;
}

fn some_in(p: vec2<f32>, again: i32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(corner(within(i, again)), corner(within(i + vec2<f32>(1.0, 0.0), again)), u.x);
    let b = mix(corner(within(i + vec2<f32>(0.0, 1.0), again)), corner(within(i + vec2<f32>(1.0, 1.0), again)), u.x);
    return mix(a, b, u.y);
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
