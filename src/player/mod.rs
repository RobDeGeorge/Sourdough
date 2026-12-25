//! The player: what they ask for (`input`), how the body moves (`motion`), and
//! what they see (`camera`).

mod camera;
mod input;
pub mod motion;

use avian3d::prelude::*;
use bevy::prelude::*;

pub use camera::PlayerCamera;
#[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
pub use input::IntentSystems;
pub use input::PlayerIntent;

use crate::area::CurrentArea;
use crate::messages::ToGame;
use crate::state::AppState;
use motion::{Motion, Solids};

const WALK_SPEED: f32 = 4.6;
const SPRINT_SPEED: f32 = 8.4;
const FLY_SPEED: f32 = 10.5;
const FLY_FAST_SPEED: f32 = 22.0;
/// Wade in to about the waist and no further.
const WADE_DEPTH: f32 = 0.85;
/// Deeper than this, the tide brings you back to where you last stood dry.
const LOST_DEPTH: f32 = 1.6;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    Walk,
    Fly,
}

impl MoveMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "Walk",
            Self::Fly => "Free-Fly",
        }
    }
}

#[derive(Component)]
pub struct Player {
    /// Body position one fixed tick ago, for smooth drawing between ticks.
    previous: Vec3,
    /// Feet position of the last safe, dry, solid footing.
    safe_feet: Vec3,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((input::InputPlugin, camera::CameraPlugin))
            .add_systems(OnEnter(AppState::Playing), spawn_player)
            .add_systems(
                Update,
                obey_interface
                    .run_if(in_state(AppState::Playing))
                    .before(camera::CameraSystems),
            )
            .add_systems(FixedUpdate, move_player.run_if(in_state(AppState::Playing)));
    }
}

fn spawn_player(mut commands: Commands, area: Res<CurrentArea>, mut intent: ResMut<PlayerIntent>) {
    let feet = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
    let motion = Motion::standing_at(feet);
    intent.look_towards(motion.pos, area.spawn.look_at.into());
    commands.spawn((
        Name::new("Player"),
        Player { previous: motion.pos, safe_feet: feet },
        MoveMode::Walk,
        motion,
        Transform::from_translation(motion.pos),
        motion::body_collider(),
        // In the physics world so doors and triggers can notice the player, but
        // moved by `move_player` alone.
        RigidBody::Kinematic,
        CustomPositionIntegration,
    ));
}

fn move_player(
    time: Res<Time>,
    area: Res<CurrentArea>,
    mut intent: ResMut<PlayerIntent>,
    query: MoveAndSlide,
    player: Single<(Entity, &Collider, &MoveMode, &mut Player, &mut Motion, &mut Transform)>,
) {
    let (entity, shape, mode, mut player, mut motion, mut transform) = player.into_inner();
    let before = *motion;
    let jump = std::mem::take(&mut intent.jump);
    player.previous = before.pos;

    match mode {
        MoveMode::Fly => {
            let speed = if intent.sprint { FLY_FAST_SPEED } else { FLY_SPEED };
            let wish = intent.fly_direction() * speed;
            motion.pos += wish * time.delta_secs();
            motion.pos.y = motion.pos.y.clamp(area.water_level_y - 0.5, 75.0);
            motion.vel = Vec3::ZERO;
            motion.ground = None;
        }
        MoveMode::Walk => {
            let filter = SpatialQueryFilter::from_excluded_entities([entity]);
            let solids = Solids { query: &query, shape, filter: &filter };
            let speed = if intent.sprint { SPRINT_SPEED } else { WALK_SPEED };
            let wish = intent.walk_direction() * speed;
            motion::advance(&mut motion, &solids, wish, jump, time.delta());

            // The sea floor is solid, but walking stops at the waist.
            let shallowest = area.water_level_y - WADE_DEPTH;
            if before.ground.is_some()
                && motion.feet().y < shallowest
                && motion.feet().y < before.feet().y
            {
                *motion = before;
                motion.vel = Vec3::ZERO;
            }

            let b = area.bounds;
            motion.pos.x = motion.pos.x.clamp(b.min_x + 2.0, b.max_x - 2.0);
            motion.pos.z = motion.pos.z.clamp(b.min_z + 2.0, b.max_z - 2.0);

            let feet = motion.feet();
            if feet.y < area.water_level_y - LOST_DEPTH {
                *motion = Motion::standing_at(player.safe_feet + Vec3::Y * 0.05);
                player.previous = motion.pos;
            } else if motion.ground.is_some() && feet.y > area.water_level_y {
                player.safe_feet = feet;
            }
        }
    }
    transform.translation = motion.pos;
}

/// Requests from the pause menu and the page around the game.
fn obey_interface(
    mut requests: MessageReader<ToGame>,
    area: Res<CurrentArea>,
    mut intent: ResMut<PlayerIntent>,
    player: Single<(&mut Player, &mut Motion, &mut MoveMode)>,
) {
    let (mut player, mut motion, mut mode) = player.into_inner();
    let mut toggle = std::mem::take(&mut intent.toggle_mode);
    for request in requests.read() {
        match request {
            ToGame::ToggleMode => toggle = !toggle,
            ToGame::Teleport { pos, target } => {
                // A bookmark stores where the eye was.
                let eye = Vec3::from(*pos);
                *motion = Motion::standing_at(eye - Vec3::Y * camera::EYE_HEIGHT);
                *mode = MoveMode::Fly;
                intent.look_towards(eye, (*target).into());
                player.previous = motion.pos;
            }
            ToGame::ReturnToSpawn => {
                *motion = Motion::standing_at(Vec3::from(area.spawn.pos) + Vec3::Y * 0.1);
                *mode = MoveMode::Walk;
                intent.look_towards(motion.pos, area.spawn.look_at.into());
                player.previous = motion.pos;
            }
            _ => {}
        }
    }
    if toggle {
        *mode = match *mode {
            MoveMode::Walk => MoveMode::Fly,
            MoveMode::Fly => MoveMode::Walk,
        };
    }
}
