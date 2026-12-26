//! One table for every mesh, instead of one each.
//!
//! In the browser Bevy 0.20 gives every mesh a small buffer of its own that says how big
//! it is, to unpack squeezed positions and uv with, and for every picture lists each of
//! them afresh: once for plain meshes and twice for bending ones, whether it bends or not.
//! That was a quarter of the processor's time. We squeeze neither, so nobody reads them:
//! without a size a mesh shares the one buffer that is kept for such meshes.

use bevy::mesh::Mesh;
use bevy::prelude::*;
use bevy::render::mesh::RenderMesh;
use bevy::render::mesh::allocator::allocate_and_free_meshes;
use bevy::render::render_asset::ExtractedAssets;
use bevy::render::{Render, RenderApp, RenderSystems};

pub struct TablesPlugin;

impl Plugin for TablesPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, share.in_set(RenderSystems::PrepareAssets).before(allocate_and_free_meshes));
        }
    }
}

/// The world keeps its own copy of the size, by which it knows what is in view.
fn share(mut arrived: ResMut<ExtractedAssets<RenderMesh>>) {
    if arrived.extracted.is_empty() {
        return;
    }
    for (_, mesh) in &mut arrived.extracted {
        if !squeezed(mesh) {
            mesh.final_aabb = None;
        }
    }
}

/// Whether the buffer is needed to draw it. The spare one itself is such a mesh.
fn squeezed(mesh: &Mesh) -> bool {
    let place = mesh.attribute(Mesh::ATTRIBUTE_POSITION).is_none_or(|p| p.as_float3().is_none());
    place || mesh.final_uv_ranges.iter().any(Option::is_some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{AttributeQuantization, PrimitiveTopology};

    fn corner() -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.5, 0.5, 0.5, 1.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0], [1.0, 2.0], [0.5, 7.0]])
    }

    #[test]
    fn only_what_is_squeezed_keeps_its_own() {
        assert!(!squeezed(&corner()));
        assert!(!squeezed(&super::super::grass::packed(corner(), AttributeQuantization::Float16)), "our own plants share");
        let mut mesh = corner();
        mesh.compress_positions().unwrap();
        assert!(squeezed(&mesh));
        let mut mesh = corner();
        mesh.compress_uv0().unwrap();
        assert!(squeezed(&mesh));
    }
}
