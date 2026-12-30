// Fresh water: a stream, its falls and the pool under them. Used by
// src/world/brook.rs, whose mesh knows how deep the water is, where it is torn
// white, and how many seconds it has been on its way.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
@if(VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::render::mesh_view_bindings::view_transmission_texture;
import super::air::{air, eye_under, open_water, sky_at, through_air, haze_between, hazed_by, lamps_between, through_sea, rain_rings, rained_on};
import super::bed::{bed_from, corner, noise2, some};
import super::sea_life::{ring_light, ring_wave, rings_capped, rings_gather, rings_tinted, RINGS_IN_WATER, RINGS_REFLECT};

// The simulated water around whoever stands in the pond or by it: `stir` in water.rs. As in ocean.wesl.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pool: vec4<f32>; // corner x and z, width, in use
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var slopes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var slopes_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> rings: array<vec4<f32>, 16>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> thing: vec4<f32>; // round what stands in it: middle, radius
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var bed_picture: texture_2d<f32>; // bed.rs
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var bed_sampler: sampler;
// What stands round a pool: its middle, with how far off the ground stands on the whole between, then two of 32 directions to each, how far and how high. `Round` in brook.rs.
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var<uniform> round: array<vec4<f32>, 17>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.color.a < -3.0 { return boiling(in); }
    let t = globals.time;
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);
    let depth = in.color.r * 2.0;
    // In a pool under a fall it says how near that comes down, and the way (uv_b) is the way out from there.
    let struck = select(0.0, in.color.g, in.color.b > 0.99 && in.color.a > -0.5);
    // Falling it turns white within its first metre.
    let torn = max(in.color.g - struck, 0.95 * smoothstep(0.03, 0.13, max(in.color.a, 0.0)));
    let still = min(in.color.b, 1.0); // 1 in the pool, 0 where it runs
    let dark = clamp(in.color.b - 1.0, 0.0, 1.0); // 1 in the cave, where no sky is to be mirrored
    let fallen = max(in.color.a, 0.0); // 0 where it does not fall, 1 after eleven metres
    let bare = clamp(-in.color.a, 0.0, 1.0); // 1 on the bare hill, with no banks to mirror
    let high = clamp(-in.color.a - 1.0, 0.0, 1.0); // 1 on the pond up on the hill, with nothing round it but sky
    // Where the bed ends over the edge its whole width bends down in one face. Seen from below that is falling water too, not a slab.
    let along_x = dpdx(in.world_position.xyz);
    let along_y = dpdy(in.world_position.xyz);
    let face = cross(along_x, along_y);
    let face_n = face / max(length(face), 1e-9);
    let from_under = smoothstep(0.3, 0.8, in.world_position.y - view.world_position.y) * (1.0 - smoothstep(0.0, 0.45, still));
    let over_edge = from_under * (1.0 - smoothstep(0.55, 0.75, abs(face_n.y)));
    let falling = max(smoothstep(0.0, 0.1, fallen), over_edge);
    let clear = max(still, high);

    // Across the stream, and along it in seconds: so a pattern moves as fast as
    // the water, and is drawn out where that falls. In the pool, metres.
    let q = in.uv;
    let e = 0.05 + dist * 0.004;
    var lean = vec2<f32>(0.0);
    let runs = (1.0 - smoothstep(0.0, 0.45, still)) * (1.0 - falling);
    // It is as long as the water is fast.
    let pace = length(in.uv_b);
    let flow = in.uv_b / max(pace, 0.001);
    let up = normalize(in.world_normal + vec3<f32>(0.0, 0.0001, 0.0));
    let steep = length(up.xz) / max(up.y, 0.2);
    var here = 0.0;
    var waves = vec4<f32>(0.0);
    if runs > 0.0 {
        waves = running_waves(p.xz + air.origin.xz, in.uv_b, t, dist, smoothstep(0.03, 0.55, steep));
        here = waves.z;
    }
    if runs < 1.0 {
        let calm_here = ripples(q, t, still);
        lean = vec2<f32>(ripples(q + vec2<f32>(e, 0.0), t, still) - calm_here, ripples(q + vec2<f32>(0.0, e), t, still) - calm_here) / e;
        here = mix(calm_here, here, runs);
    }
    // Nothing falls into the pond: only the wind stirs it, here more and there less.
    var calm = 1.0;
    if high > 0.0 { calm = mix(1.0, 0.45 + 0.75 * smoothstep(-0.2, 0.7, noise2((p.xz + air.origin.xz) * 0.11 + vec2<f32>(t * 0.05, t * 0.03))), high); }
    lean *= mix(0.065, 0.05, still) * calm / (1.0 + dist * 0.03);
    // Thin water has no room for waves.
    lean *= mix(1.0, 0.4 + 0.6 * smoothstep(0.03, 0.20, depth), 1.0 - still);
    let across = vec2<f32>(-flow.y, flow.x);
    let tilted = mix(across * lean.x + flow * lean.y, waves.xy * (0.35 + 0.65 * smoothstep(0.02, 0.20, depth)), runs);
    // Rings go out from where a fall strikes, none of them quite round nor like the last.
    let tilt = tilted + flow * rings_of_fall(struck, flow, t);
    // What legs, stones and swimmers do to it.
    var answer = vec4<f32>(0.0);
    var narrow = vec3<f32>(0.0);
    if pool.w > 0.0 && falling < 0.5 {
        let at = (p.xz - pool.xy) / max(pool.z, 0.001);
        let rim = min(min(at.x, at.y), min(1.0 - at.x, 1.0 - at.y));
        answer = textureSampleLevel(slopes, slopes_sampler, at, 0.0) * smoothstep(0.0, 0.06, rim) * clear;
        for (var i = 0; i < 16; i++) {
            if rings[i].w <= 0.0 { break; }
            // Where it runs, rings are drawn out with it.
            let off = p.xz - rings[i].xy;
            narrow += ring_wave(p.xz - flow * dot(off, flow) * 0.35 * (1.0 - clear), rings[i], dist);
        }
    }
    var stirred = answer.xy + narrow.xy * RINGS_REFLECT;
    // Where the rain strikes it; not in the cave.
    if air.weather.y > 0.0 && dark < 0.5 && falling < 0.5 { stirred += rain_rings(p.xz + air.origin.xz, t, dist) * 0.20 * rained_on(p); }
    let leans = normalize(up - vec3<f32>(tilt.x + stirred.x * 1.6, 0.0, tilt.y + stirred.y * 1.6));
    // Where running water turns over an edge it faces away from who looks along it: there one sees its last rim, not the sky overhead.
    let N = normalize(leans + V * max(0.06 - dot(leans, V), 0.0) * runs);

    // Seen by somebody who swims in it, from below.
    let deep = eye_under(p);
    if deep > 0.0 && p.y > eye.y && clear > 0.5 { return from_below(p, eye, -V, N, dist, deep); }

    let fresnel = 0.03 + 0.97 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), mix(3.4, 5.0, clear)) * mix(1.0, 0.62, runs);
    let R = reflect(-V, N);
    // A stream lies between its banks: low down it mirrors those, not the sky.
    let bank = vec3<f32>(0.020, 0.030, 0.014) * air.hour.y;
    // Where it lies thin, out on the shore, there are none.
    let thin = (1.0 - smoothstep(0.07, 0.20, depth)) * (1.0 - falling);
    let open = max(max(smoothstep(0.04, 0.26, R.y), still * 0.6), max(thin, bare));
    var rock = vec4<f32>(0.0);
    if round[0].w > 0.0 { rock = stands_round(p.xz + air.origin.xz, R); }
    var mirror = rock.rgb;
    if rock.a < 0.995 { mirror = mix(mix(bank, sky_at(normalize(vec3<f32>(R.x, abs(R.y) + 0.02, R.z))), open), mirror, rock.a); }
    // Brown-green over stones, darker where it is deep.
    let body = mix(mix(vec3<f32>(0.042, 0.046, 0.028), vec3<f32>(0.115, 0.135, 0.095), still), mix(vec3<f32>(0.014, 0.022, 0.015), vec3<f32>(0.018, 0.050, 0.046), still), smoothstep(0.05, mix(0.35, 0.9, still), depth)) * air.hour.y;
    var under = body;
    // A hill stream is clear: one sees what it runs over. Out on the shore that is the sand itself.
    let bedded = max(high, runs * smoothstep(0.05, 0.16, depth));
    if bedded > 0.0 {
        // The pond shows its bed, where a look bent by the water meets it: silt and small stones,
        // brown with peat, and further down only the dark.
        let down = refract(-V, up, 0.75);
        let bed = p.xz + air.origin.xz + down.xz / max(-down.y, 0.3) * max(depth, 0.0) + (stirred + tilt * 1.5) * min(max(depth, 0.0), 1.0) * 0.4;
        let far = 1.0 - smoothstep(5.0, 24.0, dist);
        let ground = bed_from(textureSampleGrad(bed_picture, bed_sampler, bed / 12.0, along_x.xz / 12.0, along_y.xz / 12.0), bed, far) * air.hour.y * (1.0 + 0.35 * here * smoothstep(0.02, 0.25, depth));
        let water = vec3<f32>(0.014, 0.036, 0.032) * air.hour.y;
        // The way down and up again: red goes first.
        let gone = exp(-depth * (1.0 + 1.0 / max(-down.y, 0.3)) * vec3<f32>(1.25, 0.80, 0.95));
        // Where it bends down over an edge there is no bed under it any more, only water.
        let lies = max(high, 1.0 - smoothstep(0.22, 0.60, steep));
        // Thin and full of air there, it lets the light through: it is not black (note 78).
        let bent = mix(vec3<f32>(0.070, 0.092, 0.080) * air.hour.y, water, high);
        under = mix(body, mix(bent, water + (ground - water) * gone, lies), bedded);
    }
    @if(VIEW_TRANSMISSION_TEXTURE)
    if still > 0.99 {
        // What stands in it or lies on its bed: a strut, a hull, legs, a stone. Dimmer and greener the more water is between.
        let looks = about(p, -V);
        var seen = vec4<f32>(0.0);
        if looks > 0.0 { seen = behind(in.position.xy, (tilt + stirred) * min(max(depth, 0.0), 1.0) * 0.4, dist); }
        let through = seen.a - 1.0 - dist;
        if seen.a > 1.0 && through > -0.03 {
            let water = mix(body, vec3<f32>(0.014, 0.036, 0.032) * air.hour.y, high);
            let gone = exp(-max(through, 0.0) * (1.0 + V.y) * vec3<f32>(1.25, 0.80, 0.95));
            under = mix(under, water + (seen.rgb - water) * gone, looks);
        }
        // It also mirrors what stands in it, and lies in its shade: without that a ship hangs over the pond.
        let mirrors = about(p, normalize(vec3<f32>(R.x, max(R.y, 0.02), R.z)));
        if mirrors > 0.0 {
            let own = mirrored(p, R, dist);
            mirror = mix(mirror, own.rgb, own.a * mirrors);
        }
        let beside = 1.0 - smoothstep(thing.w - 1.5, thing.w, distance(p.xz, thing.xz));
        if beside > 0.0 {
            var near_it = 0.35;
            @if(!LESS) { near_it = crowded(p, eye); }
            let shade = 1.0 - 0.55 * near_it * beside;
            under *= shade;
            mirror *= mix(1.0, shade, 0.5);
        }
    }
    if pool.w > 0.0 && falling < 0.5 {
        // Crests gather the light on the bed and in the water, troughs scatter it.
        let sunk = clamp(depth, 0.0, 1.5);
        under = rings_tinted(under, rings_capped(rings_gather(answer.w, sunk, RINGS_IN_WATER) * ring_light(narrow.z, sunk)));
    }
    var color = mix(under, mirror, fresnel);
    // Each ripple has a side towards the bright horizon and a side away from it.
    color *= 1.0 + clamp(answer.y * 3.2 - answer.x * 0.8, -0.55, 1.6);
    let lit_side = (narrow.y * 3.2 - narrow.x * 0.8) * RINGS_REFLECT;
    color = rings_tinted(color, 1.0 + 0.45 * lit_side / (0.45 + abs(lit_side)));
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
        color += air.moon_color.rgb * glint * mix(0.12, 0.20, fine);
    }

    // Every kind of water works out only what is its own: all of it for each dot took 7 of 20 ms at the stream, most of it
    // to be multiplied by nothing (29 December, #315). What is left out here would not be seen.
    // White water: threads that hang together at the lip and come apart below;
    // round the foot of a fall, clumps that wander off and go out.
    let way = q.y - t;
    let swirls = still * (1.0 - runs);
    // In a fall they are short, and hang in strands that part further down and wander. In metres, not in seconds:
    // the water is so fast at the foot that whatever goes by seconds is drawn out there into straight stripes.
    let other = select(0.0, in.uv_b.y * 0.077, in.uv_b.y > 50.0); // each of its narrow veils has a part of its own: `strands`
    var strand = 0.0;
    var drops = 0.0;
    var gusts = 0.0;
    if falling > 0.0 {
        let down_m = max(fallen - 0.1, 0.0) * 12.5;
        let hangs = q.x + 0.22 * noise2(vec2<f32>(down_m * 0.55 - t * 1.7, other)) * (0.3 + 2.0 * fallen);
        strand = some(vec2<f32>(hangs * 3.1 + 7.0 + other, down_m * 0.16 - t * 0.9));
        drops = some(vec2<f32>(hangs * 7.0 + other, down_m * 1.3 - t * 8.0)) * 0.50 + some(vec2<f32>(hangs * 16.0 + 3.0, down_m * 3.6 - t * 21.0)) * 0.50;
        // It comes down in gusts, thick and thin by turns.
        gusts = some(vec2<f32>(hangs * 1.7 + other + 40.0, down_m * 0.60 - t * 3.9));
    }
    // Where it runs over stones that lie shallow: small white water that stays in its place.
    let shallows = (1.0 - still) * (1.0 - falling) * (1.0 - runs);
    var riffle = 0.0;
    var stony = shallows > 0.0;
    @if(LESS) { stony = false; }
    if stony {
        // Bent and turned, or the squares of the noise show.
        let bent = q + 0.30 * vec2<f32>(noise2(q * 2.1 + 3.0), noise2(q * 1.9 + 21.0)) + 0.10 * vec2<f32>(noise2(q * 6.3 + 9.0), noise2(q * 5.7 + 33.0));
        let turned = vec2<f32>(bent.x * 0.80 - bent.y * 0.60, bent.x * 0.60 + bent.y * 0.80);
        let stones = some(turned * 1.2 + 2.0) * 0.65 + some(turned * 3.3 + 7.0) * 0.35;
        if stones > 0.58 {
            // A little only: bent as much as the stones it curls like marbled paper.
            let fray = q + 0.07 * vec2<f32>(noise2(q * 5.3 + 9.0), noise2(q * 4.7 + 33.0));
            let torn_up = some(vec2<f32>(fray.x * 5.0 + fray.y * 0.9, (fray.y - t) * 1.9)) * 0.40 + some(vec2<f32>(fray.x * 12.0 - fray.y * 1.3, (fray.y - t) * 5.0 + 5.0)) * 0.33
                + some(vec2<f32>(fray.x * 29.0, (fray.y - t) * 14.0 + 9.0)) * 0.27;
            riffle = smoothstep(0.58, 0.84, stones) * smoothstep(0.44, 0.74, torn_up) * shallows;
        }
    }
    // Broken water froths, and that opens in holes.
    let broken = clamp(answer.z + 0.7 * smoothstep(0.32, 0.9, length(stirred)), 0.0, 1.0);
    var froth = 0.0;
    if broken > 0.01 {
        let drift = p.xz + air.origin.xz + stirred * 0.25;
        let clumps = noise2(drift * 3.1) * 0.42 + noise2(drift * 8.3 + 4.0) * 0.30 + noise2(drift * 21.0) * 0.18 + noise2(drift * 47.0) * 0.10;
        froth = smoothstep(0.50, 0.95, broken + clumps * 0.75 + 0.12) * (0.55 + 0.45 * smoothstep(-0.4, 0.5, clumps));
    }
    // How the white is broken up; where there is none nobody asks.
    var grain = 0.0;
    if torn > 0.0 || froth > 0.0 || riffle > 0.0 || falling > 0.0 {
        var flat = waves.w;
        if runs < 1.0 && falling < 1.0 && swirls < 1.0 {
            let threads = some(vec2<f32>(q.x * 4.5, way * 1.6)) * 0.40 + some(vec2<f32>(q.x * 11.0 + 3.0, way * 3.1)) * 0.35
                + some(vec2<f32>(q.x * 27.0, way * 6.0 + 9.0)) * 0.25;
            flat = mix(threads, waves.w, runs);
        }
        var boil = 0.0;
        if swirls > 0.0 {
            boil = some(q * 1.7 + vec2<f32>(t * 0.35, -t * 0.28)) * 0.45 + some(q * 4.6 + vec2<f32>(-t * 0.8, t * 0.9)) * 0.33
                + some(q * 12.0 + vec2<f32>(t * 1.4, t * 1.1)) * 0.22;
        }
        grain = mix(mix(flat, strand * 0.45 + drops * 0.55, falling), boil, swirls);
    }
    var foam = max(froth, max(smoothstep(0.42, 0.95, torn * 1.05 + (grain - 0.5) * 1.1 * smoothstep(0.0, 0.15, torn)) * mix(1.0, 0.45 + 0.55 * smoothstep(0.30, 0.60, grain), falling), riffle * 0.75));
    // Running white water is a net of bubbles with holes in it, thick at the foot of a step and thin where it drifts off;
    // and where it thins out against the bank a little of it is always caught.
    let caught = smoothstep(0.11, 0.03, depth) * smoothstep(0.05, 0.3, steep) * 0.35;
    let net = smoothstep(0.0, 0.24, max(torn, caught) * 1.10 - (1.0 - waves.w) * 0.98);
    let bends = smoothstep(0.22, 0.85, steep) * (1.0 - smoothstep(0.0, 0.45, still)) * (1.0 - smoothstep(0.10, 0.24, fallen));
    var rags = 0.0;
    var bow = 0.0;
    if bends > 0.0 || (runs > 0.0 && (net > 0.0 || foam > 0.0)) {
        // The current pulls it out into rags, some longer than others, that bend round what stands in the way.
        bow = 0.55 * noise2(rim_place(p) * 0.9 + 17.0) + 0.16 * noise2(rim_place(p) * 3.7);
        rags = some(vec2<f32>((q.x + bow) * 8.0, way * 1.2)) * 0.42 + some(vec2<f32>((q.x + bow) * 21.0 + 3.0, way * 3.4)) * 0.34;
        @if(LESS) { rags = rags * 1.32; }
        @if(!LESS) { rags += some(vec2<f32>((q.x + bow) * 47.0, way * 10.0 + 9.0)) * 0.24; }
    }
    // Never a white sheet: even at the foot of a step the water shows between the streaks, and a streak is bubbles.
    let least_white = mix(0.68, 0.53, net);
    var thinned = 0.0;
    if net > 0.0 && rags > least_white {
        let bubbles = mix(0.62, smoothstep(0.25, 0.70, some(vec2<f32>((q.x + bow) * 95.0, way * 60.0))), 1.0 - smoothstep(2.5, 9.0, dist));
        thinned = smoothstep(0.0, 0.35, net) * smoothstep(least_white, least_white + 0.13, rags) * (0.40 + 0.60 * bubbles) * 0.85;
    }
    foam = mix(foam, max(froth, thinned), runs);
    // Where it bends over the edge it is drawn out into threads at once, close beside each other and as long as the bend.
    if bends > 0.0 {
        let drawn = some(vec2<f32>((q.x + 0.3 * bow) * 6.0, way * 0.9)) * 0.40 + some(vec2<f32>((q.x + 0.3 * bow) * 17.0 + 3.0, way * 1.7)) * 0.35 + some(vec2<f32>((q.x + 0.3 * bow) * 43.0, way * 3.0 + 9.0)) * 0.25;
        let least = mix(0.62, 0.40, bends);
        foam = max(foam, smoothstep(least, least + 0.20, drawn) * bends * 0.85);
    }
    let sky = air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04;
    let white = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.33))) * vec3<f32>(1.0, 1.0, 1.03), 0.6) * mix(0.70 + 0.55 * mix(grain, rags, runs), 0.50 + 0.85 * grain, falling);
    color = mix(color, white, foam * 0.9);
    if dark > 0.0 {
        // Black water: what little it shows is a lamp's light, broken by the ripples of a drop.
        var spark = vec3<f32>(0.0);
        for (var left = air.reached_all.y; left != 0u; left &= left - 1u) {
            let i = i32(firstTrailingBit(left));
            let to_lamp = air.lamps[i].xyz - p;
            let d2 = dot(to_lamp, to_lamp);
            if d2 > 400.0 { continue; }
            let H = normalize(to_lamp / sqrt(max(d2, 0.0001)) + V);
            spark += air.lamp_colors[i].rgb * air.lamps[i].w * (pow(max(dot(N, H), 0.0), 420.0) * 1.6 + pow(max(dot(N, H), 0.0), 40.0) * 0.05) / (1.0 + d2 * 0.12);
        }
        color = mix(color, color * 0.012 + spark, dark);
    }
    // A pool on the shore ends in wet dark rock, not in a pale line of its own bed.
    let shore_pool = high * (1.0 - smoothstep(1.5, 3.0, p.y - air.sky[0].w));
    if shore_pool > 0.0 {
        let uneven = 0.5 + 0.5 * noise2(rim_place(p) * 6.0 + 2.0);
        color *= mix(1.0, mix(0.38, 1.0, smoothstep(0.01, 0.07 + 0.07 * uneven, depth)), shore_pool);
    }
    // Up to three colours of one place go through the same air: it is worked out once.
    let lamps = lamps_between(p, eye);
    let under_water = eye_under(p);
    var haze = vec4<f32>(0.0);
    if under_water <= 0.0 { haze = haze_between(p, eye); }
    color = airy(color, p, eye, under_water, haze, lamps);

    // Gone before the sea begins, whatever the tide.
    let above = smoothstep(-0.03, 0.10, p.y - air.sky[0].w);
    // The rim wanders in and out between what lies there.
    let rim_at = p.xz + air.origin.xz;
    var wander = 0.0;
    if runs > 0.0 && depth < 0.12 { 
        wander = noise2(rim_at * 2.7) * 0.5;
        @if(!LESS) { wander += noise2(rim_at * 8.3 + 9.0) * 0.3 + noise2(rim_at * 21.0) * 0.2; }
        wander *= 0.055 * runs;
    }
    // The pond lies on ground so even that it ended in a line drawn with a ruler (the owner's note 42). It comes and goes a hand or
    // two, and is so thin there that one sees the ground through it, dark with wet, before it has a bed and a colour of its own.
    let pond = high * (1.0 - shore_pool) * (1.0 - falling);
    var laps = depth;
    if pond > 0.0 {
        let bays = noise2(rim_at * 0.9 + 3.0) * 0.45 + noise2(rim_at * 2.9 + 11.0) * 0.30 + noise2(rim_at * 9.1) * 0.25;
        laps = depth - pond * 0.055 * (1.0 + bays);
    }
    let has_colour = mix(1.0, smoothstep(0.0, 0.17, laps), pond);
    if has_colour < 1.0 {
        let wet = airy(vec3<f32>(0.030, 0.025, 0.017) * air.hour.y, p, eye, under_water, haze, lamps);
        color = mix(wet * (1.0 - fresnel) + color * fresnel, color, has_colour);
    }
    let edge = mix(smoothstep(0.0, 0.045 - 0.02 * pond, laps + wander - 0.015 * runs), 1.0, falling);
    // A stream is shallow and brown with peat: it hides more of its bed than a pool so deep would.
    let sheet = clamp(1.0 - exp(-depth * mix(6.0, 1.9, still)) + 0.05 + fresnel * 0.9 + foam, 0.0, 1.0);
    // Falling water has no straight sides, and holes, more of them further down.
    let side = abs(q.x) / 1.27;
    // At the edge it is still one water, and only opens on the way down.
    let least = mix(0.36, 0.72, smoothstep(0.25, 1.0, side)) + fallen * 0.10 - 0.45 * (1.0 - smoothstep(0.08, 0.22, fallen)) * (1.0 - smoothstep(0.80, 1.0, side));
    // The narrow veils come out of the sheet little by little: begun all at once they had a straight top edge.
    let ragged = 0.035 * noise2(vec2<f32>(q.x * 9.0 + other, t * 0.7));
    let ends = smoothstep(0.0, 0.055, in.color.r) * select(1.0, smoothstep(0.21, 0.36, fallen + ragged), in.uv_b.y > 50.0);
    let whole = smoothstep(least - 0.15, least + 0.17, strand * 0.38 + drops * 0.36 + gusts * 0.26) * ends * select(0.86, 0.68, in.uv_b.y > 50.0);
    // Seen along its own sheet a strand would be a stiff rod. And a stream has no underside: from below its lip one sees air.
    let along_it = smoothstep(0.06, 0.42, abs(dot(face_n, V)));
    let sheer = mix(select(0.45, 0.0, in.uv_b.y > 50.0), 1.0, along_it);
    let seen_above = mix(1.0, smoothstep(-0.03, 0.03, dot(face_n * sign(face_n.y + 1e-6), V)), (1.0 - smoothstep(0.0, 0.45, still)) * (1.0 - smoothstep(0.14, 0.30, fallen)));
    // The bed is in the colour already, so nothing of the rock below shows but at the very shore.
    let whole_bed = mix(sheet, 1.0, bedded);
    let covers = whole_bed * mix(0.58, 1.0, has_colour) * edge * above * mix(1.0, whole * sheer, falling) * seen_above;
    let film = soaked(p.xz + air.origin.xz, depth) * runs * above * seen_above;
    if film <= 0.0 { return vec4<f32>(color, covers); }
    // Under the thin edge of the water and beside it: earth, dark with wet, that keeps a little of the sky.
    let earth = airy(vec3<f32>(0.020, 0.016, 0.010) * air.hour.y + sky_at(vec3<f32>(0.0, 1.0, 0.0)) * 0.012, p, eye, under_water, haze, lamps);
    let all = covers + film * (1.0 - covers);
    return vec4<f32>((color * covers + earth * film * (1.0 - covers)) / max(all, 0.001), all);
}

// `through_air` in air.wesl, for who has the haze and the light in it already.
fn airy(color: vec3<f32>, at: vec3<f32>, eye: vec3<f32>, under_water: f32, haze: vec4<f32>, lamps: vec3<f32>) -> vec3<f32> {
    if under_water > 0.0 { return through_sea(color, at, eye, under_water); }
    return min(hazed_by(color, haze) + lamps, vec3<f32>(60.0));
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

// What was drawn at this place before the water: its colour, and 1 + how far off it is; just 1 for the ground, which is
// painted here. `painted.wesl` writes that. `lean` is how far the ripples push the look aside, in metres.
@if(VIEW_TRANSMISSION_TEXTURE)
fn behind(at: vec2<f32>, lean: vec2<f32>, dist: f32) -> vec4<f32> {
    let size = min(vec2<f32>(textureDimensions(view_transmission_texture)), view.viewport.xy + view.viewport.zw);
    let aside = vec3<f32>(lean.x, 0.0, lean.y);
    let dots = view.clip_from_view[1][1] * view.viewport.w * 0.5 / max(dist, 0.3);
    let moved = vec2<f32>(dot(aside, view.world_from_view[0].xyz), -dot(aside, view.world_from_view[1].xyz)) * dots;
    let bent = textureLoad(view_transmission_texture, vec2<i32>(clamp(at + moved, vec2<f32>(0.0), size - 1.0)), 0);
    // Never something that stands before the water.
    if bent.a <= 1.0 || bent.a - 1.0 > dist { return bent; }
    return textureLoad(view_transmission_texture, vec2<i32>(clamp(at, vec2<f32>(0.0), size - 1.0)), 0);
}

// Whether a look from `p` comes near what stands in the water, 0 to 1, softly at the rim: elsewhere nothing is searched.
fn about(p: vec3<f32>, way: vec3<f32>) -> f32 {
    let to = thing.xyz - p;
    let miss = length(to - way * max(dot(to, way), 0.0));
    return 1.0 - smoothstep(max(thing.w - 1.5, 0.0), thing.w + 0.001, miss);
}

// Where in the picture a place of the world is, in dots, and what was drawn there.
@if(VIEW_TRANSMISSION_TEXTURE)
fn drawn_at(place: vec3<f32>, size: vec2<f32>) -> vec4<f32> {
    let clip = view.clip_from_world * vec4<f32>(place, 1.0);
    if clip.w < 0.05 { return vec4<f32>(0.0); }
    let at = clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) { return vec4<f32>(0.0); }
    return textureLoad(view_transmission_texture, vec2<i32>(min(view.viewport.xy + at * view.viewport.zw, size - 1.0)), 0);
}

// What the water mirrors of the things in the picture, and how surely: along the mirrored look in steps that grow.
@if(VIEW_TRANSMISSION_TEXTURE)
fn mirrored(p: vec3<f32>, R: vec3<f32>, dist: f32) -> vec4<f32> {
    let size = min(vec2<f32>(textureDimensions(view_transmission_texture)), view.viewport.xy + view.viewport.zw);
    let eye = view.world_position.xyz;
    let way = normalize(vec3<f32>(R.x, max(R.y, 0.02), R.z));
    var far = 0.04;
    var last = 0.0;
    for (var i = 0; i < 18; i++) {
        let place = p + way * far;
        let seen = drawn_at(place, size);
        let behind_it = distance(place, eye) - (seen.a - 1.0);
        if seen.a > 1.0 && behind_it > 0.0 && behind_it < (far - last) * 2.4 + 0.25 {
            // A burning lamp would lie on the water as a hard yellow box, for the steps are coarse: it only gives a gleam.
            let bright = max(seen.r, max(seen.g, seen.b));
            let most = 0.10 + 0.9 * air.hour.y;
            return vec4<f32>(seen.rgb * min(1.0, most / max(bright, 0.001)), (1.0 - smoothstep(6.0, 11.0, far)) * mix(1.0, 0.35, smoothstep(most, most * 2.0, bright)));
        }
        last = far;
        far = far * 1.28 + 0.03;
    }
    return vec4<f32>(0.0);
}

// How closely things stand round this place of the water, 0 to 1.
@if(VIEW_TRANSMISSION_TEXTURE)
fn crowded(p: vec3<f32>, eye: vec3<f32>) -> f32 {
    let size = min(vec2<f32>(textureDimensions(view_transmission_texture)), view.viewport.xy + view.viewport.zw);
    var sum = 0.0;
    for (var i = 0; i < 12; i++) {
        let turn = f32(i) * 2.4;
        let place = p + vec3<f32>(cos(turn), 0.0, sin(turn)) * (0.08 + 0.055 * f32(i)) + vec3<f32>(0.0, 0.10, 0.0);
        let seen = drawn_at(place, size);
        let off = distance(place, eye) - (seen.a - 1.0);
        if seen.a > 1.0 && off > -0.25 && off < 1.6 { sum += 1.0 - 0.045 * f32(i); }
    }
    return smoothstep(0.0, 6.5, sum);
}

fn round_at(k: i32) -> vec2<f32> {
    let two = round[1 + (k & 31) / 2];
    return select(two.xy, two.zw, (k & 1) == 1);
}

// What a look mirrored at `at` meets of the ground round the pool: its colour, and how surely it is there. The ground is taken
// for a wall in every direction, as far off and as high as it hides the sky from the middle of the pool.
fn stands_round(at: vec2<f32>, R: vec3<f32>) -> vec4<f32> {
    let flat_way = max(length(R.xz), 0.001);
    let way = R.xz / flat_way;
    let off = at - round[0].xz;
    let along = dot(off, way);
    let aside = dot(off, off) - along * along;
    // Which wall it is, by how far they stand off on the whole; then how far off that one is.
    let to = off + way * (sqrt(max(round[0].y * round[0].y - aside, 0.0)) - along);
    let part = to.y / max(abs(to.x) + abs(to.y), 0.001);
    let turn = select(2.0 - part, part + 4.0, to.x >= 0.0) * 8.0;
    let wall = mix(round_at(i32(turn)), round_at(i32(turn) + 1), fract(turn));
    let high = max(R.y, 0.0) / flat_way * max(sqrt(max(wall.x * wall.x - aside, 0.0)) - along, 0.3);
    let hides = 1.0 - smoothstep(wall.y * 0.88 - 0.15, wall.y * 1.06 + 0.10, high);
    // Bare rock where it is steep, with its beds one over the other; else a green bank. In the colour of the hour's light: blue by night.
    let steep = smoothstep(0.65, 1.25, wall.y / max(wall.x, 0.1));
    let light = air.ground.rgb + air.sky[1].rgb * 0.6 + air.sky[2].rgb * 2.1;
    let tint = mix(vec3<f32>(1.0), light / max(dot(light, vec3<f32>(0.30, 0.59, 0.11)), 0.0001), 0.6);
    let beds = 1.0 + 0.32 * noise2(vec2<f32>(high * 1.1, (to.x + to.y) * 0.25));
    return vec4<f32>(mix(vec3<f32>(0.030, 0.042, 0.020), vec3<f32>(0.052, 0.046, 0.038), steep) * tint * beds * air.hour.y, hides);
}

// How much the water leans outward, `struck` as the pool's mesh tells it.
fn rings_of_fall(struck: f32, out: vec2<f32>, t: f32) -> f32 {
    if struck <= 0.0 { return 0.0; }
    let far = (1.0 - struck) * 8.0;
    let uneven = noise2(out * 1.7 + t * 0.21) * 1.3 + noise2(out * 4.1 - t * 0.33) * 0.6;
    let weak = exp(-far * 0.42) * smoothstep(0.0, 0.12, struck);
    return (cos(far * 7.5 - t * 6.4 + uneven) * 0.075 + cos(far * 13.0 - t * 9.7 + uneven * 2.0) * 0.045) * weak;
}

// How white water would lie here, 0 to 1, carried out from the foot of the fall in two copies as in `running_waves`.
fn froth_at(q: vec2<f32>, out: vec2<f32>, far: f32, t: f32) -> f32 {
    let lasts = 1.7;
    let speed = 0.95 * exp(-far * 0.35);
    var sum = 0.0;
    for (var i = 0; i < 2; i++) {
        let n = t / lasts + f32(i) * 0.5;
        let age = fract(n);
        let own = vec2<f32>(corner(vec2<f32>(floor(n) % 997.0, f32(i) + 3.0)), corner(vec2<f32>(floor(n) % 997.0, f32(i) + 12.0))) * 40.0;
        var at = q - out * speed * (age - 0.5) * lasts + own;
        at += 0.16 * vec2<f32>(noise2(at * 2.3), noise2(at * 2.1 + 9.0));
        // Bubbles gather in lace: ridges of the noise, small ones among large.
        let lace = (1.0 - abs(noise2(at * 2.4))) * 0.38 + (1.0 - abs(noise2(at * 6.1 + 5.0))) * 0.34 + (1.0 - abs(noise2(at * 15.0 + 2.0))) * 0.28;
        sum += lace * (1.0 - abs(age * 2.0 - 1.0));
    }
    return sum;
}

// White water round the foot of a fall: `boiling` in brook.rs. Only the foam, for the pool lies under it.
fn boiling(in: VertexOutput) -> vec4<f32> {
    let t = globals.time;
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let q = in.uv;
    // Not from a point: a fall comes down along a line as wide as its strands hang (`Struck` in brook.rs).
    let far = in.color.g * 3.6;
    let out = in.uv_b / max(length(in.uv_b), 0.05);
    // It comes in gusts, further on one side than on the other.
    let gust = 0.35 * noise2(out * 1.3 + vec2<f32>(t * 0.23, -t * 0.17));
    let r = far * (1.0 + gust) / 3.6;
    let here = froth_at(q, out, far, t);
    let e = 0.035;
    let slope = vec2<f32>(froth_at(q + vec2<f32>(e, 0.0), out, far, t) - here, froth_at(q + vec2<f32>(0.0, e), out, far, t) - here) / e;
    // Whole in the middle, then lace, then shreds that go out.
    let least = mix(0.20, 0.98, pow(clamp(r, 0.0, 1.0), 0.62));
    // It is made of bubbles: up close one sees them, and where it thins out they lie singly.
    let close = 1.0 - smoothstep(4.0, 14.0, distance(p, eye));
    let adrift = q - out * 0.55 * exp(-far * 0.35) * t;
    let fizz = mix(0.5, some(adrift * 34.0) * 0.55 + some(adrift * 83.0 + 7.0) * 0.45, close);
    let foam = smoothstep(least - 0.10, least + 0.20, here + (fizz - 0.5) * 0.30) * (1.0 - smoothstep(0.55, 1.0, r));
    let hides = foam * clamp(in.color.r, 0.0, 1.0);
    if hides < 0.004 { discard; }
    let sky = air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04;
    let white = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.33))) * vec3<f32>(1.0, 1.0, 1.03), 0.6);
    // Lumps have a light and a dark side, and between them one looks down into the water.
    let N = normalize(vec3<f32>(-slope.x * 0.07, 1.0, -slope.y * 0.07));
    let turned = clamp(0.5 + 0.9 * dot(N.xz, normalize(air.moon.xz + vec2<f32>(0.001, 0.0))), 0.0, 1.0);
    let lit = 0.56 + 0.30 * turned + 0.30 * (here - 0.55) + 0.34 * (fizz - 0.5) + air.moon_color.rgb * 0.10 * turned;
    let color = through_air(white * max(lit, vec3<f32>(0.2)), p, eye);
    return vec4<f32>(color, hides * mix(0.92, 0.55, smoothstep(0.1, 0.7, r)));
}

fn rim_place(p: vec3<f32>) -> vec2<f32> { return p.xz + air.origin.xz; }

// How dark the bank is with wet: most at the water's edge, gone a hand or two above it, higher here than there.
fn soaked(at: vec2<f32>, depth: f32) -> f32 {
    // It goes on under the water until that has a bed of its own: it ended at a hand's depth, and there the dry bank shone
    // through as a pale line along both sides (the owner's note 44).
    if depth > 0.30 { return 0.0; }
    var ragged = noise2(at * 1.3 + 5.0) * 0.5;
    @if(!LESS) { ragged += noise2(at * 4.1) * 0.3 + noise2(at * 13.0 + 7.0) * 0.2; }
    return 0.72 * (1.0 - smoothstep(0.02, 0.19 + 0.10 * ragged, -depth + 0.05 * ragged)) * (1.0 - smoothstep(0.16, 0.30, depth));
}

// The surface of water that runs: how it leans in x and z, how high it stands, and how white water would lie
// on it, 0 to 1. `goes` is metres a second. The pattern is carried along by the water in two copies, each for
// a second and a bit; while one is taken back to where it began only the other is seen. So nothing is ever drawn out.
fn running_waves(at: vec2<f32>, goes: vec2<f32>, t: f32, dist: f32, rough: f32) -> vec4<f32> {
    let lasts = 1.15;
    var small = 1.0 - smoothstep(6.0, 26.0, dist);
    // "simple": the two large waves, and none of the small ones that lie on them.
    @if(LESS) { small = 0.0; }
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let n = t / lasts + f32(i) * 0.5;
        let age = fract(n);
        let own = vec2<f32>(corner(vec2<f32>(floor(n) % 997.0, f32(i))), corner(vec2<f32>(floor(n) % 997.0, f32(i) + 9.0))) * 40.0;
        let origin_at = at - goes * (age - 0.5) * lasts + own;
        let share = 1.0 - abs(age * 2.0 - 1.0);
        let a = slope_noise(origin_at * 1.5);
        let b = slope_noise(vec2<f32>(origin_at.x * 0.8 - origin_at.y * 0.6, origin_at.x * 0.6 + origin_at.y * 0.8) * 3.9 + a.z * 0.5);
        var w = vec4<f32>(a.xy * 1.5 * 0.050 + vec2<f32>(b.x * 0.8 + b.y * 0.6, b.y * 0.8 - b.x * 0.6) * 3.9 * 0.016, a.z * 0.6 + b.z * 0.4, 0.0);
        if small > 0.0 {
            let c = slope_noise(origin_at * 10.7 + b.z);
            w += vec4<f32>(c.xy * 10.7 * 0.0042 * small, c.z * 0.15 * small, 0.0);
        }
        // Bubbles: clumps, and holes in them.
        let fine = noise2(origin_at * 13.0 + b.xy * 0.3) * small;
        w.w = 0.5 + 0.5 * (a.z * 0.28 + b.z * 0.45 + noise2(origin_at * 7.1 + 3.0) * 0.50 + (fine + noise2(origin_at * 29.0) * small * 0.6) * 0.65);
        sum += w * share;
    }
    // Two copies laid over each other are flatter than one.
    sum = vec4<f32>(sum.xyz * 1.25, clamp(0.5 + (sum.w - 0.5) * 1.35, 0.0, 1.0));
    // Some waves stand where they are, over the stones that make them.
    let s = slope_noise(at * 2.3 + 71.0);
    let lean = sum.xy * (0.55 + 1.5 * rough) + s.xy * 2.3 * 0.030 * (0.4 + 1.2 * rough);
    return vec4<f32>(lean / (1.0 + dist * 0.02), sum.z * 0.7 + s.z * 0.3, sum.w);
}

// As noise2, with the way it rises: x and y the slope, z the height.
fn slope_noise(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let d = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = corner(i);
    let b = corner(i + vec2<f32>(1.0, 0.0));
    let c = corner(i + vec2<f32>(0.0, 1.0));
    let k = a - b - c + corner(i + vec2<f32>(1.0, 1.0));
    return vec3<f32>(d * (vec2<f32>(b - a, c - a) + k * u.yx), a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y - 0.5) * 2.0;
}

fn ripples(q: vec2<f32>, t: f32, still: f32) -> f32 {
    if still > 0.5 {
        return noise2(q * 1.3 + vec2<f32>(t * 0.25, t * 0.2)) * 0.5 + noise2(q * 3.4 + vec2<f32>(-t * 0.5, t * 0.45)) * 0.25;
    }
    // Some run with the water; some stand behind the stones that make them.
    return noise2(vec2<f32>(q.x * 2.2, (q.y - t) * 1.3)) * 0.45 + noise2(vec2<f32>(q.x * 5.0, (q.y - t) * 3.0)) * 0.2
        + noise2(vec2<f32>(q.x * 2.6 + 5.0, q.y * 2.4)) * 0.5;
}
