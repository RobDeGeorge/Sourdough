// Ice, clear and cut in flat sides: src/world/ice.rs. One sees half through it; it is whitest at its edges and where a side
// turns away from the eye, and has a little light of its own, or it would be a dark splinter by night.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, in_hall, sky_at, sky_light, through_air};

struct Ice {
    // x: how much light of its own.
    glows: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ice: Ice;

// How far a place on a side is from its nearest edge, in widths of that side: on the left half of the paint sides with four
// corners, on the right those with three. `Cut` in shots.rs lays them so.
fn from_edge(uv: vec2<f32>) -> f32 {
    if uv.x < 0.5 {
        let u = clamp((uv.x - 0.01) / 0.48, 0.0, 1.0);
        return min(min(u, 1.0 - u), min(uv.y, 1.0 - uv.y) * 4.0);
    }
    let u = clamp((uv.x - 0.51) / 0.48, 0.0, 1.0);
    return max(min(min(u - uv.y * 0.5, 1.0 - uv.y * 0.5 - u), uv.y * 4.0), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let V = normalize(eye - p + vec3<f32>(0.0, 1e-5, 0.0));
    var N = normalize(in.world_normal + vec3<f32>(0.0, 1e-5, 0.0));
    if dot(N, V) < 0.0 { N = -N; }
    let facing = clamp(dot(N, V), 0.0, 1.0);
    let rim = pow(1.0 - facing, 2.0);

    // A thin line along the edges. Far off it would be thinner than a dot of the picture: there it is that wide and fainter.
    var line = 0.0;
    @if(VERTEX_UVS_A) {
        let far = from_edge(in.uv);
        let dot_wide = max(fwidth(far), 0.0001);
        let wide = max(0.07, dot_wide * 1.2);
        line = (1.0 - smoothstep(wide * 0.35, wide, far)) * min(0.07 / dot_wide, 1.0);
    }

    // In the laboratory's hall no sky comes in: its own light is that of what else stands there (HALL_LIGHT in painted.wesl).
    let hall = in_hall(p).x;
    let L = air.moon.xyz;
    let sun = air.moon_color.rgb * (0.25 + 0.75 * max(dot(N, L), 0.0)) * 0.35;
    let around = mix(sky_light(N) + sun, vec3<f32>(0.46, 0.50, 0.52), hall);
    let pale = clamp(0.7 * rim + line, 0.0, 1.0);
    let solid = clamp(0.44 + 0.26 * rim + 0.30 * line, 0.0, 0.92);

    // No two sides are quite as bright, or it would be one flat shape.
    let side = 0.78 + 0.30 * dot(N, vec3<f32>(0.37, 0.80, 0.47));
    var color = mix(vec3<f32>(0.50, 0.72, 0.90), vec3<f32>(0.93, 0.98, 1.0), pale) * around * side * solid;
    color += vec3<f32>(0.30, 0.52, 0.70) * ice.glows.x * side * (0.45 + 0.7 * rim + 0.8 * line);
    // What it mirrors.
    let H = normalize(L + V + vec3<f32>(0.0, 1e-5, 0.0));
    let mirror = 0.03 + 0.6 * pow(1.0 - facing, 5.0);
    color += (sky_at(reflect(-V, N)) * mirror + air.moon_color.rgb * pow(max(dot(N, H), 0.0), 120.0) * 0.8) * (1.0 - hall);

    // Haze only on the light that is its own; what is behind has had its share.
    let hazed = max(through_air(color, p, eye) - through_air(vec3<f32>(0.0), p, eye) * (1.0 - solid), vec3<f32>(0.0));
    return vec4<f32>(hazed, solid);
}
