//! Flames, for every light in an area that throws embers.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct FireMaterial {
    #[uniform(0)]
    fire: Vec4,
}

impl Material for FireMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/fire.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

/// Turns about its upright axis to face the viewer.
#[derive(Component)]
struct FacesYou;

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<FireMaterial>::default())
            .add_systems(OnEnter(AppState::Building), light_fires)
            .add_systems(PostUpdate, face_viewer.before(TransformSystems::Propagate));
    }
}

/// The flame's root sits this far under the light it belongs to.
const BELOW_LIGHT: f32 = 0.34;

fn light_fires(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    area: Res<CurrentArea>,
) {
    let card = meshes.add(Rectangle::new(1.0, 1.0));
    for light in area.layout.lights.iter().filter(|l| l.embers > 0) {
        let root = Vec3::from(light.pos) - Vec3::Y * BELOW_LIGHT;
        // One tall flame and two small ones around it, each on its own beat.
        for (at, wide, tall, beat, bright) in [
            (Vec3::ZERO, 0.95, 1.25, 0.0, 1.0),
            (Vec3::new(0.17, 0.0, 0.10), 0.62, 0.78, 7.3, 0.85),
            (Vec3::new(-0.16, 0.0, 0.08), 0.58, 0.70, 13.1, 0.85),
        ] {
            commands.spawn((
                InArea,
                FacesYou,
                NotShadowCaster,
                Mesh3d(card.clone()),
                MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(beat, bright, 0.0, 0.0) })),
                Transform::from_translation(root + at + Vec3::Y * tall * 0.5)
                    .with_scale(Vec3::new(wide, tall, 1.0)),
            ));
        }
    }
}

fn face_viewer(
    camera: Query<&Transform, (With<PlayerCamera>, Without<FacesYou>)>,
    mut cards: Query<&mut Transform, With<FacesYou>>,
) {
    let Ok(camera) = camera.single() else { return };
    for mut card in &mut cards {
        let to = camera.translation - card.translation;
        card.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
    }
}
