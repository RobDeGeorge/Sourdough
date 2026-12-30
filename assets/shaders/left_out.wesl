// What the picture of depths beforehand leaves out (painted_depth.wesl: grass, herbs, what fades) stands still in the world, and
// only the eye moves: how far that carries it from one picture to the next. src/world/over_time.rs
import bevy_render::view::View;
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// `PreviousViewData` of the engine.
struct Before {
    view_from_world: mat4x4<f32>,
    clip_from_world: mat4x4<f32>,
    unjittered_clip_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    view_from_clip: mat4x4<f32>,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> before: Before;
@group(0) @binding(2) var depth: texture_depth_2d; // of all that is solid
@group(0) @binding(3) var early: texture_depth_2d; // of what was drawn beforehand, and has its own way written already

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec2<f32> {
    let at = vec2<i32>(in.position.xy);
    let near = textureLoad(depth, at, 0);
    // Beforehand everything lies a tenth of a millimetre to the metre further off.
    if near <= textureLoad(early, at, 0) * 1.0003 { discard; }
    let across = (in.position.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let far = view.world_from_clip * vec4<f32>(across, near, 1.0);
    let p = vec4<f32>(far.xyz / far.w, 1.0);
    let now = view.unjittered_clip_from_world * p;
    let then = before.unjittered_clip_from_world * p;
    return (now.xy / now.w - then.xy / then.w) * vec2<f32>(0.5, -0.5);
}
