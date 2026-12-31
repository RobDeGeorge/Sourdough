//! Nobody's hand goes through their own leg (note 120). What one holds hangs before the eye, so whoever looks steeply down swings it,
//! fist, fore-arm and all, into the lap. Here thighs, shins and trunk are rods with a thickness, and so are hand, fore-arm and thing:
//! where they meet the thing is pushed out, quickly out and slowly back; and looking down it is held a little further out and ahead.
//!
//! `body.rs` says where the limbs were in the picture before, seen from the eye; `gloves.rs` calls this before the hands are put on, and
//! hands, sleeves and arms follow the thing by themselves. Switch `hands_clear`.

use bevy::prelude::*;

use super::gait::{ARMS, CHEST, HIPS, LEGS, Pose, smooth};
use super::gloves::Wrists;
use super::in_hand::{Carried, Place};
use crate::player::PlayerCamera;
use crate::switches::Switches;

/// From here to there, so thick.
#[derive(Clone, Copy, Debug)]
pub struct Rod(Vec3, Vec3, f32);

/// Trousers are thicker than legs by this much, and it is what is left between them and the hand.
const SPARE: f32 = 0.008;
const THIGH: f32 = 0.078;
const SHIN: f32 = 0.052;
const TRUNK: f32 = 0.115;
const FIST: f32 = 0.045;
const FOREARM: f32 = 0.038;
const THING: f32 = 0.012;
/// A share of a second to get out of the way, and to come back.
const OUT: f32 = 30.0;
const BACK: f32 = 4.0;
/// Once out of the way it stays there for so long after a leg last came near: longer than a stride, or it would bob at every step.
const STAYS: f32 = 1.3;
/// Out to the side and ahead, looking all the way down.
const ASIDE: Vec2 = Vec2::new(0.05, 0.07);
/// Further than this nothing is pushed: then something else is wrong.
const MOST: f32 = 0.45;

#[derive(Resource, Default)]
pub struct Apart {
    /// Thighs, shins, trunk, from the eye, in the world's directions.
    limbs: Vec<Rod>,
    elbows: [Vec3; 2],
    /// How far what is held has been pushed, as one looks (right, up, behind), level: whoever turns takes it along.
    by: Vec3,
    /// Seconds it still stays there.
    stays: f32,
    /// The thing as it was last drawn, from which the wrists were counted.
    was: Option<Transform>,
    /// Where the eye was then: wrists are told in the world.
    stood: Vec3,
}

/// The shortest way from one rod's middle line to the other's: where on the first, where on the second (0 to 1), and the way.
fn between(a: &Rod, b: &Rod) -> (f32, f32, Vec3) {
    let (u, v, w) = (a.1 - a.0, b.1 - b.0, a.0 - b.0);
    let (uu, uv, vv, uw, vw) = (u.length_squared(), u.dot(v), v.length_squared(), u.dot(w), v.dot(w));
    let across = uu * vv - uv * uv;
    let mut s = if across > 1e-8 { ((uv * vw - vv * uw) / across).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 1e-8 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    if uu > 1e-8 {
        s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    }
    (s, t, (b.0 + v * t) - (a.0 + u * s))
}

/// How deep the second is in the first, the way out of it, and where on the second.
fn depth(limb: &Rod, mine: &Rod, else_: Vec3) -> (f32, Vec3, f32) {
    let (_, t, way) = between(limb, mine);
    (limb.2 + mine.2 - way.length(), way.try_normalize().unwrap_or(else_), t)
}

/// Hand, fore-arm and thing as they are held. A fore-arm turns about its elbow: only its wrist is moved.
struct Holding {
    /// Fist and thing move as a whole.
    whole: Vec<Rod>,
    /// Elbow and wrist.
    arms: Vec<Rod>,
}

/// How far it has to go to be out of all of them.
fn out_of(limbs: &[Rod], held: &Holding, start: Vec3, ahead: Vec3) -> Vec3 {
    let mut by = start;
    for _ in 0..12 {
        let whole = held.whole.iter().map(|r| (Rod(r.0 + by, r.1 + by, r.2 + SPARE), false));
        let arms = held.arms.iter().map(|r| (Rod(r.0, r.1 + by, r.2 + SPARE), true));
        let worst = whole
            .chain(arms)
            .flat_map(|(mine, turns)| limbs.iter().map(move |limb| (limb, mine, turns)))
            .map(|(limb, mine, turns)| {
                let (deep, way, at) = depth(limb, &mine, ahead);
                // Near the elbow no wrist can help.
                (if turns && at < 0.3 { 0.0 } else { deep }, way, if turns { at.max(0.3) } else { 1.0 })
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((deep, way, at)) = worst.filter(|w| w.0 > 0.0005) else { break };
        by += way * deep / at;
    }
    by.clamp_length_max(MOST)
}

/// Where a thing reaches to from its grip, in its own directions.
fn reaches(name: &str) -> Vec3 {
    match name {
        "Laser_Rifle" => Vec3::NEG_Z * 0.80,
        "Portal_Gun" => Vec3::NEG_Z * 0.28,
        "Hop_Glass" => Vec3::Y * 0.08,
        "Spell_Book" => Vec3::ZERO,
        "Axe" => Vec3::Y * 0.56,
        _ => Vec3::Y * 0.75,
    }
}

impl Apart {
    /// Where the limbs are now, for the next picture.
    pub fn saw(&mut self, pose: &Pose, eye: Vec3) {
        let at = |bone: usize| pose.at[bone] - eye;
        self.limbs.clear();
        for [_, thigh, _, shin, foot, _] in LEGS {
            // The first hand's breadth below the hip belongs to the trunk.
            self.limbs.push(Rod(at(thigh).lerp(at(shin), 0.15), at(shin), THIGH));
            self.limbs.push(Rod(at(shin), at(foot), SHIN));
        }
        self.limbs.push(Rod(at(HIPS), at(CHEST), TRUNK));
        self.elbows = [0, 1].map(|arm| at(ARMS[arm][3]));
    }

    /// The thing from the eye, in the world's directions, as it would be held; `wrists` as they were with it last.
    fn step(&mut self, name: &str, held: Transform, wrists: [Option<Vec3>; 2], look: Quat, pushes: bool, dt: f32) -> Vec3 {
        let arms: Vec<Rod> = self.was.map_or(vec![], |was| {
            (0..2).filter_map(|arm| wrists[arm].map(|w| Rod(self.elbows[arm], held.transform_point(was.rotation.inverse() * (w - was.translation)), FOREARM))).collect()
        });
        let ahead = (look * Vec3::NEG_Z + look * Vec3::Y * 0.5).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y);
        let level = Quat::from_rotation_y((-ahead.x).atan2(-ahead.z));
        let now = level * self.by;
        let down = smooth(0.6, 1.25, -(look * Vec3::NEG_Z).y.clamp(-1.0, 1.0).asin());
        // From where it is now, no more than it must; from where it belongs, only when nothing has been near for a while.
        let (out, home) = if pushes && !self.limbs.is_empty() {
            let whole = vec![Rod(held.translation, held.translation, FIST), Rod(held.translation, held.transform_point(reaches(name)), THING)];
            let start = (right * ASIDE.x * held.translation.dot(right).signum() + ahead * ASIDE.y) * down;
            let held = Holding { whole, arms };
            (out_of(&self.limbs, &held, now, ahead), out_of(&self.limbs, &held, start, ahead))
        } else {
            (now, Vec3::ZERO)
        };
        self.stays = if pushes { self.stays - dt } else { 0.0 };
        let mut to = now;
        if out.distance(now) > 0.001 {
            to += (out - now) * (1.0 - (-OUT * dt).exp());
            self.stays = STAYS;
        } else if self.stays <= 0.0 {
            to += (home - now) * (1.0 - (-BACK * dt).exp());
        }
        self.by = level.inverse() * to;
        to
    }
}

/// After whatever is held has got its place, before the hands are put on it.
pub(super) fn keep(
    time: Res<Time>,
    switches: Res<Switches>,
    mut apart: ResMut<Apart>,
    wrists: Res<Wrists>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Carried>)>,
    mut things: Query<(&Carried, &mut Transform)>,
) {
    let eye = camera.translation;
    let Some((thing, mut at)) = things.iter_mut().find(|(t, _)| t.place == Place::Hand).filter(|_| switches.on("hands_clear")) else {
        (apart.was, apart.by, apart.stays) = (None, Vec3::ZERO, 0.0);
        return;
    };
    let held = Transform { translation: at.translation - eye, ..*at };
    // On its way out of the belt it comes from where the leg is, out of the picture.
    let stood = apart.stood;
    let by = apart.step(thing.name, held, wrists.0.map(|w| w.map(|w| w - stood)), camera.rotation, thing.draw.ready(), time.delta_secs());
    if by.length_squared() > 1e-8 {
        at.translation += by;
    }
    apart.was = Some(Transform { translation: at.translation - eye, ..*at });
    apart.stood = eye;
}

#[cfg(test)]
mod tests {
    use super::super::draw::manner;
    use super::super::gait::{Gait, Moment, tests::made};
    use super::*;

    const ALL: [&str; 7] = ["Sword", "Axe", "Hammer", "Portal_Gun", "Hop_Glass", "Laser_Rifle", "Spell_Book"];
    /// What one does: how fast, squatting, sliding, how high the eye is.
    const DOES: [(&str, f32, bool, bool, f32); 7] = [
        ("stands", 0.0, false, false, 1.62),
        ("strolls", 1.4, false, false, 1.62),
        ("goes", 4.6, false, false, 1.62),
        ("runs", 8.4, false, false, 1.62),
        ("squats", 0.0, true, false, 0.92),
        ("goes squatting", 2.0, true, false, 0.92),
        ("slides", 6.0, true, true, 0.80),
    ];

    /// The deepest that fist, fore-arm or thing goes into a limb, and the furthest the hand jumps in a picture beside how the look moves it.
    fn worst(name: &str, does: (&str, f32, bool, bool, f32), real: bool, clear: bool) -> (f32, f32, f32) {
        // Slowly down to the end, and up again.
        let (deep, jump, far, _) = plays(name, does, real, clear, |i| (0.0, -1.45 * smooth(0.0, 1.0, 1.0 - ((i as f32 - 330.0) / 230.0).abs())));
        (deep, jump, far)
    }

    /// The same for any look, yaw and pitch, and every push of the last four seconds, as one looks.
    fn plays(name: &str, does: (&str, f32, bool, bool, f32), real: bool, clear: bool, look: impl Fn(u32) -> (f32, f32)) -> (f32, f32, f32, Vec<Vec3>) {
        let mut last = vec![];
        let (rest, eyes) = made();
        let mut gait = if real { Gait::real() } else { Gait::default() };
        let mut apart = Apart::default();
        let (mut feet, mut deep, mut jump, mut far) = (Vec3::ZERO, 0.0f32, 0.0f32, 0.0f32);
        let dt = 1.0 / 60.0;
        let mut wrist: Option<Vec3> = None;
        let mut was = Vec3::ZERO;
        let left = name == "Spell_Book";
        for i in 0..600u32 {
            let vel = Vec3::NEG_Z * does.1;
            feet += vel * dt;
            let (yaw, pitch) = look(i);
            let turned = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
            let eye = feet + Vec3::Y * does.4;
            let pose = manner(name).rest;
            let held = Transform { translation: turned * pose.at, rotation: turned * pose.turn, scale: Vec3::ONE };
            let by = if clear { apart.step(name, held, if left { [wrist, None] } else { [None, wrist] }, turned, true, dt) } else { Vec3::ZERO };
            let now = Transform { translation: held.translation + by, ..held };
            apart.was = Some(now);
            // A hand's length behind the grip, towards the elbow.
            let to = now.translation + (turned * Vec3::new(if left { -0.02 } else { 0.02 }, -0.05, 0.07));
            wrist = Some(to);
            let holds = if left { [Some(to + eye), None] } else { [None, Some(to + eye)] };
            let m = Moment { eye, feet, yaw, pitch, holds, vel, ground: true, low: does.2, sliding: does.3, dt };
            let pose = gait.step(&m, &rest, eyes, &|_: Vec3| (0.0, Vec3::Y));
            apart.saw(&pose, eye);
            if i > 90 {
                let arm = Rod(apart.elbows[!left as usize].lerp(to, 0.3), to, FOREARM);
                for mine in [Rod(now.translation, now.translation, FIST), Rod(now.translation, now.transform_point(reaches(name)), THING), arm] {
                    deep = apart.limbs.iter().map(|l| depth(l, &mine, Vec3::NEG_Z).0).fold(deep, f32::max);
                }
                (jump, far) = (jump.max((apart.by - was).length()), far.max(by.length()));
            }
            if i >= 360 {
                last.push(apart.by);
            }
            was = apart.by;
        }
        (deep, jump, far, last)
    }

    /// Whoever walks along looking down sees their sword lie still: after the first strides it neither bobs with the legs nor trembles at
    /// the edge of one.
    #[test]
    fn nothing_trembles_while_one_walks_and_looks_down() {
        let (mut said, mut wrong) = (String::new(), false);
        for real in [false, true] {
            for does in DOES {
                for name in ALL {
                    for pitch in [-0.8, -1.1, -1.4] {
                        let (.., last) = plays(name, does, real, true, |i| (0.0, pitch * smooth(0.0, 60.0, i as f32)));
                        let (low, high) = last.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
                        // To and fro: how often it turns round, not counting what nobody could see.
                        let steps: Vec<Vec3> = last.windows(2).map(|w| w[1] - w[0]).filter(|d| d.length() > 0.0003).collect();
                        let turns = steps.windows(2).filter(|w| w[0].dot(w[1]) < 0.0).count();
                        if (high - low).length() > 0.006 || turns > 2 {
                            wrong = true;
                            said += &format!("BAD real {real} {:14} {name:12} looking {pitch}: wanders {:.1} cm, turns round {turns} times in 4 s\n", does.0, (high - low).length() * 100.0);
                        }
                    }
                }
            }
        }
        assert!(!wrong, "\n{said}");
    }

    /// Note 120: whatever one holds and whatever one does, from level to straight down: hand, fore-arm and thing are a centimetre at most
    /// in one's own legs and trunk, and nothing twitches.
    #[test]
    fn no_hand_goes_through_a_leg() {
        let (mut said, mut wrong) = (String::new(), false);
        for real in [false, true] {
            for does in DOES {
                for name in ALL {
                    let (before, ..) = worst(name, does, real, false);
                    let (deep, jump, far) = worst(name, does, real, true);
                    let bad = deep > 0.010 || jump > 0.03;
                    wrong |= bad;
                    said += &format!("{} real {real} {:14} {name:12} deep {:.1} cm, was {:.1}; twitch {:.1} cm a picture; pushed {:.0} cm\n", if bad { "BAD" } else { "ok " }, does.0, deep * 100.0, before.max(0.0) * 100.0, jump * 100.0, far * 100.0);
                }
            }
        }
        println!("{said}");
        assert!(!wrong, "\n{said}");
    }

    /// Looking down and turning right round in half a second: what one holds comes along where it is in the picture, not left behind
    /// pointing the old way, and creeping home (claude-6 saw it). The legs come after a turn, so a hand may brush them for a moment.
    #[test]
    fn whoever_turns_takes_the_push_along() {
        let (mut said, mut wrong) = (String::new(), false);
        for real in [false, true] {
            for does in DOES.into_iter().filter(|d| d.1 == 0.0) {
                for name in ALL {
                    let turns = |i: u32| (std::f32::consts::PI * ((i as f32 - 400.0) / 30.0).clamp(0.0, 1.0), -1.1 * smooth(0.0, 60.0, i as f32));
                    let (deep, jump, _, last) = plays(name, does, real, true, turns);
                    let before = last[30];
                    let off = last[40..].iter().map(|p| p.distance(before)).fold(0.0, f32::max);
                    let bad = off > 0.05 || jump > 0.03 || deep > 0.03;
                    wrong |= bad;
                    said += &format!("{} real {real} {:14} {name:12} strays {:.1} cm in the picture, twitch {:.1} cm, deep {:.1} cm\n", if bad { "BAD" } else { "ok " }, does.0, off * 100.0, jump * 100.0, deep * 100.0);
                }
            }
        }
        assert!(!wrong, "\n{said}");
    }

    #[test]
    fn rods_know_how_far_apart_they_are() {
        let (a, b) = (Rod(Vec3::ZERO, Vec3::X, 0.1), Rod(Vec3::new(0.5, 0.3, -1.0), Vec3::new(0.5, 0.3, 1.0), 0.1));
        let (s, t, way) = between(&a, &b);
        assert!((s - 0.5).abs() < 1e-4 && (t - 0.5).abs() < 1e-4 && way.distance(Vec3::Y * 0.3) < 1e-4, "{s} {t} {way}");
        // A point, and two in one line.
        assert!((between(&a, &Rod(Vec3::new(2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), 0.0)).2.length() - 1.0).abs() < 1e-4);
        assert!((between(&a, &Rod(Vec3::new(3.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), 0.0)).2.length() - 1.0).abs() < 1e-4);
    }
}
