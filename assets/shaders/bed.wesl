// The bottom of fresh water, silt and stones, and the noise that goes with it: seen through the
// water (brook.wesl), and on the ground itself by whoever dives there (painted.wesl).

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
            let plain = mix(length(own), max(max(flat.x, flat.y), (flat.x + flat.y) * 0.74), 0.25 + 0.7 * a) / size;
            // Too far off to be seen here, however uneven it is: six of nine. All that follows is dear.
            if plain * 0.71 >= 1.28 { continue; }
            let r = plain * (1.0 + 0.20 * noise2(off / size * 1.3 + c * 7.0) + 0.09 * noise2(off / size * 3.7 + c * 5.0));
            let there = 1.0 - smoothstep(0.86, 1.0, r);
            let shade = (1.0 - smoothstep(0.9, 1.28, r)) * (1.0 - there);
            if there > best.z {
                // Round on top, and lit from one side.
                let light = (0.45 + 0.85 * b) * (1.0 - 0.28 * r * r * r - 0.18 * (off.x + off.y) / size) * (0.80 + 0.40 * some(at * 4.7 + c));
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
