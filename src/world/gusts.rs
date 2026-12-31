//! A gust of wind from the hand of whoever reads it in the spell book (`spells.rs`): nothing flies, what stands before one is
//! flung away, a robot staggers, water sprays, and aimed at the ground close by it throws oneself up.

use avian3d::prelude::*;
use bevy::ecs::system::SystemParamValidationError;
use bevy::prelude::*;

use super::shots::FALLS;
use super::water::Sea;
use super::{Dust, Splash, Struck};
use crate::feel::Feel;
use crate::player::Player;
use crate::player::motion::{Motion, met_by_blows};
use crate::state::AppState;

/// So far it reaches, in metres, and so wide it is: the cosine of half its angle. Closer than `CLOSE` it catches everything.
const REACH: f32 = 6.0;
const WIDE: f32 = 0.80;
const CLOSE: f32 = 1.0;
/// Kilograms it flings at full speed; what is heavier goes slower.
const LIGHT: f32 = 45.0;
/// How high it throws oneself, in metres, from ground no further off than this.
const HIGH: f32 = 3.0;
const GROUND: f32 = 3.0;

/// From here, that way, so many times as strong as a click.
#[derive(Message, Clone, Copy)]
pub struct Gust {
    pub at: Vec3,
    pub way: Dir3,
    pub much: f32,
}

pub struct GustsPlugin;

impl Plugin for GustsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Gust>().add_systems(Update, blow.run_if(in_state(AppState::Playing)));
    }
}

/// How much of it reaches something that is so far from the hand: 0 beside it or beyond it.
fn part(off: Vec3, way: Vec3) -> f32 {
    let far = off.length();
    if far > REACH || far > CLOSE && off.dot(way) < WIDE * far { 0.0 } else { 1.0 - (far / REACH).powi(2) }
}

/// Metres a second up, for somebody who blows at the ground.
fn lifts(way: Vec3, ground: Option<f32>, much: f32) -> f32 {
    if way.y > -0.6 || ground.is_none_or(|far| far > GROUND) { 0.0 } else { (2.0 * FALLS * HIGH * much).sqrt() }
}

#[allow(clippy::type_complexity)]
fn blow(
    mut commands: Commands,
    mut gusts: MessageReader<Gust>,
    feel: Res<Feel>,
    (space, sea): (SpatialQuery, Result<Sea, SystemParamValidationError>),
    bodies: Query<&ColliderOf>,
    player: Single<(Entity, &mut Motion), With<Player>>,
    mut things: Query<(Entity, &RigidBody, &GlobalTransform, &ComputedMass, &mut LinearVelocity, &mut AngularVelocity), Without<RigidBodyDisabled>>,
    (mut struck, mut dusts, mut wet): (MessageWriter<Struck>, MessageWriter<Dust>, MessageWriter<Splash>),
) {
    let (me, mut motion) = player.into_inner();
    let filter = met_by_blows(me);
    for gust in gusts.read() {
        let (at, way) = (gust.at, *gust.way);
        let fast = feel.get("spells.gust", 9.0) * gust.much;
        let whose = |hit: &RayHitData| bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
        for (one, kind, place, mass, mut speed, mut spin) in &mut things {
            let off = place.translation() - at;
            let much = part(off, way);
            if !kind.is_dynamic() || much <= 0.0 {
                continue;
            }
            // Not round a corner.
            let far = off.length();
            if let Ok(there) = Dir3::new(off)
                && space.cast_ray(at, there, far, true, &filter).is_some_and(|h| whose(&h) != one && h.distance < far - 0.6)
            {
                continue;
            }
            let goes = fast * much * (LIGHT / mass.value().max(0.1)).min(1.0);
            speed.0 += (off.normalize_or(way) + way).normalize_or(way) * goes + Vec3::Y * 0.35 * goes;
            spin.0 += way.cross(Vec3::Y) * -0.5 * goes;
            commands.entity(one).remove::<Sleeping>();
        }
        let ahead = space.cast_ray(at, gust.way, REACH, true, &filter);
        if let Some(hit) = &ahead {
            struck.write(Struck { body: whose(hit), at: at + way * hit.distance, push: way * 1.1 * part(way * hit.distance, way) * gust.much });
        }
        let up = lifts(way, ahead.map(|h| h.distance), gust.much);
        if up > 0.0 {
            motion.vel.y = motion.vel.y.max(0.0).max(up);
            motion.vel -= way.with_y(0.0) * 4.0;
            motion.ground = None;
        }
        let far = ahead.map_or(REACH, |h| h.distance);
        for k in [0.12, 0.35, 0.6] {
            dusts.write(Dust { at: at + way * (far * k + 0.4), push: way * fast * 0.8, wide: 0.25 + far * k * 0.45, puffs: 5 });
        }
        // Where it meets water before anything else.
        if way.y < -0.1
            && let Some(top) = sea.as_ref().ok().and_then(|sea| sea.surface(at + way * REACH))
            && (0.0..far).contains(&((at.y - top) / -way.y))
        {
            let there = at + way * ((at.y - top) / -way.y);
            wet.write(Splash { at: there, strength: 0.8 * gust.much });
            dusts.write(Dust { at: there + Vec3::Y * 0.1, push: way.with_y(0.0) * 3.0 + Vec3::Y * 2.5, wide: 0.8, puffs: 10 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_what_is_before_the_hand_and_less_the_further_off() {
        let way = Vec3::X;
        assert_eq!((part(Vec3::X * -2.0, way), part(Vec3::Z * 3.0, way), part(Vec3::X * 7.0, way)), (0.0, 0.0, 0.0));
        assert!(part(Vec3::X, way) > part(Vec3::new(4.0, 0.0, 1.0), way) && part(Vec3::new(4.0, 0.0, 1.0), way) > 0.3);
        assert!(part(Vec3::Z * 0.5, way) > 0.9, "what is at one's feet goes too");
    }

    #[test]
    fn it_throws_one_up_only_from_the_ground() {
        let down = Vec3::new(0.3, -1.0, 0.0).normalize();
        let up = lifts(down, Some(1.7), 1.0);
        assert!((up * up / (2.0 * FALLS) - HIGH).abs() < 0.01, "{up}");
        assert_eq!((lifts(down, None, 1.0), lifts(down, Some(5.0), 1.0), lifts(Vec3::X, Some(1.0), 1.0)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn it_is_not_in_its_own_way() {
        _ = IntoSystem::into_system(blow).initialize(&mut World::new());
    }
}
