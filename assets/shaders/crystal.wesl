// The crystal in the laboratory: src/world/crystal.rs. Nothing behind it is asked for: what one sees in it is worked out along the
// bent ray, flaws, veils and the light in its depth. So it is drawn once, like any solid thing.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::air::{air, through_air, noise2, hash2, gem_breath, gem_colour, hall_at};

struct Stone {
    // x: how bright its depth is; y: how large it is, 1 for the great one.
    made: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> stone: Stone;

fn veil(q: vec3<f32>) -> f32 {
    return noise2(q.xy * 1.9 + q.z * 1.3) * 0.62 + noise2(q.zy * 3.7 - q.x * 2.1 + 7.0) * 0.38;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let V = normalize(eye - p + vec3<f32>(0.0, 1e-5, 0.0));
    // Everything in it turns with it.
    let stands = get_world_from_local(in.instance_index);
    let turn = mat3x3<f32>(normalize(stands[0].xyz), normalize(stands[1].xyz), normalize(stands[2].xyz));
    let size = max(stone.made.y, 0.02);
    let at = (p - stands[3].xyz) * turn / size;
    var n = normalize(in.world_normal + vec3<f32>(0.0, 1e-6, 0.0)) * turn;
    let v = V * turn;

    // Quartz grows in steps: fine lines run across its sides, and its slopes are smoother.
    let side = 1.0 - smoothstep(0.35, 0.75, abs(n.y));
    let steps = noise2(vec2<f32>(at.y * 95.0, dot(at.xz, vec2<f32>(3.0, 2.0)))) + 0.5 * noise2(vec2<f32>(at.y * 260.0, 3.0)) - 0.75;
    let near = 1.0 - smoothstep(2.0, 9.0, distance(p, eye));
    n = normalize(n + vec3<f32>(noise2(at.xy * 5.0) - 0.5, steps * side * near * 1.2, noise2(at.zy * 5.0 + 4.0) - 0.5) * 0.10);
    let facing = clamp(dot(n, v), 0.02, 1.0);
    let mirror = 0.045 + 0.955 * pow(1.0 - facing, 5.0);

    let breath = gem_breath();
    let into = refract(-v, n, 0.65);
    // Its colour is another from every side.
    let round = atan2(v.z, v.x);
    let shift = 0.5 + 0.5 * sin(round * 2.0 + n.x * 1.3 + n.z * 0.9);

    // Through it, step by step, until about where it ends on the far side.
    var lit = vec3<f32>(0.0);
    var clear = 1.0;
    let far = 0.42;
    var q = at;
    for (var i = 0; i < 7; i++) {
        q += into * far / 7.0;
        let deep = exp(-dot(q.xz, q.xz) * 34.0) * exp(-q.y * q.y * 2.6);
        let cloud = smoothstep(0.42, 0.80, veil(q * 4.2 + vec3<f32>(0.0, globals.time * 0.012, 0.0)));
        // Milky towards the foot, clear towards its point.
        let milk = cloud * mix(0.55, 0.12, smoothstep(-0.5, 0.35, q.y));
        lit += clear * gem_colour(shift + q.y * 0.35) * (deep * (0.16 + 0.95 * cloud) * breath * 1.5 + milk * 0.10);
        clear *= 1.0 - milk * 0.38;
    }
    // The faces on its other side throw the light about: each is as bright as what it happens to mirror.
    let sector = floor(atan2(q.z, q.x) * 0.95493 + 0.5);
    let band = floor(q.y * 2.3 + sector * 0.37);
    let thrown = hash2(vec2<f32>(sector + 9.0, band + 21.0));
    let back = hall_at(normalize(turn * vec3<f32>(cos(sector * 1.0472 + thrown * 2.0), thrown * 1.7 - 0.55, sin(sector * 1.0472 + thrown * 2.0))));
    // It has come through much stone by then: never white, in the stone's own colour, and uneven from cloud to cloud.
    let through = 0.30 + 1.05 * smoothstep(0.30, 0.75, veil(q * 5.0 + thrown * 3.0));
    lit += clear * min(back, vec3<f32>(0.62)) * mix(vec3<f32>(0.42, 0.70, 0.86), gem_colour(shift + thrown * 0.5 - 0.25), 0.45) * (0.12 + 0.68 * thrown * thrown) * through;
    // Only here and there a sliver of a tube comes through whole.
    let sliver = abs(fract(dot(q, vec3<f32>(3.1, 1.3, 2.3)) + thrown * 5.0) - 0.5);
    lit += clear * vec3<f32>(0.80, 0.95, 1.0) * (1.0 - smoothstep(0.012, 0.045, sliver)) * step(0.62, thrown) * 0.75;

    // Cracks in it, thin as air: they shine all at once, and in all colours, when one looks along the right way.
    for (var k = 0; k < 3; k++) {
        let f = f32(k);
        let lies = normalize(vec3<f32>(sin(f * 2.3 + 0.4), 0.55 - f * 0.45, cos(f * 1.9)));
        let along = dot(into, lies);
        let t = (0.05 * (f - 1.0) + f * 0.02 - dot(at - vec3<f32>(0.0, 0.32 - f * 0.34, 0.0), lies)) / select(along, 0.001, abs(along) < 0.001);
        if t < 0.0 || t > far { continue; }
        let on = at + into * t - vec3<f32>(0.0, 0.32 - f * 0.34, 0.0);
        let ragged = noise2(on.xy * 17.0 + on.z * 11.0 + f * 5.0);
        let patchy = smoothstep(0.17, 0.10, length(on) + (ragged - 0.5) * 0.12);
        let flash = pow(1.0 - abs(along), 3.0);
        let film = 0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + ragged * 9.0 + along * 14.0);
        lit += patchy * flash * mix(vec3<f32>(0.75, 0.90, 1.0), film, 0.55) * (0.35 + 0.65 * breath) * 0.85;
    }

    let shine = hall_at(reflect(-V, turn * n));
    var color = lit * stone.made.x * (1.0 - mirror) + shine * mirror;
    // Its rubbed edges catch the light: there the faces are slivers, and turn quickly from pixel to pixel.
    return vec4<f32>(through_air(color, p, eye), 1.0);
}
