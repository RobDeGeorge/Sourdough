// Where the clouds are. The sky draws them (sky.wesl) and the stars hide
// behind them (star.wesl). `how`: x how much cloud, y how fast it drifts.
import bevy_pbr::render::mesh_view_bindings::globals;
import super::air::noise2;

// A direction, to a place on the sheet of cloud. The sheet curves down with
// the world, so it never quite runs to a line.
fn on_the_sheet(dir: vec3<f32>, how: vec4<f32>) -> vec2<f32> {
    return dir.xz * (1.15 / (dir.y + 0.10)) + vec2<f32>(globals.time * how.y, 0.0);
}

// Small tufts far off would only shimmer.
fn sharp_at(dir: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(3.0, 7.5, 1.0 / (dir.y + 0.10));
}

// How thick the cloud is over a place on the sheet. Torn: big soft masses,
// pulled about, with their edges eaten into small tufts.
fn thickness(p: vec2<f32>, fine: f32) -> f32 {
    let pull = vec2<f32>(noise2(p * 0.55 + 3.7), noise2(p * 0.55 + 41.3));
    let q = p + pull * 0.75;
    var sum = noise2(q * vec2<f32>(0.55, 0.8)) * 0.60 + noise2(q * vec2<f32>(1.3, 1.7) + 11.0) * 0.34 + noise2(q * 3.3 + pull * 1.5 + 23.0) * 0.27;
    if fine > 0.0 {
        sum += (noise2(q * 7.1 + pull * 2.0 + 5.0) * 0.19 + noise2(q * 15.7 + 9.0) * 0.12) * fine;
    }
    return sum;
}

// Thicker than this there is cloud, thinner there is a gap.
fn gaps(how: vec4<f32>) -> f32 {
    return mix(0.55, -0.25, how.x);
}

// How much sky the cloud hides, 0 to 1. Far off it melts into the haze.
fn hides(thick: f32, dir: vec3<f32>, how: vec4<f32>) -> f32 {
    return smoothstep(gaps(how), gaps(how) + 0.32, thick) * mix(0.25, 0.88, smoothstep(0.0, 0.10, dir.y));
}
