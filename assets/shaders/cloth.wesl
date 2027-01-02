// What cloth, leather and sawn wood are made of, close by: painted.wesl asks. Tried out as plain pictures first, beside photographs.
import super::air::noise2;

// `times`: how much brighter than its colour. `high`: metres it stands out. `fuzz`: the soft edge light of short hairs.
struct Stuff { times: f32, rough: f32, high: f32, fuzz: f32 }

const ROUND: f32 = 6.2831853;

// How much of something that repeats after `period` metres can be seen where a dot is `foot` metres wide. Finer than that it would crawl.
fn holds(period: f32, foot: f32) -> f32 { return 1.0 - smoothstep(0.22, 0.50, foot / period); }

// `m`: metres on the cloth, `foot`: how many of them one dot covers, `drawn`: how bright its own picture is here, 0 to 1: seams and hems are dark in it.
fn stuff_of(kind: f32, m: vec2<f32>, foot: f32, drawn: f32) -> Stuff {
    let broad = noise2(m * vec2<f32>(9.0, 7.0));
    // What is dark in the picture lies deeper: that gives seams, hems and pockets their relief.
    let seams = drawn * 0.0022 * (1.0 - smoothstep(0.0015, 0.0045, foot));
    if kind < 1.5 {
        // Wool in herringbone: ribs 12 mm wide, threads that lean one way and then the other.
        let fold = abs(fract(m.x / 0.024) * 2.0 - 1.0) * 0.012;
        let t = (m.y + fold) / 0.0034;
        let seen = holds(0.0034, foot);
        let thread = cos(t * ROUND) * seen;
        let own = noise2(vec2<f32>(floor(t) * 0.71, floor(m.x / 0.012) * 3.1)) * holds(0.007, foot);
        // From further off one rib is still a little darker than the next.
        let rib = (step(0.5, fract(m.x / 0.024)) - 0.5) * holds(0.024, foot);
        let fleck = noise2(m * vec2<f32>(420.0, 170.0)) * holds(0.005, foot);
        return Stuff(1.0 + 0.28 * thread + 0.16 * own + 0.10 * rib + 0.20 * fleck + 0.10 * broad, 0.94 + 0.05 * broad, seams + thread * 0.00022 + fleck * 0.0001, 0.55);
    }
    if kind < 2.5 {
        // Linen: no two threads are as thick, and a thick one runs on for centimetres.
        let a = noise2(m * vec2<f32>(900.0, 34.0)) + noise2(m * vec2<f32>(31.0, 870.0) + 9.0);
        let b = noise2(m * vec2<f32>(390.0, 15.0) + 3.0) + noise2(m * vec2<f32>(17.0, 410.0) + 5.0);
        let fine = a * holds(0.0022, foot);
        let thick = b * holds(0.0050, foot);
        return Stuff(1.0 + 0.075 * fine + 0.035 * thick + 0.05 * broad, 0.86 + 0.08 * broad, seams + fine * 0.00010 + thick * 0.00005, 0.25);
    }
    if kind < 3.5 {
        // Work trousers: twill, rubbed pale where it is worn.
        let thread = cos((m.y + m.x * 0.8) / 0.0024 * ROUND) * holds(0.0019, foot);
        let fleck = noise2(m * vec2<f32>(500.0, 120.0)) * holds(0.004, foot);
        let wear = smoothstep(-0.1, 0.8, noise2(m * vec2<f32>(8.0, 5.0)) + 0.4 * noise2(m * vec2<f32>(31.0, 23.0)));
        return Stuff(0.92 + 0.20 * thread + 0.16 * fleck + 0.30 * wear, 0.92 - 0.12 * wear, seams + thread * 0.00015 + fleck * 0.00006, 0.20);
    }
    if kind < 4.5 {
        // Leather: pores, creases where it bends, and scuffs that no longer shine.
        let pores = noise2(m * 620.0) * holds(0.0035, foot);
        let crease = (1.0 - smoothstep(0.0, 0.16, abs(noise2(m * vec2<f32>(38.0, 95.0) + noise2(m * 21.0) * 0.8)))) * holds(0.010, foot);
        let scuff = smoothstep(0.05, 0.65, noise2(m * 17.0) + 0.5 * noise2(m * vec2<f32>(140.0, 60.0)) * holds(0.012, foot));
        return Stuff(1.0 + 0.10 * pores - 0.22 * crease + 0.35 * scuff, 0.46 + 0.36 * scuff + 0.08 * broad, seams + pores * 0.00010 - crease * 0.00035, 0.0);
    }
    if kind < 5.5 {
        // Oilskin: smooth, and shines in patches.
        let worn = smoothstep(-0.2, 0.7, noise2(m * 13.0) + 0.5 * noise2(m * 47.0) * holds(0.03, foot));
        return Stuff(1.0 + 0.06 * broad - 0.08 * worn, 0.36 + 0.30 * worn, seams + noise2(m * vec2<f32>(60.0, 42.0)) * 0.0004 * holds(0.02, foot), 0.0);
    }
    // Knitted: its picture has the stitches.
    return Stuff(1.0 + 0.06 * broad, 0.94 + 0.05 * broad, seams * 1.6, 0.60);
}

// A sawn board along its grain.
struct Board { color: vec3<f32>, rough: f32, high: f32 }

// `u` runs along it, `v` across from its middle, both metres; `own` is the board's number, `luck` and `luck2` its two dice; `c` its colour.
fn board(u: f32, v: f32, own: f32, luck: f32, luck2: f32, c: vec3<f32>, foot: f32, lasts: f32) -> Board {
    let fine = 1.0 - smoothstep(0.0012, 0.005, foot);
    let mid = 1.0 - smoothstep(0.004, 0.018, foot);
    // The grain flows round a knot as water does round a stone, and within it are rings of its own.
    let cell = floor(u / 0.9);
    let knot = vec2<f32>((cell + 0.2 + 0.6 * hash_of(vec2<f32>(cell, own + 2.0))) * 0.9, (hash_of(vec2<f32>(cell + 7.0, own)) - 0.5) * 0.14);
    let has = step(0.50, hash_of(vec2<f32>(cell * 3.0, own * 1.3)));
    let wide = 0.008 + 0.014 * hash_of(vec2<f32>(cell + 3.0, own * 2.1));
    let q = vec2<f32>((u - knot.x) * 0.5, v - knot.y);
    let far = dot(q, q);
    let keeps = wide * wide * 2.25;
    let across = knot.y + q.y * (1.0 - has * keeps / max(far, keeps));
    let out = sqrt(far);
    let inside = has * (1.0 - smoothstep(wide * 0.8, wide * 1.15, out));
    let sway = noise2(vec2<f32>(u * 0.9, v * 3.0 + own)) * 0.030 + noise2(vec2<f32>(u * 3.0, v * 9.0)) * 0.006;
    let y = (across + sway) * (75.0 + 70.0 * luck2);
    // Good years and bad ones. The wood of late summer is hard and dark: the weather leaves it standing.
    let t = y + noise2(vec2<f32>(y * 0.45, own)) * 0.9;
    let f = fract(t);
    var late = smoothstep(0.25, 0.82, f) * (1.0 - smoothstep(0.86, 1.0, f)) * (0.55 + 0.45 * noise2(vec2<f32>(floor(t) * 0.73, u * 0.8 + own)));
    if inside > 0.0 { late = mix(late, 0.35 + 0.35 * cos(out * 1500.0 + noise2(q * 90.0) * 1.5), inside); }
    late = mix(0.27, late, mid);
    let fibre = (noise2(vec2<f32>(u * 5.0, v * 230.0 + own)) + noise2(vec2<f32>(u * 9.0, v * 510.0)) * 0.6) * fine;
    let worn = smoothstep(-0.2, 0.6, noise2(vec2<f32>(u * 1.3 + 4.0, v * 7.0 + own * 2.0)));
    // Dried open along the grain, few and thin: as wide everywhere, however fast the noise runs there.
    let line = noise2(vec2<f32>(u * 0.8 + 9.0, v * 26.0 + own * 3.0));
    let runs = abs(noise2(vec2<f32>(u * 0.8 + 9.0, (v + 0.0005) * 26.0 + own * 3.0)) - line) / 0.0005;
    let from_it = abs(line - 0.05) / max(runs, 2.0);
    let gapes = smoothstep(0.15, 0.60, noise2(vec2<f32>(u * 1.1, v * 6.0 + own))) * (1.0 - inside);
    let half_wide = 0.0011 * gapes;
    let crack = (1.0 - smoothstep(half_wide * 0.5, half_wide + foot * 0.8 + 0.0001, from_it)) * gapes * min(1.0, half_wide * 2.0 / max(foot, 0.00001)) * mid;
    var made = c * (1.25 - 0.62 * late + fibre * 0.15);
    made = mix(made, made * vec3<f32>(0.50, 0.38, 0.30), inside * mid);
    made *= 1.0 - crack * 0.80;
    let high = late * 0.0008 * (1.0 - smoothstep(0.0012, 0.0038, foot)) + fibre * 0.00018 * (1.0 - smoothstep(0.0004, 0.0016, foot)) - crack * 0.0025 * (1.0 - smoothstep(0.0005, 0.0018, foot)) + inside * 0.0006 * mid;
    return Board(made, clamp(0.96 - 0.28 * late - 0.18 * worn * late - 0.20 * inside, 0.45, 1.0), high * lasts);
}

fn hash_of(p: vec2<f32>) -> f32 {
    var h = fract(vec3<f32>(p.xyx) * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}
