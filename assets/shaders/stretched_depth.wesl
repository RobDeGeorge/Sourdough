// How far off everything is, from the picture as small as the world is drawn to one as large as the window: src/world/afterwards.rs
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var small: texture_depth_2d; // filled only in its upper left corner
@group(0) @binding(1) var<uniform> part: vec4<f32>; // how much of it, across and down

@fragment
fn fragment(in: FullscreenVertexOutput) -> @builtin(frag_depth) f32 {
    return textureLoad(small, vec2<i32>(in.position.xy * part.xy), 0);
}
