//! In deep water the body floats with the eyes just clear of the surface, and
//! swims: level while you look ahead, down when you look down, wherever you
//! look once under, though a body that swims level comes up again slowly. Nothing here can drown anybody. Out again by the beach, or
//! with Space at anything low enough to pull yourself up on.

use avian3d::math::*;
use bevy::prelude::*;
use std::time::Duration;

use super::PlayerIntent;
use super::camera::EYE_HEIGHT;
use super::motion::{self, HALF_HEIGHT, Motion, Solids};

const SPEED: f32 = 1.9;
const FAST: f32 = 3.2;
/// Water stops you sooner than air and lets you go sooner than ground.
const PULL: f32 = 8.0;
/// How far the eyes are out of the water when you float.
const CLEAR: f32 = 0.14;
/// The feet hang this far down.
const HANG: f32 = EYE_HEIGHT - CLEAR;
/// Deeper than this you swim; with ground underfoot shallower than the second,
/// you stand up. Apart, so that a wave does not change it twice a second.
const DEEP: f32 = 1.42;
const STANDS: f32 = 1.34;
/// Looking down further than this, forward is down.
const DIVES: f32 = -0.45;
/// Looking no further down than this, a body under water comes up by itself, this fast.
const LEVEL: f32 = -0.12;
const RISES: f32 = 0.4;
/// How high above the water you can reach to pull yourself out.
const PULLS_UP: f32 = 1.75;
/// Seconds. Nearly three metres from the water to the planks of a dock.
const CLIMB: f32 = 1.7;
/// Metres a second at which the way up follows what floats: more than a wave lifts it.
const FOLLOWS: f32 = 2.5;
/// Seconds for which a press of Space still counts: under a crest, or in a trough, there is nothing to take hold of yet.
const WAITS: f32 = 1.6;

/// What the body does with the water.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub enum Swim {
    #[default]
    No,
    /// `under`: the eyes are below the surface. `ledge`: something to climb here. `asked`: seconds for which one still wants out.
    Yes { under: bool, ledge: bool, asked: f32 },
    /// Pulling yourself out, from here, back to where nothing hangs over you, to there; 0 to 1.
    Climbing { from: Vec3, clear: Vec3, to: Vec3, done: f32 },
}

impl Swim {
    /// For the hints on the page.
    pub fn says(&self) -> Option<&'static str> {
        match self {
            Self::Yes { ledge: true, .. } => Some("ledge"),
            Self::Yes { under: true, .. } => Some("under"),
            Self::Yes { .. } => Some("swimming"),
            _ => None,
        }
    }
}

/// How much slower legs are in water this deep.
pub fn wading(deep: f32) -> f32 {
    let k = ((deep - 0.25) / 1.0).clamp(0.0, 1.0);
    1.0 - 0.58 * k * k * (3.0 - 2.0 * k)
}

/// How much of the water's own pace a body on its legs is given: ankle deep nothing, to the waist about half.
pub fn pushed(deep: f32) -> f32 {
    let k = ((deep - 0.12) / 0.8).clamp(0.0, 1.0);
    0.5 * k * k * (3.0 - 2.0 * k)
}

/// One tick. `flow` is how the water itself moves, `surface` is the height of the water here. False when the water
/// has no part in it, and the body walks.
pub fn advance(m: &mut Motion, swim: &mut Swim, solids: &Solids, intent: &PlayerIntent, jump: bool, surface: Option<f32>, flow: Vec3, dt: Duration) -> bool {
    let secs = dt.as_secs_f32();
    if let Swim::Climbing { from, clear, to, done } = swim {
        *done = (*done + secs / (CLIMB + 0.4 * from.distance(*clear))).min(1.0);
        // What floats goes up and down meanwhile, and one arrives where its top is then: not in it, and not above it.
        let top = to.y - HALF_HEIGHT - 0.03;
        let over = to.with_y(top + 0.6);
        if let Some(hit) = solids.query.spatial_query.cast_ray(over.real(), Dir3::NEG_Y, 1.2, true, solids.filter)
            && hit.distance > 0.01
        {
            to.y += (over.y - hit.distance.f32() - top).clamp(-FOLLOWS * secs, FOLLOWS * secs);
        }
        // Off from under the edge, up, then over it.
        let ease = |t: f32| t.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
        let (off, up, over) = (ease(*done / 0.3), ease((*done - 0.12) / 0.58), ease((*done - 0.6) / 0.4));
        m.pos = from.lerp(*clear, off).lerp(*to, over).with_y(from.y + (to.y - from.y) * up);
        m.vel = Vec3::ZERO;
        m.ground = None;
        if *done >= 1.0 {
            *swim = Swim::No;
        }
        return true;
    }
    let Some(surface) = surface else {
        *swim = Swim::No;
        return false;
    };
    let deep = surface - m.feet().y;
    if *swim == Swim::No && deep < DEEP {
        return false;
    }
    let floats = surface - HANG + HALF_HEIGHT;
    let under = m.pos.y + EYE_HEIGHT - HALF_HEIGHT < surface - 0.05;

    let ahead = Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z;
    // Only from the top: from below, first come up.
    let ledge = if m.pos.y > floats - 0.35 { shelf(m.pos, ahead, surface, solids) } else { None };
    // Whoever goes down has thought better of it.
    let down = intent.travel.y < -0.1 || (intent.pitch < DIVES && intent.travel.z > 0.1);
    let asked = match *swim {
        _ if down => 0.0,
        _ if jump => WAITS,
        Swim::Yes { asked, .. } => (asked - secs).max(0.0),
        _ => 0.0,
    };
    if let (true, Some((clear, to))) = (jump || asked > 0.0, ledge) {
        *swim = Swim::Climbing { from: m.pos, clear, to, done: 0.0 };
        return true;
    }

    let diving = under || down;
    let speed = if intent.sprint { FAST } else { SPEED } * intent.pace;
    let mut want = if diving { intent.fly_direction() } else { intent.walk_direction() } * speed;
    let going_down = want.y < -0.5;
    let above = m.pos.y - floats;
    let on_top = above > -0.30 && want.y > -0.2;
    if on_top {
        // On top: up and down with the waves.
        want.y = (-above * 5.0).clamp(-3.0, 1.6);
    } else {
        if want.length() < 0.1 {
            want.y = 0.35;
        } else if intent.pitch > LEVEL && intent.travel.y > -0.1 {
            // Whoever jumped in and swims straight on would stay down there otherwise.
            want.y = want.y.max(RISES);
        }
        if asked > 0.0 {
            want.y = want.y.max(SPEED);
        }
        // Nobody leaps out like a dolphin.
        want.y = want.y.min(-above * 4.0);
    }
    let vel = m.vel.move_towards(want + flow.with_y(0.0), PULL * secs);
    let (mut pos, mut got) = solids.slide(m.pos, vel, dt, false);
    // The side of a boat leans out: who swims on against it would be led down along it, and under her.
    // On top it only stops one, or leads along it, and keeps one a little off.
    let into = (vel - got).with_y(0.0).normalize_or_zero();
    if on_top && into != Vec3::ZERO && pos.y < m.pos.y + vel.y.min(0.0) * secs - 1e-4 {
        let along = vel.with_y(0.0) - into * vel.with_y(0.0).dot(into).max(0.0);
        (pos, got) = solids.slide(m.pos, along - into * 0.3 + Vec3::Y * vel.y, dt, false);
    }
    m.pos = pos;
    m.vel = got;
    m.ground = None;

    // Ground under the feet, and shallow enough to stand.
    if !going_down
        && let Some((drop, normal)) = solids.ground_below(m.pos, 0.12)
        && surface - (m.feet().y - drop) < STANDS
    {
        m.pos.y -= drop;
        m.vel.y = 0.0;
        m.ground = Some(normal);
        *swim = Swim::No;
        return true;
    }
    *swim = Swim::Yes { under: m.pos.y + EYE_HEIGHT - HALF_HEIGHT < surface - 0.05, ledge: ledge.is_some(), asked };
    true
}

/// Something ahead to pull yourself up on: where to push back to first, and where the
/// middle of the body would stand, with room for it and for the way there.
fn shelf(from: Vec3, ahead: Vec3, surface: f32, solids: &Solids) -> Option<(Vec3, Vec3)> {
    let space = &solids.query.spatial_query;
    let still = solids.filter;
    let free = |at: Vec3| space.shape_intersections(solids.shape, at.real(), Quat::IDENTITY, still).is_empty();
    // The rail of a boat is no wider than a hand, and right overhead where her side leans out.
    [0.35, 0.55, 0.85, 1.15, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30, 0.40, 0.45, 0.50, 0.60, 0.70].into_iter().find_map(|out| {
        let over = (from + ahead * out).with_y(surface + PULLS_UP + 0.3);
        let hit = space.cast_ray(over.real(), Dir3::NEG_Y, (PULLS_UP + 0.2).real(), true, still)?;
        let top = over.y - hit.distance.f32();
        if hit.distance.f32() < 0.02 || !motion::walkable(hit.normal.f32()) {
            return None;
        }
        // Standing back from the edge a little.
        let stands = (from + ahead * (out + 0.18)).with_y(top + HALF_HEIGHT + 0.03);
        let rises = stands.y - from.y;
        if rises <= 0.2 || !free(stands) {
            return None;
        }
        // A dock stands on legs, and who swims up to it is under its edge.
        [0.0, 0.25, 0.5, 0.75, 1.0, 1.2].into_iter().find_map(|back| {
            let clear = from - ahead * back;
            let way = (back == 0.0 || solids.clearance(from, -ahead, back) > back - 0.03)
                && solids.clearance(clear, Vec3::Y, rises) > rises - 0.05
                && [0.25, 0.5, 0.75].into_iter().all(|k| free(clear.lerp(stands, k).with_y(stands.y)));
            way.then_some((clear, stands))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::motion::tests::{TICK, block, ramp, world};
    use super::*;
    use avian3d::prelude::*;
    use bevy::ecs::system::RunSystemOnce;

    /// Some seconds in a sea that stands three metres over the floor.
    fn swim_for(app: &mut App, feet: Vec3, seconds: f32, ask: impl Fn(f32, &mut PlayerIntent) -> bool + Send + Sync + 'static) -> Vec<(Motion, Swim)> {
        swim_in(app, |_| 3.0, feet, seconds, ask)
    }

    /// The same where the sea goes up and down.
    fn swim_in(app: &mut App, sea: impl Fn(f32) -> f32 + Send + Sync + 'static, feet: Vec3, seconds: f32, ask: impl Fn(f32, &mut PlayerIntent) -> bool + Send + Sync + 'static) -> Vec<(Motion, Swim)> {
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let (mut m, mut swim) = (Motion::standing_at(feet), Swim::No);
                (0..(seconds / TICK.as_secs_f32()) as usize)
                    .map(|i| {
                        let mut intent = PlayerIntent::default();
                        // Towards +X.
                        intent.yaw = -std::f32::consts::FRAC_PI_2;
                        let jump = ask(i as f32 * TICK.as_secs_f32(), &mut intent);
                        if !advance(&mut m, &mut swim, &solids, &intent, jump, Some(sea(i as f32 * TICK.as_secs_f32())), Vec3::ZERO, TICK) {
                            motion::advance(&mut m, &solids, intent.walk_direction() * 4.0, jump, TICK);
                        }
                        (m, swim)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    fn eyes(m: &Motion) -> f32 {
        m.feet().y + EYE_HEIGHT
    }

    #[test]
    fn falls_in_and_comes_up_to_float() {
        let path = swim_for(&mut world([]), Vec3::Y * 5.0, 8.0, |_, _| false);
        assert!(path.iter().any(|(m, _)| eyes(m) < 2.9), "went under");
        let (last, swim) = path.last().unwrap();
        assert!((eyes(last) - 3.0 - CLEAR).abs() < 0.03, "eyes at {}", eyes(last));
        assert_eq!(*swim, Swim::Yes { under: false, ledge: false, asked: 0.0 });
    }

    #[test]
    fn dives_looking_down_and_never_leaps_out() {
        let path = swim_for(&mut world([]), Vec3::Y * 1.5, 9.0, |t, i| {
            i.travel.z = 1.0;
            i.pitch = if t < 2.0 { -1.0 } else { 1.2 };
            i.sprint = true;
            false
        });
        assert!(path.iter().any(|(m, s)| m.feet().y < 0.4 && matches!(s, Swim::Yes { under: true, .. })));
        assert!(path.iter().all(|(m, _)| eyes(m) < 3.45), "leapt out");
        assert!(eyes(&path.last().unwrap().0) > 3.0);
    }

    #[test]
    fn walks_out_up_a_beach() {
        let path = swim_for(&mut world([ramp(20.0)]), Vec3::new(-4.0, 1.5, 0.0), 12.0, |_, i| {
            i.travel.z = 1.0;
            false
        });
        // Beyond the top of the ramp there is water again.
        assert!(path.iter().any(|(m, swim)| m.feet().y > 3.2 && m.ground.is_some() && *swim == Swim::No), "never came out");
    }

    #[test]
    fn climbs_a_dock_but_not_a_wall() {
        for (top, gets_out) in [(4.1, true), (6.5, false)] {
            let dock = block(Vec3::new(4.0, top, 8.0), Vec3::new(4.0, top / 2.0, 0.0));
            let path = swim_for(&mut world([dock]), Vec3::new(0.0, 1.5, 0.0), 7.0, |t, i| {
                i.travel.z = if t < 3.0 { 1.0 } else { 0.0 };
                (3.5..3.52).contains(&t)
            });
            let last = path.last().unwrap().0;
            assert_eq!(last.feet().y > top - 0.05 && last.ground.is_some(), gets_out, "top {top}: feet at {}", last.feet());
        }
    }

    #[test]
    fn one_press_of_space_gets_out_at_a_dock_in_any_part_of_a_wave() {
        // Out of reach in a trough, and at a crest the water stands over one's head.
        let sea = |t: f32| 3.0 + 0.7 * (t * std::f32::consts::TAU / 2.2).sin();
        let failed: Vec<usize> = (0..40)
            .filter(|n| {
                let dock = block(Vec3::new(4.0, 4.4, 8.0), Vec3::new(4.0, 2.2, 0.0));
                let press = 4.0 + *n as f32 * 2.2 / 40.0;
                let path = swim_in(&mut world([dock]), sea, Vec3::new(0.0, 1.5, 0.0), 10.0, move |t, i| {
                    i.travel.z = if t < 3.0 { 1.0 } else { 0.0 };
                    (press..press + TICK.as_secs_f32()).contains(&t)
                });
                path.last().unwrap().0.feet().y < 4.35
            })
            .collect();
        assert!(failed.is_empty(), "{} of 40 stay in the water: {failed:?}", failed.len());
    }

    #[test]
    fn space_far_from_anything_is_soon_forgotten() {
        let dock = block(Vec3::new(4.0, 4.1, 8.0), Vec3::new(12.0, 2.05, 0.0));
        let path = swim_for(&mut world([dock]), Vec3::new(0.0, 1.5, 0.0), 10.0, |t, i| {
            i.travel.z = if t > 2.0 { 1.0 } else { 0.0 };
            (1.0..1.02).contains(&t)
        });
        let last = path.last().unwrap();
        assert!(last.0.pos.x > 9.0 && matches!(last.1, Swim::Yes { ledge: true, .. }), "at {} {:?}", last.0.pos, last.1);
    }

    #[test]
    fn climbs_out_from_under_the_edge_of_a_dock_on_legs() {
        // Planks from x 2 on, clear of the water, and a leg a little further in.
        let planks = block(Vec3::new(4.0, 0.2, 8.0), Vec3::new(4.0, 4.0, 0.0));
        let leg = block(Vec3::new(0.3, 4.0, 8.0), Vec3::new(2.5, 2.0, 0.0));
        let path = swim_for(&mut world([planks, leg]), Vec3::new(0.0, 1.5, 0.0), 7.0, |t, i| {
            i.travel.z = if t < 3.0 { 1.0 } else { 0.0 };
            (3.5..3.52).contains(&t)
        });
        assert!(path.iter().any(|(m, _)| m.pos.x > 1.9), "it never got under the edge");
        let last = path.last().unwrap().0;
        assert!(last.feet().y > 4.0 && last.ground.is_some(), "feet at {}", last.feet());
    }

    #[test]
    fn a_crouch_goes_under_a_beam_and_stands_up_only_beyond_it() {
        let beam = block(Vec3::new(2.0, 0.5, 8.0), Vec3::new(3.0, 1.55, 0.0));
        world([beam])
            .world_mut()
            .run_system_once(|query: MoveAndSlide| {
                let (tall, low, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let mut m = Motion::standing_at(Vec3::ZERO);
                m.crouch();
                let solids = Solids { query: &query, shape: &low, filter: &filter };
                for _ in 0..90 {
                    motion::advance(&mut m, &solids, Vec3::X * 2.0, false, TICK);
                }
                assert!((2.0..4.0).contains(&m.pos.x) && !m.rise(&solids), "at {}", m.pos);
                for _ in 0..90 {
                    motion::advance(&mut m, &solids, Vec3::X * 2.0, false, TICK);
                }
                assert!(m.feet().y.abs() < 0.05 && m.rise(&solids), "at {}", m.pos);
                let mut m = Motion::standing_at(Vec3::ZERO);
                let solids = Solids { query: &query, shape: &tall, filter: &filter };
                for _ in 0..180 {
                    motion::advance(&mut m, &solids, Vec3::X * 2.0, false, TICK);
                }
                assert!(m.pos.x < 2.0, "walked through the beam");
            })
            .unwrap();
    }
}
