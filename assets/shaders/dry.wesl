// Nothing to see: only its depth matters. Laid across a boat before the sea is
// drawn, it keeps the sea out. Used by src/world/boat.rs.
import bevy_pbr::render::forward_io::VertexOutput;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
