//! Things a film carries in: a file from `assets`, painted as everything here is, moved by whoever brought it.

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;

use super::painted::Painted;
use super::yard;
use crate::area::{CurrentArea, InArea};

pub struct PropsPlugin;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dress.run_if(resource_exists::<CurrentArea>));
    }
}

#[derive(Component)]
struct Bare(Handle<Gltf>, String);

pub fn bring(commands: &mut Commands, assets: &AssetServer, model: &str, with: impl Bundle) {
    commands.spawn((InArea, Name::new("Prop"), Bare(assets.load(model.to_owned()), model.to_owned()), Transform::from_xyz(0.0, -300.0, 0.0), Visibility::default(), with));
}

fn dress(
    mut commands: Commands,
    bare: Query<(Entity, &Bare)>,
    (assets, area): (Res<AssetServer>, Res<CurrentArea>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (looks, mut painted): (Res<Assets<StandardMaterial>>, ResMut<Assets<Painted>>),
) {
    for (root, Bare(file, path)) in &bare {
        if !assets.is_loaded_with_dependencies(file) {
            continue;
        }
        let Some(gltf) = gltfs.get(file) else { continue };
        let paints = yard::paints(path, gltf, &assets, &looks, &mut painted, &area);
        for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
            // The plainer twins of the kit are for far off.
            if node.name.contains("_Far") || node.name.contains("_LOD") {
                continue;
            }
            for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                let paint = part.material.as_ref().and_then(|m| paints.get(&m.id())).cloned();
                let paint = paint.unwrap_or_else(|| painted.add(super::painted::dressed("", StandardMaterial::default(), &area)));
                commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint), node.transform, ChildOf(root)));
            }
        }
        commands.entity(root).remove::<Bare>();
    }
}
