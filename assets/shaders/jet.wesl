// The blue fire behind an engine. Used by src/world/ship_lights.rs: the mesh is
// only the room it may fill, and the look goes through that in small steps.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::noise2;

struct Blast {
    mouth: vec4<f32>,  // the middle of the nozzle, w how hard it blows
    along: vec4<f32>, // which way, w how far
    size: vec4<f32>,  // how wide it leaves, how high the floor under it is, room to the side,
                      // w 0 a glow in the nozzle, 1 the long flame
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
    // From outside it begins at the near face; from within at the eye, or the jet
    // would vanish as one walks into it. The normal says which face this is.
    let e = eye - blast.mouth.xyz;
    let ez = dot(e, aim);
    let within = ez > 0.0 && ez < long && length(e - aim * ez) < blast.size.z;
    if within == (dot(in.world_normal, dir) < 0.0) { discard; }
    let first = select(in.world_position.xyz, eye, within);
    // Where the look leaves the room again: through its side, its end, or the floor.
    let start = first - blast.mouth.xyz;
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
    if dir.y < -0.0001 { far = min(far, (blast.size.y - first.y) / dir.y); }
    if far <= 0.0 || first.y < blast.size.y { discard; }

    // Any two directions across it, for the streaks.
    let u = normalize(cross(aim, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(aim.y) > 0.7)));
    let v = cross(aim, u);
    let t = globals.time;
    let step = far / f32(STEPS);
    let shift = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
    // Over 1 is the push at full speed: whiter.
    let burn = min(blast.size.w, 1.0);
    let white = clamp(blast.size.w - 1.0, 0.0, 1.0);
    let hard = smoothstep(0.35, 0.8, power) * burn;
    var body = 0.0;
    var core = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let on = (f32(i) + shift) * step;
        let z = z0 + dz * on;
        let across = side + dside * on;
        let s = clamp(z / long, 0.0, 1.0);
        let up = first.y + dir.y * on - blast.size.y;
        // Near the floor it has to go somewhere: outwards.
        let wide = blast.size.x * (0.95 + 0.35 * s - 0.30 * s * s) * (1.0 + 1.4 * exp(-up * 3.5));
        let r = length(across) / wide;
        let flow = vec2<f32>(z * 2.6 - t * 17.0, dot(across, u) * 9.0 + dot(across, v) * 6.0);
        let torn = 0.5 + 0.5 * (noise2(flow) * 0.7 + noise2(flow * 2.3 + 7.0) * 0.3);
        let left = 1.0 - s;
        body += exp(-2.4 * r * r) * left * left * mix(1.0, torn * 1.9, 0.25 + 0.65 * s);
        // Bright knots when it blows hard: no two alike, and lost in the blue further back.
        let q = z / (blast.size.x * 2.7);
        let knots = 0.5 + 0.5 * cos((q + 0.30 * noise2(vec2<f32>(q * 0.8, t * 1.7))) * 6.2832);
        let clear = hard * exp(-3.2 * s) * (0.7 + 0.45 * noise2(vec2<f32>(q * 1.1 + 5.0, t * 5.0)));
        core += exp(-11.0 * r * r) * exp(-3.2 * s) * left * mix(1.0, 0.35 + 1.5 * knots * knots, clear);
    }
    body *= step / blast.size.x;
    core *= step / blast.size.x;
    let breath = (0.94 + 0.06 * sin(t * 41.0 + blast.mouth.x)) * (0.45 + 0.55 * power) * mix(0.22, 1.0, burn);
    let light = (vec3<f32>(0.05, 0.24, 1.10) * body * 1.5 + mix(vec3<f32>(0.55, 0.85, 1.25), vec3<f32>(1.10, 1.20, 1.35), white) * core * (2.6 + 1.6 * white)) * breath;
    // A little of what is behind goes, or by day it would only turn pale sand paler.
    return vec4<f32>(light, 0.75 * (1.0 - exp(-body * 1.3 * breath)));
}
