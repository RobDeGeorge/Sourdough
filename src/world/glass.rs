//! Glass you can hold: the bottle on the porch table. Its shape comes from
//! `blender/bottle.py`; anything there with the material `Glass_Bottle`, or
//! another name in `tint_of`, is drawn like this. Window panes are in `painted.wesl`.

use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::painted::Painted;
use crate::area::CurrentArea;

/// What gets through where the wall is thickest, by the name of the material.
fn tint_of(name: &str) -> Option<Vec3> {
    match name {
        // Clear, for whatever is in it: `milkshakes.rs`.
        "Glass_Clear" => Some(Vec3::new(0.86, 0.91, 0.90)),
        // Old sea-blue glass.
        "Glass_Bottle" => Some(Vec3::new(0.06, 0.29, 0.68)),
        // Clear glass with kerosene behind it: "thick" is where the kerosene stands.
        "Glass_Kerosene" => Some(Vec3::new(0.90, 0.76, 0.42)),
        // The bottles of booze.py: whisky in clear glass, brown glass, green glass.
        "Glass_Whisky" => Some(Vec3::new(0.90, 0.58, 0.20)),
        "Glass_Brown" => Some(Vec3::new(0.52, 0.23, 0.08)),
        "Glass_Green" => Some(Vec3::new(0.34, 0.62, 0.30)),
        _ => None,
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Wall)]
pub(super) struct GlassMaterial {
    #[uniform(0)]
    tint: Vec4,
    #[uniform(100)]
    air: Air,
}

/// Colouring what is behind it, or shining.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Wall {
    colours: bool,
}

impl From<&GlassMaterial> for Wall {
    fn from(m: &GlassMaterial) -> Self {
        Self { colours: m.tint.w > 0.5 }
    }
}

impl Material for GlassMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/glass.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.tint.w > 0.5 { AlphaMode::Multiply } else { AlphaMode::Premultiplied }
    }

    /// Both are drawn in one place, so say which goes first.
    fn depth_bias(&self) -> f32 {
        if self.tint.w > 0.5 { -0.05 } else { 0.0 }
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

pub struct GlassPlugin;

impl Plugin for GlassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<GlassMaterial>::default())
            .add_systems(Update, (blow, tint).chain().run_if(resource_exists::<CurrentArea>));
    }
}

fn blow(
    mut commands: Commands,
    area: Res<CurrentArea>,
    mut glasses: ResMut<Assets<GlassMaterial>>,
    things: Query<(Entity, &Mesh3d, &GltfMaterialName, Option<&VisibilityRange>), Added<MeshMaterial3d<Painted>>>,
) {
    for (thing, shape, name, seen) in &things {
        let Some(tint) = tint_of(&name.0) else { continue };
        let mut layer = |colours: f32| glasses.add(GlassMaterial { tint: tint.extend(colours), air: Air::of(&area) });
        let (shine, colour) = (layer(0.0), layer(1.0));
        let within = commands.spawn((shape.clone(), MeshMaterial3d(colour), NotShadowCaster, ChildOf(thing))).id();
        // Both or neither: how far off it is drawn does not pass on to what hangs from it.
        if let Some(seen) = seen {
            commands.entity(within).insert(seen.clone());
        }
        commands.entity(thing).remove::<MeshMaterial3d<Painted>>().insert((MeshMaterial3d(shine), NotShadowCaster));
    }
}

fn tint(area: Res<CurrentArea>, now: Option<Res<Now>>, mut glasses: ResMut<Assets<GlassMaterial>>, fresh: Query<(), Added<MeshMaterial3d<GlassMaterial>>>) {
    let Some(now) = now.filter(|n| n.is_changed() || !fresh.is_empty()) else { return };
    let air = Air::at(&area, &now);
    for (_, glass) in glasses.iter_mut() {
        glass.air.turn_to(&air);
    }
}
