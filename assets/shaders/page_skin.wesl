// People's skin on the character page. That room has its own lamps and none of the world's air, so all it takes from
// the world is the skin itself: skin.wesl, the same as in the game. Used by src/ui/desktop/flesh.rs.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{view, lights, clustered_lights};
import bevy_pbr::render::mesh_view_types::{POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::clustered_forward;
import bevy_pbr::render::shadows::fetch_spot_shadow;
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_normal_local_to_world, mesh_position_local_to_world, mesh_tangent_local_to_world};
import super::hair::{Strand, goes, hair_by, hairs_own, one_hair, runs};
import super::skin::{eye_by, into_socket, red_edge, skin_by, skin_here};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> says: vec4<f32>; // x: 1 with the new light, 0 with the engine's; y: 1 for an eyeball; z: for hair 1, or 2 if its picture has the roots at the top; w: how sleek hair is, and above 0.9 it is single strands: 2 in the round that only says how near they are, 1 in the one that lights those

/// A strand comes as a ribbon so wide to either side of its middle, lying on the head (for its shadow): tufts6.py.
const LIES: f32 = 0.00001;
/// Thinner than so many dots a ribbon would break into pieces: it is drawn so wide, and then takes fewer of the four samples of a dot.
/// Which ones is the strand's own affair: if all left out the same, a whole head of them would be glass.
const THINNEST: f32 = 0.6;

@vertex
fn vertex(given: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(given, given.instance_index);
    let stands = get_world_from_local(given.instance_index);
    @if(VERTEX_NORMALS) { out.world_normal = mesh_normal_local_to_world(v.normal, given.instance_index); }
    out.world_position = mesh_position_local_to_world(stands, vec4<f32>(v.position, 1.0));
    @if(VERTEX_UVS_A) { out.uv = v.uv; }
    @if(VERTEX_TANGENTS) { out.world_tangent = mesh_tangent_local_to_world(stands, v.tangent, given.instance_index); }
    @if(VERTEX_COLORS) { out.color = v.color; }
    @if(VERTEX_NORMALS && VERTEX_TANGENTS && VERTEX_UVS_A && VERTEX_COLORS) {
        if says.w > 0.9 {
            let n = out.world_normal;
            let way = out.world_tangent.xyz;
            let side = sign(v.tangent.w);
            let middle = out.world_position.xyz - cross(n, way) * (LIES * side);
            let to_eye = view.world_position - middle;
            let far = -(view.view_from_world * vec4<f32>(middle, 1.0)).z;
            let dot_here = 2.0 * max(far, 0.01) / (view.viewport.w * view.clip_from_view[1][1]);
            let half_wide = max(v.uv.x * 0.001, 0.00001);
            let drawn = max(half_wide, 0.5 * THINNEST * dot_here);
            let across = cross(way, to_eye);
            out.world_position = vec4<f32>(middle + across * (inverseSqrt(max(dot(across, across), 1e-12)) * side * drawn), 1.0);
            out.color.a = half_wide / drawn;
        }
    }
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) { out.instance_index = given.instance_index; }
    return out;
}

struct Seen {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) samples: u32,
}

/// The samples a strand takes that covers so much of its ribbon.
fn taken(covers: f32, own: f32) -> u32 {
    let many = u32(clamp(floor(covers * 4.0 + fract(own * 61.0)), 1.0, 4.0));
    let bits = ((1u << many) - 1u) << (u32(own * 997.0) % 4u);
    return (bits | (bits >> 4u)) & 15u;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> Seen {
    var seen: Seen;
    // Single strands, tens of thousands of them over each other, are drawn twice: first how near each is, in the samples it takes. Then
    // light, where that is still the nearest (flesh.rs asks for the same depth): so no hidden hair costs any.
    @if(VERTEX_COLORS && VERTEX_UVS_A) {
        if says.w > 1.5 {
            seen.color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
            seen.samples = taken(in.color.a * 1.25, in.uv.y);
            return seen;
        }
    }
    let all = lit(in, is_front);
    seen.color = all.color;
    seen.samples = 0xffffffffu;
    return seen;
}

fn lit(in: VertexOutput, is_front: bool) -> FragmentOutput {
    var it = pbr_input_from_standard_material(in, is_front);
    var along = vec3<f32>(0.0, -1.0, 0.0);
    @if(VERTEX_UVS_A) { along = runs(in.world_position.xyz, in.uv, it.N) * select(-1.0, 1.0, says.z > 1.5); }
    @if(VERTEX_TANGENTS) { along = goes(in.world_tangent.xyz, it.N); }
    let hair = says.z > 0.5;
    let made = it.material.metallic;
    it.material.metallic = 0.0;
    // A hair's edge is one pixel wide, however near one is: else its soft rim in the picture is drawn in the four steps of the samples.
    let rim = max(fwidth(it.material.base_color.a), 0.02);
    if hair && says.x > 0.5 { it.material.base_color.a = clamp((it.material.base_color.a - 0.45) / rim + 0.5, 0.0, 1.0); }
    var own = 0.5;
    @if(VERTEX_COLORS && VERTEX_UVS_A) { if says.w > 0.9 { it.material.base_color.a = 1.0; own = in.uv.y; } }
    if hair { it.material.base_color = alpha_discard(it.material.flags, it.material.alpha_cutoff, it.material.base_color); }
    // Skin lets through where hair covers it (`skin` in skin.rs): no light gets there, or the scalp shines gray between the locks.
    var bare = 1.0;
    if !hair && says.y < 0.5 {
        bare = clamp(it.material.base_color.a, 0.0, 1.0);
        // The inside of a head, as in painted.wesl: through a nostril one sees as far as the back of it, and there is no light in there.
        if !is_front {
            bare = 0.0;
            it.material.base_color = vec4<f32>(it.material.base_color.rgb * vec3<f32>(0.07, 0.04, 0.04), 1.0);
        }
        it.material.base_color = vec4<f32>(it.material.base_color.rgb * mix(0.55, 1.0, bare), 1.0);
    }
    var out: FragmentOutput;
    let smooth_n = in.world_normal * inverseSqrt(max(dot(in.world_normal, in.world_normal), 0.0001));
    let flesh = skin_here(in.world_position.xyz, smooth_n, made);
    if says.x < 0.5 {
        out.color = main_pass_post_lighting_processing(it, apply_pbr_lighting(it));
        return out;
    }
    let body = it.material.base_color.rgb;
    // Nobody here has their head turned from their body, so the piece itself says which way the face looks: to its -z.
    let stands = get_world_from_local(in.instance_index);
    let ahead = -normalize(stands[2].xyz);
    let up = normalize(stands[1].xyz);
    let right = normalize(stands[0].xyz);
    let nose = right * -sign(dot(in.world_position.xyz - stands[3].xyz, right));
    let eye = says.y > 0.5;
    var plain = body;
    @if(VERTEX_COLORS) { plain /= max(in.color.rgb, vec3<f32>(0.001)); }
    // Single strands that lie side by side shine in one band, locks from a picture each a little their own way.
    let strand = Strand(along, one_hair(body), clamp(it.material.perceptual_roughness * select(0.55, 0.42, says.w > 0.9), 0.22, 0.48), it.N, says.w, select(hairs_own(plain), own, says.w > 0.9));
    var sum = vec3<f32>(0.0);
    let view_z = (view.view_from_world * in.world_position).z;
    let near = clustered_forward::unpack_clusterable_object_index_ranges(clustered_forward::view_fragment_cluster_index(it.frag_coord.xy, view_z, it.is_orthographic));
    for (var i = near.first_point_light_index_offset; i < near.first_rect_light_index_offset; i++) {
        let id = clustered_forward::get_clusterable_object_id(i);
        let lamp = &clustered_lights.data[id];
        let to = (*lamp).position_radius.xyz - in.world_position.xyz;
        let d2 = max(dot(to, to), 0.0001);
        let part = d2 * (*lamp).color_inverse_square_range.w;
        if part >= 1.0 { continue; }
        let l = to * inverseSqrt(d2);
        var gives = (1.0 - part * part) * (1.0 - part * part) / d2;
        var open = vec3<f32>(1.0);
        // The lamps at the sides throw no shadow and shine in under the brow: less of a mirror for them, or it is eye shadow.
        var gleam = 0.5;
        if i >= near.first_spot_light_index_offset {
            var way = vec3<f32>((*lamp).light_custom_data.x, 0.0, (*lamp).light_custom_data.y);
            gleam = 1.0;
            way.y = sqrt(max(0.0, 1.0 - way.x * way.x - way.z * way.z));
            if ((*lamp).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u { way.y = -way.y; }
            let cone = clamp(dot(-way, l) * (*lamp).light_custom_data.z + (*lamp).light_custom_data.w, 0.0, 1.0);
            gives *= cone * cone;
            if gives > 0.0 && ((*lamp).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                // As under the sun: where skin just turns away its own shadow does not count, and a shadow's edge is red.
                let asked = in.world_position.xyz + l * (0.012 * (1.0 - smoothstep(-0.05, 0.25, dot(smooth_n, l))));
                let lit = fetch_spot_shadow(id, vec4<f32>(asked, 1.0), smooth_n, (*lamp).shadow_map_near_z, it.frag_coord.xy);
                open = red_edge(lit);
            }
        }
        if gives <= 0.0 { continue; }
        if hair {
            sum += hair_by((*lamp).color_inverse_square_range.rgb * gives * mix(0.6, 1.0, gleam * 2.0 - 1.0), open.y, 1.0, strand, l, it.V);
            continue;
        }
        if eye {
            sum += eye_by((*lamp).color_inverse_square_range.rgb * gives * open * into_socket(l, ahead, up, nose), body, it.N, l, it.V);
            continue;
        }
        var by = flesh;
        by.strong *= gleam * bare;
        sum += skin_by((*lamp).color_inverse_square_range.rgb * gives, open, by, body, it.N, smooth_n, l, it.V);
    }
    sum += lights.ambient_color.rgb * body * it.diffuse_occlusion * select(1.0, 0.6, eye);
    out.color = main_pass_post_lighting_processing(it, vec4<f32>(sum * view.exposure, it.material.base_color.a));
    return out;
}
