// Stars, all in one mesh. They go out behind cloud. Used by src/world/sky.rs.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::cloud::{on_the_sheet, sharp_at, thickness, hides};

struct Star {
    color: vec4<f32>,
    clouds: vec4<f32>, // as in sky.wesl
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> star: Star;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    if dir.y <= 0.0 { discard; }
    let cloud = hides(thickness(on_the_sheet(dir, star.clouds), sharp_at(dir)), dir, star.clouds) / 0.88;
    let through = (1.0 - cloud) * (1.0 - cloud);
    // Zero alpha adds to what is behind.
    return vec4<f32>(star.color.rgb * through, 0.0);
}
