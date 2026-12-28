// Small fish: src/world/shoal.rs, and the larger ones: fishes.rs. The body is bent here, and lit as something thin and silver that
// hangs in green water: the back dark, the flank a mirror that shows the water, and now and then the sun.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
import super::air::{air, eye_under, hash2, open_water, sky_at, sky_light, through_air};
import super::sea_life::{came_in, light_net};

struct Water {
    level: vec4<f32>, // x: how high the sea stands, y: metres from nose to tail, z: 1 for one that lies on its side
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skin: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skin_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var silver: texture_2d<f32>;

// `sway` in blender/small_fish.py: how far to the side, in lengths of the fish, and how fast that grows
// towards the tail. `u` 0 at the nose, 1 at the tip of the tail.
fn sway(u: f32, beat: f32, effort: f32, curl: f32) -> vec2<f32> {
    let much = (0.012 - 0.030 * u + 0.090 * u * u) * effort;
    let turn = 6.28318 * (0.95 * u - beat);
    let slope = (-0.030 + 0.180 * u) * effort * sin(turn) + much * 6.28318 * 0.95 * cos(turn);
    return vec2<f32>(much * sin(turn) + curl * 0.16 * (u - 0.35) * (u - 0.35), slope + curl * 0.32 * (u - 0.35));
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    let tag = mesh_functions::get_tag(raw.instance_index);
    let beat = f32(tag & 1023u) / 1023.0;
    let effort = f32((tag >> 10u) & 63u) / 63.0 * 2.0;
    let curl = f32((tag >> 16u) & 255u) / 255.0 * 2.0 - 1.0;
    let own = f32(tag >> 24u) / 255.0;
    let bent = sway(v.uv.x, beat, effort, curl);
    var at = v.position;
    at.x += bent.x * water.level.y;
    // The skin turns with the bend; the tail lies at +z.
    let normal = normalize(vec3<f32>(v.normal.x, v.normal.y, v.normal.z - v.normal.x * bent.y) + vec3<f32>(0.0, 1e-5, 0.0));
    out.world_normal = mesh_functions::mesh_normal_local_to_world(normal, raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(at, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(v.color.rgb * (0.86 + 0.28 * own), v.color.a);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    var tint = vec4<f32>(1.0);
    @if(VERTEX_COLORS) { tint = in.color; }
    // Fins let light through: a share of their points is left out, or all of them would have to be sorted.
    let color = textureSample(skin, skin_sampler, in.uv);
    let made = textureSample(silver, skin_sampler, in.uv);
    let solid = tint.a * color.a;
    // From some way off that would only sparkle, so there a fin is there or not.
    let large = water.level.y / 0.110;
    // The bigger kinds have fins one sees as fins, and backs with a color of their own.
    let big = smoothstep(0.15, 0.25, water.level.y);
    let cut = mix(mix(hash2(floor(in.position.xy) + 0.5) * 0.9 + 0.05, 0.55, smoothstep(0.8 * large, 2.0 * large, distance(p, eye))), 0.30, big);
    if solid < 0.98 && solid < cut { discard; }

    let V = normalize(eye - p + vec3<f32>(0.0, 1e-5, 0.0));
    var N = normalize(in.world_normal + vec3<f32>(0.0, 1e-5, 0.0));
    if dot(N, V) < 0.0 { N = -N; }
    let base = color.rgb * tint.rgb;
    let rough = clamp(made.g, 0.12, 1.0);
    let mirror = made.b;

    // What gets down here: less red with every metre.
    let under = max(water.level.x - p.y, 0.0);
    let left = exp(-vec3<f32>(0.42, 0.10, 0.08) * under);
    let deep = max(under, 0.02);
    let came = came_in(p.xz + air.origin.xz, under);
    let net = light_net(came, under);
    let sun = air.moon_color.rgb * left * net;
    // The sun stands steeper in the water than over it.
    let bent = air.moon.xz / 1.333;
    let L = normalize(vec3<f32>(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.1)), bent.y));

    var c = base * (1.0 - 0.75 * mirror) * (sky_light(N) * left + sun * (max(dot(N, L), 0.0) * 0.8 + 0.12) / 3.14159);
    // The flank shows the water on its other side, brighter from above.
    let R = reflect(-V, N);
    let round = open_water(normalize(R + vec3<f32>(0.0, 1e-4, 0.0)), deep);
    let above = sky_at(normalize(vec3<f32>(R.x, max(R.y, 0.05), R.z))) * left * smoothstep(0.55, 0.85, R.y);
    let facing = clamp(dot(N, V), 0.0, 1.0);
    let much = mirror * (0.72 + 0.28 * pow(1.0 - facing, 4.0));
    c += (round * 1.9 + above * 0.7 + sun * 0.035) * much * mix(vec3<f32>(1.0), base * 1.6, mix(0.45, 0.80, big));
    // The hard glint when one turns: scales are many small mirrors that nearly agree.
    let H = normalize(L + V + vec3<f32>(0.0, 1e-5, 0.0));
    let nh = max(dot(N, H), 0.0);
    c += sun * mirror * (pow(nh, 240.0 * (1.2 - rough)) * 5.0 + pow(nh, 22.0) * 0.30);
    // What one sees of a shoal: whoever leans over in a turn throws the light from above back at once, all its
    // side. Upright it stays dull; so the flash runs through them as they turn.
    let tips = smoothstep(0.10, 0.62, N.y) * step(0.3, mirror);
    c += (sky_light(vec3<f32>(0.0, 1.0, 0.0)) * left * 0.55 + sun * 0.42) * tips * mirror * mix(vec3<f32>(1.0), base * 1.5, big);
    // The back is darker than the water it is seen against.
    c *= 1.0 - 0.72 * smoothstep(0.35, 0.85, N.y) * (1.0 - step(0.3, mirror)) * (1.0 - water.level.z);

    var alpha = 1.0;
    if eye_under(p) <= 0.0 {
        // Drawn over a sea that is there already, as the weed is: see `thing` in sea_life.wesl.
        let far = max(distance(p, eye), 0.001);
        let v = clamp((eye.y - p.y) / far, 0.0, 1.0);
        let sky = 0.03 + 0.97 * pow(1.0 - v, 5.0);
        alpha = exp(-under * 0.85) * (1.0 - sky) * 0.94;
    }
    return vec4<f32>(through_air(c, p, eye), alpha);
}
