//! The skin of whoever stands on the character page, lit as skin is in the game (`skin.wesl`), not as a painted board.
//! Whoever puts a piece of skin there gives it `SkinOf` in place of a material; it gets its own from here.

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use crate::switches::Switches;

type Flesh = ExtendedMaterial<StandardMaterial, Lit>;

/// Matches `says` in assets/shaders/page_skin.wesl: with the new light, whether it is an eye, and whether it is hair.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Lights)]
struct Lit {
    #[uniform(100)]
    says: Vec4,
}

/// Whether this is the second round of single strands: `LIGHTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
struct Lights(u32);

impl From<&Lit> for Lights {
    fn from(lit: &Lit) -> Self {
        Self(u32::from(lit.says.w == LIGHTS))
    }
}

/// How sleek single strands are, and with that which round this is: first only how near they are, then light for the nearest.
pub(super) const NEAR: f32 = 2.0;
pub(super) const LIGHTS: f32 = 1.0;

impl MaterialExtension for Lit {
    fn specialize(_: &MaterialExtensionPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.0 == 1 && let Some(depth) = &mut descriptor.depth_stencil {
            (depth.depth_compare, depth.depth_write_enabled) = (Some(CompareFunction::Equal), Some(false));
        }
        Ok(())
    }

    fn vertex_shader() -> ShaderRef {
        "shaders/page_skin.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/page_skin.wesl".into()
    }
}

/// The paint this piece of skin has by itself: its colours, its relief, where it shines.
#[derive(Component)]
pub(super) struct SkinOf(pub Handle<StandardMaterial>);

/// An eyeball among them: brow, nose and cheek stand round it and keep light off.
#[derive(Component)]
pub(super) struct InSocket;

/// Hair among them, cut from a picture of strands: `hair.wesl`. Says whether the roots are at the top of that picture, and
/// for single strands without a picture, which `page_skin.wesl` turns toward the eye, the round: `NEAR` or `LIGHTS`; 0 for others.
#[derive(Component)]
pub(super) struct Grows(pub bool, pub f32);

pub(super) struct FleshPlugin;

impl Plugin for FleshPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<Flesh>::default()).add_systems(PostUpdate, wear);
    }
}

fn wear(
    mut commands: Commands,
    switches: Res<Switches>,
    skins: Query<(Entity, &SkinOf, Option<&MeshMaterial3d<Flesh>>, (Has<InSocket>, Option<&Grows>))>,
    paints: Res<Assets<StandardMaterial>>,
    mut changed: MessageReader<AssetEvent<StandardMaterial>>,
    mut flesh: ResMut<Assets<Flesh>>,
    mut was: Local<(bool, bool)>,
) {
    let on = (switches.on("new_skin"), switches.on("new_hair"));
    let turned = *was != on;
    *was = on;
    let new: Vec<_> = changed.read().filter_map(|e| if let AssetEvent::Modified { id } = e { Some(*id) } else { None }).collect();
    for (piece, of, has, (eye, hair)) in &skins {
        if has.is_some() && !turned && !new.contains(&of.0.id()) {
            continue;
        }
        let Some(mut base) = paints.get(&of.0).cloned() else { continue };
        // The blue of that picture is how strong skin shines; the shader takes it from where metal would be.
        base.metallic = if base.metallic_roughness_texture.is_some() { 1.0 } else { 0.0 };
        if hair.is_some_and(|h| h.1 == LIGHTS) {
            // Nothing of it is seen through, but so it comes after everything that says how near it is.
            base.alpha_mode = AlphaMode::Blend;
        }
        let made = Flesh { base, extension: Lit { says: Vec4::new(f32::from(if hair.is_some() { on.1 } else { on.0 }), f32::from(eye), hair.map_or(0.0, |h| if h.0 { 2.0 } else { 1.0 }), hair.map_or(0.0, |h| h.1)) } };
        match has {
            Some(own) => _ = flesh.insert(own.id(), made),
            None => _ = commands.entity(piece).insert(MeshMaterial3d(flesh.add(made))),
        }
    }
}
