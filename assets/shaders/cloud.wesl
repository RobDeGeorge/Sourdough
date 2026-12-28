// Where the clouds are. The sky draws them (sky.wesl) and the stars hide
// behind them (star.wesl). `how`: x how much cloud, y how fast it drifts.
//
// Nothing here slides past in one piece. Every size of cloud goes its own way
// at its own pace, so masses pull apart, tufts form at one edge and melt at the
// other, and no shape comes back within the hour. A layer that moves is as cheap as one that stands still.
import bevy_pbr::render::mesh_view_bindings::globals;
import super::air::noise2;

// The clock starts again every hour. A straight drift would jump there; a wide
// circle, gone round a whole number of times, does not. `speed` is in sheets a
// second. At the start it is nothing, so pictures taken then stay the same.
fn way(speed: f32, rounds: f32, first: f32) -> vec2<f32> {
    let turn = 6.2831853 * rounds / 3600.0;
    let a = globals.time * turn;
    return (vec2<f32>(sin(a + first), -cos(a + first)) - vec2<f32>(sin(first), -cos(first))) * speed / turn;
}

// A direction, to a place on the sheet of cloud. The sheet curves down with
// the world, so it never quite runs to a line.
fn on_the_sheet(dir: vec3<f32>, how: vec4<f32>) -> vec2<f32> {
    return dir.xz * (1.15 / (dir.y + 0.10)) + way(how.y, 1.0, 0.0);
}

// Small tufts far off would only shimmer.
fn sharp_at(dir: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(3.0, 7.5, 1.0 / (dir.y + 0.10));
}

// How thick the cloud is over a place on the sheet. Torn: big soft masses,
// pulled about, with their edges eaten into small tufts.
fn thickness(p: vec2<f32>, fine: f32) -> f32 {
    // What pulls them about crosses the wind, so they are never pulled the same way for long.
    let across = way(0.0030, 2.0, 2.1);
    let pull = vec2<f32>(noise2((p + across) * 0.55 + 3.7), noise2((p - across) * 0.55 + 41.3));
    let q = p + pull * 0.75;
    let slow = way(0.0020, 1.0, 3.4);
    let quick = way(0.0027, 3.0, 5.0);
    var sum = noise2(q * vec2<f32>(0.55, 0.8)) * 0.60 + noise2((q + slow) * vec2<f32>(1.3, 1.7) + 11.0) * 0.34 + noise2((q + quick) * 3.3 + pull * 1.5 + 23.0) * 0.27;
    if fine > 0.0 {
        sum += (noise2((q - slow) * 7.1 + pull * 2.0 + 5.0) * 0.19 + noise2((q - quick * 0.7) * 15.7 + 9.0) * 0.12) * fine;
    }
    return sum;
}

// Thicker than this there is cloud, thinner there is a gap.
fn gaps(how: vec4<f32>) -> f32 {
    return mix(0.55, -0.25, how.x);
}

// Under a rain sky the thin places are filled: grey, thicker here and there, but no holes.
fn filled(thick: f32, how: vec4<f32>) -> f32 {
    let full = smoothstep(1.2, 1.6, how.x);
    let least = gaps(how) + 0.42;
    return mix(thick, least + max(thick - least, (thick - least) * 0.12), full);
}

// How much sky the cloud hides, 0 to 1. Far off it melts into the haze.
fn hides(thick: f32, dir: vec3<f32>, how: vec4<f32>) -> f32 {
    return smoothstep(gaps(how), gaps(how) + 0.32, thick) * mix(0.25, 0.88, smoothstep(0.0, 0.10, dir.y));
}
