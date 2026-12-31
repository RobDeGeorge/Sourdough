// The light of the ship's lamp, hanging in the air. Used by src/world/ship_lights.rs.
// The mesh is only the cone it fills; how bright it is, is added up along the look.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::air::over_the_sea;

struct Shine {
    lamp: vec4<f32>,  // the point of the cone, w how strong
    along: vec4<f32>, // which way, w how far
    size: vec4<f32>,  // cosine of how wide, how high the ground is where it lands, what is left along it, within it
    color: vec4<f32>, // w how far until something solid stands in its way
    thins: vec4<f32>, // x 1 when it is drawn together: then it thins from the lamp on
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> shine: Shine;

const STEPS: i32 = 8;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let seen = distance(in.world_position.xyz, eye);
    let dir = (in.world_position.xyz - eye) / max(seen, 0.001);
    let aim = shine.along.xyz;
    let long = shine.along.w;
    let stop = min(long, shine.color.w);
    let edge = shine.size.x;
    let k = edge * edge;

    let w = eye - shine.lamp.xyz;
    let wa = dot(w, aim);
    let da = dot(dir, aim);
    let ww = dot(w, w);
    let wd = dot(w, dir);
    // From outside it begins at the near face. From within, at the eye, and only the far face counts.
    let within = wa > 0.0 && wa < stop && wa * wa > k * ww;
    // By the way the cone itself faces here, worked out: the mesh's own normals point
    // straight to the side, and from behind the ship that cut a hard disc out of it.
    let here = in.world_position.xyz - shine.lamp.xyz;
    let near_face = dot(k * here - dot(here, aim) * aim, dir) < 0.0;
    if within == near_face { discard; }
    var first = select(seen, 0.0, within);
    var last = select(first + long, seen, within);
    if !within {
        // Where the look leaves the cone again.
        let a = da * da - k;
        let b = da * wa - k * wd;
        let c = wa * wa - k * ww;
        let root = sqrt(max(b * b - a * c, 0.0));
        if abs(a) > 0.00001 {
            let one = (-b - root) / a;
            let two = (-b + root) / a;
            if one > first + 0.01 && wa + da * one > 0.0 { last = min(last, one); }
            if two > first + 0.01 && wa + da * two > 0.0 { last = min(last, two); }
        }
    }
    // Behind a rock there is none of it, or it comes out on the other side.
    if da > 0.0001 { last = min(last, (stop - wa) / da); }
    else if da < -0.0001 { first = max(first, (stop - wa) / da); }
    else if wa > stop { discard; }
    if dir.y < -0.0001 { last = min(last, (shine.size.y - eye.y) / dir.y); }
    if last <= first { discard; }

    // Steps of the same angle seen from the lamp: many close to it, where it is bright.
    let nearest = -wd;
    let off = max(sqrt(max(ww - wd * wd, 0.0)), 0.03);
    let turn0 = atan((first - nearest) / off);
    let turn = (atan((last - nearest) / off) - turn0) / f32(STEPS);
    let shift = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
    let t = globals.time * 0.25;
    // In the open nothing cuts it, and it runs out by itself.
    let cut_short = 1.0 - smoothstep(0.80, 1.0, stop / long);
    var sum = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let on = nearest + off * tan(turn0 + (f32(i) + shift) * turn);
        let p = w + dir * on;
        let r = max(length(p), 0.05);
        let x = clamp((dot(p, aim) / r - edge) / (1.0 - edge), 0.0, 1.0);
        // Where something solid stops it, it thins out before that: cut off there it hung in the air as a bright box (seen in note 94).
        // Drawn together it thins all the way, as the lighthouse's does: thick to the end, it ended as a round puff.
        let open = mix(1.0 - smoothstep(0.35, 1.0, r / long), pow(max(1.0 - r / long, 0.0), 1.7), shine.thins.x);
        let end = open * (1.0 - cut_short * smoothstep(mix(0.62, 0.30, shine.thins.x), 1.0, dot(p, aim) / stop));
        let q = (p + shine.lamp.xyz) * 0.16;
        let mist = 0.8 + 0.2 * sin(q.x * 1.3 + t + sin(q.z * 0.9 - t * 0.7) * 1.5) * cos(q.y * 1.9 + q.z * 0.6 + t);
        sum += x * x * (0.6 + 0.4 * x) * pow(r, mix(0.75, 0.45, shine.thins.x)) * end * mist;
    }
    // Looking along it there is so much of it that it would hide what it lights.
    // From the seat even its rim is only a few degrees off: so by the square, and there it all but goes.
    let along = mix(shine.size.z, 1.0, max(1.0 - da * da, 0.0));
    // Standing in it, one is dazzled by the lamp, not lost in fog.
    let deep = (wa / sqrt(max(ww, 0.0001)) - edge) / (1.0 - edge);
    let veil = mix(1.0, shine.size.w, smoothstep(0.0, 0.35, deep));
    let much = 1.0 - exp(-sum * turn / off * along * veil * shine.lamp.w);
    // Zero alpha adds to what is behind; anything more would darken it.
    return vec4<f32>(shine.color.rgb * much * over_the_sea(in.world_position.xyz, eye), 0.0);
}
