// Ice, clear and cut in flat sides: src/world/ice.rs. One sees half through it. What is in it is worked out along the bent ray,
// clouds and the sides behind, as in the great crystal (crystal.wesl), in pale blue and shorter. It has a little light of its
// own, or it would be a dark splinter by night.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, hall_at, hash2, in_hall, noise2, sky_at, sky_light, through_air};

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
    let rim = pow(1.0 - facing, 3.0);

    // Everything in it goes with it. Counted in its own length: y from -0.5 to 0.5.
    let stands = get_world_from_local(in.instance_index);
    let long = max(length(stands[1].xyz), 0.001);
    let turn = mat3x3<f32>(normalize(stands[0].xyz), stands[1].xyz / long, normalize(stands[2].xyz));
    let at = (p - stands[3].xyz) * turn / long;
    let n = N * turn;
    let into = refract(-(V * turn), n, 0.76);

    // Through it, step by step: milky at its foot, clear at its point, and never even.
    var milk = 0.0;
    var clear = 1.0;
    var q = at;
    for (var i = 0; i < 4; i++) {
        q += into * 0.035;
        let veil = noise2(q.xy * vec2<f32>(26.0, 7.0) + q.z * 19.0) * 0.6 + noise2(q.zy * vec2<f32>(47.0, 15.0) - q.x * 31.0 + 7.0) * 0.4;
        let here = smoothstep(0.0, 0.55, veil) * mix(0.42, 0.14, smoothstep(-0.35, 0.40, q.y));
        milk += clear * here;
        clear *= 1.0 - here;
    }
    // The sides behind throw the light about, each as bright as what it happens to mirror.
    let sector = floor(atan2(q.z, q.x) * 0.95493 + 0.5);
    let thrown = hash2(vec2<f32>(sector + 9.0, floor(q.y * 3.1 + sector * 0.37) + 21.0));

    // A narrow glint on an edge, only here and there. Far off it would be thinner than a dot of the picture: there it is that wide
    // and fainter.
    var glint = 0.0;
    @if(VERTEX_UVS_A) {
        let far = from_edge(in.uv);
        let dot_wide = max(fwidth(far), 0.0001);
        let wide = max(0.045, dot_wide * 1.1);
        let some = smoothstep(0.10, 0.60, noise2(vec2<f32>(at.y * 6.0 + n.x * 2.0, n.z * 3.0 + at.x * 9.0 + 3.0)));
        glint = (1.0 - smoothstep(wide * 0.3, wide, far)) * min(0.045 / dot_wide, 1.0) * some;
    }

    // In the laboratory's hall no sky comes in: its own light is that of what else stands there (HALL_LIGHT in painted.wesl).
    let hall = in_hall(p).x;
    let L = air.moon.xyz;
    let sun = air.moon_color.rgb * (0.25 + 0.75 * max(dot(N, L), 0.0)) * 0.35;
    let around = mix(sky_light(N) + sun, vec3<f32>(0.46, 0.50, 0.52), hall);
    let solid = clamp(0.26 + 0.50 * milk + 0.20 * rim + 0.16 * thrown * thrown + 0.35 * glint, 0.0, 0.92);

    // Its own blue where it is clear and deep, nearly white where it is milky.
    let inside = mix(vec3<f32>(0.30, 0.58, 0.82), vec3<f32>(0.84, 0.94, 1.0), clamp(milk * 1.3 + 0.35 * rim, 0.0, 1.0));
    let side = 0.70 + 0.20 * dot(N, vec3<f32>(0.37, 0.80, 0.47)) + 0.55 * thrown * thrown;
    var color = inside * around * side * solid;
    color += inside * ice.glows.x * (0.12 + 0.45 * milk + 0.30 * thrown * thrown + 0.25 * rim);
    color += vec3<f32>(0.86, 0.95, 1.0) * glint * (0.35 * around + 0.45 * ice.glows.x);
    // What it mirrors.
    let H = normalize(L + V + vec3<f32>(0.0, 1e-5, 0.0));
    let mirror = 0.03 + 0.6 * pow(1.0 - facing, 5.0);
    let back = reflect(-V, N);
    color += mix(sky_at(back) * mirror + air.moon_color.rgb * pow(max(dot(N, H), 0.0), 120.0) * 0.8, hall_at(back) * mirror, hall);

    // Haze only on the light that is its own; what is behind has had its share.
    let hazed = max(through_air(color, p, eye) - through_air(vec3<f32>(0.0), p, eye) * (1.0 - solid), vec3<f32>(0.0));
    return vec4<f32>(hazed, solid);
}
