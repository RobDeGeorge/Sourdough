//! Flames: a fire for every light in an area that throws embers, and a small
//! steady one on the wick of every other lamp.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::hanging::OfLamp;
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
            .add_systems(OnEnter(AppState::Building), (light_fires, light_wicks))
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
        // Tongues all round the logs, low and wide, each on its own beat.
        for (at, wide, tall, beat, bright) in [
            (Vec3::new(0.0, 0.05, 0.0), 0.95, 1.15, 0.0, 0.95),
            (Vec3::new(0.24, 0.0, 0.10), 0.62, 0.72, 7.3, 0.80),
            (Vec3::new(-0.25, 0.0, 0.06), 0.66, 0.66, 13.1, 0.80),
            (Vec3::new(0.05, 0.0, -0.25), 0.72, 0.80, 21.7, 0.75),
            (Vec3::new(-0.06, -0.02, 0.27), 0.60, 0.48, 31.9, 0.80),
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

/// A lamp flame is this big for a lamp of a hundred watts.
const WICK: Vec2 = Vec2::new(0.085, 0.135);

fn light_wicks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    area: Res<CurrentArea>,
) {
    let card = meshes.add(Rectangle::new(1.0, 1.0));
    for (i, light) in area.layout.lights.iter().enumerate().filter(|(_, l)| l.embers == 0) {
        let size = WICK * (light.watts / 100.0).clamp(0.3, 2.0).powf(0.35);
        commands.spawn((
            InArea,
            OfLamp(light.pos.into()),
            FacesYou,
            NotShadowCaster,
            Mesh3d(card.clone()),
            MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(i as f32 * 3.7, 1.0, 1.0, 0.0) })),
            Transform::from_translation(light.pos.into()).with_scale(size.extend(1.0)),
        ));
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
