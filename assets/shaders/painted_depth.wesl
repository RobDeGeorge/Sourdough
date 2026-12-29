// What is nearest, drawn before any paint, so that only that is painted: the switch `depth_first`. Used by src/world/painted.rs.
// Shadows are drawn by this too, and for them nothing is different from the engine's own.
// What is missing here is painted all the same, only not spared: so grass, herbs and all that moves in other ways stay out.
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
import bevy_pbr::render::mesh_functions;
@if(SKINNED)
import bevy_pbr::render::skinning;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::pbr_prepass_functions::prepass_sample_color_and_alpha_discard;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import bevy_render::globals::Globals;
import super::painted::{surface, placed, push_of, pine};
import super::air::air;
@if(VISIBILITY_RANGE_DITHER)
import super::painted::middle_of;

// Elsewhere than in the picture itself.
@group(0) @binding(1) var<uniform> clock: Globals;

// The eye, not a lamp: a lamp looks straight, or at a square.
fn by_eye() -> bool {
    return view.clip_from_view[3][3] == 0.0 && view.clip_from_view[0][0] != view.clip_from_view[1][1];
}

// Does it stand here exactly as `vertex` in painted.wesl puts it?
fn known() -> bool {
    @if(LIFTED) { return false; }
    @if(BENDS) { return false; }
    let kind = surface.kind.x;
    if surface.kind.w == 4.0 || surface.kind.w == 9.0 { return false; }
    return kind == 1.0 || kind == 2.0 || (kind >= 4.0 && kind <= 7.0) || kind == 9.0 || kind == 14.0;
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let v = decompress_vertex(raw, raw.instance_index);
    var out: VertexOutput;
    // Who has bones stands as they do, and so does his shadow.
    @if(SKINNED)
    let model = skinning::skin_model(v.joint_indices, v.joint_weights, raw.instance_index);
    @if(!SKINNED)
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    let eye = by_eye();
    @if(VERTEX_COLORS) {
        if eye && surface.kind.y > 0.0 {
            let push = push_of(placed(out.world_position.xyz), v.color.a, clock.time);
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
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    var whole = true;
    @if(VISIBILITY_RANGE_DITHER) {
        if eye {
            out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(raw.instance_index, middle_of(raw.instance_index, model));
            whole = out.visibility_range_dither == 0;
        } else {
            out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(raw.instance_index, mesh_functions::get_world_from_local(raw.instance_index)[3]);
        }
    }
    // As the engine does it for cards that cut off what lies before the sun's own picture.
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    if eye {
        // A hair further off than it is painted, a tenth of a millimetre to the metre: rounding must not hide a thing behind itself.
        out.position.z *= 0.9999;
        if !whole || !known() || air.house_up.w >= 16.0 { out.position = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    }
    return out;
}

// Throws away what is cut out.
fn thinned(in: VertexOutput) {
    @if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    @if(VERTEX_UVS_A) {
        let uv_x = dpdx(in.uv);
        let uv_y = dpdy(in.uv);
        if surface.kind.x == 2.0 && in.uv.x > 18.0 {
            if by_eye() && pine(in.uv, uv_x, uv_y).x < 0.0 { discard; }
        }
    }
    prepass_sample_color_and_alpha_discard(in);
}

@if(!PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) { thinned(in); }

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    thinned(in);
    var out: FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}
