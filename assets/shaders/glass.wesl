// Blown glass, small enough to hold: src/world/glass.rs. Drawn twice: first it
// colours what stands behind it, as glass does, then its shine goes on top.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, sky_at, sky_light, through_air, unsteady, noise2};

struct Glass {
    // What gets through a wall as thick as red = 1 in the vertex colour; w 1 when colouring, 0 for the shine.
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> glass: Glass;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let V = normalize(eye - p + vec3<f32>(0.0, 1e-5, 0.0));
    var made = vec4<f32>(0.5, 0.1, 0.0, 1.0);
    @if(VERTEX_COLORS) { made = in.color; }

    // Blown, not ground: the surface wanders a little.
    let q = vec2<f32>(atan2(in.world_normal.z, in.world_normal.x) * 2.2, p.y * 34.0);
    let wander = vec3<f32>(noise2(q * 2.3) - 0.5, 0.6 * (noise2(q * 1.7 + 9.0) - 0.5), noise2(q * 2.9 + 4.0) - 0.5) * 0.16;
    var N = normalize(in.world_normal + wander + vec3<f32>(0.0, 1e-5, 0.0));
    if dot(N, V) < 0.0 { N = -N; }
    let facing = clamp(dot(N, V), 0.0, 1.0);

    // Bent on its way in, light never runs quite along the wall. It goes
    // through two of them, and at the rim through a great deal of glass.
    let inside = sqrt(1.0 - (1.0 - facing * facing) / 2.31);
    let far = 2.0 * made.r * min(1.0 / max(inside - 0.62, 0.09) * 0.38, 3.2);
    let through = pow(glass.tint.rgb, vec3<f32>(far));
    if glass.tint.w > 0.5 { return vec4<f32>(through, 1.0); }

    let mirror = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
    let R = reflect(-V, N);
    var shine = sky_at(normalize(vec3<f32>(R.x, max(R.y, 0.02), R.z)));
    // Below the horizon it mirrors the table and the ground.
    shine = mix(shine, air.ground.rgb * 0.35, smoothstep(0.05, -0.25, R.y));
    var color = shine * mirror;
    // The wall behind, seen from within: hollow, so its lights sit on the other side.
    let M = normalize(2.0 * facing * V - N);
    let half_through = sqrt(through);

    // Light that wanders in the glass itself.
    let around = sky_light(N) * 0.55 + sky_light(-N) * 0.45;
    var lit = around * 0.30;

    let L = air.moon.xyz;
    let H = normalize(L + V + vec3<f32>(0.0, 1e-5, 0.0));
    color += air.moon_color.rgb * (pow(max(dot(N, H), 0.0), 900.0) * 2.2 + pow(max(dot(N, H), 0.0), 60.0) * 0.04);
    color += air.moon_color.rgb * half_through * pow(max(dot(M, H), 0.0), 300.0) * 0.7;
    lit += air.moon_color.rgb * 0.05 * pow(max(dot(-V, L), 0.0), 3.0);

    for (var i = 0; i < 24; i++) {
        let tint = air.lamp_colors[i];
        if tint.w == 0.0 { continue; }
        let to = air.lamps[i].xyz - p;
        let d2 = max(dot(to, to), 0.02);
        if d2 > 220.0 { continue; }
        let l = to / sqrt(d2);
        let bright = tint.rgb * air.lamps[i].w * unsteady(i) / (d2 + 1.0);
        let h = normalize(l + V + vec3<f32>(0.0, 1e-5, 0.0));
        color += bright * (pow(max(dot(N, h), 0.0), 700.0) * 5.0 + pow(max(dot(N, h), 0.0), 40.0) * 0.05);
        color += bright * half_through * pow(max(dot(M, h), 0.0), 250.0) * 1.2;
        // Lit from behind, the whole wall glows.
        lit += bright * (0.05 + 0.35 * pow(max(dot(-V, l), 0.0), 4.0));
    }

    color += half_through * glass.tint.rgb * lit * 0.35;
    var solid = mirror;

    // Dust on the shoulders, and the bloom salt air leaves.
    let film = clamp(made.g * 0.22 * smoothstep(0.1, 0.9, in.world_normal.y + 0.35) + made.b * 0.16, 0.0, 0.5);
    color = mix(color, sky_light(N) * vec3<f32>(0.62, 0.60, 0.55), film);
    solid = mix(solid, 1.0, film);

    // Haze only on the light that is the bottle's own; what is behind has had its share.
    let hazed = max(through_air(color, p, eye) - through_air(vec3<f32>(0.0), p, eye) * (1.0 - solid), vec3<f32>(0.0));
    return vec4<f32>(hazed, clamp(solid, 0.0, 1.0));
}
