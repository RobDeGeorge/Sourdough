// The sky dome. Used by src/world/sky.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, sky_at, sunward, lamp_glow, fbm2, noise2};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> clouds: vec4<f32>; // x amount, y speed

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
    var c = sky_at(dir);
    // The sun: a disc with a soft edge, squashed a little by the air near the
    // horizon, in a glare that fills more of the sky the higher it stands.
    let off = dir - air.sun.xyz;
    let low = 1.0 - smoothstep(0.0, 0.22, air.sun.y);
    let gap = length(vec3<f32>(off.x, off.y * (1.0 + 0.16 * low), off.z));
    let hot = mix(vec3<f32>(1.0, 0.93, 0.80), vec3<f32>(1.0, 0.40, 0.12), low);
    if dir.y > -0.02 {
        c += hot * air.hour.w * (smoothstep(0.0235, 0.0205, gap) * mix(26.0, 7.0, low) + 0.9 * exp(-gap * 16.0) + 0.16 * exp(-gap * 3.2));
    }
    // Long flat bars of cloud, like the wood grain in a print: dark violet
    // bodies with the sunset caught along their undersides.
    let h = max(dir.y, 0.0);
    let drift = globals.time * clouds.y;
    let q = vec2<f32>(dir.x * 2.3 + dir.z * 0.9 + drift, h * 21.0 + dir.z * 1.5);
    let shape = fbm2(q + vec2<f32>(fbm2(q * 0.6) * 0.9, 0.0));
    let below = fbm2(q + vec2<f32>(fbm2(q * 0.6) * 0.9, -0.55));
    let band = smoothstep(0.015, 0.07, h) * (1.0 - smoothstep(0.20, 0.46, h));
    let body = smoothstep(0.10, 0.34, shape) * band * clouds.x;
    let lit = clamp((shape - below) * 2.0 + 0.35, 0.0, 1.0);
    let west = mix(0.85, sunward(dir.z), air.sun.w);
    let dark = mix(air.sky[2].rgb, air.sky[1].rgb, 0.55) * 0.85;
    let glow = mix(air.sky[1].rgb, air.sky[0].rgb * 1.25 + air.sky[4].rgb, west * west);
    c = mix(c, mix(dark, glow, lit * mix(0.35, 1.0, west)), body * 0.8);
    c += lamp_glow(eye, dir, 400.0);
    return vec4<f32>(c, 1.0);
}
