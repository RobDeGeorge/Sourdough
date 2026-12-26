// The blue fire behind an engine. Used by src/world/ship_lights.rs: the mesh is
// only the room it may fill, and the look goes through that in small steps.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::noise2;

struct Blast {
    mouth: vec4<f32>,  // the middle of the nozzle, w how hard it blows
    along: vec4<f32>, // which way, w how far
    size: vec4<f32>,  // how wide it leaves, how high the floor under it is, room to the side
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> blast: Blast;

const STEPS: i32 = 14;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let near = distance(in.world_position.xyz, eye);
    let dir = (in.world_position.xyz - eye) / max(near, 0.001);
    let aim = blast.along.xyz;
    let long = blast.along.w;
    let power = blast.mouth.w;
    // Where the look leaves the room again: through its side, its end, or the floor.
    let start = in.world_position.xyz - blast.mouth.xyz;
    let z0 = dot(start, aim);
    let dz = dot(dir, aim);
    let side = start - aim * z0;
    let dside = dir - aim * dz;
    let a = max(dot(dside, dside), 0.00001);
    let b = dot(side, dside);
    let c = dot(side, side) - blast.size.z * blast.size.z;
    var far = (-b + sqrt(max(b * b - a * c, 0.0))) / a;
    if dz > 0.0001 { far = min(far, (long - z0) / dz); }
    if dz < -0.0001 { far = min(far, -z0 / dz); }
    if dir.y < -0.0001 { far = min(far, (blast.size.y - in.world_position.y) / dir.y); }
    if far <= 0.0 || in.world_position.y < blast.size.y { discard; }

    // Any two directions across it, for the streaks.
    let u = normalize(cross(aim, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(aim.y) > 0.7)));
    let v = cross(aim, u);
    let t = globals.time;
    let step = far / f32(STEPS);
    let shift = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
    var body = 0.0;
    var core = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let on = (f32(i) + shift) * step;
        let z = z0 + dz * on;
        let across = side + dside * on;
        let s = clamp(z / long, 0.0, 1.0);
        let up = in.world_position.y + dir.y * on - blast.size.y;
        // Near the floor it has to go somewhere: outwards.
        let wide = blast.size.x * (0.95 + 0.45 * s) * (1.0 + 1.4 * exp(-up * 3.5));
        let r = length(across) / wide;
        let flow = vec2<f32>(z * 2.6 - t * 17.0, dot(across, u) * 9.0 + dot(across, v) * 6.0);
        let torn = 0.5 + 0.5 * (noise2(flow) * 0.7 + noise2(flow * 2.3 + 7.0) * 0.3);
        let left = 1.0 - s;
        body += exp(-2.4 * r * r) * left * sqrt(left) * mix(1.0, torn * 1.9, 0.25 + 0.65 * s);
        // Bright knots, one behind the other, when it blows hard.
        let knots = 0.5 + 0.5 * cos(z / (blast.size.x * 2.5) * 6.2832);
        core += exp(-11.0 * r * r) * exp(-3.6 * s) * mix(1.0, 0.35 + 1.5 * knots * knots, smoothstep(0.35, 0.8, power));
    }
    body *= step / blast.size.x;
    core *= step / blast.size.x;
    let breath = (0.94 + 0.06 * sin(t * 41.0 + blast.mouth.x)) * (0.25 + 0.75 * power);
    let light = (vec3<f32>(0.05, 0.24, 1.10) * body * 1.5 + vec3<f32>(0.55, 0.85, 1.25) * core * 2.6) * breath;
    // A little of what is behind goes, or by day it would only turn pale sand paler.
    return vec4<f32>(light, 0.55 * (1.0 - exp(-body * 0.8 * breath)));
}
