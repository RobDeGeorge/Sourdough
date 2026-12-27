// Fresh water: a stream, its falls and the pool under them. Used by
// src/world/brook.rs, whose mesh knows how deep the water is, where it is torn
// white, and how many seconds it has been on its way.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::{air, noise2, sky_at, through_air};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);
    let depth = in.color.r * 2.0;
    let torn = in.color.g;
    let still = in.color.b; // 1 in the pool, 0 where it runs

    // Across the stream, and along it in seconds: so a pattern moves as fast as
    // the water, and is drawn out where that falls. In the pool, metres.
    let q = in.uv;
    let e = 0.05 + dist * 0.004;
    var lean = vec2<f32>(0.0);
    let here = ripples(q, t, still);
    lean = vec2<f32>(ripples(q + vec2<f32>(e, 0.0), t, still) - here, ripples(q + vec2<f32>(0.0, e), t, still) - here) / e;
    lean *= mix(0.16, 0.10, still) / (1.0 + dist * 0.03);
    let flow = in.uv_b;
    let across = vec2<f32>(-flow.y, flow.x);
    let tilt = across * lean.x + flow * lean.y;
    let up = normalize(in.world_normal + vec3<f32>(0.0, 0.0001, 0.0));
    let N = normalize(up - vec3<f32>(tilt.x, 0.0, tilt.y));

    let fresnel = 0.03 + 0.97 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 5.0);
    let R = reflect(-V, N);
    let mirror = sky_at(normalize(vec3<f32>(R.x, abs(R.y) + 0.02, R.z)));
    // Brown-green over stones, darker where it is deep.
    let body = mix(vec3<f32>(0.115, 0.135, 0.095), vec3<f32>(0.018, 0.050, 0.046), smoothstep(0.05, 0.9, depth)) * air.hour.y;
    var color = mix(body, mirror, fresnel);
    let glint = pow(max(dot(N, normalize(air.moon.xyz + V)), 0.0), 380.0);
    color += air.moon_color.rgb * smoothstep(0.15, 0.6, glint) * 0.7;

    // White water: threads that hang together at the lip and come apart below;
    // round the foot of a fall, clumps that wander off and go out.
    let way = q.y - t;
    let fine = 1.0 / (1.0 + dist * 0.02);
    let threads = noise2(vec2<f32>(q.x * 4.5, way * 1.6)) * 0.45 + noise2(vec2<f32>(q.x * 11.0 + 3.0, way * 3.1)) * 0.35
        + noise2(vec2<f32>(q.x * 27.0, way * 6.0 + 9.0)) * 0.30 * fine;
    let boil = noise2(q * 1.7 + vec2<f32>(t * 0.35, -t * 0.28)) * 0.5 + noise2(q * 4.6 + vec2<f32>(-t * 0.8, t * 0.9)) * 0.35
        + noise2(q * 12.0 + vec2<f32>(t * 1.4, t * 1.1)) * 0.25 * fine;
    let grain = mix(threads, boil, still);
    let foam = smoothstep(0.42, 0.95, torn * 1.05 + grain * 0.55 * smoothstep(0.0, 0.15, torn));
    let sky = air.sky[0].rgb * 0.62 + air.sky[1].rgb * 0.5 + 0.04;
    let white = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.33))) * vec3<f32>(1.0, 1.0, 1.03), 0.6) * (0.86 + 0.35 * grain);
    color = mix(color, white, foam * 0.9);
    color = through_air(color, p, eye);

    // Gone before the sea begins, whatever the tide.
    let above = smoothstep(-0.03, 0.10, p.y - air.sky[0].w);
    let edge = smoothstep(0.0, 0.045, depth);
    // Falling water is thin at its sides and has holes.
    let sheet = clamp(1.0 - exp(-depth * 1.7) + 0.05 + fresnel * 0.9 + foam, 0.0, 1.0);
    return vec4<f32>(color, sheet * edge * above);
}

fn ripples(q: vec2<f32>, t: f32, still: f32) -> f32 {
    if still > 0.5 {
        return noise2(q * 1.3 + vec2<f32>(t * 0.25, t * 0.2)) * 0.5 + noise2(q * 3.4 + vec2<f32>(-t * 0.5, t * 0.45)) * 0.25;
    }
    // Some run with the water; some stand behind the stones that make them.
    return noise2(vec2<f32>(q.x * 2.2, (q.y - t) * 1.3)) * 0.45 + noise2(vec2<f32>(q.x * 5.0, (q.y - t) * 3.0)) * 0.2
        + noise2(vec2<f32>(q.x * 2.6 + 5.0, q.y * 2.4)) * 0.5;
}
