// The metal of what lies over the world: brushed, a little cloudy, rubbed bright along its edges, with a scratch
// here and there, and the ship's rivets. All in points of the page.

fn dice(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + 0.137);
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn soft_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(dice(cell), dice(cell + vec2<f32>(1.0, 0.0)), s.x), mix(dice(cell + vec2<f32>(0.0, 1.0)), dice(cell + vec2<f32>(1.0, 1.0)), s.x), s.y);
}

// `along` 0 to 1 from its lower to its upper edge, `deep` how far inside the edge.
fn metal(p: vec2<f32>, along: f32, deep: f32) -> vec3<f32> {
    let brushed = soft_noise(p * vec2<f32>(0.11, 2.6)) - 0.5;
    let cloud = soft_noise(p * 0.075 + 7.0) - 0.5;
    let light = mix(0.75, 1.45, along) * (1.0 + 0.55 * brushed + 0.8 * cloud);
    let steel = vec3<f32>(0.027, 0.029, 0.036) * light;
    let worn = smoothstep(0.50, 0.78, soft_noise(p * vec2<f32>(0.21, 0.27) + 3.0) * 0.6 + soft_noise(p * vec2<f32>(1.1, 3.1)) * 0.45) * smoothstep(2.6, 0.6, deep);
    // Long thin scratches, a few.
    let q = vec2<f32>(p.x * 0.96 + p.y * 0.28, p.y * 0.96 - p.x * 0.28);
    let scratch = smoothstep(0.93, 0.985, soft_noise(q * vec2<f32>(0.055, 1.9) + 21.0)) * 0.5;
    return steel + vec3<f32>(0.17, 0.14, 0.10) * worn + vec3<f32>(0.035, 0.034, 0.033) * scratch;
}

// A rivet at `at`, lit from the upper left; y goes up. Its shade, its body, its light: w how solid.
fn rivet(p: vec2<f32>, at: vec2<f32>, r: f32, soft: f32) -> vec4<f32> {
    let far = distance(p, at);
    let shade = 0.6 * smoothstep(r * 1.7, r * 0.7, distance(p, at + vec2<f32>(0.25, -0.45) * r));
    let body = smoothstep(soft, -soft, far - r);
    let shine = smoothstep(r * 0.75, 0.0, distance(p, at + vec2<f32>(-0.3, 0.33) * r));
    let brass = mix(vec3<f32>(0.20, 0.10, 0.035), vec3<f32>(0.85, 0.52, 0.20), shine);
    return vec4<f32>(brass * body, max(body, shade));
}
