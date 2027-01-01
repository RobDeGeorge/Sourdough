//! How a thing one holds comes into the hand and goes out of it again (the owner's note 94): places and moments only,
//! nothing of the world. `in_hand.rs` says what is wanted and what goes first; whoever holds the thing puts this on top.
//! All as the eye sees it, like `swing.rs`: x right, y up, -z ahead.

use bevy::prelude::*;

use super::holds::{self, Held, Way};
use super::swing::{Pose, held};

/// How far a thing is from where it is held, and how it is turned from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Off {
    pub at: Vec3,
    pub turn: Quat,
}

impl Off {
    pub const NONE: Self = Self { at: Vec3::ZERO, turn: Quat::IDENTITY };

    /// From how it is held to how it lies there.
    pub fn between(held: Pose, there: Pose) -> Self {
        Self { at: there.at - held.at, turn: there.turn * held.turn.inverse() }
    }

    pub fn on(&self, pose: Pose) -> Pose {
        Pose { at: pose.at + self.at, turn: self.turn * pose.turn }
    }

    fn towards(self, to: Self, k: f32) -> Self {
        Self { at: self.at.lerp(to.at, k), turn: self.turn.slerp(to.turn, k) }
    }
}

/// What is a thing's own in it: a sword is drawn from the left hip, a hammer goes over the shoulder.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    /// How it is held.
    pub rest: Pose,
    /// Where it is when it cannot be seen any more; it comes from there and goes there.
    pub hid: Pose,
    /// What draws its way aside while it comes: it bends towards this, and does not reach it.
    pub by: Pose,
    /// Seconds to go and to come.
    pub down: f32,
    pub up: f32,
    /// How far it sinks when the hand catches its weight, in metres.
    pub sinks: f32,
}

pub fn manner(name: &str) -> Manner {
    match name {
        // A long shaft, from the right hip.
        "Axe" => Manner {
            rest: held(),
            hid: Pose::of([0.34, -0.86, -0.16], [0.10, -0.75, 0.65], [0.0, -0.65, -0.75]),
            by: Pose::of([0.48, -0.40, -0.46], [0.60, 0.40, 0.10], [-0.2, 0.2, -1.0]),
            down: 0.16,
            up: 0.36,
            sinks: 0.030,
        },
        // Up to the shoulder with a swing, and down from there.
        "Hammer" => Manner {
            rest: held(),
            hid: Pose::of([0.36, -0.90, -0.14], [0.10, -0.80, 0.55], [0.0, -0.55, -0.80]),
            by: Pose::of([0.44, 0.02, -0.40], [0.34, 0.70, 0.62], [-0.2, 0.6, -0.8]),
            down: 0.17,
            up: 0.40,
            sinks: 0.050,
        },
        // Its muzzle hangs down, and comes up last.
        "Portal_Gun" => Manner {
            rest: gun(super::portal_gun::HELD, 0.05, 0.0),
            hid: gun(Vec3::new(0.30, -0.78, -0.20), -0.35, -1.15),
            by: gun(Vec3::new(0.30, -0.28, -0.34), -0.20, -0.50),
            down: 0.16,
            up: 0.38,
            sinks: 0.035,
        },
        // Small and light, up from the side.
        "Hop_Glass" => Manner {
            rest: super::hop::held(0.0),
            hid: gun(Vec3::new(0.30, -0.66, -0.18), 0.0, -0.6),
            by: gun(Vec3::new(0.30, -0.30, -0.34), 0.0, 0.0),
            down: 0.13,
            up: 0.26,
            sinks: 0.012,
        },
        // The butt goes to the shoulder, and the barrel follows.
        "Laser_Rifle" => Manner {
            rest: gun(super::rifle::HIP, 0.03, 0.0),
            hid: gun(Vec3::new(0.30, -0.95, -0.06), 0.45, -1.25),
            by: gun(Vec3::new(0.27, -0.26, -0.20), 0.40, -0.40),
            down: 0.16,
            up: 0.35,
            sinks: 0.028,
        },
        // It rises open from the left side, and hovers.
        "Spell_Book" => {
            let at = |at: Vec3, aside: f32| Pose { at, turn: Quat::from_rotation_y(aside) * super::spells::turn_of() };
            Manner { rest: at(super::spells::HELD, 0.0), hid: at(Vec3::new(-0.36, -0.95, -0.22), 0.8), by: at(Vec3::new(-0.34, -0.34, -0.40), 0.4), down: 0.18, up: 0.42, sinks: 0.020 }
        }
        // Out of its sheath on the left hip, with a turn of the wrist.
        _ => Manner {
            rest: held(),
            hid: Pose::of([-0.12, -0.80, -0.16], [-0.25, -0.70, 0.67], [0.2, -0.67, -0.70]),
            by: Pose::of([0.10, -0.24, -0.60], [-0.90, 0.10, -0.35], [0.2, 0.9, -0.3]),
            down: 0.14,
            up: 0.30,
            sinks: 0.014,
        },
    }
}

/// A gun: where its grip is, how far it looks aside and up.
fn gun(at: Vec3, aside: f32, up: f32) -> Pose {
    Pose { at, turn: Quat::from_rotation_y(aside) * Quat::from_rotation_x(up) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing {
    Held,
    Comes,
    Goes,
    Gone,
}

/// So far an arm reaches. What hangs further off comes the rest of the way to the hand.
const ARM: f32 = 0.80;
/// Seconds for the empty hand to get to a thing on its peg, or back from it.
const REACHES: f32 = 0.18;
/// This share of its way up is behind it when it begins to come: nobody sees that part, and an empty hand is waiting.
const BEGUN: f32 = 0.22;
/// The empty hand, out of sight.
const EMPTY: Vec3 = Vec3::new(0.30, -0.80, -0.15);

/// Where one thing is on its way.
#[derive(Debug)]
pub struct Draw {
    doing: Doing,
    t: f32,
    /// How long this takes.
    long: f32,
    start: Off,
    now: Off,
    /// It comes from its peg or goes there, instead of out of sight.
    peg: bool,
    /// It was on its way already and has turned round: no bend in its way then.
    turned: bool,
    rest: Pose,
    /// How still it is, though the hand sways: on its peg wholly. And how still it was when this began.
    calm: f32,
    calmed: f32,
    /// Where the hand is while it does not hold the thing yet, or no more.
    hand: Option<Vec3>,
    /// It goes round the body to its place there or comes from it, and not merely out of sight: where the empty hand set out from, and
    /// how much of the way, from home to where it is held, lies behind it.
    round: Option<(Vec3, f32)>,
    reaches: f32,
}

impl Default for Draw {
    fn default() -> Self {
        Self { doing: Doing::Held, t: 0.0, long: 0.0, start: Off::NONE, now: Off::NONE, peg: false, turned: false, rest: held(), calm: 0.0, calmed: 0.0, hand: None, round: None, reaches: 0.0 }
    }
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Draw {
    /// It is up: now it can strike and shoot.
    pub fn ready(&self) -> bool {
        self.doing == Doing::Held
    }

    pub fn goes(&self) -> bool {
        self.doing == Doing::Goes
    }

    pub fn gone(&self) -> bool {
        self.doing == Doing::Gone
    }

    /// It goes to its peg, or came from there.
    pub fn at_peg(&self) -> bool {
        self.peg
    }

    pub fn hand(&self) -> Option<Vec3> {
        self.hand
    }

    /// Into the hand: from its peg, or from where one carries it.
    pub fn come(&mut self, m: &Manner, peg: bool) {
        let start = Off::between(m.rest, m.hid);
        let calm = if peg { 1.0 } else { 0.0 };
        *self = Self { doing: Doing::Comes, t: if peg { -REACHES } else { m.up * BEGUN }, long: m.up, start, now: start, peg, turned: false, rest: m.rest, calm, calmed: calm, hand: peg.then_some(EMPTY), ..default() };
    }

    /// Wanted after all, while it went.
    pub fn come_back(&mut self, m: &Manner) {
        *self = Self { doing: Doing::Comes, t: 0.0, long: m.up * 0.7, start: self.now, now: self.now, peg: false, turned: true, rest: m.rest, calm: self.calm, calmed: self.calm, hand: None, ..default() };
    }

    /// Out of the hand, from wherever it is now: `now` is what a blow or anything else has made of it.
    pub fn go(&mut self, m: &Manner, now: Off, peg: bool) {
        let start = if self.doing == Doing::Held { now } else { self.now };
        *self = Self { doing: Doing::Goes, t: 0.0, long: if peg { m.up * 0.8 } else { m.down }, start, now: start, peg, turned: false, rest: m.rest, calm: self.calm, calmed: self.calm, hand: None, ..default() };
    }

    /// Into the hand from its place on the body. The empty hand sets out from there, as the eye sees it.
    pub fn come_round(&mut self, m: &Manner, it: &Held, from: Vec3) {
        *self = Self { doing: Doing::Comes, t: -it.reach, long: it.up, rest: m.rest, hand: Some(from), round: Some((from, 0.0)), reaches: it.reach, ..default() };
    }

    /// Back to its place on the body from wherever it is: `now` is what a blow or anything else has made of it.
    pub fn go_round(&mut self, m: &Manner, it: &Held, now: Off) {
        let (start, k) = match (self.doing, self.round) {
            // Not yet in the hand: then it need not go anywhere.
            (Doing::Comes, Some((from, k))) if self.t < 0.0 => {
                self.doing = Doing::Gone;
                self.round = Some((self.hand.unwrap_or(from), k));
                return;
            }
            (Doing::Comes, Some((_, k))) => (Off::NONE, k),
            (Doing::Held, _) => (now, 1.0),
            _ => (self.now, 1.0),
        };
        *self = Self { doing: Doing::Goes, t: 0.0, long: it.away, start, now: start, rest: m.rest, round: Some((Vec3::ZERO, k)), ..default() };
    }

    /// Wanted after all, while it went round.
    pub fn back_round(&mut self, it: &Held) {
        if let Some((_, k)) = self.round {
            (self.doing, self.long, self.t, self.hand) = (Doing::Comes, it.up, 0.0, None);
            self.round = Some((Vec3::ZERO, k));
        }
    }

    /// While what two hands hold is behind the back, the left one has nothing to do with it.
    pub fn one_handed(&self) -> bool {
        self.goes_round() && self.lets_go() >= 1.0
    }

    /// The left hand is still on its way to what comes: it is the one of one's own arm, for the one on the gun is there before the arm is.
    pub fn reaches_out(&self) -> bool {
        self.round.is_some_and(|(_, k)| self.doing != Doing::Held && k < 0.93)
    }

    pub fn goes_round(&self) -> bool {
        self.round.is_some()
    }

    /// Where the hand is, as the eye sees it, if it is not simply where the thing is held.
    pub fn last_hand(&self) -> Option<Vec3> {
        self.hand.or_else(|| self.round.filter(|_| self.doing != Doing::Held).map(|_| self.rest.at + self.now.at))
    }

    /// How near it is to its place on the body: there 1, in the hand 0.
    pub fn home(&self) -> f32 {
        self.round.filter(|_| self.doing != Doing::Held).map_or(0.0, |(_, k)| 1.0 - soft(k))
    }

    /// As `step`, round the body. `way`: where home and the two places on the way are now, as the eye sees them; `near` as in `holds.rs`;
    /// `lift`: how far `apart.rs` moves it once it is in the hand, for the way leads there.
    pub fn step_round(&mut self, it: &Held, way: &Way, near: holds::Near, lift: Vec3, dt: f32) {
        let Some((from, k)) = self.round else { return };
        let rest = self.rest;
        let there = |k: f32, start: Off, gripped: f32| {
            let held = start.on(Pose { at: rest.at + lift, ..rest });
            let p = holds::along(way, held, soft(k));
            Off::between(rest, Pose { at: p.at + it.aside(way, held, soft(k), gripped, near), ..p })
        };
        // On the body it does not sway with the eye.
        self.calm = 1.0 - soft(k);
        match self.doing {
            Doing::Held | Doing::Gone => {}
            Doing::Comes => {
                self.t += dt;
                if self.t < 0.0 {
                    // The hand goes ahead, and the thing waits where it hangs.
                    let far = soft(1.0 + self.t / self.reach());
                    self.now = there(0.0, Off::NONE, far);
                    let hand = from.lerp(self.now.on(rest).at, far);
                    // From the back to the hip it goes round the body too, and where it takes hold it is where the thing is.
                    self.hand = Some(hand + holds::beside(hand, near) * (1.0 - soft((far - 0.8) / 0.2)));
                    self.calm = 1.0;
                    return;
                }
                self.hand = None;
                let k = (k + dt.min(self.t) / self.long.max(1e-3)).min(1.0);
                // What a blow had made of it is forgotten on the way.
                self.start = self.start.towards(Off::NONE, k);
                (self.now, self.round) = (there(k, self.start, 1.0), Some((from, k)));
                if k >= 1.0 {
                    (self.doing, self.now, self.hand, self.round, self.calm) = (Doing::Held, Off::NONE, None, None, 0.0);
                }
            }
            Doing::Goes => {
                self.t += dt;
                let k = (k - dt / self.long.max(1e-3)).max(0.0);
                (self.now, self.round) = (there(k, self.start, 0.0), Some((from, k)));
                if k <= 0.0 {
                    self.doing = Doing::Gone;
                }
            }
        }
    }

    /// How long the empty hand is on its way.
    fn reach(&self) -> f32 {
        self.reaches.max(1e-3)
    }

    /// Where the hand and a thing on its peg meet.
    fn meets(&self, peg: Off) -> Off {
        Off { at: (self.rest.at + peg.at).clamp_length_max(ARM) - self.rest.at, ..peg }
    }

    /// `peg`: where its peg is now, from how it is held.
    pub fn step(&mut self, m: &Manner, peg: Option<Off>, dt: f32) {
        self.t += dt;
        let k = (self.t / self.long.max(1e-3)).clamp(0.0, 1.0);
        let peg = peg.filter(|_| self.peg);
        self.hand = None;
        match self.doing {
            Doing::Held | Doing::Gone => {}
            Doing::Comes => {
                let start = peg.map_or(self.start, |p| self.meets(p));
                let s = soft(k / 0.78);
                self.calm = self.calmed * (1.0 - s);
                let mut now = if self.turned || peg.is_some() {
                    start.towards(Off::NONE, s)
                } else {
                    let by = Off::between(m.rest, m.by);
                    start.towards(by, s).towards(by.towards(Off::NONE, s), s)
                };
                // The hand has it, and gives under its weight.
                let x = ((k - 0.55) / 0.45).max(0.0);
                let sinks = m.sinks * (std::f32::consts::PI * x).sin() * (1.0 - x) * 1.7;
                now.at.y -= sinks;
                now.turn = Quat::from_rotation_x(-sinks * 2.2) * now.turn;
                if let Some(peg) = peg.filter(|_| self.t < 0.0) {
                    let near = soft(1.0 + self.t / REACHES);
                    now = peg.towards(start, near);
                    self.hand = Some(EMPTY.lerp(self.rest.at + start.at, near));
                }
                self.now = now;
                if self.t >= self.long {
                    (self.doing, self.now, self.calm) = (Doing::Held, Off::NONE, 0.0);
                }
            }
            Doing::Goes => {
                let to = peg.map_or(Off::between(m.rest, m.hid), |p| self.meets(p));
                self.calm = if peg.is_some() { self.calmed.max(soft(k)) } else { self.calmed * (1.0 - k) };
                self.now = self.start.towards(to, if peg.is_some() { soft(k) } else { k * k * (1.6 - 0.6 * k) });
                let after = self.t - self.long;
                if let Some(peg) = peg.filter(|_| after > 0.0) {
                    let far = soft(after / REACHES);
                    self.now = to.towards(peg, far);
                    self.hand = Some((self.rest.at + to.at).lerp(EMPTY, far));
                }
                if after >= if peg.is_some() { REACHES } else { 0.0 } {
                    self.doing = Doing::Gone;
                }
            }
        }
    }

    pub fn put_on(&self, pose: Pose) -> Pose {
        self.now.on(pose.towards(self.rest, self.calm))
    }

    /// How far the second hand is from taking hold: 1 is away, 0 has it.
    pub fn lets_go(&self) -> f32 {
        if let Some((_, k)) = self.round.filter(|_| self.doing != Doing::Held) {
            return 1.0 - soft((k - 0.35) / 0.50);
        }
        let k = (self.t / self.long.max(1e-3)).clamp(0.0, 1.0);
        match self.doing {
            Doing::Held => 0.0,
            Doing::Comes => 1.0 - soft((k - 0.40) / 0.45),
            Doing::Goes => soft(k / 0.6),
            Doing::Gone => 1.0,
        }
    }

    /// How bright its lights are: they wake as it comes up, not quite evenly, and fade as it goes.
    pub fn wakes(&self) -> f32 {
        let k = match (self.doing, self.round) {
            (Doing::Comes, Some((_, k))) => k,
            (Doing::Goes, Some((_, k))) => 1.0 - k,
            _ => (self.t / self.long.max(1e-3)).clamp(0.0, 1.0),
        };
        match self.doing {
            // On its peg it is awake.
            _ if self.peg => 1.0,
            Doing::Held => 1.0,
            Doing::Comes => {
                let x = ((k - 0.35) / 0.65).max(0.0);
                (x * x + 0.25 * (x * 21.0).sin() * x * (1.0 - x)).clamp(0.02, 1.0)
            }
            Doing::Goes => 1.0 - 0.9 * k,
            Doing::Gone => 0.1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(&str, f32); 6] = [("Sword", 0.82), ("Axe", 0.56), ("Hammer", 0.62), ("Portal_Gun", 0.0), ("Laser_Rifle", 0.0), ("Spell_Book", 0.0)];
    const DT: f32 = 1.0 / 120.0;

    /// Above the lower edge of the widest picture there is, and before the eye.
    fn seen(p: Vec3) -> bool {
        p.z < -0.02 && p.y.abs() < -p.z * 47.5_f32.to_radians().tan()
    }

    /// Grip and far end. A gun points ahead, a blade along its own +y.
    fn ends(name: &str, long: f32, pose: Pose) -> Vec<Vec3> {
        let along = if long > 0.0 { Vec3::Y * long } else { Vec3::NEG_Z * if name == "Laser_Rifle" { 0.86 } else { 0.28 } };
        (0..=8).map(|i| pose.at + pose.turn * along * (i as f32 / 8.0)).collect()
    }

    #[test]
    fn out_of_the_hand_is_out_of_the_picture_and_in_it_is_as_ever() {
        for (name, long) in ALL {
            let m = manner(name);
            let mut d = Draw::default();
            assert_eq!(d.put_on(m.rest), m.rest);
            d.go(&m, Off::NONE, false);
            (0..60).for_each(|_| d.step(&m, None, DT));
            assert!(d.gone());
            let away = d.put_on(m.rest);
            assert!(ends(name, long, away).iter().all(|p| !seen(*p)), "{name}: {:.2?}", ends(name, long, away));
            d.come(&m, false);
            // It is on its way already, and still not to be seen.
            d.step(&m, None, 0.0);
            assert!(!d.ready() && ends(name, long, d.put_on(m.rest)).iter().all(|p| !seen(*p)), "{name}: {:.2?}", ends(name, long, d.put_on(m.rest)));
            (0..(m.up / DT) as u32 + 2).for_each(|_| d.step(&m, None, DT));
            assert!(d.ready() && d.put_on(m.rest) == m.rest, "{name}");
        }
    }

    #[test]
    fn it_never_jumps_however_often_one_changes_ones_mind() {
        for (name, _) in ALL {
            let m = manner(name);
            let mut d = Draw::default();
            d.come(&m, false);
            d.step(&m, None, 0.0);
            let mut last = d.put_on(m.rest);
            for i in 0..600 {
                if i % 37 == 20 && !d.goes() {
                    d.go(&m, Off::NONE, false);
                } else if i % 37 == 30 && d.goes() {
                    d.come_back(&m);
                }
                d.step(&m, None, DT);
                let now = d.put_on(m.rest);
                assert!(now.at.distance(last.at) < 0.09, "{name}, {i}: {:.3} m in one picture", now.at.distance(last.at));
                assert!(now.turn.angle_between(last.turn) < 0.45 && now.turn.is_normalized(), "{name}, {i}: turns {:.2}", now.turn.angle_between(last.turn));
                last = now;
            }
        }
    }

    #[test]
    fn light_things_are_quicker_than_heavy_ones() {
        let up = |name| manner(name).up;
        assert!(up("Sword") < up("Laser_Rifle") && up("Laser_Rifle") < up("Hammer"));
        assert!(ALL.iter().all(|(name, _)| (0.30..=0.45).contains(&up(name)) && (0.12..=0.20).contains(&manner(name).down)));
    }

    #[test]
    fn from_a_peg_it_comes_from_there_and_goes_back_there() {
        let m = manner("Hammer");
        let peg = Off { at: Vec3::new(-0.2, 0.3, -0.9), turn: Quat::from_rotation_z(2.0) };
        let mut d = Draw::default();
        d.come(&m, true);
        d.step(&m, Some(peg), 0.0);
        assert!(d.now.at.distance(peg.at) < 1e-4 && d.hand() == Some(EMPTY));
        // The hand never goes further than an arm is long, and the thing is in it when it comes away.
        let mut last = d.put_on(m.rest).at;
        while !d.ready() {
            d.step(&m, Some(peg), DT);
            let now = d.put_on(m.rest).at;
            assert!(d.hand().is_none_or(|h| h.length() < ARM + 0.08) && now.distance(last) < 0.12, "{:.3}", now.distance(last));
            assert!(d.hand().is_some() || now.length() < ARM + 0.08, "{now}");
            last = now;
        }
        d.go(&m, Off::NONE, true);
        d.step(&m, Some(peg), 1.0);
        assert!(d.gone() && d.now.at.distance(peg.at) < 1e-4);
    }

    #[test]
    fn a_blow_that_is_broken_off_goes_from_where_it_was() {
        let m = manner("Sword");
        let there = Pose::of([0.09, -0.17, -0.70], [0.06, 0.06, -1.0], [-1.0, -0.40, 0.0]);
        let mut d = Draw::default();
        d.go(&m, Off::between(m.rest, there), false);
        d.step(&m, None, 0.0);
        let now = d.put_on(m.rest);
        assert!(now.at.distance(there.at) < 1e-4 && now.turn.angle_between(there.turn) < 1e-2);
    }

    #[test]
    fn the_second_hand_and_the_lights_come_while_it_comes() {
        let m = manner("Portal_Gun");
        let mut d = Draw::default();
        d.come(&m, false);
        assert!(d.lets_go() == 1.0 && d.wakes() < 0.05);
        (0..60).for_each(|_| d.step(&m, None, DT));
        assert!(d.lets_go() == 0.0 && d.wakes() == 1.0);
    }
}
