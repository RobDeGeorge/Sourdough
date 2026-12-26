// The sky dome. Used by src/world/sky.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, sky_at, lamp_glow, fbm2, noise2};

// Matches `Sky` in src/world/sky.rs. Lengths are in world radii.
struct Sky {
    clouds: vec4<f32>, // x amount, y speed
    luma: vec4<f32>,   // from the middle of the world; w how big
    vesper: vec4<f32>,
    dust: vec4<f32>,   // square to its path; w how bright
    eye: vec4<f32>,    // x how bright moons look at this hour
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

// How thick the cloud is over a place on the sheet. Torn: big soft masses,
// pulled about, with their edges eaten into small tufts.
fn thickness(p: vec2<f32>, fine: f32) -> f32 {
    let pull = vec2<f32>(noise2(p * 0.55 + 3.7), noise2(p * 0.55 + 41.3));
    let q = p + pull * 0.75;
    let mass = noise2(q * vec2<f32>(0.55, 0.8)) * 0.60 + noise2(q * vec2<f32>(1.3, 1.7) + 11.0) * 0.34;
    let tufts = noise2(q * 3.3 + pull * 1.5 + 23.0) * 0.27 + (noise2(q * 7.1 + pull * 2.0 + 5.0) * 0.19 + noise2(q * 15.7 + 9.0) * 0.12) * fine;
    return mass + tufts;
}

// A broken sheet of cloud overhead, running down to the horizon. Colour in
// rgb, and how much sky it hides in a.
fn clouds(dir: vec3<f32>) -> vec4<f32> {
    // The sheet curves down with the world, so it never quite runs to a line.
    let reach = 1.0 / (dir.y + 0.10);
    let p = dir.xz * reach * 1.15 + vec2<f32>(globals.time * heaven.clouds.y, 0.0);
    // Small tufts far off would only shimmer.
    let fine = 1.0 - smoothstep(3.0, 7.5, reach);
    let here = thickness(p, fine);
    // The same, a step towards the light: is this an edge that catches it?
    let sun = air.sun.xyz;
    let across = sun.xz / max(length(sun.xz), 0.2);
    let ahead = thickness(p + across * 0.22, 0.0);
    let gaps = mix(0.55, -0.25, heaven.clouds.x);
    let body = smoothstep(gaps, gaps + 0.32, here);
    let deep = smoothstep(gaps + 0.12, gaps + 0.70, here);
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

    // By day white above blue-grey; by night whatever the moon gives.
    let low = air.sky[1].rgb;
    let mid = air.sky[2].rgb;
    let moonlit = pow(max(dot(dir, air.moon.xyz), 0.0), 6.0);
    // At night nothing lights them but the sky itself.
    let day = (low * 0.55 + air.sky[0].rgb * 0.75) * mix(0.42, 1.0, smoothstep(0.08, 0.30, air.sky[0].b + air.sky[0].r));
    let plain = day * mix(0.75, 1.25, edge) + air.moon_color.rgb * moonlit * 0.05;
    let grey = mix(low, mid, 0.55) * vec3<f32>(0.92, 0.90, 0.98);
    let bright = mix(plain, flame, burning * 0.9);
    // Thick cloud keeps the light out: its middle is blue-grey.
    let lit = mix(1.0, 0.10, deep) * mix(0.55, 1.15, edge);
    let colour = mix(grey, bright, clamp(lit, 0.0, 1.0));
    // Far off it melts into the haze.
    let melt = smoothstep(0.0, 0.10, dir.y);
    return vec4<f32>(mix(sky_at(dir), colour, melt), body * mix(0.25, 0.88, melt));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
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
        c += dust(dir);
        // Luma is nearer, so it goes in front.
        let vesper = moon(dir, heaven.vesper, vesper_map, vesper_relief, pixel);
        let luma = moon(dir, heaven.luma, luma_map, luma_relief, pixel);
        c += (vesper.rgb * vesper.a * (1.0 - luma.a) + luma.rgb * luma.a) * heaven.eye.x;
    }
    if dir.y > 0.0 {
        let cloud = clouds(dir);
        c = mix(c, cloud.rgb, cloud.a);
    }
    c += lamp_glow(eye, dir, 400.0);
    return vec4<f32>(c, 1.0);
}
