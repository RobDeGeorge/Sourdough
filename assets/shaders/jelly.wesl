// Moon jellyfish: src/world/jellies.rs. Drawn together and let go here, and lit as clear jelly with a little
// milk in it: what one sees is the light that the milk scatters, and the rim, where one looks through most of it.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, eye_under, open_water, sky_light, through_air};
import super::sea_life::{came_in, light_net};

struct Water {
    level: vec4<f32>, // x: how high the sea stands
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skin: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skin_sampler: sampler;

const WIDE: f32 = 0.12; // the bell, from the middle to the rim

// 0 open, 1 drawn together: quick to close, slow to open, then a rest.
fn beat(t: f32) -> f32 {
    let n = fract(t);
    return smoothstep(0.0, 0.22, n) * (1.0 - smoothstep(0.26, 0.80, n));
}

// `pulse` in blender/jellyfish.py, with y up. `u` is 0 at the crown, 1 at the rim, 2 at the ends of what hangs.
fn pulse(p: vec3<f32>, u: f32, bell: bool, t: f32, drift: vec2<f32>) -> vec3<f32> {
    if bell {
        let s = beat(t - 0.10 * u) * u * u;
        return vec3<f32>(p.x * (1.0 - 0.30 * s), p.y - 0.16 * WIDE * s + 0.05 * WIDE * beat(t) * (1.0 - u), p.z * (1.0 - 0.30 * s));
    }
    let far = max(u - 1.0, 0.0);
    let rim = smoothstep(0.5, 0.9, length(p.xz) / WIDE);
    let s = beat(t - 0.10 - 0.25 * far) * rim;
    let late = far * far * WIDE;
    let wave = sin(6.28318 * (t * 0.5 - 0.6 * far) + 3.0 * p.x / WIDE);
    return vec3<f32>(p.x * (1.0 - 0.30 * s) + late * (0.10 * wave - 0.5 * drift.x),
        p.y - 0.16 * WIDE * s + late * 0.22 * beat(t - 0.2 * far) * (1.0 - rim),
        p.z * (1.0 - 0.30 * s) + late * (0.08 * wave - 0.5 * drift.y));
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    let tag = mesh_functions::get_tag(raw.instance_index);
    let t = f32(tag & 4095u) / 4095.0 * 2.0;
    let drift = vec2<f32>(f32((tag >> 12u) & 63u), f32((tag >> 18u) & 63u)) / 63.0 * 2.0 - 1.0;
    var at = v.position;
    @if(VERTEX_UVS_B) { at = pulse(v.position, v.uv_b.x, v.uv_b.y > 0.5, t, drift); }
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(at, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(v.color.rgb * mix(vec3<f32>(1.0), vec3<f32>(1.05, 0.95, 1.06), f32(tag >> 24u) / 255.0), v.color.a);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let color = textureSample(skin, skin_sampler, in.uv);
    var tint = vec4<f32>(1.0);
    @if(VERTEX_COLORS) { tint = in.color; }
    let V = normalize(eye - p + vec3<f32>(0.0, 1e-5, 0.0));
    let N = normalize(in.world_normal + vec3<f32>(0.0, 1e-5, 0.0));
    let along = 1.0 - abs(dot(N, V));

    let under = max(water.level.x - p.y, 0.0);
    let left = exp(-vec3<f32>(0.42, 0.10, 0.08) * under);
    let sun = air.moon_color.rgb * left * light_net(came_in(p.xz + air.origin.xz, under), under);
    // Light goes through it from every side, most from above; the sun behind it makes it shine.
    let through = pow(clamp(dot(-V, air.moon.xyz) * 0.5 + 0.5, 0.0, 1.0), 4.0);
    let up = sky_light(vec3<f32>(0.0, 1.0, 0.0)) * left;
    var c = color.rgb * tint.rgb * (up * 0.75 + sun * (0.16 + 0.35 * through));
    // The water round it shows in the clear parts.
    c += open_water(vec3<f32>(-V.x, 0.15, -V.z), max(under, 0.02)) * 0.35;
    // By night a breath of light of its own.
    c += color.rgb * vec3<f32>(0.003, 0.010, 0.012);
    var alpha = clamp(color.a * tint.a * (0.75 + 1.1 * along * along * along), 0.0, 0.95);

    if eye_under(p) <= 0.0 {
        // Drawn over a sea that is there already, as the fish are.
        let v = clamp((eye.y - p.y) / max(distance(p, eye), 0.001), 0.0, 1.0);
        alpha *= exp(-under * 0.85) * (1.0 - (0.03 + 0.97 * pow(1.0 - v, 5.0))) * 0.94;
    }
    return vec4<f32>(through_air(c, p, eye), alpha);
}
