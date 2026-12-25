// The sky dome. Used by src/world/sky.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, sky_at, lamp_glow, fbm2, noise2};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> clouds: vec4<f32>; // x amount, y speed

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
    var c = sky_at(dir);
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
    let west = clamp(-dir.z * 0.5 + 0.5, 0.0, 1.0);
    let dark = mix(air.sky[2].rgb, air.sky[1].rgb, 0.55) * 0.85;
    let glow = mix(air.sky[1].rgb, air.sky[0].rgb * 1.25 + air.sky[4].rgb, west * west);
    c = mix(c, mix(dark, glow, lit * mix(0.35, 1.0, west)), body * 0.8);
    c += lamp_glow(eye, dir, 400.0);
    return vec4<f32>(c, 1.0);
}
