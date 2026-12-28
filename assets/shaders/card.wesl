// The card in the lower left corner: a shield of worn metal with a figure in it, and beside it, out of one piece
// with it, a bar that is there when it has something to say. Along the bar's foot how much breath is left.
// In points from the lower left corner, up and right.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import super::metal::{metal, rivet};

struct Card {
    size: vec4<f32>,   // how wide and high the room is; 1 with the bar; what is left of the breath, 0 for nothing to show
}

@group(1) @binding(0) var<uniform> card: Card;

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.479, 0.107);
const INSIDE: vec3<f32> = vec3<f32>(0.0085, 0.0068, 0.0105);
const CLAY: vec3<f32> = vec3<f32>(0.074, 0.056, 0.047);
const WATER: vec3<f32> = vec3<f32>(0.156, 0.434, 0.516);

// The shield, round the clock from its lower left corner; then how thick the gold is from each corner to the next.
const N: i32 = 5;
const SHIELD: array<vec2<f32>, 5> = array<vec2<f32>, 5>(vec2<f32>(2.0, 2.0), vec2<f32>(2.0, 78.0), vec2<f32>(57.0, 78.0), vec2<f32>(78.0, 44.0), vec2<f32>(52.0, 2.0));
const THICK: array<f32, 5> = array<f32, 5>(1.6, 2.6, 2.0, 1.6, 1.6);
// The bar, from the shield's foot: its end runs as the shield's lower edge does.
const BAR: array<vec2<f32>, 4> = array<vec2<f32>, 4>(vec2<f32>(52.0, 2.0), vec2<f32>(68.1, 28.0), vec2<f32>(236.0, 28.0), vec2<f32>(219.9, 2.0));
const BAR_THICK: array<f32, 4> = array<f32, 4>(0.0, 1.1, 0.9, 1.2);

fn to_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let way = b - a;
    return distance(p, a + way * clamp(dot(p - a, way) / max(dot(way, way), 0.0001), 0.0, 1.0));
}

// How far inside a side, going round the clock.
fn inside_of(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let way = normalize(b - a);
    return (p.x - a.x) * way.y - (p.y - a.y) * way.x;
}

fn in_shield(p: vec2<f32>) -> f32 {
    var deep = 1000.0;
    for (var i = 0; i < N; i++) {
        deep = min(deep, inside_of(p, SHIELD[i], SHIELD[(i + 1) % N]));
    }
    return deep;
}

fn in_bar(p: vec2<f32>) -> f32 {
    var deep = 1000.0;
    for (var i = 0; i < 4; i++) {
        deep = min(deep, inside_of(p, BAR[i], BAR[(i + 1) % 4]));
    }
    return deep;
}

// One colour laid over what is there; w how solid.
fn over(under: vec4<f32>, color: vec3<f32>, much: f32) -> vec4<f32> {
    let m = clamp(much, 0.0, 1.0);
    let whole = m + under.w * (1.0 - m);
    return vec4<f32>((color * m + under.rgb * under.w * (1.0 - m)) / max(whole, 0.0001), whole);
}

fn oval(q: vec2<f32>, at: vec2<f32>, r: vec2<f32>) -> f32 {
    let d = (q - at) / r;
    return (length(d) - 1.0) * min(r.x, r.y);
}

// Nobody in particular, until there is a person to stand here: head, hair, neck, a coat with its collar up.
fn figure(q: vec2<f32>) -> f32 {
    // A jaw, a cheek and hair that sits close; the neck widens into the shoulders.
    let jaw = oval(q, vec2<f32>(0.0, 0.27), vec2<f32>(0.185, 0.24));
    let skull = oval(q, vec2<f32>(0.0, 0.43), vec2<f32>(0.232, 0.255));
    let head = min(jaw, min(skull, oval(q, vec2<f32>(0.025, 0.50), vec2<f32>(0.245, 0.215))));
    let neck = max(abs(q.x) - 0.135 - 0.30 * max(0.0, -0.02 - q.y), abs(q.y) - 0.30);
    let coat = min(oval(q, vec2<f32>(0.0, -0.98), vec2<f32>(0.80, 0.80)), max(oval(q, vec2<f32>(0.0, -0.86), vec2<f32>(0.70, 0.60)), -q.y - 2.0));
    let collar = max(abs(abs(q.x) - 0.215 - 0.30 * (q.y + 0.16)) - 0.085, abs(q.y + 0.17) - 0.155 - 0.35 * (abs(q.x) - 0.2)) * 0.9;
    return min(min(head, neck), min(coat, collar));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = in.size.x / card.size.x; // dots of the screen to one of the page
    let p = vec2<f32>(in.uv.x, 1.0 - in.uv.y) * card.size.xy;
    let soft = 0.6 / point;
    let bar = card.size.z > 0.5;
    var color = vec4<f32>(0.0);

    let shield = in_shield(p);
    if bar {
        let deep = in_bar(p);
        // Its left end is the shield's edge, where nothing is worn.
        let open = min(min(inside_of(p, BAR[1], BAR[2]), inside_of(p, BAR[2], BAR[3])), inside_of(p, BAR[3], BAR[0]));
        color = over(color, metal(p, p.y / 30.0, open), 0.95 * smoothstep(-soft, soft, deep));
        for (var i = 1; i < 4; i++) {
            color = over(color, GOLD, 0.92 * smoothstep(soft, -soft, to_line(p, BAR[i], BAR[(i + 1) % 4]) - BAR_THICK[i] * 0.5));
        }
        for (var i = 0; i < 2; i++) {
            let r = rivet(p, select(vec2<f32>(224.5, 22.5), vec2<f32>(213.5, 7.2), i == 1), 1.3, soft);
            color = over(color, r.rgb / max(r.w, 0.001), r.w);
        }
    }

    color = over(color, metal(p, p.y / 80.0, shield), smoothstep(-soft, soft, shield));
    let within = smoothstep(-soft, soft, shield - 4.6);
    let up = clamp(p.y / 80.0, 0.0, 1.0);
    color = over(color, INSIDE * (0.8 + 1.1 * up), within);
    let q = (p - vec2<f32>(32.0, 40.0)) / 40.0;
    let body = figure(q);
    // Light from the upper left lies along its edge.
    let lit = smoothstep(-0.03, 0.035, figure(q + vec2<f32>(-0.034, 0.030)));
    let shade = 0.80 + 0.45 * clamp(q.y * 0.5 + 0.5 - q.x * 0.35, 0.0, 1.0);
    color = over(color, CLAY * shade + vec3<f32>(0.42, 0.20, 0.075) * lit, within * smoothstep(0.012, -0.012, body));
    // The opening of the coat between the collar's wings.
    color = over(color, CLAY * 0.45, 0.8 * within * smoothstep(0.02, -0.02, abs(q.x) * 1.5 + abs(q.y + 0.27) - 0.10));
    color = over(color, vec3<f32>(0.30, 0.15, 0.045), 0.85 * smoothstep(soft, -soft, abs(shield - 4.6) - 0.3));
    for (var i = 0; i < N; i++) {
        // With the bar beside it the shield's foot is only a seam.
        let seam = bar && i == 3 && p.y < 28.0;
        let thick = select(THICK[i], 0.7, seam);
        color = over(color, GOLD, select(0.95, 0.45, seam) * smoothstep(soft, -soft, to_line(p, SHIELD[i], SHIELD[(i + 1) % N]) - thick * 0.5));
    }
    for (var i = 0; i < 4; i++) {
        var at = vec2<f32>(7.2, 72.8);
        if i == 1 { at = vec2<f32>(7.2, 7.2); }
        if i == 2 { at = vec2<f32>(53.4, 72.8); }
        if i == 3 { at = vec2<f32>(71.4, 44.0); }
        let r = rivet(p, at, 1.6, soft);
        color = over(color, r.rgb / max(r.w, 0.001), r.w);
    }
    if bar && card.size.w > 0.0 {
        let a = vec2<f32>(58.0, 4.2);
        let b = vec2<f32>(214.0, 4.2);
        color = over(color, WATER, smoothstep(soft, -soft, to_line(p, a, mix(a, b, card.size.w)) - 1.3));
    }
    return color;
}
