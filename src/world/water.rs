//! The sea. Its surface comes with the scene, as meshes whose material is
//! named "Sea"; this gives them their look.

use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;

use super::air::Air;
use crate::area::CurrentArea;

/// Matches `Ocean` in assets/shaders/ocean.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Ocean {
    deep: Vec4,
    shallow: Vec4,
    foam: Vec4,
    vesper: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct OceanMaterial {
    #[uniform(0)]
    ocean: Ocean,
    #[uniform(100)]
    air: Air,
}

impl Material for OceanMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ocean.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/ocean.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<OceanMaterial>::default()).add_observer(pour_sea);
    }
}

fn pour_sea(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&GltfMaterialName>,
    mut materials: ResMut<Assets<OceanMaterial>>,
    area: Res<CurrentArea>,
) {
    let look = &area.def.look;
    let c = |v: [f32; 3]| Vec3::from(v).extend(1.0);
    let sea = materials.add(OceanMaterial {
        ocean: Ocean {
            deep: c(look.deep_water),
            shallow: c(look.shallow_water),
            foam: c(look.foam),
            vesper: Vec3::from(area.def.moons.vesper_dir).normalize_or(Vec3::Y).extend(0.0),
        },
        air: Air::of(&area),
    });
    for part in children.iter_descendants(ready.entity) {
        if names.get(part).is_ok_and(|n| n.0 == "Sea") {
            commands
                .entity(part)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(sea.clone()), NotShadowCaster));
        }
    }
}
