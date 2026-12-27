//! The player: what they ask for (`input`), how the body moves (`motion`), and
//! what they see (`camera`).

mod arrive;
mod camera;
mod input;
pub mod motion;

use avian3d::prelude::*;
use bevy::prelude::*;

pub use camera::{CameraSystems, EYE_HEIGHT, Outlook, PlayerCamera};
pub use input::{IntentSystems, PlayerIntent};

use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi};
use crate::state::AppState;
use crate::world::tide::Tide;
use crate::world::tiles::CEILING;
use motion::{Motion, Solids};

const WALK_SPEED: f32 = 4.6;
const SPRINT_SPEED: f32 = 8.4;
const FLY_SPEED: f32 = 10.5;
const FLY_FAST_SPEED: f32 = 22.0;
/// Wade in to about the waist and no further.
const WADE_DEPTH: f32 = 0.85;
/// Stands in for the water level where there is none.
const NO_SEA: f32 = -200.0;
/// Deeper than this, the tide brings you back to where you last stood dry.
const LOST_DEPTH: f32 = 1.6;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    Walk,
    Fly,
    /// Sitting in a boat, which decides where the body is: `world/boat.rs`.
    Row,
    /// Sitting on something: `world/seats.rs`.
    Sit,
    /// In the ship, or on her ladder: `world/ship.rs`.
    Ride,
}

/// Somewhere past the edge of the area where the player was set down. They can
/// walk about near it.
#[derive(Resource, Default)]
pub struct Camp(pub Option<Vec3>);

/// How far from there, in metres.
const CAMP: f32 = 24.0;

impl MoveMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "Walk",
            Self::Fly => "Free-Fly",
            Self::Row => "Row",
            Self::Sit => "Sit",
            Self::Ride => "Ship",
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

impl Player {
    /// The middle of the numbers has moved: `world/origin.rs`.
    pub fn shift(&mut self, off: Vec3) {
        self.previous -= off;
        self.safe_feet -= off;
    }
}

/// Moves the body, once per fixed tick.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoveSystems;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Camp>()
            .add_plugins((input::InputPlugin, camera::CameraPlugin))
            .add_systems(OnEnter(AppState::Playing), spawn_player)
            .add_systems(
                Update,
                obey_interface
                    .run_if(in_state(AppState::Playing))
                    .before(camera::CameraSystems),
            )
            .add_systems(FixedUpdate, move_player.in_set(MoveSystems).run_if(in_state(AppState::Playing)));
    }
}

fn spawn_player(mut commands: Commands, area: Res<CurrentArea>, mut intent: ResMut<PlayerIntent>) {
    let feet = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
    let motion = Motion::standing_at(feet);
    intent.look_along(area.spawn.facing.into());
    commands.spawn((
        InArea,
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
    tide: Res<Tide>,
    camp: Res<Camp>,
    mut intent: ResMut<PlayerIntent>,
    query: MoveAndSlide,
    player: Single<(Entity, &Collider, &MoveMode, &mut Player, &mut Motion, &mut Transform)>,
) {
    let (entity, shape, mode, mut player, mut motion, mut transform) = player.into_inner();
    // With no sea, only a fall out of the world counts as lost.
    let sea = tide.level(&area).unwrap_or(NO_SEA);
    let before = *motion;
    let jump = std::mem::take(&mut intent.jump);
    player.previous = before.pos;

    match mode {
        MoveMode::Row | MoveMode::Sit | MoveMode::Ride => {}
        MoveMode::Fly => {
            let speed = if intent.sprint { FLY_FAST_SPEED } else { FLY_SPEED };
            let wish = intent.fly_direction() * speed * intent.pace;
            motion.pos += wish * time.delta_secs();
            motion.pos.y = motion.pos.y.clamp(sea - 0.5, if area.def.tiles { CEILING } else { 75.0 });
            motion.vel = Vec3::ZERO;
            motion.ground = None;
        }
        MoveMode::Walk => {
            let filter = SpatialQueryFilter::from_excluded_entities([entity]).with_mask(!motion::LOOSE);
            let solids = Solids { query: &query, shape, filter: &filter };
            let speed = if intent.sprint { SPRINT_SPEED } else { WALK_SPEED };
            let wish = intent.walk_direction() * speed * intent.pace;
            motion::advance(&mut motion, &solids, wish, jump, time.delta());

            // The sea floor is solid, but walking stops at the waist.
            let shallowest = sea - WADE_DEPTH;
            if before.ground.is_some()
                && motion.feet().y < shallowest
                && motion.feet().y < before.feet().y
            {
                *motion = before;
                motion.vel = Vec3::ZERO;
            }

            let b = area.layout.bounds;
            let edge = area.def.edge_margin;
            let inside = Vec3::new(motion.pos.x.clamp(b.min_x + edge, b.max_x - edge), motion.pos.y, motion.pos.z.clamp(b.min_z + edge, b.max_z - edge));
            motion.pos = match camp.0 {
                Some(camp) if inside != motion.pos => {
                    let out = (motion.pos - camp).with_y(0.0);
                    let kept = camp.with_y(motion.pos.y) + out.clamp_length_max(CAMP);
                    // Whichever is nearer: home, or the ship.
                    if kept.distance(motion.pos) < inside.distance(motion.pos) { kept } else { inside }
                }
                _ => inside,
            };

            let feet = motion.feet();
            if feet.y < sea - LOST_DEPTH {
                // The tide may have covered it since.
                if player.safe_feet.y < sea - WADE_DEPTH {
                    player.safe_feet = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
                }
                *motion = Motion::standing_at(player.safe_feet + Vec3::Y * 0.05);
                player.previous = motion.pos;
            } else if motion.ground.is_some() && feet.y > sea {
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
    tide: Res<Tide>,
    space: SpatialQuery,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    mut intent: ResMut<PlayerIntent>,
    player: Single<(Entity, &mut Player, &mut Motion, &mut MoveMode)>,
    mut ui: MessageWriter<ToUi>,
) {
    let (me, mut player, mut motion, mut mode) = player.into_inner();
    let mut toggle = std::mem::take(&mut intent.toggle_mode);
    for request in requests.read() {
        match request {
            ToGame::ToggleMode => toggle = !toggle,
            // Out of a boat or the ship you step with E, or fly.
            ToGame::Mode { fly: false } if matches!(*mode, MoveMode::Row | MoveMode::Ride) => {}
            ToGame::Mode { fly } => *mode = if *fly { MoveMode::Fly } else { MoveMode::Walk },
            ToGame::Teleport { pos, target, walk } => {
                // A bookmark stores where the eye was.
                let eye = Vec3::from(*pos);
                *motion = Motion::standing_at(eye - Vec3::Y * camera::EYE_HEIGHT);
                *mode = if *walk { MoveMode::Walk } else { MoveMode::Fly };
                intent.look_towards(eye, (*target).into());
                player.previous = motion.pos;
            }
            ToGame::Stand { x, z, look } => {
                let (b, edge) = (area.layout.bounds, area.def.edge_margin);
                let (in_x, in_z) = (x.clamp(b.min_x + edge, b.max_x - edge), z.clamp(b.min_z + edge, b.max_z - edge));
                let sea = tide.level(&area).unwrap_or(NO_SEA);
                // What is solid is a part of the thing that has the name.
                let land = |part: Entity| parents.get(part).ok().and_then(|p: &ChildOf| names.get(p.parent()).ok()).is_some_and(|n| n.as_str() == "Ground");
                let Some(feet) = arrive::stand(&space, &land, me, in_x, in_z, sea - WADE_DEPTH + 0.1) else {
                    ui.write(ToUi::Answer { text: format!("There is nowhere to stand near {in_x:.1} {in_z:.1}."), ok: false });
                    continue;
                };
                *motion = Motion::standing_at(feet + Vec3::Y * 0.05);
                *mode = MoveMode::Walk;
                if let Some(look) = look {
                    intent.look_along((*look).into());
                }
                player.previous = motion.pos;
                let edge = if (in_x, in_z) == (*x, *z) { "" } else { " That is as far as the world goes." };
                ui.write(ToUi::Answer { text: format!("At {:.1} {:.1}, height {:.1}.{edge}", feet.x, feet.z, feet.y), ok: true });
            }
            ToGame::ReturnToSpawn => {
                *motion = Motion::standing_at(Vec3::from(area.spawn.pos) + Vec3::Y * 0.1);
                *mode = MoveMode::Walk;
                intent.look_along(area.spawn.facing.into());
                player.previous = motion.pos;
            }
            _ => {}
        }
    }
    if toggle {
        *mode = match *mode {
            MoveMode::Walk | MoveMode::Row | MoveMode::Sit | MoveMode::Ride => MoveMode::Fly,
            MoveMode::Fly => MoveMode::Walk,
        };
    }
}
