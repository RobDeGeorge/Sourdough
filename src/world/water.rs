//! The sea. Its surface comes with the scene, as meshes whose material is
//! named "Sea"; this gives them their look.

use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;

use super::air::Air;
use super::ripples::Pool;
use super::tide::Tide;
use crate::area::CurrentArea;

/// Matches `Ocean` in assets/shaders/ocean.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Ocean {
    deep: Vec4,
    shallow: Vec4,
    /// The colour, then how high the tide stands.
    foam: Vec4,
    vesper: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OceanMaterial {
    #[uniform(0)]
    ocean: Ocean,
    /// Where the simulated water is, and the slopes of its surface.
    #[uniform(1)]
    pool: Vec4,
    #[texture(2)]
    #[sampler(3)]
    slopes: Option<Handle<Image>>,
    #[uniform(100)]
    pub air: Air,
}

impl OceanMaterial {
    pub fn set_vesper(&mut self, way: Vec3) {
        self.ocean.vesper = way.extend((way.y / 0.12).clamp(0.0, 1.0));
    }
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

    /// Draw the sea before anything else you can see through. It is one huge
    /// mesh, so sorting by distance would put it over flames and glass.
    fn depth_bias(&self) -> f32 {
        -10_000.0
    }
}

/// Where the sea's surface is. The twin of `swell` in ocean.wesl.
#[derive(SystemParam)]
pub struct Sea<'w, 's> {
    area: Res<'w, CurrentArea>,
    pub tide: Res<'w, Tide>,
    time: Res<'w, Time<Virtual>>,
    space: SpatialQuery<'w, 's>,
}

impl Sea<'_, '_> {
    pub fn level(&self) -> Option<f32> {
        self.tide.level(&self.area)
    }

    /// Height of the water at a place, or `None` where there is no sea.
    pub fn surface(&self, p: Vec3) -> Option<f32> {
        let level = self.level()?;
        // Swell dies away in the shallows, and there is none under the land.
        let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
        let top = Vec3::new(p.x, level + 0.02, p.z);
        let depth = self.space.cast_ray(top, Dir3::NEG_Y, 4.0, false, &filter).map_or(4.0, |hit| hit.distance);
        let k = (depth / 4.0).clamp(0.0, 1.0);
        Some(level + swell(p.xz(), self.time.elapsed_secs_wrapped()) * SWELL * k * k * (3.0 - 2.0 * k) - 0.01)
    }
}

/// Matches the vertex shader.
const SWELL: f32 = 0.14;

fn swell(p: Vec2, t: f32) -> f32 {
    (p.y * 0.21 + t * 0.55 + p.x * 0.05).sin() * 0.5
        + (p.x * 0.13 - p.y * 0.11 + t * 0.41).sin() * 0.3
        + (p.x * 0.33 + p.y * 0.27 + t * 0.8).sin() * 0.2
}

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<OceanMaterial>::default()).add_observer(pour_sea).add_systems(Update, (stir, rise));
    }
}

/// Hand the simulated water to the shader. Touching the material is also what
/// makes it notice the new picture.
fn stir(pool: Option<Res<Pool>>, mut seas: ResMut<Assets<OceanMaterial>>, mut was: Local<bool>) {
    let Some(pool) = pool else { return };
    if !pool.stirring && !*was {
        return;
    }
    *was = pool.stirring;
    for (_, sea) in seas.iter_mut() {
        sea.pool = pool.place();
        sea.slopes = Some(pool.slopes.clone());
    }
}

/// Tell the sea how high to stand, when it has moved by a hair or more.
fn rise(tide: Res<Tide>, mut seas: ResMut<Assets<OceanMaterial>>) {
    let stale: Vec<_> = seas.iter().filter(|(_, sea)| (sea.ocean.foam.w - tide.height).abs() > 0.0008).map(|(id, _)| id).collect();
    for id in stale {
        if let Some(mut sea) = seas.get_mut(id) {
            sea.ocean.foam.w = tide.height;
        }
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
            foam: Vec3::from(look.foam).extend(0.0),
            vesper: Vec3::from(area.def.moons.vesper_dir).normalize_or(Vec3::Y).extend(1.0),
        },
        pool: Vec4::ZERO,
        slopes: None,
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
