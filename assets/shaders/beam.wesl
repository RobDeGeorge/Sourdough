// Light hanging in the air: beams and halos. Used by src/world/beam.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::over_the_sea;

struct Glow {
    color: vec4<f32>,
    // x: how sharply it fades towards the outline. y: 1 fades along V, 0 does not. z: 1 is measured like all other light.
    shape: vec4<f32>,
    // Which way a straight ray runs, if w is 1: seen at a slant its outline is as soft as from the side.
    axis: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> glow: Glow;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    if glow.axis.w > 0.5 {
        let across = to_eye - glow.axis.xyz * dot(to_eye, glow.axis.xyz);
        to_eye = across / max(length(across), 1e-4);
    }
    // Thickest where we look through the middle, nothing at the outline.
    let through = pow(abs(dot(normalize(in.world_normal), to_eye)), glow.shape.x);
    let fade = pow(1.0 - clamp(in.uv.y, 0.0, 1.0), 1.7) * smoothstep(0.0, 0.03, in.uv.y);
    // Mist drifts through the light in slow banks.
    let p = in.world_position.xyz * 0.16;
    let t = globals.time * 0.25;
    let mist = 0.82 + 0.18 * sin(p.x * 1.3 + t + sin(p.z * 0.9 - t * 0.7) * 1.5) * cos(p.y * 1.9 + p.z * 0.6 + t);
    let along = mix(1.0, fade * mist, glow.shape.y) * over_the_sea(in.world_position.xyz, view.world_position.xyz);
    // A ray that passes close by the eye is cut open by it, and one would see the cut: the haze round it ends softly before that.
    let by_the_eye = mix(1.0, smoothstep(0.14, 0.50, distance(view.world_position.xyz, in.world_position.xyz)), glow.axis.w);
    // Zero alpha adds to what is behind; anything more would darken it.
    return vec4<f32>(glow.color.rgb * glow.color.a * mix(1.0, view.exposure, glow.shape.z) * through * along * by_the_eye, 0.0);
}
