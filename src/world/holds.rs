//! How everything one can hold lies on the body, and how it gets from there into the hand and back (notes 156 and 161): places and ways
//! only, nothing of the world. The numbers of each thing are in `assets/things/holds.json`, none are here. `holster.rs` hangs what is not
//! in use, `draw.rs` goes the ways, `in_hand.rs` says what is wanted.
//!
//! The ways were sought by trying (claude-8, 1 January 2027): many thousand bent lines, and kept was the one on which neither the thing nor
//! the fore-arm touched any of three dressed bodies, one of them made a fifth wider. A test in `clipping.rs` goes them with people
//! dressed on the character page.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::clearance::Bulk;
use super::gait::{ARMS, CHEST, HIPS, LEGS, Places, Pose as Body, smooth};
use super::swing::Pose;

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum On {
    Chest,
    Hips,
    /// The right one.
    Thigh,
}

impl On {
    fn bone(self) -> usize {
        match self {
            On::Chest => CHEST,
            On::Hips => HIPS,
            On::Thigh => LEGS[1][1],
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug)]
struct Lies {
    at: [f32; 3],
    turn: [f32; 4],
}

impl Lies {
    fn pose(self) -> Pose {
        Pose { at: self.at.into(), turn: Quat::from_array(self.turn).normalize() }
    }
}

#[derive(Deserialize, Clone, Copy, Debug)]
struct Home {
    on: On,
    at: [f32; 3],
    turn: [f32; 4],
    out: [f32; 3],
}

impl Home {
    /// Moved so much further out.
    fn pose(&self, off: f32) -> Pose {
        Pose { at: Vec3::from(self.at) + Vec3::from(self.out).normalize() * off, turn: Quat::from_array(self.turn).normalize() }
    }
}

/// How one's own fingers close round it: see `holds.json`.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Grip {
    pub fingers: [f32; 5],
    pub ends: f32,
    pub palm: [f32; 3],
}

/// How it is held as others see it, where one's own eyes see it hang before them: with its `butt` in the `hollow` before the right
/// shoulder (from that joint, as the chest is turned), so that it turns about the shoulder wherever one looks; and the left shoulder is so
/// far ahead of the right one, in radians, for with a gun at the shoulder nobody stands square.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Outside {
    butt: [f32; 3],
    hollow: [f32; 3],
    pub turned: f32,
    /// A small thing swings with the stride, so much of how far one knee is ahead of the other. Nothing: it is held still, as a gun is.
    #[serde(default)]
    pub swings: f32,
}

/// The butt is as high as this to either side of its middle, and so thick.
const PLATE: f32 = 0.05;
const THICK: f32 = 0.012;
/// So far it may press into the cloth, and as far as that `Bulk` is too thick for it, being the furthest of a hand's breadth all round.
const GIVES: f32 = 0.025;
/// No further does a small thing swing to and fro.
const SWING: f32 = 0.12;

impl Outside {
    /// How far the thing is to be moved that an eye, which looks to `look`, has at `held` before it, all as the body is seen. Further out
    /// than `hollow` for whoever is thicker there.
    pub fn moves(&self, body: &Body, look: Quat, held: Pose, inside: impl Fn(Vec3, f32) -> Option<(f32, Vec3)>) -> Vec3 {
        let chest = body.turn[CHEST];
        let turn = look * held.turn;
        let mut at = body.at[ARMS[1][1]] + chest * Vec3::from(self.hollow);
        // The right hand goes with the left knee, and a little up as it comes forward.
        let ahead = (body.at[LEGS[0][3]] - body.at[LEGS[1][3]]).dot(chest * Vec3::NEG_Z);
        let swing = (ahead * self.swings).clamp(-SWING, SWING);
        at += chest * Vec3::new(0.0, swing.max(0.0) * 0.5, -swing);
        for _ in 0..10 {
            if [-PLATE, 0.0, PLATE].iter().all(|up| inside(at + turn * Vec3::Y * *up, THICK).is_none_or(|(deep, _)| deep < GIVES)) {
                break;
            }
            at += chest * Vec3::NEG_Z * 0.01;
        }
        at - (look * held.at + turn * Vec3::from(self.butt))
    }
}

#[derive(Deserialize, Debug)]
pub struct Held {
    pub outside: Option<Outside>,
    home: Home,
    way: [Lies; 2],
    shape: Vec<[f32; 4]>,
    pub away: f32,
    pub up: f32,
    pub reach: f32,
    /// It is in a pouch there, and seen only from above.
    #[serde(default)]
    pub pouch: bool,
    pub grip: Option<Grip>,
}

#[derive(Deserialize)]
struct File {
    things: BTreeMap<String, Held>,
}

fn all() -> &'static BTreeMap<String, Held> {
    static ALL: OnceLock<BTreeMap<String, Held>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str::<File>(include_str!("../../assets/things/holds.json")).expect("holds.json").things)
}

/// What is said of a thing. None: it has no place on the body yet.
pub fn of(name: &str) -> Option<&'static Held> {
    all().get(name)
}

/// Where the trunk is that things hang on: chest, hips and the right thigh, each as what brings a place of somebody upright, counted from the eye, to where
/// it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trunk {
    pub(super) chest: (Vec3, Quat),
    pub(super) hips: (Vec3, Quat),
    pub(super) thigh: (Vec3, Quat),
}

impl Trunk {
    pub fn of(body: &Body, rest: &Places, eyes: Vec3) -> Self {
        let bone = |b: usize| (body.at[b] - body.turn[b] * (rest[b] - eyes), body.turn[b]);
        Self { chest: bone(On::Chest.bone()), hips: bone(On::Hips.bone()), thigh: bone(On::Thigh.bone()) }
    }

    /// The same by chest and hips as they are drawn: a breath and a round back move them a little.
    pub fn drawn(chest: &Transform, hips: &Transform, body: &Body, rest: &Places, eyes: Vec3) -> Self {
        let bone = |now: &Transform, b: usize| (now.translation - now.rotation * (rest[b] - eyes), now.rotation);
        Self { chest: bone(chest, CHEST), hips: bone(hips, HIPS), ..Self::of(body, rest, eyes) }
    }

    /// The same in the next picture: see `next`.
    pub fn guess(was: [Self; 3], dt: [f32; 2]) -> Self {
        Self { chest: next(was.map(|w| w.chest), dt), hips: next(was.map(|w| w.hips), dt), thigh: next(was.map(|w| w.thigh), dt) }
    }

    fn bone(&self, on: On) -> (Vec3, Quat) {
        match on {
            On::Chest => self.chest,
            On::Hips => self.hips,
            On::Thigh => self.thigh,
        }
    }

    /// How the bone is turned on which this thing hangs.
    pub fn turned(&self, it: &Held) -> Quat {
        self.bone(it.home.on).1
    }

    fn put(&self, on: On, p: Pose) -> Pose {
        let (at, turn) = self.bone(on);
        Pose { at: at + turn * p.at, turn: turn * p.turn }
    }

    /// The same as somebody sees it whose eye is there and looks that way.
    pub fn seen(&self, eye: Vec3, look: Quat) -> Self {
        let back = look.inverse();
        let see = |(at, turn): (Vec3, Quat)| (back * (at - eye), back * turn);
        Self { chest: see(self.chest), hips: see(self.hips), thigh: see(self.thigh) }
    }
}

/// Home and the two places on the way, in this order.
pub type Way = [Pose; 3];

impl Held {
    /// How far out of its place it has to be moved to lie on the clothes of somebody, `bulk`, and not in them. Never more than a hand's
    /// breadth and a half: then it is the numbers that are wrong.
    pub fn fits(&self, bulk: &Bulk, rest: &Places, eyes: Vec3) -> f32 {
        const STEP: f32 = 0.004;
        let still = Body { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
        // From a little further in than it is said: whoever is slim has it close.
        (-15..38)
            .map(|k| k as f32 * STEP)
            .find(|off| {
                self.balls(self.hung(*off)).all(|(at, round)| bulk.inside(&still, eyes + at, round).is_none())
            })
            .unwrap_or(0.15)
    }

    /// Home and way, with somebody whose trunk is there and on whom it lies so much further out.
    /// How far further out it is held than others hold it, in the eye's directions, by whoever has so broad a chest that it would lie in it.
    pub fn rests(&self, held: Pose, bulk: &Bulk, rest: &Places, eyes: Vec3) -> Vec3 {
        let still = Body { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
        self.pushed(held, Near { inside: &|at, round| bulk.inside(&still, eyes + at, round), shoulder: SHOULDER }).clamp_length_max(0.08)
    }

    /// All there is of it where it hangs, for an arm that goes past: the neck of a pouch stands out above what is in it.
    pub fn worn(&self, home: Pose) -> impl Iterator<Item = (Vec3, f32)> {
        self.balls(home).chain(self.pouch.then(|| (home.at + home.turn * Vec3::Y * 0.048, 0.042)))
    }

    /// TRIAL: the gun at the thigh. 0: as in the file, 1: as it is today, else the tilt and how far back.
    pub fn hung(&self, off: f32) -> Pose {
        // Handle to the back, degrees the lower end is tilted in, out from the middle, behind the eye.
        const PLACES: [(bool, f32, f32, f32); 8] = [
            (false, 0.0, 0.26, 0.144),
            (false, 0.0, 0.26, 0.144),
            (false, 0.0, 0.26, 0.165),
            (false, 0.0, 0.26, 0.185),
            (true, 8.0, 0.22, 0.144),
            (true, 4.0, 0.22, 0.144),
            (true, 8.0, 0.22, 0.10),
            (false, 0.0, 0.22, 0.10),
        ];
        let (bag, gun) = PAIR.with(|p| p.get());
        let n = PLACE.with(|p| p.get());
        let p = self.home.pose(off);
        if self.pouch && bag.x > 0.0 {
            return Pose { at: Vec3::new(p.at.x - 0.235 + bag.x, bag.y, bag.z), ..p };
        }
        if self.home.on == On::Thigh && gun.y < 0.0 {
            return Pose { at: Vec3::new(p.at.x, gun.y, gun.z), ..p };
        }
        if self.home.on != On::Thigh || n == 0 {
            return p;
        }
        let (back, tilt, out, behind) = PLACES[n as usize];
        let old = Quat::from_xyzw(-0.4874, -0.4874, -0.5123, 0.5123).normalize();
        let round = if back { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        Pose { at: Vec3::new(p.at.x - 0.26 + out, p.at.y, behind), turn: Quat::from_rotation_z(-tilt.to_radians()) * round * old }
    }

    pub fn way(&self, trunk: &Trunk, off: f32) -> Way {
        let home = self.hung(off);
        let first = self.way[0].pose();
        [home, Pose { at: home.at + first.at, ..first }, self.way[1].pose()].map(|p| trunk.put(self.home.on, p))
    }

    pub fn on_the_back(&self) -> bool {
        self.home.on == On::Chest
    }

    /// How far what hangs there is pushed aside by the body as it is just now: a pouch at the hip by the thigh that comes up.
    pub fn pushed(&self, home: Pose, near: Near) -> Vec3 {
        self.pushed_on(Vec3::ZERO, home, near)
    }

    /// The same if it has been pushed so far already.
    pub fn pushed_on(&self, by: Vec3, home: Pose, near: Near) -> Vec3 {
        clear(by, near, &|by| self.balls(Pose { at: home.at + by, ..home }).collect())
    }

    /// How far it has to go aside so far along its way, with the fore-arm behind it, to pass the body as it is just now: in a slide the
    /// thighs are where somebody upright has nothing. `gripped`: how far a hand has come that takes it from home, 0 to 1. It sees a little ahead and behind, so it goes aside before it has to, and softly.
    pub fn aside(&self, way: &Way, held: Pose, k: f32, gripped: f32, near: Near) -> Vec3 {
        const SEES: f32 = 0.20;
        let passes = |k: f32, by: Vec3| {
            let at = along(way, held, k);
            clear(by, near, &|by| self.balls(Pose { at: at.at + by, ..at }).chain(arm(at.at + by, near.shoulder)).collect())
        };
        let ahead = (-4..=4)
            .map(|j| j as f32 / 5.0)
            .map(|j| passes((k + j * SEES).clamp(0.0, 1.0), Vec3::ZERO) * (1.0 - j.abs()))
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or_default();
        // At home it is where it hangs, and in the hand `apart.rs` sees to it.
        let by = self.pushed(way[0], near).lerp(passes(k, ahead), smooth(0.0, 0.03, k).max(gripped));
        // Half way between two places that are clear there may be something.
        let at = along(way, held, k);
        clear(by, near, &|by| self.balls(Pose { at: at.at + by, ..at }).collect()) * smooth(1.0, 0.92, k)
    }

    /// The balls that fill it, with its grip there.
    pub fn balls(&self, at: Pose) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        self.shape.iter().map(move |b| (at.at + at.turn * Vec3::new(b[0], b[1], b[2]), b[3]))
    }
}

/// So far along the way from home, 0, to where it is held, 1: a bend without a corner that leaves towards the first place and arrives
/// from the second.
pub fn along(way: &Way, held: Pose, k: f32) -> Pose {
    let [a, b, c] = *way;
    let (ab, bc, cd) = (a.towards(b, k), b.towards(c, k), c.towards(held, k));
    ab.towards(bc, k).towards(bc.towards(cd, k), k)
}

/// The body as somebody sees it who wears it: how deep a ball lies in it, and the way out; and where the right shoulder is.
#[derive(Clone, Copy)]
pub struct Near<'a> {
    pub inside: &'a dyn Fn(Vec3, f32) -> Option<(f32, Vec3)>,
    pub shoulder: Vec3,
}

/// Where a bone will be in the next picture, by where it was in the last three, the newest last, and how long the last two took. In a run
/// a shin is flung up behind, and what is carried gets its place before the body does: so how it gets faster counts as well.
fn next(was: [(Vec3, Quat); 3], dt: [f32; 2]) -> (Vec3, Quat) {
    let dt = dt.map(|dt| dt.max(1e-3));
    let goes = |a: Vec3, b: Vec3, dt: f32| (b - a) / dt;
    let turns = |a: Quat, b: Quat, dt: f32| {
        let by = b * a.inverse();
        (if by.w < 0.0 { -by } else { by }).normalize().to_scaled_axis() / dt
    };
    let ahead = |before: Vec3, now: Vec3, most: f32| (now + (now - before).clamp_length_max(most)) * dt[1];
    let [(a0, q0), (a1, q1), (a2, q2)] = was;
    let at = a2 + ahead(goes(a0, a1, dt[0]), goes(a1, a2, dt[1]), 4.0);
    (at, (Quat::from_scaled_axis(ahead(turns(q0, q1, dt[0]), turns(q1, q2, dt[1]), 8.0)) * q2).normalize())
}

/// The whole body in the next picture: see `next`.
pub fn guess(was: [&Body; 3], dt: [f32; 2]) -> Body {
    let all: [(Vec3, Quat); 27] = std::array::from_fn(|b| next(was.map(|w| (w.at[b], w.turn[b])), dt));
    Body { at: all.map(|a| a.0), turn: all.map(|a| a.1), ..*was[2] }
}

/// How far all these balls have to go for none to be in the body, if they have gone so far already. All that are inside push together, or
/// it would go to and fro between chest and thigh for ever; and the longer it takes, the more it goes out to the right, or up where a heel is
/// flung up behind.
fn clear(mut by: Vec3, near: Near, balls: &dyn Fn(Vec3) -> Vec<(Vec3, f32)>) -> Vec3 {
    for i in 0..24 {
        let (mut most, mut sum, mut free) = ((0.0, Vec3::X), Vec3::ZERO, Vec3::X);
        for (at, (deep, out)) in balls(by).into_iter().filter_map(|(at, round)| Some((at, (near.inside)(at, round)?))) {
            sum += out * deep;
            if deep > most.0 {
                most = (deep, out);
                free = if at.z > 0.12 && at.y < -0.70 { Vec3::Y } else { Vec3::X };
            }
        }
        if most.0 < 0.002 {
            break;
        }
        let out = (sum.normalize_or_zero() + free * 0.06 * i as f32).normalize_or(free);
        by += out * ((most.0 + 0.002) / out.dot(most.1).clamp(0.35, 1.0)).min(0.05);
    }
    by.clamp_length_max(0.40)
}

/// Hand and fore-arm of a right arm whose hand is there.
fn arm(hand: Vec3, shoulder: Vec3) -> [(Vec3, f32); 3] {
    let bent = elbow(hand, shoulder);
    [(hand, 0.035), (hand.lerp(bent, 0.35), 0.035), (hand.lerp(bent, 0.7), 0.04)]
}

/// How far the empty hand there has to go aside to be beside the body and not in it.
pub fn beside(hand: Vec3, near: Near) -> Vec3 {
    clear(Vec3::ZERO, near, &|by| arm(hand + by, near.shoulder).to_vec())
}

/// Where the right shoulder is of somebody upright.
pub const SHOULDER: Vec3 = Vec3::new(0.17, -0.24, 0.09);

/// Where the elbow is of a right arm whose hand is there, all as the eye sees it, for the hand to be turned towards it: out to the side
/// and a little down. Arms are as long as most people's.
/// Where the right shoulder is, from the chest: `joint` is how far it is from that, standing straight. The arm as it is drawn follows the hand
/// and draws its shoulder along; a hand that asked there for its own way led itself up to 20 cm astray.
pub fn shoulder(body: &Body, joint: Vec3) -> Vec3 {
    body.at[CHEST] + body.turn[CHEST] * joint
}

// TRIAL
thread_local! {
    pub static PAIR: std::cell::Cell<(Vec3, Vec3)> = const { std::cell::Cell::new((Vec3::ZERO, Vec3::ZERO)) };
    pub static PLACE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn elbow(hand: Vec3, shoulder: Vec3) -> Vec3 {
    const LONG: [f32; 2] = [0.27, 0.25];
    let to = hand - shoulder;
    let far = to.length().clamp(0.05, LONG[0] + LONG[1] - 0.001);
    let way = to.normalize_or(Vec3::NEG_Y);
    let up = (far * far + LONG[0] * LONG[0] - LONG[1] * LONG[1]) / (2.0 * far);
    let out = Vec3::new(0.8, -0.25, 0.15).reject_from_normalized(way).normalize_or(Vec3::X);
    shoulder + way * up + out * (LONG[0] * LONG[0] - up * up).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_every_thing_can_be_used() {
        let far = |b: &[f32; 4]| Vec3::new(b[0], b[1], b[2]).length();
        for name in ["Axe", "Hammer", "Sword", "Laser_Rifle", "Portal_Gun", "Hop_Glass"] {
            let it = of(name).unwrap_or_else(|| panic!("{name} has no place on the body"));
            assert!(!it.shape.is_empty() && it.shape.iter().all(|b| b[3] > 0.005 && far(b) < 1.0), "{name}");
            // The owner's note 161 by Maud: a third of a second for small things, just over half a one for long ones, both halves together.
            let long = it.shape.iter().any(|b| far(b) > 0.45);
            assert!(it.away + it.reach + it.up <= if long { 0.555 } else { 0.42 }, "{name} takes {}", it.away + it.reach + it.up);
        }
        assert!(of("Spoon").is_none());
    }

    /// Wherever one looks the butt stays before the shoulder, and the gun comes before nobody's face: it turns about the shoulder.
    #[test]
    fn a_gun_turns_about_the_shoulder() {
        let (rest, eyes) = crate::world::gait::tests::made();
        let it = of("Laser_Rifle").unwrap().outside.unwrap();
        let held = crate::world::draw::manner("Laser_Rifle").rest;
        for turned in [0.0f32, it.turned] {
            // As an eye sees the body that looks level; the trunk turned round its own middle.
            let round = Quat::from_rotation_y(-turned);
            let body = Body { at: rest.map(|p| round * p - eyes), turn: [round; 27], long: [1.0; 27], air: 0.0 };
            let shoulder = body.at[ARMS[1][1]];
            for pitch in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
                let look = Quat::from_rotation_x(pitch);
                let by = it.moves(&body, look, held, |_, _| None);
                let seen = |p: Vec3| look * (held.at + held.turn * p) + by;
                let hollow = seen(it.butt.into());
                assert!(hollow.distance(shoulder + round * Vec3::from(it.hollow)) < 1e-4, "{pitch}: {hollow}");
                // The eyes are at 0, the gun's length goes past them on the right and under them.
                for along in (0..20).map(|i| 0.4 - 0.06 * i as f32) {
                    let p = seen(Vec3::new(0.0, 0.05, along));
                    assert!(p.distance(Vec3::new(0.0, -0.02, 0.02)) > 0.12, "{pitch}: {along} along it is in the face, at {p}");
                }
            }
        }
        // Whoever is thicker there has it further out.
        let body = Body { at: rest.map(|p| p - eyes), turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
        let front = |at: Vec3, round: f32| Some((at.z + 0.10 + round, Vec3::NEG_Z)).filter(|(deep, _)| *deep > 0.0);
        let thick = it.moves(&body, Quat::IDENTITY, held, front) - it.moves(&body, Quat::IDENTITY, held, |_, _| None);
        assert!(thick.z < -0.02 && thick.x.abs() < 1e-5, "{thick}");
    }

    /// Note of #500: with the glass in the hand the arm was stretched out before the eyes as one ran.
    #[test]
    fn a_small_thing_is_held_close_and_swings_with_the_stride() {
        let (rest, eyes) = crate::world::gait::tests::made();
        let it = of("Hop_Glass").unwrap().outside.unwrap();
        let held = crate::world::draw::manner("Hop_Glass").rest;
        let at = |left_knee: f32| {
            let mut body = Body { at: rest.map(|p| p - eyes), turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
            body.at[LEGS[0][3]].z -= left_knee;
            (held.at + it.moves(&body, Quat::IDENTITY, held, |_, _| None), body.at[ARMS[1][1]])
        };
        for knee in [-0.5, -0.2, 0.0, 0.2, 0.5] {
            let (hand, shoulder) = at(knee);
            assert!((0.25..0.47).contains(&hand.distance(shoulder)), "{knee}: {}", hand.distance(shoulder));
        }
        assert!(at(0.4).0.z < at(0.0).0.z - 0.05 && at(-0.4).0.z > at(0.0).0.z + 0.05);
    }

    #[test]
    fn a_way_begins_at_home_and_ends_in_the_hand_and_goes_along_with_whoever_turns() {
        let (rest, eyes) = (crate::world::gait::tests::made().0, Vec3::new(0.0, 1.62, -0.11));
        let still = Body { at: rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
        let trunk = Trunk::of(&still, &rest, eyes);
        let it = of("Axe").unwrap();
        let way = it.way(&trunk, 0.0);
        let held = Pose { at: eyes + Vec3::new(0.3, -0.37, -0.58), turn: Quat::IDENTITY };
        assert!(way[0].at.distance(eyes + it.home.pose(0.0).at) < 1e-5);
        assert!(along(&way, held, 0.0).at.distance(way[0].at) < 1e-5 && along(&way, held, 1.0).at.distance(held.at) < 1e-5);
        // Whoever turns round has it on the back still, and sees it where it was.
        let round = Quat::from_rotation_y(2.0);
        let turned = Body { at: rest.map(|p| round * p), turn: [round; 27], ..still };
        let there = it.way(&Trunk::of(&turned, &rest, eyes), 0.0)[0];
        assert!(there.at.distance(round * way[0].at) < 1e-4);
        let seen = it.way(&Trunk::of(&turned, &rest, eyes).seen(round * eyes, round), 0.0)[0];
        assert!(seen.at.distance(it.home.pose(0.0).at) < 1e-4 && seen.turn.angle_between(it.home.pose(0.0).turn) < 1e-2);
    }
}
