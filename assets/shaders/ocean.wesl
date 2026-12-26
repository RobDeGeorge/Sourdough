// The sea. Used by src/world/water.rs. The mesh knows its own depth and how far
// the shore is: see `sea_mesh` in blender/make_land.py.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, sky_at, through_air, noise2, fbm2, walls2};

struct Ocean {
    deep: vec4<f32>,
    shallow: vec4<f32>,
    foam: vec4<f32>,   // w how high the tide stands
    other: vec4<f32>, // xyz towards the moon that is not lighting the world, w how bright it is
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ocean: Ocean;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> pool: vec4<f32>; // corner x and z, width, in use
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var slopes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var slopes_sampler: sampler;

// `swell` in water.rs is the same sum, so that boats ride what is drawn.
fn swell(p: vec2<f32>, t: f32) -> f32 {
    return sin(p.y * 0.21 + t * 0.55 + p.x * 0.05) * 0.5 + sin(p.x * 0.13 - p.y * 0.11 + t * 0.41) * 0.3
        + sin(p.x * 0.33 + p.y * 0.27 + t * 0.8) * 0.2;
}

// The sheet of water that slides up the beach and drains away.
fn swash(p: vec2<f32>, depth: f32) -> f32 {
    let beat = globals.time * 0.8 + noise2(p * 0.07) * 5.0;
    // Up quickly, back slowly.
    let run = sin(beat - 0.45 * sin(beat));
    return (0.055 + 0.075 * run + 0.03 * noise2(p * 0.45)) * (1.0 - smoothstep(0.15, 1.2, depth));
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.color = v.color;
    let p = out.world_position.xz;
    // Swell dies away in the shallows. The mesh knows the depth at the middle
    // of the tide, up to a metre above it.
    let deep = v.color.r * 9.0 - 1.0 + ocean.foam.w;
    out.world_position.y += swell(p, globals.time) * 0.14 * smoothstep(0.0, 4.0, deep) - 0.01 + swash(p, deep) + ocean.foam.w;
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

fn height(p: vec2<f32>, t: f32) -> f32 {
    return noise2(p * vec2<f32>(0.55, 0.9) + vec2<f32>(t * 0.22, t * 0.31)) * 0.5
        + noise2(p * vec2<f32>(1.3, 1.9) + vec2<f32>(-t * 0.38, t * 0.42)) * 0.28
        + noise2(p * vec2<f32>(3.1, 4.3) + vec2<f32>(t * 0.6, t * 0.5)) * 0.11;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);

    // Ripples, fading with distance before they turn to sparkle.
    let e = 0.06 + dist * 0.004;
    let h0 = height(p.xz, t);
    let grad = vec2<f32>(height(p.xz + vec2<f32>(e, 0.0), t) - h0, height(p.xz + vec2<f32>(0.0, e), t) - h0) / e;
    let rough = 0.17 / (1.0 + dist * 0.022);
    // The simulated water around the player, laid over the open sea.
    let in_pool = (p.xz - pool.xy) / max(pool.z, 0.001);
    let rim = min(min(in_pool.x, in_pool.y), min(1.0 - in_pool.x, 1.0 - in_pool.y));
    let answer = textureSampleLevel(slopes, slopes_sampler, in_pool, 0.0).xyz * pool.w * smoothstep(0.0, 0.06, rim);
    let stirred = answer.xy;
    let lean = vec2<f32>(grad.x, grad.y) * rough + stirred * 1.6;
    let N = normalize(vec3<f32>(-lean.x, 1.0, -lean.y));

    let fresnel = 0.03 + 0.97 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 5.0);
    let R = reflect(-V, N);
    let mirror = sky_at(normalize(vec3<f32>(R.x, abs(R.y) + 0.02, R.z)));

    // How much water is really over the sand here, swash and all.
    let still = in.color.r * 9.0 - 1.0 + ocean.foam.w;
    let sheet = still + swash(p.xz, still) - 0.012 * (noise2(p.xz * 1.6) + 1.0) - 0.007 * (noise2(p.xz * 5.0) + 1.0);
    let depth = max(sheet, 0.0);
    // The beach falls about a metre in five.
    let shore = (in.color.g - 0.25) * 40.0 + ocean.foam.w * 5.0;
    let body = mix(ocean.shallow.rgb, ocean.deep.rgb, smoothstep(0.1, 3.5, depth)) * air.hour.y;
    var color = mix(body, mirror, fresnel);

    // Each ripple has a side towards the bright horizon and a side away from it.
    color *= 1.0 + clamp(stirred.y * 3.2 - stirred.x * 0.8, -0.55, 1.6);

    // A road of moonlight, broken by the ripples into flakes.
    // Close by, finer ripples break it into sparks; without them each flake
    // would lie there like a scrap of white paper.
    var fine = stirred * 0.6;
    let by = 1.0 - smoothstep(7.0, 22.0, dist);
    if by > 0.0 {
        let q = p.xz + grad * 0.02;
        fine += by * (vec2<f32>(noise2(q * 9.0 + t * 1.3), noise2(q * 9.0 + 31.0 - t * 1.1)) * 0.075
            + vec2<f32>(noise2(q * 23.0 - t * 2.1), noise2(q * 23.0 + 17.0 + t * 1.9)) * 0.085);
    }
    let road_n = normalize(vec3<f32>(-grad.x * 0.30 - fine.x, 1.0, -grad.y * 0.30 - fine.y));
    let luma = pow(max(dot(road_n, normalize(air.moon.xyz + V)), 0.0), 420.0);
    let other = pow(max(dot(road_n, normalize(ocean.other.xyz + V)), 0.0), 500.0);
    color += air.moon_color.rgb * smoothstep(0.12, 0.55, luma) * 0.85 + vec3<f32>(0.55, 0.72, 1.0) * smoothstep(0.2, 0.6, other) * 0.35 * ocean.other.w;

    // Steep little crests catch the light and froth.
    // Where water was broken the bubbles stay a while, in shreds.
    // It thins by opening holes, not by fading all over.
    let broken = clamp(answer.z + 0.7 * smoothstep(0.32, 0.9, length(stirred)), 0.0, 1.0);
    var froth = 0.0;
    if broken > 0.01 {
        let drift = p.xz + stirred * 0.25;
        let clumps = noise2(drift * 3.1) * 0.42 + noise2(drift * 8.3 + 4.0) * 0.30 + noise2(drift * 21.0) * 0.18 + noise2(drift * 47.0) * 0.10;
        froth = smoothstep(0.50, 0.95, broken + clumps * 0.75 + 0.12) * (0.55 + 0.45 * smoothstep(-0.4, 0.5, clumps));
    }

    // Lamps draw long wavering streaks towards you.
    for (var i = 0; i < 24; i++) {
        let tint = air.lamp_colors[i];
        if tint.w == 0.0 { break; }
        let to_lamp = air.lamps[i].xyz - p;
        let d2 = dot(to_lamp, to_lamp);
        let H = normalize(to_lamp / sqrt(d2) + V);
        let streak = pow(max(dot(N, H), 0.0), 240.0);
        color += tint.rgb * air.lamps[i].w * (streak * 6.0 / (d2 * 0.12 + 14.0) + 0.10 / (d2 + 6.0));
    }

    // Foam: thin lines that run in, tear into lace and are gone, then the
    // bright edge of the water itself. See reference/shore.
    let ragged = fbm2(p.xz * 0.55 + vec2<f32>(t * 0.05, 0.0)) * 1.5 + noise2(p.xz * 2.1) * 0.22;
    let run = shore + ragged;
    let wave = fract(run / 5.0 + t * 0.085);
    let front = smoothstep(0.90, 0.985, wave) * (1.0 - smoothstep(0.985, 1.0, wave));
    let trail = smoothstep(0.35, 0.95, wave) * (1.0 - smoothstep(0.985, 1.0, wave));
    let warp = vec2<f32>(noise2(p.xz * 1.3 + t * 0.07), noise2(p.xz * 1.3 + 7.0 - t * 0.06)) * 0.7
        + vec2<f32>(noise2(p.xz * 5.3 + 3.0), noise2(p.xz * 5.3 - 11.0)) * 0.16;
    var web = 0.0;
    if (shore < 11.0 && dist < 70.0) {
        // Bubbles gather in nets, big holes among small, torn where they thin.
        let torn = noise2(p.xz * 0.9 - t * 0.04) * 0.5 + 0.5;
        web = max(1.0 - smoothstep(0.02, 0.05 + 0.17 * torn, walls2(p.xz * 2.1 + warp)),
            (1.0 - smoothstep(0.02, 0.24 * torn + 0.03, walls2(p.xz * 6.5 - warp * 2.0))) * 0.75);
    }
    let near = 1.0 - smoothstep(1.5, 9.0, shore);
    // The edge of the sheet carries a thin bright line of bubbles.
    let edge = sheet + noise2(p.xz * 3.0) * 0.006;
    let lip = smoothstep(0.0, 0.006, edge) * (1.0 - smoothstep(0.008, 0.040 + 0.02 * noise2(p.xz * 1.1), edge));
    let foam = clamp((front * 0.8 + trail * web * 0.55) * near + lip * (0.55 + 0.4 * web) + froth * 0.9, 0.0, 1.0);
    let foam_light = ocean.foam.rgb * (air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04);
    // Foam is white; the evening only tints it.
    let white = mix(foam_light, vec3<f32>(dot(foam_light, vec3<f32>(0.33))) * vec3<f32>(1.06, 0.99, 1.0), 0.6);
    color = mix(color, white, foam * 0.88);

    color = through_air(color, p, eye);
    // Clear at the very edge, so the sand shows through.
    let alpha = clamp(1.0 - exp(-max(depth, 0.0) * 1.15) + 0.06 + fresnel * 0.9 + foam, 0.0, 1.0) * smoothstep(0.0, 0.022, sheet);
    return vec4<f32>(color, alpha);
}
