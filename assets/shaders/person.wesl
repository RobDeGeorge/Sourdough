// The character page: a tall shield of worn metal with somebody in it, and at its foot, out of one piece with it,
// a slanting plate for what can be chosen. The card's shape, made large. In points from the lower left corner.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import super::metal::{metal, rivet};

@group(1) @binding(0) var<uniform> room: vec4<f32>; // how wide and high
@group(1) @binding(1) var someone: texture_2d<f32>;
@group(1) @binding(2) var someone_sampler: sampler;

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.479, 0.107);
const INSIDE: vec3<f32> = vec3<f32>(0.0085, 0.0068, 0.0105);

const SHIELD: array<vec2<f32>, 5> = array<vec2<f32>, 5>(vec2<f32>(4.0, 4.0), vec2<f32>(4.0, 972.0), vec2<f32>(600.0, 972.0), vec2<f32>(836.0, 506.0), vec2<f32>(520.0, 4.0));
const PLATE: array<vec2<f32>, 4> = array<vec2<f32>, 4>(vec2<f32>(520.0, 4.0), vec2<f32>(750.4, 370.0), vec2<f32>(1780.0, 370.0), vec2<f32>(1548.0, 4.0));
const RIVETS: array<vec2<f32>, 7> = array<vec2<f32>, 7>(vec2<f32>(19.0, 957.0), vec2<f32>(19.0, 19.0), vec2<f32>(590.0, 956.0), vec2<f32>(816.0, 506.0), vec2<f32>(511.0, 20.0), vec2<f32>(1745.0, 354.0), vec2<f32>(1540.0, 20.0));
// How far in the dark begins, and where the picture lies: left, foot, width, height.
const RIM: f32 = 28.0;
const PICTURE: vec4<f32> = vec4<f32>(-31.0, 34.0, 783.0, 908.0);

fn to_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let way = b - a;
    return distance(p, a + way * clamp(dot(p - a, way) / max(dot(way, way), 0.0001), 0.0, 1.0));
}

// How far inside a side, going round the clock.
fn inside_of(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let way = normalize(b - a);
    return (p.x - a.x) * way.y - (p.y - a.y) * way.x;
}

// One colour laid over what is there; w how solid.
fn over(under: vec4<f32>, color: vec3<f32>, much: f32) -> vec4<f32> {
    let m = clamp(much, 0.0, 1.0);
    let whole = m + under.w * (1.0 - m);
    return vec4<f32>((color * m + under.rgb * under.w * (1.0 - m)) / max(whole, 0.0001), whole);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = in.size.x / room.x; // dots of the screen to one of the page
    let p = vec2<f32>(in.uv.x, 1.0 - in.uv.y) * room.xy;
    let soft = 0.6 / point;
    var shield = 10000.0;
    var edge = 10000.0;
    for (var i = 0; i < 5; i++) {
        shield = min(shield, inside_of(p, SHIELD[i], SHIELD[(i + 1) % 5]));
        edge = min(edge, to_line(p, SHIELD[i], SHIELD[(i + 1) % 5]));
    }
    var plate = 10000.0;
    var rim = 10000.0;
    for (var i = 0; i < 4; i++) {
        plate = min(plate, inside_of(p, PLATE[i], PLATE[(i + 1) % 4]));
        if i > 0 {
            rim = min(rim, to_line(p, PLATE[i], PLATE[(i + 1) % 4]));
        }
    }
    var color = vec4<f32>(0.0);
    color = over(color, metal(p, p.y / 370.0, rim), 0.97 * smoothstep(-soft, soft, plate));
    color = over(color, GOLD, 0.92 * smoothstep(soft, -soft, rim - 1.4));
    color = over(color, metal(p, p.y / 976.0, shield), smoothstep(-soft, soft, shield));

    let within = smoothstep(-soft, soft, shield - RIM);
    color = over(color, INSIDE * (0.7 + 1.2 * clamp(p.y / 976.0, 0.0, 1.0)), within);
    let q = (p - PICTURE.xy) / PICTURE.zw;
    let there = f32(all(q > vec2<f32>(0.0)) && all(q < vec2<f32>(1.0)));
    let body = textureSampleLevel(someone, someone_sampler, vec2<f32>(q.x, 1.0 - q.y), 0.0);
    color = over(color, body.rgb, within * body.a * there);
    // Into the dark at the foot, where they are not modelled any further.
    color = over(color, INSIDE, within * smoothstep(190.0, 60.0, p.y));
    color = over(color, vec3<f32>(0.30, 0.15, 0.045), 0.85 * smoothstep(soft, -soft, abs(shield - RIM) - 1.0));
    color = over(color, GOLD, 0.95 * smoothstep(soft, -soft, edge - 2.2));
    for (var i = 0; i < 7; i++) {
        let r = rivet(p, RIVETS[i], 6.5, soft);
        color = over(color, r.rgb / max(r.w, 0.001), r.w);
    }
    return color;
}
