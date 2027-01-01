//! Places to sit: empties with `kind = "seat"` in Blender. E sits down and
//! gets up; so does walking off. Sitting is only ever looking. Code can set down
//! a [`Seat`] of its own, as on the flat rock by the pool.

use avian3d::prelude::{LayerMask, RigidBodyDisabled, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use crate::area::CurrentArea;
use crate::interaction::{Claimed, Noticing, Somebody, faces_somebody};
use crate::messages::ToUi;
use crate::player::motion::{HALF_HEIGHT, MOVABLE, Motion};
use crate::switches::Switches;
use crate::player::{EYE_HEIGHT, MoveMode, MoveSystems, PlayerCamera, PlayerIntent};

/// Eyes above the seat.
const SEATED: f32 = 0.74;
pub(super) const REACH: f32 = 1.15;
/// Seconds to sit down or get up; whoever walks off is quicker about it. The first is how it was, with the switch `sits_slowly` off.
const TAKES: [f32; 2] = [0.75, 1.5];
const HURRIES: f32 = 1.5;
/// One sits down from here, before the middle of the seat: over one's own feet.
const BEFORE: f32 = 0.48;
/// The step there: near enough, at this share of full speed, and for no longer than this if something is in the way.
const NEAR: f32 = 0.12;
const STEPS: f32 = 0.45;
const PATIENCE: f32 = 0.8;
/// Carried further off than this meanwhile, one has nothing to do with that seat any more.
const GONE: f32 = 2.0;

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
    /// As people do, or in the quick old way: by the switch as it was when one sat down.
    pub slowly: bool,
    /// The keys one walked up with are let go: from now on walking means getting up.
    rests: bool,
    /// On the way to a seat: its middle, which way it looks, and for how long already.
    comes: Option<(Vec3, Vec3, f32)>,
    /// Looking round to face out, until the player looks for themself.
    face: Option<Vec2>,
}

impl Sitting {
    fn begins(motion: &Motion, spot: Vec3, out: Vec3, slowly: bool) -> Self {
        Self {
            stood: motion.feet() + Vec3::Y * HALF_HEIGHT,
            seat: spot + Vec3::Y * (SEATED - EYE_HEIGHT + HALF_HEIGHT),
            out,
            down: 0.0,
            leaving: false,
            slowly,
            rests: false,
            comes: None,
            face: Some(Vec2::new((-out.x).atan2(-out.z), -0.05)),
        }
    }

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
            .add_systems(PreUpdate, come.after(super::ship::Tapping).in_set(crate::state::Playing))
            .add_systems(Update, choose.in_set(Choosing).before(Noticing).in_set(crate::state::Playing))
            .add_systems(FixedUpdate, settle.after(MoveSystems).in_set(crate::state::Playing));
    }
}

/// How far it is to where one sits down, on the level.
fn step_to(spot: Vec3, out: Vec3, feet: Vec3) -> Vec3 {
    (spot + out * BEFORE - feet).with_y(0.0)
}

/// Whoever was still walking as they asked may hold that key: they are led all the same. Another key, or the same one anew, and they
/// have thought better of it.
pub(super) fn thinks_better(held: &mut Vec3, travel: Vec3, since: f32) -> bool {
    if since == 0.0 {
        *held = travel;
    }
    if travel == Vec3::ZERO {
        *held = Vec3::ZERO;
    }
    travel.distance(*held) > 0.3
}

/// Whoever wants to sit down goes to stand before the seat first. Their own keys come first.
fn come(time: Res<Time>, mut intent: ResMut<PlayerIntent>, mut sitting: ResMut<Sitting>, player: Single<(&Motion, &MoveMode)>, mut held: Local<Vec3>) {
    let Some((spot, out, since)) = sitting.comes else { return };
    let to = step_to(spot, out, player.0.feet());
    let gone = to.length() > GONE || (spot.y - player.0.feet().y).abs() > GONE;
    if *player.1 != MoveMode::Walk || gone || since > PATIENCE + 0.3 || thinks_better(&mut held, intent.travel, since) {
        sitting.comes = None;
        return;
    }
    sitting.comes = Some((spot, out, since + time.delta_secs()));
    let way = Quat::from_rotation_y(-intent.yaw) * (to / 0.25).clamp_length_max(1.0) * STEPS;
    intent.travel = Vec3::new(way.x, 0.0, -way.z);
}

fn choose(
    time: Res<Time>,
    area: Res<CurrentArea>,
    mut intent: ResMut<PlayerIntent>,
    mut sitting: ResMut<Sitting>,
    mut claimed: ResMut<Claimed>,
    player: Single<(Entity, &Motion, &mut MoveMode)>,
    camera: Single<&Transform, With<PlayerCamera>>,
    people: Query<&GlobalTransform, With<Somebody>>,
    set_down: Query<(&GlobalTransform, &Seat)>,
    chairs: Chairs,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
    switches: Res<Switches>,
    space: SpatialQuery,
    doors: Query<(&super::doors::Door, &GlobalTransform)>,
) {
    let slowly = switches.on("sits_slowly");
    let (me, motion, mut mode) = player.into_inner();
    let now = match *mode {
        MoveMode::Sit => {
            sitting.rests |= intent.travel == Vec3::ZERO;
            if sitting.down > 0.9 && (intent.interact || intent.jump || sitting.rests && intent.travel.length() > 0.3 || gone(&chairs, sitting.on())) {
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
                .min_by(|a, b| a.0.total_cmp(&b.0))
                // Beside the front door stands a bench.
                .filter(|(_, spot, _)| !super::doors::rather_than(&camera, *spot, doors.iter().map(|(d, at)| d.middle(at.translation()))));
            if let Some((spot, out, since)) = sitting.comes {
                let far = step_to(spot, out, feet).length();
                if far > GONE {
                    sitting.comes = None;
                } else if since > PATIENCE || far < NEAR {
                    *mode = MoveMode::Sit;
                    *sitting = Sitting::begins(motion, spot, out, slowly);
                }
            } else if let (true, Some((_, spot, out))) = (intent.interact, near) {
                // From behind it, or from beside a deep one, there is no step to take; nor where there is no ground to step on, as at the end
                // of the dock.
                let before = (spot + out * BEFORE).with_y(feet.y + 0.5);
                let ground = || space.cast_ray(before, Dir3::NEG_Y, 0.85, true, &SpatialQueryFilter::from_mask(MOVABLE | LayerMask::DEFAULT).with_excluded_entities([me])).is_some();
                if slowly && (feet - spot).dot(out) > 0.05 && step_to(spot, out, feet).length() > NEAR && ground() {
                    sitting.comes = Some((spot, out, 0.0));
                } else {
                    *mode = MoveMode::Sit;
                    *sitting = Sitting::begins(motion, spot, out, slowly);
                }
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

fn settle(time: Res<Time>, intent: Res<PlayerIntent>, mut sitting: ResMut<Sitting>, player: Single<(&mut Motion, &mut MoveMode)>) {
    let (mut motion, mut mode) = player.into_inner();
    if *mode != MoveMode::Sit {
        return;
    }
    let hurries = if sitting.slowly && sitting.leaving && intent.travel.length() > 0.3 { HURRIES } else { 1.0 };
    let step = time.delta_secs() * hurries / TAKES[sitting.slowly as usize];
    sitting.down = (sitting.down + if sitting.leaving { -step } else { step }).clamp(0.0, 1.0);
    motion.pos = if sitting.slowly {
        super::postures::eyes_go(sitting.stood, sitting.seat, sitting.out, sitting.down)
    } else {
        sitting.stood.lerp(sitting.seat, sitting.down * sitting.down * (3.0 - 2.0 * sitting.down))
    };
    motion.vel = Vec3::ZERO;
    if sitting.leaving && sitting.down <= 0.0 {
        *mode = MoveMode::Walk;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_still_held_is_no_second_thought() {
        let (mut held, on) = (Vec3::ZERO, Vec3::Z);
        assert!(!thinks_better(&mut held, on, 0.0));
        assert!(!thinks_better(&mut held, on, 0.1));
        assert!(!thinks_better(&mut held, Vec3::ZERO, 0.2));
        assert!(thinks_better(&mut held, on, 0.3), "pressed anew");
        assert!(!thinks_better(&mut held, on, 0.0));
        assert!(thinks_better(&mut held, -on, 0.1), "back again");
        assert!(!thinks_better(&mut held, Vec3::ZERO, 0.0));
        assert!(thinks_better(&mut held, on, 0.1), "set out");
    }
}
