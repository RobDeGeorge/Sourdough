//! Places to sit: empties with `kind = "seat"` in Blender. E sits down and
//! gets up; so does walking off. Sitting is only ever looking. Code can set down
//! a [`Seat`] of its own, as on the flat rock by the pool.

use avian3d::prelude::RigidBodyDisabled;
use bevy::prelude::*;

use crate::area::CurrentArea;
use crate::interaction::{Claimed, Noticing, Somebody, faces_somebody};
use crate::messages::ToUi;
use crate::player::motion::{HALF_HEIGHT, Motion};
use crate::player::{EYE_HEIGHT, MoveMode, MoveSystems, PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// Eyes above the seat.
const SEATED: f32 = 0.74;
pub(super) const REACH: f32 = 1.15;
/// Seconds to sit down or get up.
const TAKES: f32 = 0.75;

/// Where we are going, and where we stood.
#[derive(Resource, Default)]
pub(super) struct Sitting {
    stood: Vec3,
    seat: Vec3,
    /// Which way one looks out from there.
    pub out: Vec3,
    /// 0 standing, 1 seated.
    pub down: f32,
    leaving: bool,
    /// Looking round to face out, until the player looks for themself.
    face: Option<Vec2>,
}

impl Sitting {
    /// The middle of what one sits on.
    pub fn on(&self) -> Vec3 {
        self.seat - Vec3::Y * (SEATED - EYE_HEIGHT + HALF_HEIGHT)
    }
}

/// Somewhere to sit that is set down by code: its place is the middle of the seat, and it looks the way it faces.
#[derive(Component)]
pub struct Seat {
    pub wide: f32,
    /// From how far off one can sit down: further on something deep, such as a rock.
    pub reach: f32,
}

/// A chair that came loose, and where it stood: one sits there only while it stands there.
#[derive(Component)]
pub struct Shifted(pub Vec3);

type Chairs<'w, 's> = Query<'w, 's, (&'static Shifted, &'static Transform, Has<RigidBodyDisabled>)>;

fn gone(chairs: &Chairs, seat: Vec3) -> bool {
    chairs.iter().any(|(was, at, broken)| was.0.xz().distance(seat.xz()) < 0.6 && (broken || at.translation.distance(was.0) > 0.2 || at.up().y < 0.9))
}

/// When seats say whether they want the E key.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Choosing;

pub struct SeatsPlugin;

impl Plugin for SeatsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sitting>()
            .add_systems(Update, choose.in_set(Choosing).before(Noticing).run_if(in_state(AppState::Playing)))
            .add_systems(FixedUpdate, settle.after(MoveSystems).run_if(in_state(AppState::Playing)));
    }
}

fn choose(
    time: Res<Time>,
    area: Res<CurrentArea>,
    mut intent: ResMut<PlayerIntent>,
    mut sitting: ResMut<Sitting>,
    mut claimed: ResMut<Claimed>,
    player: Single<(&Motion, &mut MoveMode)>,
    camera: Single<&Transform, With<PlayerCamera>>,
    people: Query<&GlobalTransform, With<Somebody>>,
    set_down: Query<(&GlobalTransform, &Seat)>,
    chairs: Chairs,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let (motion, mut mode) = player.into_inner();
    let now = match *mode {
        MoveMode::Sit => {
            if sitting.down > 0.9 && (intent.interact || intent.jump || intent.travel.length() > 0.3 || gone(&chairs, sitting.on())) {
                sitting.leaving = true;
            }
            if let Some(want) = sitting.face {
                // Ease round to the view, wherever we came from.
                let k = 1.0 - (-5.0 * time.delta_secs()).exp();
                let turn = (want.x - intent.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                intent.yaw += turn * k;
                intent.pitch += (want.y - intent.pitch) * k;
                if sitting.down >= 1.0 {
                    sitting.face = None;
                }
            }
            Some("seated")
        }
        // Whoever stands before a bench and looks at somebody wants to talk.
        MoveMode::Walk if motion.ground.is_some() && !faces_somebody(&area, &camera, &people) => {
            let feet = motion.feet();
            let near = area
                .layout
                .seats
                .iter()
                .filter(|s| !gone(&chairs, Vec3::from(s.pos)))
                .map(|s| (Vec3::from(s.pos), Vec3::from(s.facing), s.wide, REACH))
                .chain(set_down.iter().map(|(at, seat)| (at.translation(), at.forward().with_y(0.0).normalize_or(Vec3::NEG_Z), seat.wide, seat.reach)))
                .map(|(middle, out, wide, reach)| {
                    let along = Vec3::new(-out.z, 0.0, out.x);
                    let spot = middle + along * (feet - middle).dot(along).clamp(-wide * 0.5, wide * 0.5);
                    (spot.with_y(0.0).distance(feet.with_y(0.0)) - reach, spot, out)
                })
                .filter(|(far, spot, _)| *far < 0.0 && (spot.y - feet.y).abs() < 0.9)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let (true, Some((_, spot, out))) = (intent.interact, near) {
                *mode = MoveMode::Sit;
                *sitting = Sitting {
                    stood: motion.feet() + Vec3::Y * HALF_HEIGHT,
                    seat: spot + Vec3::Y * (SEATED - EYE_HEIGHT + HALF_HEIGHT),
                    out,
                    down: 0.0,
                    leaving: false,
                    face: Some(Vec2::new((-out.x).atan2(-out.z), -0.05)),
                };
            }
            near.map(|_| "seat")
        }
        _ => None,
    };
    claimed.0 = now.is_some();
    if *told != now {
        *told = now;
        ui.write(ToUi::Seat { state: now });
    }
}

fn settle(time: Res<Time>, mut sitting: ResMut<Sitting>, player: Single<(&mut Motion, &mut MoveMode)>) {
    let (mut motion, mut mode) = player.into_inner();
    if *mode != MoveMode::Sit {
        return;
    }
    let step = time.delta_secs() / TAKES;
    sitting.down = (sitting.down + if sitting.leaving { -step } else { step }).clamp(0.0, 1.0);
    let k = sitting.down * sitting.down * (3.0 - 2.0 * sitting.down);
    motion.pos = sitting.stood.lerp(sitting.seat, k);
    motion.vel = Vec3::ZERO;
    if sitting.leaving && sitting.down <= 0.0 {
        *mode = MoveMode::Walk;
    }
}
