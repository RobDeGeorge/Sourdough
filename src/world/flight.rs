//! How the ship moves. No world, no input, no drawing: given what the pilot
//! asks and what lies underneath, work out where she goes. The tests at the
//! bottom are the definition of "she can be flown".
//!
//! She is easy on purpose. Let go of everything and she stops and hangs there;
//! come down as hard as you like and she catches herself at the end.

use bevy::prelude::*;

/// Metres a second: ahead, ahead in a hurry, backwards, up, down.
pub const CRUISE: f32 = 17.0;
pub const FASTEST: f32 = 38.0;
const ASTERN: f32 = 6.0;
const CLIMB: f32 = 8.0;
const SINK: f32 = 6.5;
/// Radians a second, at most.
const TURN: f32 = 1.45;
/// How high she can go, and how far out before the wind turns her back.
/// From higher up the end of the sea would show.
pub const CEILING: f32 = 115.0;
pub const EDGE: f32 = 235.0;
/// Ground steeper than this will not hold her.
const STEEP: f32 = 0.90;
/// Engines this far up can carry her.
const LIFTS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Air,
    Ground,
    Water,
}

#[derive(Clone, Copy, Debug)]
pub struct Craft {
    /// The middle of her waterline.
    pub pos: Vec3,
    pub vel: Vec3,
    pub heading: f32,
    pub turn: f32,
    /// Bow up, and left wing down, in radians.
    pub nose: f32,
    pub bank: f32,
    /// Which way her deck faces: along the slope she stands on.
    pub up: Vec3,
    /// 0 engines cold, 1 all they have.
    pub power: f32,
    /// 0 a glow in the nozzles, 1 the long flame of a pilot in a hurry.
    pub burn: f32,
    /// Whether the burner is asked for: the flame itself takes a moment.
    pub boost: bool,
    /// 0 the pods hold her up, 1 they push her along.
    pub cruise: f32,
    /// 1 when the legs are down.
    pub legs: f32,
    /// How far the legs have given, and how fast.
    pub sag: f32,
    sagging: f32,
    pub footing: Footing,
}

/// What the pilot asks for. All zero, with nobody aboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Helm {
    pub manned: bool,
    /// -1 to 1.
    pub ahead: f32,
    pub rise: f32,
    pub hurry: bool,
    /// Where the pilot looks: she follows.
    pub yaw: f32,
    pub pitch: f32,
}

/// Where she would come to rest from here.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    /// How high `Craft::pos` would then be.
    pub height: f32,
    pub up: Vec3,
}

/// What happened this tick that can be heard or seen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Felt {
    /// How fast she was sinking as she touched ground or water.
    pub landed: Option<f32>,
    pub left: bool,
    /// Too steep to stand on.
    pub steep: bool,
}

fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The short way round from one bearing to another.
pub fn between(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Craft {
    pub fn resting(pos: Vec3, heading: f32) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            heading,
            turn: 0.0,
            nose: 0.0,
            bank: 0.0,
            up: Vec3::Y,
            power: 0.0,
            burn: 0.0,
            boost: false,
            cruise: 0.0,
            legs: 1.0,
            sag: 0.0,
            sagging: 0.0,
            footing: Footing::Ground,
        }
    }

    pub fn way(&self) -> Quat {
        Quat::from_rotation_y(self.heading)
    }

    pub fn fore(&self) -> Vec3 {
        self.way() * Vec3::NEG_Z
    }

    pub fn attitude(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.up) * self.way() * Quat::from_rotation_x(self.nose) * Quat::from_rotation_z(self.bank)
    }

    /// Something solid pushed back: `out` is away from it.
    pub fn bump(&mut self, out: Vec3, deep: f32) -> f32 {
        self.pos += out * deep;
        let into = -self.vel.dot(out);
        if into > 0.0 {
            self.vel += out * into * 1.25;
        }
        into.max(0.0)
    }

    pub fn step(&mut self, helm: &Helm, rest: Option<Rest>, water: Option<f32>, dt: f32) -> Felt {
        let mut felt = Felt::default();
        // Nobody at the stick: she sets herself down.
        let helm = if helm.manned { *helm } else { Helm { rise: if self.footing == Footing::Air { -0.7 } else { 0.0 }, yaw: self.heading, ..default() } };
        let under = rest.map_or(f32::MIN, |r| r.height).max(water.unwrap_or(f32::MIN));
        let afloat = water.is_some_and(|w| rest.is_none_or(|r| r.height < w));
        let high = self.pos.y - under;

        let asks = helm.ahead.abs().max(helm.rise.max(0.0));
        let want = match self.footing {
            Footing::Air => 0.46 + 0.22 * asks + if helm.hurry && asks > 0.1 { 0.32 } else { 0.0 },
            _ if !helm.manned => 0.0,
            _ => 0.14 + 0.62 * asks,
        };
        self.power += (want - self.power) * ease(if want > self.power { 2.0 } else { 1.1 }, dt);
        // The flame is there in a third of a second, and dies away softly.
        let burn = if helm.hurry && asks > 0.1 && self.footing != Footing::Ground { 1.0 } else { 0.0 };
        self.boost = burn > 0.0;
        self.burn += (burn - self.burn) * ease(if burn > self.burn { 8.0 } else { 2.2 }, dt);

        let fore = self.fore();
        let along = self.vel.dot(fore);
        let mut deck = Vec3::Y;
        let (mut nose, mut bank) = (0.0, 0.0);
        match self.footing {
            Footing::Air => {
                let top = if helm.hurry { FASTEST } else { CRUISE };
                let goal = if helm.ahead > 0.0 { top * helm.ahead } else { ASTERN * helm.ahead };
                let pull = if goal > along { 0.75 } else { 0.85 };
                let speed = along + (goal - along) * ease(pull, dt);
                // Wings bite: sideways drift dies, sooner the faster she goes.
                let across = self.vel.with_y(0.0) - fore * along;
                let flat = fore * speed + across * (-(1.1 + 0.05 * along.abs()) * dt).exp();

                // At a walk she rises and sinks on her engines; at speed she goes where she points.
                let flying = smooth(4.0, 14.0, speed);
                let mut climb = helm.rise * if helm.rise > 0.0 { CLIMB } else { SINK } * if helm.hurry { 1.5 } else { 1.0 };
                climb += speed * helm.pitch.sin() * flying;
                // She never meets the ground faster than she can take.
                climb = climb.max(-(0.75 + 1.1 * high.max(0.0)));
                if helm.rise >= 0.0 && high < 1.6 && !(helm.pitch < -0.12 && flying > 0.2) {
                    climb = climb.max((1.6 - high) * 1.6);
                }
                climb = climb.min((CEILING - self.pos.y) * 0.6);
                // Slow to change, but quick to catch herself close to the ground.
                let catches = if climb > self.vel.y && high < 14.0 { 8.0 } else { 2.2 };
                self.vel = flat.with_y(self.vel.y + (climb - self.vel.y) * ease(catches, dt));

                let out = self.pos.with_y(0.0);
                if out.length() > EDGE {
                    self.vel -= out.normalize() * (out.length() - EDGE).min(30.0) * 1.6 * dt;
                }

                let turn = (between(self.heading, helm.yaw) * 2.4).clamp(-TURN, TURN);
                self.turn += (turn - self.turn) * ease(4.5, dt);
                nose = helm.pitch * 0.85 * flying - (goal - along).clamp(-12.0, 12.0) * 0.010 * (1.0 - flying * 0.6);
                bank = (self.turn * (0.05 + 0.024 * speed.abs())).clamp(-0.75, 0.75);
                self.pos += self.vel * dt;

                let high = self.pos.y - under;
                if high <= 0.02 && self.vel.y <= 0.3 && helm.rise <= 0.0 {
                    let holds = afloat || rest.is_some_and(|r| r.up.y > STEEP);
                    if holds {
                        felt.landed = Some(-self.vel.y);
                        self.sagging = self.vel.y.max(-3.0);
                        self.footing = if afloat { Footing::Water } else { Footing::Ground };
                        self.vel.y = 0.0;
                    } else {
                        // Hang over it, sliding off downhill.
                        felt.steep = true;
                        if let Some(r) = rest {
                            self.vel += r.up.with_y(0.0) * 9.0 * dt;
                        }
                        self.vel.y = self.vel.y.max(0.0);
                    }
                }
                self.pos.y = self.pos.y.max(under);
            }
            Footing::Ground => {
                self.vel = self.vel.with_y(0.0) * (-5.0 * dt).exp();
                self.pos += self.vel * dt;
                self.turn *= (-6.0 * dt).exp();
                if let Some(r) = rest {
                    self.pos.y += (r.height - self.pos.y) * ease(12.0, dt);
                    deck = r.up;
                }
                if afloat && water.is_some_and(|w| w > self.pos.y + 0.05) {
                    self.footing = Footing::Water;
                }
            }
            Footing::Water => {
                let goal = if helm.ahead > 0.0 { if helm.hurry { 16.0 } else { 7.0 } } else { 3.0 } * helm.ahead;
                let speed = along + (goal - along) * ease(0.5, dt);
                let across = self.vel.with_y(0.0) - fore * along;
                self.vel = fore * speed + across * (-2.2 * dt).exp();
                let bite = if helm.ahead.abs() > 0.05 { 1.0 } else { 0.0 };
                let turn = (between(self.heading, helm.yaw) * 1.5).clamp(-0.7, 0.7) * bite;
                self.turn += (turn - self.turn) * ease(2.0, dt);
                nose = 0.10 * smooth(3.0, 12.0, speed);
                bank = self.turn * 0.12;
                self.pos += self.vel * dt;
                match water {
                    Some(w) if afloat => self.pos.y += (w - self.pos.y) * ease(5.0, dt),
                    _ => self.footing = Footing::Ground,
                }
            }
        }
        if self.footing != Footing::Air && felt.landed.is_none() {
            let off = helm.rise > 0.1 || (self.footing == Footing::Ground && helm.ahead > 0.5);
            if off && self.power > LIFTS {
                self.footing = Footing::Air;
                self.vel.y = 1.4;
                felt.left = true;
            }
        }
        self.heading += self.turn * dt;
        self.nose += (nose - self.nose) * ease(2.6, dt);
        self.bank += (bank - self.bank) * ease(3.2, dt);
        self.up = self.up.lerp(deck, ease(4.0, dt)).normalize_or(Vec3::Y);

        let cruise = if self.footing == Footing::Air { smooth(5.0, 15.0, self.vel.dot(self.fore())) } else { 0.0 };
        self.cruise += (cruise - self.cruise) * ease(1.8, dt);
        // Legs come out in time, and over water stay in.
        let down = match self.footing {
            Footing::Air => high < 9.0 && !afloat && self.cruise < 0.5,
            Footing::Ground => true,
            Footing::Water => false,
        };
        self.legs = self.legs.clamp(0.0, 1.0) + (if down { dt } else { -dt }) * 0.9;
        self.legs = self.legs.clamp(0.0, 1.0);
        self.sagging += (-self.sag * 90.0 - self.sagging * 9.0) * dt;
        self.sag = (self.sag + self.sagging * dt).clamp(-0.22, 0.08);
        felt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 64.0;
    const FLAT: Rest = Rest { height: 1.0, up: Vec3::Y };

    fn fly(craft: &mut Craft, helm: Helm, rest: Option<Rest>, water: Option<f32>, seconds: f32) -> Felt {
        let mut all = Felt::default();
        for _ in 0..(seconds / DT) as u32 {
            let f = craft.step(&helm, rest, water, DT);
            assert!(craft.pos.is_finite() && craft.vel.is_finite() && craft.attitude().is_finite());
            all.landed = all.landed.or(f.landed);
            all.left |= f.left;
            all.steep |= f.steep;
        }
        all
    }

    fn manned() -> Helm {
        Helm { manned: true, ..default() }
    }

    fn aloft(high: f32) -> Craft {
        Craft { footing: Footing::Air, ..Craft::resting(Vec3::Y * high, 0.0) }
    }

    #[test]
    fn she_only_blows_a_long_flame_in_a_hurry() {
        let mut c = aloft(20.0);
        let ahead = Helm { ahead: 1.0, ..manned() };
        fly(&mut c, ahead, None, None, 6.0);
        assert_eq!(c.burn, 0.0);
        fly(&mut c, Helm { hurry: true, ..ahead }, None, None, 0.34);
        assert!(c.burn > 0.9, "{}", c.burn);
        fly(&mut c, ahead, None, None, 0.3);
        assert!((0.3..0.8).contains(&c.burn), "softly: {}", c.burn);
        fly(&mut c, ahead, None, None, 3.0);
        assert!(c.burn < 0.01);
        // In a hurry to do nothing.
        fly(&mut c, Helm { hurry: true, ..manned() }, None, None, 1.0);
        assert!(c.burn < 0.01);
    }

    #[test]
    fn stands_still_until_asked() {
        let mut c = Craft::resting(Vec3::Y, 0.3);
        fly(&mut c, manned(), Some(FLAT), None, 5.0);
        assert_eq!(c.footing, Footing::Ground);
        assert!((c.pos - Vec3::Y).length() < 0.01, "{:?}", c.pos);
    }

    #[test]
    fn takes_off_and_hangs_there() {
        let mut c = Craft::resting(Vec3::Y, 0.0);
        let felt = fly(&mut c, Helm { rise: 1.0, ..manned() }, Some(FLAT), None, 4.0);
        assert!(felt.left && c.pos.y > 8.0, "{:?}", c.pos);
        fly(&mut c, manned(), Some(FLAT), None, 3.0);
        let there = c.pos;
        fly(&mut c, manned(), Some(FLAT), None, 5.0);
        assert!(c.pos.distance(there) < 0.3 && c.vel.length() < 0.05);
    }

    #[test]
    fn goes_where_the_pilot_looks() {
        let mut c = aloft(40.0);
        // Left a quarter turn: from -z to -x.
        fly(&mut c, Helm { ahead: 1.0, yaw: std::f32::consts::FRAC_PI_2, ..manned() }, Some(FLAT), None, 8.0);
        assert!(c.vel.x < -14.0 && c.vel.z.abs() < 2.0, "{:?}", c.vel);
        let yaw = c.heading;
        fly(&mut c, Helm { ahead: 1.0, yaw, pitch: 0.5, ..manned() }, Some(FLAT), None, 3.0);
        assert!(c.vel.y > 5.0, "{:?}", c.vel);
    }

    #[test]
    fn a_turn_leans_into_itself() {
        let mut c = aloft(40.0);
        fly(&mut c, Helm { ahead: 1.0, ..manned() }, None, None, 5.0);
        fly(&mut c, Helm { ahead: 1.0, yaw: 2.5, ..manned() }, None, None, 0.8);
        // Turning left, the right wing is the high one.
        assert!((c.attitude() * Vec3::X).y > 0.2);
    }

    #[test]
    fn lands_softly_from_any_height() {
        let mut c = aloft(60.0);
        let felt = fly(&mut c, Helm { rise: -1.0, hurry: true, ..manned() }, Some(FLAT), None, 25.0);
        assert_eq!(c.footing, Footing::Ground);
        assert!(felt.landed.unwrap() < 1.6, "{:?}", felt.landed);
        assert!((c.pos.y - 1.0).abs() < 0.02 && c.legs == 1.0);
    }

    #[test]
    fn a_dive_does_not_go_through_the_floor() {
        let mut c = aloft(50.0);
        for _ in 0..1500 {
            c.step(&Helm { ahead: 1.0, hurry: true, pitch: -1.3, ..manned() }, Some(FLAT), None, DT);
            assert!(c.pos.y >= 0.99);
        }
    }

    #[test]
    fn floats_and_leaves_the_water() {
        let mut c = aloft(12.0);
        fly(&mut c, Helm { rise: -1.0, ..manned() }, Some(Rest { height: -3.0, up: Vec3::Y }), Some(0.0), 12.0);
        assert_eq!(c.footing, Footing::Water);
        assert!(c.pos.y.abs() < 0.03 && c.legs == 0.0);
        fly(&mut c, Helm { ahead: 1.0, ..manned() }, None, Some(0.0), 5.0);
        assert!(c.footing == Footing::Water && c.pos.z < -8.0, "{:?}", c.pos);
        fly(&mut c, Helm { rise: 1.0, ..manned() }, None, Some(0.0), 4.0);
        assert!(c.footing == Footing::Air && c.pos.y > 5.0);
    }

    #[test]
    fn will_not_stand_on_a_cliff() {
        let mut c = aloft(6.0);
        let slope = Rest { height: 1.0, up: Vec3::new(1.0, 1.0, 0.0).normalize() };
        let felt = fly(&mut c, Helm { rise: -1.0, ..manned() }, Some(slope), None, 8.0);
        assert!(felt.steep && c.footing == Footing::Air && c.pos.x > 1.0);
    }

    #[test]
    fn left_alone_she_lands_and_goes_cold() {
        let mut c = aloft(30.0);
        c.vel = Vec3::new(10.0, 0.0, -12.0);
        fly(&mut c, Helm::default(), Some(FLAT), None, 30.0);
        assert!(c.footing == Footing::Ground && c.power < 0.02 && c.vel.length() < 0.01);
    }

    #[test]
    fn neither_the_edge_nor_the_ceiling_can_be_passed() {
        let mut c = aloft(20.0);
        fly(&mut c, Helm { ahead: 1.0, hurry: true, pitch: 0.7, ..manned() }, None, None, 60.0);
        assert!(c.pos.y < CEILING + 1.0, "{:?}", c.pos);
        assert!(c.pos.with_y(0.0).length() < EDGE + 35.0, "{:?}", c.pos);
    }
}
