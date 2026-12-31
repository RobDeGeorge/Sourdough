// The sky dome. Used by src/world/sky.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, eye_under, open_water, through_sea, sky_at, lamp_glow, window_shafts, fbm2, noise2, twilight, richer, evening};
import super::cloud::{on_the_sheet, sharp_at, thickness, gaps, hides, filled, bellies};

// Matches `Sky` in src/world/sky.rs. Lengths are in world radii.
struct Sky {
    clouds: vec4<f32>, // x amount, y speed
    luma: vec4<f32>,   // from the middle of the world; w how big
    vesper: vec4<f32>,
    dust: vec4<f32>,   // square to its path; w how bright
    eye: vec4<f32>,    // x how bright moons look at this hour, y how much fog
    flash: vec4<f32>,  // lightning: where, as things are drawn; w how strong, 0 for none
    band: vec4<f32>,   // the pole of the Milky Way's circle; w how bright its glow
    heart: vec4<f32>,  // where on it the middle is; w half of how much of a ring the sun has today, and 1 more if rain leaves a bow
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> heaven: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var luma_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var moon_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var luma_relief: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var vesper_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var vesper_relief: texture_2d<f32>;

// We stand on top of the world.
const HERE: vec3<f32> = vec3<f32>(0.0, 1.0, 0.0);

// The maps have no smaller copies, and a moon is small: take four samples.
fn four(map: texture_2d<f32>, uv: vec2<f32>, d: vec2<f32>) -> vec3<f32> {
    return 0.25 * (textureSampleLevel(map, moon_sampler, uv + d, 0.0).rgb + textureSampleLevel(map, moon_sampler, uv - d, 0.0).rgb
        + textureSampleLevel(map, moon_sampler, uv + vec2<f32>(d.x, -d.y), 0.0).rgb + textureSampleLevel(map, moon_sampler, uv + vec2<f32>(-d.x, d.y), 0.0).rgb);
}

// How much sunlight gets past the world to a place out there. The sun has some
// width, so the edge is soft.
fn past_the_world(p: vec3<f32>) -> f32 {
    let behind = -dot(p, air.sun.xyz);
    return max(smoothstep(0.92, 1.08, length(p + air.sun.xyz * behind)), step(behind, 0.0));
}

// What the air does to light from low in the sky: dimmer and redder.
fn through_air(up: f32) -> vec3<f32> {
    return exp(-vec3<f32>(0.030, 0.075, 0.160) / (max(up, 0.0) + 0.06));
}

// A moon: a ball in sunlight. Light in rgb, and how much of the pixel in a.
fn moon(dir: vec3<f32>, body: vec4<f32>, map: texture_2d<f32>, relief: texture_2d<f32>, pixel: f32) -> vec4<f32> {
    let to = body.xyz - HERE;
    let along = dot(to, dir);
    let off2 = max(dot(to, to) - along * along, 0.0);
    let edge = pixel * along;
    let off = sqrt(off2);
    if along < 0.0 || off > body.w + edge { return vec4<f32>(0.0); }
    let p = HERE + dir * (along - sqrt(max(body.w * body.w - off2, 0.0)));
    let n = normalize(p - body.xyz);
    // The same face is always towards the world.
    let face = -normalize(body.xyz);
    let north = normalize(vec3<f32>(1.0, 0.0, 0.0) - face * face.x);
    let east = cross(north, face);
    let up = clamp(dot(n, north), -1.0, 1.0);
    let uv = vec2<f32>(atan2(dot(n, east), dot(n, face)) / 6.28319 + 0.5, 0.5 - asin(up) / 3.14159);
    let d = vec2<f32>(0.5, 1.0) * pixel * along / body.w * 0.08;
    let ground = pow(four(map, uv, d), vec3<f32>(1.35)) * 1.25;
    let bump = four(relief, uv, d) * 2.0 - 1.0;
    let side = normalize(cross(north, n) + east * 1e-4);
    let m = normalize(n + (side * bump.x + cross(n, side) * bump.y) * 1.3 * smoothstep(0.10, 0.55, dot(n, -dir)));
    // Dust throws light back the way it came, so a full moon looks flat.
    let sun = max(dot(m, air.sun.xyz), 0.0) * smoothstep(-0.03, 0.10, dot(n, air.sun.xyz));
    let lit = 2.0 * sun / (sun + max(dot(n, -dir), 0.0) + 0.08);
    // In the shadow of the world the only light is every sunset at once.
    let sunset = vec3<f32>(0.20, 0.050, 0.016);
    let light = mix(sunset, vec3<f32>(1.0), past_the_world(p));
    // The world is huge from there, and lights the dark side.
    let shine = vec3<f32>(0.50, 0.72, 1.0) * 0.030 * (0.5 + 0.5 * dot(-face, air.sun.xyz));
    return vec4<f32>(ground * (light * lit + shine) * through_air(dir.y), smoothstep(body.w + edge, body.w - edge, off));
}

// Dust knocked off both moons, spread thin along the way they go.
fn dust(dir: vec3<f32>) -> vec3<f32> {
    let far = 4.22;
    let p = HERE + dir * (sqrt(dir.y * dir.y + far * far - 1.0) - dir.y);
    let off = dot(p, heaven.dust.xyz);
    if abs(off) > 0.5 { return vec3<f32>(0.0); }
    let near = exp(-1.6 * min(distance(p, heaven.luma.xyz), distance(p, heaven.vesper.xyz)));
    // Fine dust is brightest looking towards the sun.
    let towards = pow(0.5 + 0.5 * dot(dir, air.sun.xyz), 3.0);
    // Uneven, as the Milky Way is: clumps and thin places, no straight edge.
    let round = atan2(p.y, p.z) * far;
    let clumps = fbm2(vec2<f32>(round * 1.3 + globals.time * 0.003, off * 5.0));
    let fine = fbm2(vec2<f32>(round * 6.0, off * 22.0) + 9.0);
    let bent = off + 0.05 * noise2(vec2<f32>(round * 0.9, 3.0));
    let grain = clamp(0.62 + 0.75 * clumps + 0.45 * fine, 0.0, 1.6);
    let thick = 0.55 * exp(-bent * bent / 0.008) + 0.45 * exp(-bent * bent / 0.045);
    return vec3<f32>(0.95, 0.90, 0.86) * (heaven.dust.w * thick * grain * (0.011 + 0.030 * towards + 0.030 * near) * past_the_world(p)) * through_air(dir.y);
}

// As `fbm2`, from numbers that are the very same from either side of a square: with the others the lanes broke off at square corners.
fn scattered(p: vec2<f32>) -> f32 {
    let i = vec2<u32>(vec2<i32>(p));
    var h = (i.x * 0x9E3779B1u) ^ (i.y * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}
fn even(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(scattered(i), scattered(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(scattered(i + vec2<f32>(0.0, 1.0)), scattered(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y) * 2.0 - 1.0;
}
fn cloudy(p: vec2<f32>) -> f32 { return even(p) * 0.55 + even(p * 2.03 + 17.1) * 0.28 + even(p * 4.1 + 5.7) * 0.17; }

// The glow of the Milky Way behind its stars, which are a mesh of their own (`in_the_band` in sky.rs, the same circle). Soft at the
// sides, cloudy along it, with a dark lane.
fn band(dir: vec3<f32>) -> vec3<f32> {
    let much = heaven.band.w * richer();
    let off = dot(dir, heaven.band.xyz);
    if much <= 0.0 || abs(off) > 0.62 { return vec3<f32>(0.0); }
    let side = cross(heaven.heart.xyz, heaven.band.xyz);
    let round = vec2<f32>(dot(dir, heaven.heart.xyz), dot(dir, side));
    let on = round / max(length(round), 0.1);
    let heart = pow(0.5 + 0.5 * on.x, 3.0);
    // A ring, so that it has no seam.
    let q = on * (1.0 + off);
    let clumps = 0.5 + 0.7 * cloudy(q * 5.0 + 3.0);
    let fine = 0.5 + 0.7 * cloudy(q * 17.0 + 11.0);
    let bent = off + 0.09 * (clumps - 0.5);
    let wide = 0.13 + 0.07 * heart;
    let soft = exp(-bent * bent / (wide * wide)) * smoothstep(0.62, 0.40, abs(off));
    let lane = (off - 0.02 - 0.10 * (fine - 0.5)) / 0.035;
    let dark = 1.0 - (0.35 + 0.35 * heart) * exp(-lane * lane);
    // Old yellow stars in its middle, then rose and violet, young blue ones at its rim; and here and there a breath of blue-green.
    let core = exp(-off * off / 0.012);
    let rim = 1.0 - exp(-off * off / 0.045);
    var hue = mix(vec3<f32>(1.10, 0.74, 0.98), vec3<f32>(1.34, 1.00, 0.70), core * (0.35 + 0.65 * heart));
    hue = mix(hue, vec3<f32>(0.66, 0.66, 1.42), rim * 0.85);
    hue = mix(hue, vec3<f32>(0.52, 1.10, 1.12), 0.55 * smoothstep(0.62, 0.95, fine) * (1.0 - 0.6 * core));
    // Clouds of glowing gas: small and rose.
    hue = mix(hue, vec3<f32>(1.60, 0.56, 0.86), 0.6 * smoothstep(0.80, 1.05, clumps) * (1.0 - rim));
    return hue * (much * soft * dark * max(0.45 + 0.75 * clumps + 0.30 * fine, 0.0) * (0.030 + 0.080 * heart * (0.4 + 0.6 * core))) * through_air(dir.y);
}

// The colours of a rainbow, from violet at 0 to red at 1.
fn spectrum(t: f32) -> vec3<f32> {
    let d = (vec3<f32>(t) - vec3<f32>(0.76, 0.50, 0.20)) / vec3<f32>(0.25, 0.17, 0.20);
    return exp(-d * d) + vec3<f32>(0.25, 0.0, 0.0) * exp(-pow((t - 0.02) / 0.12, 2.0));
}

// A low sun behind one and the air still wet: a bow opposite the sun, a fainter one outside it the other way round, brighter
// within, darker between the two. And the ring that ice high up makes round the sun. As shares of the light that is there.
fn bow_and_ring(dir: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let sun = air.sun.xyz;
    let near = dot(dir, sun);
    let up = smoothstep(0.03, 0.12, sun.y) * smoothstep(0.03, 0.12, richer());
    let bow = up * step(1.0, heaven.heart.w) * smoothstep(0.30, 0.75, air.weather.x) * (1.0 - smoothstep(0.10, 0.45, air.weather.y)) * (1.0 - smoothstep(0.1, 0.5, air.weather.w));
    if bow > 0.0 && near < -0.55 {
        let off = degrees(acos(clamp(-near, -1.0, 1.0)));
        c += spectrum((off - 40.0) / 2.6) * vec3<f32>(0.48, 0.44, 0.44) + spectrum((53.8 - off) / 3.8) * 0.13;
        c += 0.10 * (1.0 - smoothstep(38.0, 41.5, off)) - 0.07 * smoothstep(42.4, 43.6, off) * (1.0 - smoothstep(49.0, 51.0, off));
        c *= bow;
    }
    let ring = up * min(fract(heaven.heart.w) * 2.0, 1.0) * (1.0 - smoothstep(0.02, 0.20, air.weather.y)) * (1.0 - smoothstep(0.1, 0.4, air.weather.w));
    if ring > 0.0 && near > 0.84 && near < 0.95 {
        let off = degrees(acos(clamp(near, -1.0, 1.0)));
        let edge = vec3<f32>(off) - vec3<f32>(21.4, 21.8, 22.2);
        c += ring * 0.24 * smoothstep(vec3<f32>(-0.4), vec3<f32>(0.5), edge) * exp(-max(edge, vec3<f32>(0.0)) / 2.0) * (1.0 - smoothstep(29.0, 32.0, off));
    }
    return c;
}

// A broken sheet of cloud overhead, running down to the horizon. Colour in
// rgb, and how much sky it hides in a.
fn clouds(dir: vec3<f32>) -> vec4<f32> {
    let p = on_the_sheet(dir, heaven.clouds);
    let here = filled(thickness(p, sharp_at(dir)), heaven.clouds);
    let body = hides(here, dir, heaven.clouds);
    // Most of the sky is clear: do no more work there.
    if body <= 0.0 { return vec4<f32>(0.0); }
    // The same, a step towards the light: is this an edge that catches it?
    let sun = air.sun.xyz;
    let across = sun.xz / max(length(sun.xz), 0.2);
    let ahead = filled(thickness(p + across * 0.22, 0.0), heaven.clouds);
    let deep = smoothstep(0.12, 0.70, here - gaps(heaven.clouds));
    let edge = clamp(0.5 + (here - ahead) * 1.3, 0.0, 1.0);

    // Sunset burns yellow by the sun, then orange, pink and violet with
    // distance from it. `sunset` is nothing in the day and at night.
    let near = 0.5 + 0.5 * dot(dir, normalize(vec3<f32>(sun.x, max(sun.y, 0.02), sun.z)));
    let fire = air.sky[4].rgb;
    // A high sun is white, and leaves the clouds so.
    let burning = smoothstep(0.02, 0.36, fire.r) * (1.0 - smoothstep(0.10, 0.36, sun.y));
    let away = clamp((1.0 - near) * 1.5 + dir.y * 0.75, 0.0, 1.0);
    var flame = mix(vec3<f32>(1.70, 0.86, 0.15), vec3<f32>(1.30, 0.42, 0.11), smoothstep(0.10, 0.32, away));
    flame = mix(flame, vec3<f32>(0.78, 0.23, 0.26), smoothstep(0.30, 0.58, away));
    flame = mix(flame, vec3<f32>(0.24, 0.13, 0.27), smoothstep(0.55, 1.0, away));

    let rich = twilight() * richer();
    if rich > 0.0 {
        // From gold by the sun through coral and pink to violet, over the whole sky and not only beside it. How thick it
        // is shifts the hue as well: thin cloud glows rose where the thick beside it is still orange.
        let far = clamp(away + (0.5 - edge) * 0.22 + (evening() - 0.5) * 0.25, 0.0, 1.0);
        var glow = mix(vec3<f32>(2.05, 1.05, 0.16), vec3<f32>(1.90, 0.52, 0.12), smoothstep(0.05, 0.24, far));
        glow = mix(glow, vec3<f32>(1.35, 0.32, 0.27), smoothstep(0.22, 0.45, far));
        glow = mix(glow, vec3<f32>(0.82, 0.26, 0.46), smoothstep(0.42, 0.68, far));
        glow = mix(glow, vec3<f32>(0.42, 0.22, 0.56), smoothstep(0.66, 1.0, far));
        // The glow leaves the clouds overhead last, and the ones by the sun later still.
        let left = smoothstep(-0.52, -0.08, sun.y - 0.12 * (1.0 - near));
        flame = mix(flame, glow * mix(0.10, 0.95, left), rich);
    }

    // By day white above blue-grey; by night whatever the moon gives.
    let low = air.sky[1].rgb;
    let mid = air.sky[2].rgb;
    let moonlit = pow(max(dot(dir, air.moon.xyz), 0.0), 6.0);
    // At night nothing lights them but the sky itself.
    let day = (low * 0.55 + air.sky[0].rgb * 0.75) * mix(0.42, 1.0, smoothstep(0.08, 0.30, air.sky[0].b + air.sky[0].r));
    let plain = day * mix(0.75, 1.25, edge) + air.moon_color.rgb * moonlit * 0.05;
    let grey = mix(low, mid, 0.55) * mix(vec3<f32>(0.92, 0.90, 0.98), vec3<f32>(0.96, 0.99, 1.0), smoothstep(1.25, 1.55, heaven.clouds.x));
    let bright = mix(plain, flame, max(burning * 0.9, rich * 0.88));
    // Thick cloud keeps the light out: its middle is blue-grey.
    let lit = mix(1.0, mix(0.10, 0.30, rich), deep) * mix(0.55, 1.15, edge);
    // Its unlit middle is blue against the glow, not grey.
    let shaded = mix(grey, dot(grey, vec3<f32>(0.33)) * vec3<f32>(0.80, 0.78, 1.65), rich * 0.75);
    var colour = mix(shaded, bright, clamp(lit, 0.0, 1.0));
    let closed = smoothstep(1.25, 1.55, heaven.clouds.x);
    if closed > 0.0 { colour = mix(colour, mix(colour, grey, 0.5) * mix(1.30, 0.66, bellies(p)), closed); }
    if heaven.flash.w > 0.0 {
        // Lightning inside it: hot round the strike, and a faint light through the whole mass. Thin cloud lets it out, a thick middle holds
        // it back, so the shapes stand out dark against it.
        let to = heaven.flash.xyz - view.world_position.xyz;
        let far = max(length(to), 1.0);
        let off = acos(clamp(dot(dir, to / far), -1.0, 1.0)) * far;
        let lets = mix(1.25, 0.30, deep) * mix(0.55, 1.35, edge);
        colour += vec3<f32>(0.78, 0.86, 1.10) * heaven.flash.w * lets * (3.2 * exp(-off / 130.0) + 0.70 * exp(-off / 620.0));
    }
    // Far off it melts into the haze.
    let melt = smoothstep(0.0, 0.10, dir.y);
    return vec4<f32>(mix(sky_at(dir), colour, melt), body);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
    // Under water the sky is only behind the surface; all round is more water.
    let deep = eye_under(in.world_position.xyz);
    if deep > 0.0 && dir.y < 0.12 { return vec4<f32>(through_sea(open_water(dir, deep), in.world_position.xyz, eye, deep), 1.0); }
    var c = sky_at(dir);
    let pixel = length(fwidth(dir)) * 0.7;
    // The sun: a disc with a soft edge, squashed a little by the air near the
    // horizon, in a glare that fills more of the sky the higher it stands.
    let off = dir - air.sun.xyz;
    let low = 1.0 - smoothstep(0.0, 0.22, air.sun.y);
    let gap = length(vec3<f32>(off.x, off.y * (1.0 + 0.16 * low), off.z));
    let hot = mix(vec3<f32>(1.0, 0.93, 0.80), vec3<f32>(1.0, 0.40, 0.12), low);
    if dir.y > -0.02 {
        c += hot * air.hour.w * (smoothstep(0.0235, 0.0205, gap) * mix(26.0, 7.0, low) + 0.9 * exp(-gap * 16.0) + 0.16 * exp(-gap * 3.2));
    }
    if dir.y > -0.02 {
        c += dust(dir) + band(dir);
        // Luma is nearer, so it goes in front.
        let vesper = moon(dir, heaven.vesper, vesper_map, vesper_relief, pixel);
        let luma = moon(dir, heaven.luma, luma_map, luma_relief, pixel);
        c += (vesper.rgb * vesper.a * (1.0 - luma.a) + luma.rgb * luma.a) * heaven.eye.x;
    }
    if dir.y > 0.0 {
        let cloud = clouds(dir);
        c = mix(c, cloud.rgb, cloud.a);
    }
    if dir.y > -0.02 { c += bow_and_ring(dir) * dot(c, vec3<f32>(0.3333)); }
    // Fog lies over the lot, thinnest overhead, and thins out high up as in `through_air`.
    if heaven.eye.y > 0.0 {
        let lies = heaven.eye.y * exp(-max(eye.y - 60.0, 0.0) / 160.0);
        c = mix(c, sky_at(dir), lies * mix(1.0, 0.80, smoothstep(0.0, 0.6, dir.y)));
        @if(MULTISAMPLED) { c += window_shafts(eye, dir, 400.0) * smoothstep(0.0, 0.1, heaven.eye.y); }
    }
    // Else it comes with that of all the rest: glow.wesl.
    @if(MULTISAMPLED) { c += lamp_glow(eye, dir, 400.0); }
    return vec4<f32>(c, 1.0);
}
