//! The view from the player's eyes.

use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::light::cluster::{ClusterConfig, ClusterZConfig};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use super::motion::{HALF_HEIGHT, Motion};
use super::{MoveMode, Player, PlayerIntent};
use crate::area::InArea;
use crate::messages::ToGame;
use crate::state::AppState;

/// Eyes above the soles.
pub const EYE_HEIGHT: f32 = 1.62;
const DEFAULT_FOV_DEG: f32 = 60.0;

#[derive(Component, Default)]
pub struct PlayerCamera {
    /// Eases the eye over steps instead of jolting up them.
    lag: f32,
    last_eye_y: Option<f32>,
    stride: f32,
    bob: f32,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraSystems;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), spawn_camera).add_systems(
            Update,
            (follow_player.run_if(in_state(AppState::Playing)), apply_fov).in_set(CameraSystems),
        );
    }
}

/// How the view is divided up to decide which lights reach which pixels.
///
/// WebGL2 has 16384 slots for the answers, and every light may need one in
/// every cell; past that, lights drop out. 960 cells always leave room for 17
/// lights in view. An area with more needs fewer cells, or fewer lights.
fn light_grid() -> ClusterConfig {
    if cfg!(target_arch = "wasm32") {
        ClusterConfig::FixedZ {
            total: 960,
            z_slices: 12,
            z_config: ClusterZConfig::default(),
            dynamic_resizing: true,
        }
    } else {
        ClusterConfig::default()
    }
}

fn spawn_camera(mut commands: Commands) {
    let camera = commands.spawn((
        InArea,
        PlayerCamera::default(),
        Camera3d::default(),
        Hdr,
        Msaa::Off,
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.15,
            low_frequency_boost: 0.45,
            low_frequency_boost_curvature: 0.9,
            high_pass_frequency: 0.85,
            ..Bloom::NATURAL
        },
        Projection::Perspective(PerspectiveProjection {
            fov: DEFAULT_FOV_DEG.to_radians(),
            near: 0.1,
            far: 650.0,
            ..default()
        }),
        DistanceFog {
            color: Color::srgba(0.18, 0.13, 0.20, 1.0),
            directional_light_color: Color::srgba(0.95, 0.68, 0.44, 0.35),
            directional_light_exponent: 10.0,
            falloff: FogFalloff::ExponentialSquared { density: 0.0054 },
        },
    )).id();
    commands.entity(camera).insert(light_grid());
}

/// Movement runs at a fixed rate; draw the body partway between the last two
/// ticks so motion is smooth at any frame rate.
fn follow_player(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    intent: Res<PlayerIntent>,
    player: Single<(&Player, &Motion, &MoveMode)>,
    camera: Single<(&mut PlayerCamera, &mut Transform)>,
) {
    let (player, motion, mode) = *player;
    let (mut camera, mut transform) = camera.into_inner();
    let dt = time.delta_secs();

    let body = player.previous.lerp(motion.pos, fixed.overstep_fraction());
    let mut eye = body + Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);

    let walking = *mode == MoveMode::Walk && motion.ground.is_some();
    let rise = camera.last_eye_y.map_or(0.0, |last| eye.y - last);
    camera.last_eye_y = Some(eye.y);
    let speed = motion.vel.with_y(0.0).length();
    // Only soften small, sudden changes: a step, not a hill or a teleport.
    if walking && rise.abs() > speed * dt * 1.2 + 0.01 && rise.abs() < 0.5 {
        camera.lag -= rise;
    }
    camera.lag *= (-14.0 * dt).exp();

    let sway = if walking && speed > 0.5 { 0.038 } else { 0.0 };
    camera.bob = camera.bob.lerp(sway, (8.0 * dt).min(1.0));
    camera.stride += dt * (3.2 + speed);
    eye.y += camera.lag + camera.stride.sin() * camera.bob;

    transform.translation = eye;
    transform.rotation = intent.look();
}

fn apply_fov(
    mut requests: MessageReader<ToGame>,
    mut projections: Query<&mut Projection, With<PlayerCamera>>,
) {
    for request in requests.read() {
        if let ToGame::Settings { fov_deg: Some(fov), .. } = request {
            for mut projection in &mut projections {
                if let Projection::Perspective(p) = &mut *projection {
                    p.fov = fov.clamp(45.0, 95.0).to_radians();
                }
            }
        }
    }
}
