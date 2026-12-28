// The card in the lower left corner: a frame with a figure in it, a bar beside it that is there when it has
// something to say, and along the bar's foot how much breath is left. The shapes are in src/ui/desktop/chart.rs,
// in points from the lower left corner, up and right.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Card {
    size: vec4<f32>,   // how wide and high the room is; how many corners the frame has; 1 with the bar
    figure: vec4<f32>, // where it stands, how large; and how far out the rivets are of a round frame, or 0
    breath: vec4<f32>, // what is left of it, 0 for nothing to show
    bar: array<vec4<f32>, 4>,
    frame: array<vec4<f32>, 24>,
}

@group(1) @binding(0) var<uniform> card: Card;

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.479, 0.107);
const NIGHT: vec3<f32> = vec3<f32>(0.0035, 0.003, 0.004);
const INSIDE: vec3<f32> = vec3<f32>(0.0105, 0.0085, 0.0125);
const CLAY: vec3<f32> = vec3<f32>(0.117, 0.093, 0.076);
const WATER: vec3<f32> = vec3<f32>(0.156, 0.434, 0.516);

// To a line between two points.
fn to_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let way = b - a;
    return distance(p, a + way * clamp(dot(p - a, way) / max(dot(way, way), 0.0001), 0.0, 1.0));
}

// Whether going from a to b passes p on its right: an odd number of times, and p is inside.
fn crosses(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> bool {
    if (a.y > p.y) == (b.y > p.y) {
        return false;
    }
    return p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
}

// To the edge of the frame, below zero inside.
fn to_frame(p: vec2<f32>) -> f32 {
    let n = i32(card.size.z);
    var near = 10000.0;
    var inside = false;
    for (var i = 0; i < n; i++) {
        let a = card.frame[i].xy;
        let b = card.frame[(i + 1) % n].xy;
        near = min(near, to_line(p, a, b));
        if crosses(p, a, b) {
            inside = !inside;
        }
    }
    return select(near, -near, inside);
}

fn to_bar(p: vec2<f32>) -> f32 {
    var near = 10000.0;
    var inside = false;
    for (var i = 0; i < 4; i++) {
        let a = card.bar[i].xy;
        let b = card.bar[(i + 1) % 4].xy;
        near = min(near, to_line(p, a, b));
        if crosses(p, a, b) {
            inside = !inside;
        }
    }
    return select(near, -near, inside);
}

// One colour laid over what is there; w how solid.
fn over(under: vec4<f32>, color: vec3<f32>, much: f32) -> vec4<f32> {
    let m = clamp(much, 0.0, 1.0);
    let whole = m + under.w * (1.0 - m);
    return vec4<f32>((color * m + under.rgb * under.w * (1.0 - m)) / max(whole, 0.0001), whole);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = in.size.x / card.size.x; // dots of the screen to one of the page
    let p = vec2<f32>(in.uv.x, 1.0 - in.uv.y) * card.size.xy;
    let soft = 0.75 / point;
    var color = vec4<f32>(0.0);

    if card.size.w > 0.5 {
        let edge = to_bar(p);
        color = over(color, NIGHT, 0.80 * smoothstep(soft, -soft, edge));
        color = over(color, GOLD, 0.85 * smoothstep(soft, -soft, abs(edge) - 0.6));
        if card.breath.x > 0.0 {
            let a = card.bar[0].xy + vec2<f32>(4.0, 0.0);
            let b = card.bar[3].xy - vec2<f32>(4.0, 0.0);
            color = over(color, WATER, smoothstep(soft, -soft, to_line(p, a, mix(a, b, card.breath.x)) - 1.4));
        }
    }

    let edge = to_frame(p);
    let within = smoothstep(soft, -soft, edge);
    color = over(color, mix(INSIDE, INSIDE * 2.6, clamp(p.y / card.size.y, 0.0, 1.0)), 0.96 * within);
    // A plain figure, until the owner says whose face it is.
    let q = (p - card.figure.xy) / card.figure.z;
    let head = (length((q - vec2<f32>(0.0, 0.24)) * vec2<f32>(1.17, 1.0)) - 0.315) * card.figure.z;
    let body = (length((q - vec2<f32>(0.0, -1.0)) * vec2<f32>(1.21, 1.0)) - 0.80) * card.figure.z;
    color = over(color, CLAY * (0.72 + 0.4 * clamp(q.y + 0.6 - q.x * 0.5, 0.0, 1.0)), within * smoothstep(soft, -soft, min(head, body)));
    let far = card.figure.w;
    if far > 0.0 {
        for (var i = 0; i < 3; i++) {
            let way = radians(15.0 + 30.0 * f32(i));
            let rivet = distance(p, vec2<f32>(1.0) + vec2<f32>(cos(way), sin(way)) * (far - 5.5)) - 1.6;
            color = over(color, GOLD, 0.9 * smoothstep(soft, -soft, rivet));
        }
    }
    color = over(color, GOLD, 0.95 * smoothstep(soft, -soft, abs(edge) - 0.75));
    return color;
}
