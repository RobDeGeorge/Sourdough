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
@if(MOTION_VECTOR_PREPASS && PREPASS_FRAGMENT)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import bevy_render::globals::Globals;
import super::painted::{surface, placed, push_of, pine, root_lift};
import super::air::air;
@if(BENDS && MOTION_VECTOR_PREPASS)
import super::painted::spine;
@if(VISIBILITY_RANGE_DITHER)
import super::painted::{middle_of, whole_body};

// Elsewhere than in the picture itself.
@group(0) @binding(1) var<uniform> clock: Globals;

// The eye, not a lamp: a lamp looks straight, or at a square.
fn by_eye() -> bool {
    return view.clip_from_view[3][3] == 0.0 && view.clip_from_view[0][0] != view.clip_from_view[1][1];
}

// Does it stand here exactly as `vertex` in painted.wesl puts it?
fn known() -> bool {
    @if(LIFTED) { return false; }
    // Hair, cut out here by the same picture as in the paint; its corners are never seen through. `hair_first` in painted.rs.
    @if(HAIR_FIRST) { return true; }
    // Bent below, like the paint, where its motion is asked for.
    @if(BENDS && !MOTION_VECTOR_PREPASS) { return false; }
    let kind = surface.kind.x;
    if surface.kind.w == 4.0 || surface.kind.w == 9.0 { return false; }
    // Smoothing over time has to know of all that goes its own way, people too; it draws more here for that.
    @if(MOTION_VECTOR_PREPASS) {
        if kind == 0.0 || kind == 8.0 || (kind >= 10.0 && kind <= 12.0) { return true; }
    }
    return kind == 1.0 || kind == 2.0 || (kind >= 4.0 && kind <= 7.0) || kind == 9.0 || kind == 14.0;
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var v = decompress_vertex(raw, raw.instance_index);
    // An animal: how it bends is told once, so the picture before has it bent as now, where it was then.
    @if(BENDS && MOTION_VECTOR_PREPASS && VERTEX_UVS_A)
    v.position = spine(v.position, vec3<f32>(0.0, 1.0, 0.0), v.uv)[0];
    var out: VertexOutput;
    // Who has bones stands as they do, and so does his shadow.
    @if(SKINNED)
    let model = skinning::skin_model(v.joint_indices, v.joint_weights, raw.instance_index);
    @if(!SKINNED)
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    var lift = 0.0;
    @if(!SKINNED) {
        if surface.kind.x == 9.0 {
            lift = root_lift(out.world_position.xyz - model[3].xyz, mesh_functions::get_tag(raw.instance_index)).x;
            out.world_position.y += lift;
        }
    }
    let eye = by_eye();
    @if(VERTEX_COLORS) {
        if eye && surface.kind.y > 0.0 {
            let push = push_of(placed(out.world_position.xyz), v.color.a, clock.time);
            out.world_position.x += push;
            out.world_position.z += push * 0.35;
            out.world_position.y -= push * push * 0.45;
        }
    }
    // Where it was in the picture before: by its own way, its bones and the wind of then.
    @if(MOTION_VECTOR_PREPASS) {
        @if(SKINNED && HAS_PREVIOUS_SKIN)
        let before = skinning::skin_prev_model(v.joint_indices, v.joint_weights, raw.instance_index);
        @if(SKINNED && !HAS_PREVIOUS_SKIN)
        let before = model;
        @if(!SKINNED)
        let before = mesh_functions::get_previous_world_from_local(raw.instance_index);
        out.previous_world_position = mesh_functions::mesh_position_local_to_world(before, vec4<f32>(v.position, 1.0));
        out.previous_world_position.y += lift;
        @if(VERTEX_COLORS) {
            if eye && surface.kind.y > 0.0 {
                let push = push_of(placed(out.previous_world_position.xyz), v.color.a, clock.time - clock.delta_time);
                out.previous_world_position.x += push;
                out.previous_world_position.z += push * 0.35;
                out.previous_world_position.y -= push * push * 0.45;
            }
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
            out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(raw.instance_index, middle_of(raw.instance_index, whole_body(raw.instance_index, model)));
            whole = out.visibility_range_dither == 0;
            // Cut by the same pattern here as in the paint, which then writes no depth of its own: `known_first` in painted.rs.
            @if(FADES_TOO) { whole = abs(out.visibility_range_dither) < 16; }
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
    @if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
