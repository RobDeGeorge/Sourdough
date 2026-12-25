// How every solid thing is lit. Used by src/world/painted.rs.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import super::air::{air, sky_light, sky_at, through_air, noise2, fbm2};

struct Surface {
    kind: vec4<f32>,   // x: 0 plain, 1 land, 2 leaves, 3 grass blades, 4 loose rock. y: sway in metres. z: water level
    sand: vec4<f32>,
    wet: vec4<f32>,
    grass: vec4<f32>,
    grass_dry: vec4<f32>,
    rock: vec4<f32>,
    rock_dark: vec4<f32>,
    path: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> surface: Surface;

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_COLORS) {
        if surface.kind.y > 0.0 {
            // Alpha says how freely this point moves. Gusts roll in off the sea.
            let p = out.world_position.xyz;
            let t = globals.time;
            let gust = noise2(p.xz * 0.09 - vec2<f32>(t * 0.55, t * 0.2)) * 0.5 + 0.5;
            let flutter = sin(t * 3.1 + p.x * 1.7 + p.z * 1.3) * 0.18;
            let push = surface.kind.y * v.color.a * (gust * 0.9 + flutter);
            if surface.kind.x == 3.0 {
                // Blades shrink into the ground before the eye can miss them.
                let far = distance(p.xz, view.world_position.xz);
                out.world_position.y -= v.color.b * smoothstep(30.0, 52.0, far);
            }
            out.world_position.x += push;
            out.world_position.z += push * 0.35;
            out.world_position.y -= push * push * 0.45;
        }
    }
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
    @if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, raw.instance_index);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

struct Ground {
    color: vec3<f32>,
    rough: f32,
    rocky: f32,
}

// Two greens in broad drifts, shared by the ground and the blades on it.
fn turf(broad: f32, mid: f32) -> vec3<f32> {
    return mix(surface.grass.rgb, surface.grass_dry.rgb, smoothstep(-0.15, 0.35, broad + mid * 0.35));
}

// Turns the four amounts painted by the land tool into colour, with crisp,
// hand-cut edges between them however coarse the mesh is.
fn ground_at(weights: vec4<f32>, p: vec3<f32>, facet: vec3<f32>) -> Ground {
    let broad = fbm2(p.xz * 0.11);
    let mid = fbm2(p.xz * 0.55 + 31.0);
    let fine = noise2(p.xz * 3.1);
    let edge = mid * 0.30 + fine * 0.10;
    let path = clamp(1.0 - weights.r - weights.g - weights.b, 0.0, 1.0);

    // Brush strokes run along the slope in two tones.
    var c = turf(broad, mid);
    c *= 1.0 + 0.10 * smoothstep(0.1, 0.35, fine) - 0.08 * smoothstep(-0.1, -0.4, fine);
    var rough = 0.97;

    let near = 1.0 - smoothstep(6.0, 22.0, distance(p, view.world_position.xyz));
    let ripples = noise2(vec2<f32>(p.x * 1.1 + mid * 1.5, p.z * 3.6 + broad * 4.0));
    let sand = surface.sand.rgb * (1.0 + 0.09 * near * smoothstep(-0.1, 0.3, ripples) + 0.16 * broad + 0.05 * mid);
    c = mix(c, sand, smoothstep(0.44, 0.56, weights.r + edge));

    let trod = surface.path.rgb * (1.0 + 0.12 * mid + 0.07 * smoothstep(0.2, 0.4, fine));
    c = mix(c, trod, smoothstep(0.40, 0.55, path + edge * 0.8));

    // Tilted beds of stone, picked out in two tones, lit on their ledges.
    let bed = p.y * 1.15 + fbm2(p.xz * 0.16) * 1.8;
    let layer = hash_step(bed);
    let stone = mix(surface.rock_dark.rgb, surface.rock.rgb, clamp(0.25 + layer * 0.6 + facet.y * 0.6 + mid * 0.25, 0.0, 1.0));
    let rocky = smoothstep(0.42, 0.54, weights.b + edge * 0.9);
    c = mix(c, stone, rocky);
    rough = mix(rough, 0.9, rocky);

    // The tide leaves everything near it dark and shining.
    let tide = surface.kind.z + 0.34 + mid * 0.16 + broad * 0.10 + sin(globals.time * 0.32) * 0.06;
    let wet = 1.0 - smoothstep(-0.05, 0.10, p.y - tide);
    c = mix(c, mix(surface.wet.rgb, c * 0.45, rocky), wet);
    rough = mix(rough, 0.46, wet);
    return Ground(c, rough, rocky);
}

fn hash_step(x: f32) -> f32 {
    let i = floor(x);
    let a = fract(sin(i * 12.9898) * 437.585);
    let b = fract(sin((i + 1.0) * 12.9898) * 437.585);
    return mix(a, b, smoothstep(0.82, 1.0, fract(x)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let p = in.world_position.xyz;
    var open = pbr.diffuse_occlusion;
    var wet_shine = 0.0;

    @if(VERTEX_COLORS) {
        if surface.kind.x == 1.0 || surface.kind.x == 4.0 {
            let facet = normalize(cross(dpdy(p), dpdx(p)));
            let up = select(facet, -facet, dot(facet, pbr.N) < 0.0);
            var amounts = in.color;
            if surface.kind.x == 4.0 {
                let moss = smoothstep(0.78, 0.95, up.y) * smoothstep(1.2, 2.4, p.y - surface.kind.z) * 0.8;
                amounts = vec4<f32>(0.0, moss, 1.0 - moss, 1.0);
            }
            let g = ground_at(amounts, p, up);
            pbr.material.base_color = vec4<f32>(g.color, 1.0);
            pbr.material.perceptual_roughness = g.rough;
            pbr.material.reflectance = vec3<f32>(mix(0.15, 0.32, step(g.rough, 0.6)));
            wet_shine = 1.0 - smoothstep(0.32, 0.8, g.rough);
            // Stone keeps its cut faces; everything else is soft.
            pbr.N = normalize(mix(pbr.N, up, g.rocky * 0.85));
            open = vec3<f32>(in.color.a);
        } else if surface.kind.x == 2.0 {
            // Leaves carry their shading in the colour, and alpha is for the wind.
            pbr.material.base_color.a = 1.0;
        } else if surface.kind.x == 3.0 {
            // Red: height up the blade. Green: this blade's own shade.
            let tone = turf(fbm2(p.xz * 0.11), fbm2(p.xz * 0.55 + 31.0));
            let c = tone * mix(0.80, 1.75, in.color.r * in.color.r) * (0.75 + in.color.g * 0.5);
            pbr.material.base_color = vec4<f32>(c, 1.0);
            pbr.material.perceptual_roughness = 0.95;
            pbr.material.reflectance = vec3<f32>(0.1);
            open = vec3<f32>(0.55 + 0.45 * in.color.r);
        }
    }

    var out: FragmentOutput;
    if (pbr.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) != 0u {
        out.color = pbr.material.base_color;
    } else {
        pbr.diffuse_occlusion = open;
        out.color = apply_pbr_lighting(pbr);
        let body = pbr.material.base_color.rgb * (1.0 - pbr.material.metallic * 0.6);
        var fill = sky_light(pbr.N);
        if surface.kind.x == 2.0 || surface.kind.x == 3.0 {
            // Light comes through leaves from behind.
            let through = pow(max(dot(-pbr.V, air.moon.xyz), 0.0), 3.0);
            fill += air.moon_color.rgb * through * 0.35;
        }
        out.color = vec4<f32>(out.color.rgb + body * fill * open, out.color.a);
        // A thin bright outline where a surface turns away towards the sky.
        let graze = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0);
        let mirror = sky_at(reflect(-pbr.V, pbr.N) * vec3<f32>(1.0, sign(1.0), 1.0));
        out.color = vec4<f32>(out.color.rgb + mirror * open * (graze * 0.10 + wet_shine * (0.05 + graze * 0.8)), out.color.a);
    }
    out.color = vec4<f32>(through_air(out.color.rgb, p, view.world_position.xyz), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
