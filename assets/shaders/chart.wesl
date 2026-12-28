// The map in the corner of the screen: the island painted from above (scripts/look/minimap.py), turned so that what
// one looks at is up, with a mark for each place, for the ship and in the middle for whoever plays.
// Used by src/ui/desktop/chart.rs.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Chart {
    here: vec4<f32>, // where one is, x and z; which way one looks, from north to east; how far it is to the edge, in metres
    ship: vec4<f32>, // where she is, x and z; which way she points; 1 if there is one
    size: vec4<f32>, // half the picture, in metres; how wide this is on the page and half the map in it, both in points; how many marks
    marks: array<vec4<f32>, 40>, // x, z, and what it is: 0 a place, 1 a note
}

@group(1) @binding(0) var<uniform> chart: Chart;
@group(1) @binding(1) var island: texture_2d<f32>;
@group(1) @binding(2) var island_sampler: sampler;

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.479, 0.107);
const PEARL: vec3<f32> = vec3<f32>(0.871, 0.791, 0.672);
const RED: vec3<f32> = vec3<f32>(0.68, 0.085, 0.045);

// From the world to points on the page, y down.
fn on_page(world: vec2<f32>, scale: f32) -> vec2<f32> {
    let off = world - chart.here.xy;
    let c = cos(chart.here.z);
    let s = sin(chart.here.z);
    return vec2<f32>(off.y * c - off.x * s, -(off.x * c + off.y * s)) * scale;
}

fn painted(at: vec2<f32>) -> vec3<f32> {
    let half = chart.size.x;
    let uv = vec2<f32>(at.y + half, half - at.x) / (2.0 * half);
    return textureSampleLevel(island, island_sampler, uv, 0.0).rgb;
}

// How far from the middle, as a square has it.
fn out(p: vec2<f32>) -> f32 {
    return max(abs(p.x), abs(p.y));
}

fn over(under: vec3<f32>, color: vec3<f32>, much: f32) -> vec3<f32> {
    return mix(under, color, clamp(much, 0.0, 1.0));
}

// Below zero inside. An arrowhead that points up, notched behind.
fn arrow(p: vec2<f32>, big: f32) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y) / big;
    let side = dot(q - vec2<f32>(0.0, -1.0), normalize(vec2<f32>(1.75, -0.72)));
    let tail = dot(q - vec2<f32>(0.0, 0.38), normalize(vec2<f32>(-0.37, 0.72)));
    return max(side, tail) * big;
}

// Her hull, her wings and her tail, from above, nose up.
fn craft(p: vec2<f32>, big: f32) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y) / big;
    let hull = length(q * vec2<f32>(3.4, 1.0)) - 1.0;
    let wing = max(q.x - 0.95, abs(q.y - 0.12 - q.x * 0.22) - 0.20);
    let tail = max(q.x - 0.45, abs(q.y - 0.82) - 0.12);
    return min(min(hull * 0.4, wing), tail) * big;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = in.size.x / chart.size.y; // dots of the screen to one of the page
    let p = (in.uv - 0.5) * chart.size.y;
    let radius = chart.size.z;
    let r = out(p);
    let soft = 0.75 / point;
    let scale = radius / chart.here.w;

    let c = cos(chart.here.z);
    let s = sin(chart.here.z);
    let m = p / scale;
    let at = chart.here.xy + vec2<f32>(-m.y * c - m.x * s, -m.y * s + m.x * c);
    // Several looks to one dot, for the picture is finer than the map, and would sparkle in turning.
    let d = 0.28 / (scale * point);
    var color = (painted(at + vec2<f32>(d, d * 0.5)) + painted(at + vec2<f32>(-d * 0.5, d)) + painted(at - vec2<f32>(d, d * 0.5)) + painted(at - vec2<f32>(-d * 0.5, d))) * 0.25;
    // A little darker to the edge, where the letters are.
    color *= 1.0 - 0.34 * smoothstep(0.70, 1.0, r / radius);

    for (var i = 0; i < i32(chart.size.w); i++) {
        let mark = chart.marks[i];
        let to = on_page(mark.xy, scale);
        let there = smoothstep(radius - 3.0, radius - 8.0, out(to));
        let q = p - to;
        // A small diamond for a place, a dot for a note.
        let edge = select(abs(q.x) + abs(q.y) - 3.0, length(q) - 1.9, mark.z > 0.5);
        color = over(color, vec3<f32>(0.01), 0.7 * there * smoothstep(1.4 + soft, 1.4 - soft, edge));
        color = over(color, select(PEARL, RED, mark.z > 0.5), there * smoothstep(soft, -soft, edge));
    }

    if chart.ship.w > 0.5 {
        // Too far off for the map, she stays at its edge, on the side where she is.
        var to = on_page(chart.ship.xy, scale);
        let far = out(to);
        let rim = radius - 10.0;
        to *= min(1.0, rim / max(far, 0.001));
        let turn = chart.ship.z - chart.here.z;
        let q = p - to;
        let own = vec2<f32>(q.x * cos(turn) + q.y * sin(turn), -q.x * sin(turn) + q.y * cos(turn));
        let edge = craft(own, 6.5);
        color = over(color, vec3<f32>(0.01), 0.75 * smoothstep(1.3 + soft, 1.3 - soft, edge));
        color = over(color, PEARL, smoothstep(soft, -soft, edge));
    }

    let me = arrow(p, 7.5);
    color = over(color, vec3<f32>(0.01), 0.8 * smoothstep(1.3 + soft, 1.3 - soft, me));
    color = over(color, GOLD, smoothstep(soft, -soft, me));

    // The ring, and a dark line on either side of it.
    let ring = abs(r - radius) - 0.7;
    let case_ = abs(r - radius) - 2.4;
    color = over(color, vec3<f32>(0.004), 0.75 * smoothstep(soft, -soft, case_));
    color = over(color, GOLD, 0.85 * smoothstep(soft, -soft, ring));
    let whole = mix(0.94, 0.75, smoothstep(radius, radius + 1.0, r));
    return vec4<f32>(color, whole * smoothstep(radius + 2.4 + soft, radius + 2.4 - soft, r));
}
