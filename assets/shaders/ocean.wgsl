#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::mesh_view_bindings::globals

struct OceanUniforms {
    deep_color: vec4<f32>,
    shallow_color: vec4<f32>,
    sky_horizon: vec4<f32>,
    sky_zenith: vec4<f32>,
    luma_dir: vec4<f32>,
    vesper_dir: vec4<f32>,
    beacon_pos: vec4<f32>,
    params: vec4<f32>, // x=wave_scale, y=speed, z=normal_strength, w=shore_radius
};

@group(2) @binding(0) var<uniform> ocean: OceanUniforms;
@group(2) @binding(1) var normal_tex: texture_2d<f32>;
@group(2) @binding(2) var normal_sampler: sampler;

fn sample_wave_normal(world_xz: vec2<f32>, t: f32) -> vec3<f32> {
    let base = world_xz * 0.16 * ocean.params.x;
    let uv1 = base + vec2<f32>(t * 0.032, t * 0.021);
    let uv2 = base * 2.35 + vec2<f32>(-t * 0.026, t * 0.038);
    let uv3 = base * 0.52 + vec2<f32>(t * 0.011, -t * 0.015);

    let n1 = textureSample(normal_tex, normal_sampler, uv1).xyz * 2.0 - 1.0;
    let n2 = textureSample(normal_tex, normal_sampler, uv2).xyz * 2.0 - 1.0;
    let n3 = textureSample(normal_tex, normal_sampler, uv3).xyz * 2.0 - 1.0;

    let blend = vec3<f32>(
        (n1.x * 0.55 + n2.x * 0.45 + n3.x * 0.35) * ocean.params.z,
        1.0,
        (n1.y * 0.55 + n2.y * 0.45 + n3.y * 0.35) * ocean.params.z
    );
    return normalize(blend);
}

fn lantern_water_glint(world_pos: vec3<f32>, light_pos: vec3<f32>, N: vec3<f32>, V: vec3<f32>, power: f32) -> f32 {
    let to_l = light_pos - world_pos;
    let d2 = dot(to_l, to_l);
    let L = to_l / max(sqrt(d2), 0.001);
    let H = normalize(L + V);
    let spec = pow(max(dot(N, H), 0.0), 42.0);
    let soft = pow(max(dot(N, H), 0.0), 8.0) * 0.18;
    return (spec + soft) * (power / (d2 + 8.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time * ocean.params.y;
    let world_pos = in.world_position.xyz;
    let cam_pos = view.world_position.xyz;
    let to_cam = cam_pos - world_pos;
    let dist = length(to_cam);
    let V = to_cam / max(dist, 0.001);

    // Distance-attenuated multi-layer animated wave ripples
    let dist_fade = clamp(1.0 - dist / 240.0, 0.22, 1.0);
    let N_raw = sample_wave_normal(world_pos.xz, t);
    let N = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), N_raw, dist_fade));

    // Physical Schlick Fresnel
    let ndotv = clamp(dot(N, V), 0.0, 1.0);
    let fresnel = 0.03 + 0.97 * pow(1.0 - ndotv, 4.6);

    // Reflected dark twilight sky gradient
    let R = reflect(-V, N);
    let sky_h = clamp(R.y * 1.9, 0.0, 1.0);
    let refl_sky = mix(ocean.sky_horizon.rgb * 0.52, ocean.sky_zenith.rgb * 0.85, pow(sky_h, 0.6));

    // Cove depth tint (rich marine dark teal -> midnight navy)
    let cove_dist = length(world_pos.xz - vec2<f32>(0.0, 2.0));
    let depth_t = clamp(cove_dist / max(ocean.params.w, 1.0), 0.0, 1.0);
    let water_body = mix(ocean.shallow_color.rgb, ocean.deep_color.rgb, depth_t);

    var color = mix(water_body, refl_sky, fresnel * 0.82);

    // Shimmering twin-moon specular reflections (Luma = warm pearl, Vesper = silver-blue)
    let luma_l = normalize(ocean.luma_dir.xyz);
    let h_luma = normalize(luma_l + V);
    let spec_luma = pow(max(dot(N, h_luma), 0.0), 160.0) * 1.85 + pow(max(dot(N, h_luma), 0.0), 20.0) * 0.22;
    color += vec3<f32>(1.0, 0.93, 0.80) * spec_luma;

    let vesper_l = normalize(ocean.vesper_dir.xyz);
    let h_vesper = normalize(vesper_l + V);
    let spec_vesper = pow(max(dot(N, h_vesper), 0.0), 200.0) * 1.35 + pow(max(dot(N, h_vesper), 0.0), 24.0) * 0.14;
    color += vec3<f32>(0.80, 0.88, 1.0) * spec_vesper;

    // Warm golden reflections of the Cove Lighthouse & Lantern Dock lamps dancing on the ripples!
    var warm_glint = lantern_water_glint(world_pos, ocean.beacon_pos.xyz, N, V, 120.0);
    warm_glint += lantern_water_glint(world_pos, vec3<f32>(-2.6, 3.0, -4.0), N, V, 18.0);
    warm_glint += lantern_water_glint(world_pos, vec3<f32>(-1.4, 3.0, -8.5), N, V, 18.0);
    warm_glint += lantern_water_glint(world_pos, vec3<f32>(-2.6, 3.0, -13.0), N, V, 20.0);
    warm_glint += lantern_water_glint(world_pos, vec3<f32>(5.5, 4.0, 7.2), N, V, 26.0);
    color += vec3<f32>(1.0, 0.66, 0.26) * warm_glint;

    // Distant twilight coastal mist blend
    let fog_f = 1.0 - exp(-pow(dist * 0.0050, 2.0));
    color = mix(color, ocean.sky_horizon.rgb * 0.56, clamp(fog_f, 0.0, 0.92));

    return vec4<f32>(color, 0.96);
}
