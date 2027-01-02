//! How the ship moves. No world, no input, no drawing: given what the pilot
//! asks and what lies underneath, work out where she goes. The tests at the
//! bottom are the definition of "she can be flown".
//!
//! She is easy on purpose. Let go of everything and she stops and hangs there;
//! come down as hard as you like and she catches herself at the end.

use crate::feel::Feel;
use bevy::prelude::*;

/// Metres a second: ahead, and ahead in a hurry.
pub const CRUISE: f32 = 17.0;
pub const FASTEST: f32 = 38.0;
/// The same with the switch `ship_dash`: 220 km/h.
pub const SURGE: f32 = 61.0;

/// What one feels flying her, all in one place so that it can be tried while the game runs: `ships.rs` has the page's words for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feels {
    /// Metres a second: ahead, ahead in a hurry, backwards, up, down.
    pub cruise: f32,
    pub hurry: f32,
    pub astern: f32,
    pub climbs: f32,
    pub sinks: f32,
    /// How she gains speed and loses it, and how soon she rises or falls as she is asked: so much of what is missing a second.
    pub gathers: f32,
    pub brakes: f32,
    pub heeds: f32,
    /// How hard the burner pushes.
    pub push: f32,
    /// Radians a second, at most; how closely her bow follows the pilot's eyes; how soon a drift to the side dies.
    pub turns: f32,
    pub follows: f32,
    pub grips: f32,
    /// How far she leans at most, radians.
    pub leans: f32,
    /// A barrel roll: seconds once round, and metres to the side.
    pub roll: f32,
    pub aside: f32,
    /// Under water, metres a second: ahead, ahead in a hurry, up and down on her engines.
    pub dives: f32,
    pub dives_fast: f32,
    pub heaves: f32,
    /// How far the horizon tips in a roll seen from behind her, and how much wider one sees at full speed, in radians.
    pub tips: f32,
    pub wider: f32,
    /// Metres the eye falls back behind her while the burner pushes.
    pub back: f32,
}

impl Default for Feels {
    fn default() -> Self {
        Self {
            cruise: CRUISE,
            hurry: SURGE,
            astern: 6.0,
            climbs: 8.0,
            sinks: 6.5,
            gathers: 0.75,
            brakes: BRAKES,
            heeds: 2.2,
            push: 0.75,
            turns: 1.45,
            follows: FOLLOWS,
            grips: GRIPS,
            leans: LEANS,
            roll: 0.9,
            aside: 6.0,
            dives: 9.7,
            dives_fast: 14.0,
            heaves: 4.0,
            tips: 0.52,
            wider: 0.157,
            back: 2.0,
        }
    }
}

impl Feels {
    /// What of it belongs to the eye and not to her: as it stands in `feel.json`, or was moved on the Dev page.
    pub fn seen(self, feel: &Feel) -> Self {
        let get = |name: &str, usual| feel.get(&format!("ship.{name}"), usual);
        Self { tips: get("tips", self.tips), wider: get("wider", self.wider), back: get("back", self.back), ..self }
    }
}

/// As built; what goes with each of these is reckoned from them.
const BRAKES: f32 = 0.85;
const FOLLOWS: f32 = 2.4;
const GRIPS: f32 = 1.1;
const LEANS: f32 = 0.75;
/// So high up at least she rolls.
const ROLLS_FROM: f32 = 5.0;
/// How high she can go, and how far out before the wind turns her back.
/// From higher up the end of the sea would show.
pub const CEILING: f32 = 115.0;
pub const EDGE: f32 = 235.0;
/// Under water she comes up by herself, metres a second.
const FLOATS_UP: f32 = 0.7;
/// Coming up faster than this she leaps out.
const LEAPS: f32 = 3.0;
/// She goes under in flight only with the bow this far down, in radians, and this much way on: lower than one looks when skimming.
const PLUNGES: f32 = -0.35;
const PLUNGES_FROM: f32 = 9.0;
/// And from where she floats, when "down" has been let go and is then held this long.
const HOLDS_DOWN: f32 = 0.35;
/// Ground steeper than this will not hold her.
const STEEP: f32 = 0.90;
/// Engines this far up can carry her.
const LIFTS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Air,
    Ground,
    Water,
    /// Below the surface: the switch `ship_dives`.
    Under,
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
    /// A barrel roll: -1 to the left, 1 to the right, 0 none; how much of it is done; which one comes after it.
    rolling: f32,
    rolled: f32,
    next: f32,
    /// Something was in the way: the rest of it goes round on the spot.
    held: bool,
    /// How far out the wind turns her back.
    pub edge: f32,
    /// The current that does the same under water.
    stream: Vec3,
    /// Afloat: seconds "down" has been held, or none while it is still the one that brought her down.
    down: Option<f32>,
    pub feels: Feels,
}

/// What the pilot asks for. All zero, with nobody aboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Helm {
    pub manned: bool,
    /// -1 to 1.
    pub ahead: f32,
    pub rise: f32,
    pub hurry: bool,
    /// In a hurry she may go as fast as `SURGE`.
    pub swift: bool,
    /// A barrel roll is asked for: -1 left, 1 right.
    pub roll: f32,
    /// She may go under water.
    pub dives: bool,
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
    /// How fast she was as she went under, and as she came out again.
    pub dived: Option<f32>,
    pub rose: Option<f32>,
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
            rolling: 0.0,
            rolled: 0.0,
            next: 0.0,
            held: false,
            edge: EDGE,
            stream: Vec3::ZERO,
            down: None,
            feels: Feels::default(),
        }
    }

    pub fn way(&self) -> Quat {
        Quat::from_rotation_y(self.heading)
    }

    pub fn fore(&self) -> Vec3 {
        self.way() * Vec3::NEG_Z
    }

    pub fn attitude(&self) -> Quat {
        self.level() * Quat::from_rotation_z(self.round())
    }

    /// The same without the barrel roll.
    pub fn level(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.up) * self.way() * Quat::from_rotation_x(self.nose) * Quat::from_rotation_z(self.bank)
    }

    /// How far round a barrel roll has brought her, in radians: left wing down first, or the right one.
    fn round(&self) -> f32 {
        -self.rolling * std::f32::consts::TAU * smooth(0.0, 1.0, self.rolled)
    }

    /// How fast she rolls: -1 to the left, 1 to the right, most in the middle of it.
    pub fn whirl(&self) -> f32 {
        self.rolling * 4.0 * self.rolled * (1.0 - self.rolled)
    }

    /// 1 when the burner pushes her as fast as she goes; never without the switch.
    pub fn dash(&self) -> f32 {
        self.burn * smooth(FASTEST + 1.0, (self.feels.hurry - 3.0).max(FASTEST + 2.0), self.vel.length())
    }

    fn roll(&mut self, asked: f32, high: f32, dt: f32) {
        if asked != 0.0 && self.footing == Footing::Air && high > ROLLS_FROM {
            if self.rolling == 0.0 {
                (self.rolling, self.rolled, self.held) = (asked.signum(), 0.0, false);
            } else {
                self.next = asked.signum();
            }
        }
        if self.rolling == 0.0 {
            return;
        }
        let was = smooth(0.0, 1.0, self.rolled);
        self.rolled = (self.rolled + dt / self.feels.roll).min(1.0);
        if self.footing == Footing::Air && !self.held {
            self.pos += self.way() * Vec3::X * self.rolling * self.feels.aside * (smooth(0.0, 1.0, self.rolled) - was);
        }
        if self.rolled >= 1.0 {
            let next = if self.footing == Footing::Air && high > ROLLS_FROM { self.next } else { 0.0 };
            (self.rolling, self.rolled, self.next, self.held) = (next, 0.0, 0.0, false);
        }
    }

    /// Something solid pushed back: `out` is away from it.
    pub fn bump(&mut self, out: Vec3, deep: f32) -> f32 {
        self.pos += out * deep;
        self.held = true;
        let into = -self.vel.dot(out);
        if into > 0.0 {
            self.vel += out * into * 1.25;
        }
        into.max(0.0)
    }

    pub fn step(&mut self, helm: &Helm, rest: Option<Rest>, water: Option<f32>, dt: f32) -> Felt {
        let mut felt = Felt::default();
        let feels = self.feels;
        // Nobody at the stick: she sets herself down.
        let helm = if helm.manned { *helm } else { Helm { rise: if self.footing == Footing::Air { -0.7 } else { 0.0 }, yaw: self.heading, ..default() } };
        let under = rest.map_or(f32::MIN, |r| r.height).max(water.unwrap_or(f32::MIN));
        let afloat = water.is_some_and(|w| rest.is_none_or(|r| r.height < w));
        let high = self.pos.y - under;

        // Bow down over the sea and on she goes: nobody catches her then.
        let plunges = helm.dives && helm.manned && afloat && helm.pitch < PLUNGES && self.vel.dot(self.fore()) > PLUNGES_FROM;

        let asks = helm.ahead.abs().max(helm.rise.max(0.0));
        let want = match self.footing {
            Footing::Under => 0.30 + 0.35 * asks,
            Footing::Air => 0.46 + 0.22 * asks + if helm.hurry && asks > 0.1 { 0.32 } else { 0.0 },
            _ if !helm.manned => 0.0,
            _ => 0.14 + 0.62 * asks,
        };
        self.power += (want - self.power) * ease(if want > self.power { 2.0 } else { 1.1 }, dt);
        // The flame is there in a third of a second, and dies away softly.
        let burn = if helm.hurry && asks > 0.1 && !matches!(self.footing, Footing::Ground | Footing::Under) { 1.0 } else { 0.0 };
        self.boost = burn > 0.0;
        self.burn += (burn - self.burn) * ease(if burn > self.burn { 8.0 } else { 2.2 }, dt);

        // The current is not her own way: below, she steers and rises by what she makes through the water.
        self.vel -= std::mem::take(&mut self.stream);
        let fore = self.fore();
        let along = self.vel.dot(fore);
        let mut deck = Vec3::Y;
        let (mut nose, mut bank) = (0.0, 0.0);
        match self.footing {
            Footing::Air => {
                let top = match (helm.hurry, helm.swift) {
                    (true, true) => feels.hurry,
                    (true, false) => FASTEST.max(feels.cruise),
                    _ => feels.cruise,
                };
                let goal = if helm.ahead > 0.0 { top * helm.ahead } else { feels.astern * helm.ahead };
                let pull = match (goal > along, helm.swift) {
                    // It comes with the flame, and is felt.
                    (true, true) if helm.hurry => feels.gathers + feels.push * self.burn,
                    (false, true) if along > feels.cruise => 0.6 * (feels.brakes / BRAKES),
                    (true, _) => feels.gathers,
                    (false, _) => feels.brakes,
                };
                let speed = along + (goal - along) * ease(pull, dt);
                // Wings bite: sideways drift dies, sooner the faster she goes.
                let across = self.vel.with_y(0.0) - fore * along;
                let flat = fore * speed + across * (-(1.1 + 0.05 * along.abs()) * (feels.grips / GRIPS) * dt).exp();

                // At a walk she rises and sinks on her engines; at speed she goes where she points.
                let flying = smooth(4.0, 14.0, speed);
                let mut climb = helm.rise * if helm.rise > 0.0 { feels.climbs } else { feels.sinks } * if helm.hurry { 1.5 } else { 1.0 };
                climb += speed * helm.pitch.sin() * flying;
                // She never meets the ground faster than she can take.
                if !plunges {
                    climb = climb.max(-(0.75 + 1.1 * high.max(0.0)));
                }
                if helm.rise >= 0.0 && high < 1.6 && !(helm.pitch < -0.12 && flying > 0.2) {
                    climb = climb.max((1.6 - high) * 1.6);
                }
                climb = climb.min((CEILING - self.pos.y) * 0.6);
                // Slow to change, but quick to catch herself close to the ground.
                let catches = if !plunges && climb > self.vel.y && high < 14.0_f32.max(-0.6 * self.vel.y) {
                    8.0
                } else if climb < self.vel.y && self.pos.y > CEILING - 50.0 {
                    // However softly she heeds: the ceiling holds.
                    feels.heeds.max(2.2)
                } else {
                    feels.heeds
                };
                self.vel = flat.with_y(self.vel.y + (climb - self.vel.y) * ease(catches, dt));

                let out = self.pos.with_y(0.0);
                if out.length() > self.edge {
                    // The burner alone would push through the wind of old.
                    let blows = if helm.hurry && helm.swift { 5.0 } else { 1.6 };
                    self.vel -= out.normalize() * (out.length() - self.edge).min(30.0) * blows * dt;
                }

                let turn = (between(self.heading, helm.yaw) * feels.follows).clamp(-feels.turns, feels.turns);
                // Both together, or she would swing past where one looks.
                self.turn += (turn - self.turn) * ease(4.5 * (feels.follows / FOLLOWS), dt);
                nose = helm.pitch * 0.85 * flying - (goal - along).clamp(-12.0, 12.0) * 0.010 * (1.0 - flying * 0.6);
                bank = (self.turn * (0.05 + 0.024 * speed.abs()) * (feels.leans / LEANS)).clamp(-feels.leans, feels.leans);
                self.pos += self.vel * dt;
                self.roll(helm.roll, high, dt);

                let high = self.pos.y - under;
                if plunges && high < 0.0 {
                    felt.dived = Some(self.vel.length());
                    self.footing = Footing::Under;
                } else if !plunges && high <= 0.02 && self.vel.y <= 0.3 && helm.rise <= 0.0 {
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
                if self.footing != Footing::Under {
                    self.pos.y = self.pos.y.max(under);
                }
            }
            Footing::Under => {
                let top = if helm.hurry { feels.dives_fast.max(feels.dives) } else { feels.dives };
                // `along` is over the sea bed; with the bow down or up less of her speed goes there.
                let pitch = helm.pitch.clamp(-1.2, 1.2);
                let top = top * pitch.cos();
                let goal = if helm.ahead > 0.0 { top } else { 3.0 } * helm.ahead;
                // Water takes the speed of flying off her at once, but not at one stroke.
                let speed = along + (goal - along) * ease(if along > top { 1.7 } else { 0.8 }, dt);
                let across = (self.vel - fore * along).with_y(0.0);
                let way = smooth(1.0, 5.0, speed);
                let alone = helm.ahead.abs() < 0.05 && helm.rise.abs() < 0.05;
                let mut climb = helm.rise * feels.heaves + speed * pitch.tan() * way;
                if alone {
                    climb += FLOATS_UP;
                }
                let sinks = self.vel.y + (climb - self.vel.y) * ease(if self.vel.y < -feels.heaves { 1.9 } else { 1.3 }, dt);
                self.vel = (fore * speed + across * (-1.6 * dt).exp()).with_y(sinks);
                let out = self.pos.with_y(0.0);
                if out.length() > self.edge {
                    self.stream = -out.normalize() * (out.length() - self.edge).min(25.0) * 0.8;
                    self.vel += self.stream;
                }
                let turn = (between(self.heading, helm.yaw) * 1.5).clamp(-0.8, 0.8);
                self.turn += (turn - self.turn) * ease(2.2, dt);
                nose = helm.pitch * 0.9 * way;
                bank = (self.turn * 0.05 * speed.abs()).clamp(-0.4, 0.4);
                self.pos += self.vel * dt;
                // The sea bed carries her, and she slides along it.
                if let Some(r) = rest
                    && self.pos.y < r.height
                {
                    self.pos.y = r.height;
                    let into = -self.vel.dot(r.up);
                    if into > 0.0 {
                        self.vel += r.up * into;
                    }
                }
                match water {
                    Some(w) if self.pos.y < w => {}
                    Some(w) if self.vel.y < LEAPS => {
                        self.footing = Footing::Water;
                        self.pos.y = w;
                        self.vel.y = 0.0;
                    }
                    // Out she shoots, or the water has ended.
                    _ => {
                        felt.rose = Some(self.vel.length());
                        self.vel.y *= 1.25;
                        self.footing = Footing::Air;
                    }
                }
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
        // From where she floats, down on her engines: not by the same "down" that set her on the water.
        self.down = match (self.footing, self.down) {
            (Footing::Water, None) if helm.rise > -0.1 => Some(0.0),
            (Footing::Water, Some(held)) if helm.rise < -0.1 => Some(held + dt),
            (Footing::Water, Some(_)) => Some(0.0),
            _ => None,
        };
        if self.footing == Footing::Water && felt.landed.is_none() && helm.dives && helm.manned && afloat && (self.down.is_some_and(|held| held > HOLDS_DOWN) || plunges) && rest.is_none_or(|r| r.height < self.pos.y - 1.5) {
            felt.dived = Some(self.vel.length());
            self.footing = Footing::Under;
            self.pos.y -= 0.05;
            self.vel.y = -0.8;
        }
        if matches!(self.footing, Footing::Ground | Footing::Water) && felt.landed.is_none() {
            let off = helm.rise > 0.1 || (self.footing == Footing::Ground && helm.ahead > 0.5);
            if off && self.power > LIFTS {
                self.footing = Footing::Air;
                self.vel.y = 1.4;
                felt.left = true;
            }
        }
        if self.footing != Footing::Air {
            self.roll(0.0, 0.0, dt);
        }
        self.heading += self.turn * dt;
        self.nose += (nose - self.nose) * ease(2.6, dt);
        self.bank += (bank - self.bank) * ease(3.2, dt);
        self.up = self.up.lerp(deck, ease(4.0, dt)).normalize_or(Vec3::Y);

        let cruise = match self.footing {
            Footing::Air => smooth(5.0, 15.0, self.vel.dot(self.fore())),
            Footing::Under => smooth(0.5, 4.0, self.vel.dot(self.fore())),
            _ => 0.0,
        };
        self.cruise += (cruise - self.cruise) * ease(1.8, dt);
        // Legs come out in time, and over water stay in.
        let down = match self.footing {
            Footing::Air => high < 9.0 && !afloat && self.cruise < 0.5,
            Footing::Ground => true,
            Footing::Water | Footing::Under => false,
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

    #[test]
    fn the_file_of_numbers_says_what_the_ship_came_with() {
        assert_eq!(Feels::default().seen(&Feel::of_the_file()), Feels::default());
        assert_eq!(Feels::default().seen(&Feel::default()), Feels::default());
    }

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

    /// Far from where the wind turns her back: at full speed that comes within four seconds.
    fn at_sea(high: f32) -> Craft {
        Craft { edge: 1e6, ..aloft(high) }
    }

    #[test]
    fn with_the_switch_a_hurry_is_two_hundred_and_twenty() {
        let mut c = at_sea(40.0);
        let ahead = Helm { ahead: 1.0, swift: true, ..manned() };
        fly(&mut c, ahead, None, None, 6.0);
        assert!((c.vel.length() - CRUISE).abs() < 0.5 && c.dash() == 0.0);
        let dash = Helm { hurry: true, ..ahead };
        fly(&mut c, dash, None, None, 1.0);
        assert!((38.0..52.0).contains(&c.vel.length()), "{}", c.vel.length());
        fly(&mut c, dash, None, None, 2.0);
        assert!(c.vel.length() > 59.0 && c.vel.length() <= SURGE && c.dash() > 0.95, "{}", c.vel.length());
        // Let go, and it ebbs away.
        fly(&mut c, ahead, None, None, 1.0);
        assert!((34.0..46.0).contains(&c.vel.length()), "{}", c.vel.length());
        // Without it she flies as ever.
        let mut old = at_sea(40.0);
        fly(&mut old, Helm { swift: false, ..dash }, None, None, 12.0);
        assert!((old.vel.length() - FASTEST).abs() < 0.5 && old.dash() == 0.0);
    }

    #[test]
    fn a_barrel_roll_goes_once_round_and_keeps_course_and_height() {
        for (way, swift) in [(-1.0, false), (1.0, true)] {
            let mut c = at_sea(40.0);
            let ahead = Helm { ahead: 1.0, hurry: swift, swift, ..manned() };
            fly(&mut c, ahead, None, None, 6.0);
            let (side, high) = (c.pos.x, c.pos.y);
            c.step(&Helm { roll: way, ..ahead }, None, None, DT);
            fly(&mut c, ahead, None, None, 0.2);
            // The wing on that side goes down first.
            assert!((c.attitude() * Vec3::X * way).y < -0.2, "{way}");
            fly(&mut c, ahead, None, None, 0.23);
            assert!((c.attitude() * Vec3::Y).y < -0.95 && c.whirl() * way > 0.95, "on her back half way");
            fly(&mut c, ahead, None, None, 0.6);
            assert!(c.whirl() == 0.0 && (c.attitude() * Vec3::Y).y > 0.99);
            assert!((c.pos.x - side - way * Feels::default().aside).abs() < 0.2 && (c.pos.y - high).abs() < 0.1 && c.heading.abs() < 0.01, "{:?}", c.pos);
        }
    }

    #[test]
    fn a_second_roll_follows_and_none_close_to_the_ground() {
        let mut c = aloft(40.0);
        c.step(&Helm { roll: 1.0, ..manned() }, None, None, DT);
        fly(&mut c, manned(), None, None, 0.5);
        c.step(&Helm { roll: 1.0, ..manned() }, None, None, DT);
        fly(&mut c, manned(), None, None, 0.8);
        assert!(c.whirl() > 0.5);
        fly(&mut c, manned(), None, None, 0.8);
        assert!(c.whirl() == 0.0 && (c.pos.x - 2.0 * Feels::default().aside).abs() < 0.2, "{:?}", c.pos);
        let mut low = aloft(1.0 + ROLLS_FROM - 0.5);
        low.step(&Helm { roll: 1.0, ..manned() }, Some(FLAT), None, DT);
        assert!(low.whirl() == 0.0 && low.pos.x == 0.0);
    }

    #[test]
    fn at_full_speed_neither_floor_nor_edge_gives_way() {
        let dash = Helm { ahead: 1.0, hurry: true, swift: true, ..manned() };
        let mut c = aloft(CEILING);
        for _ in 0..1500 {
            c.step(&Helm { pitch: -1.3, ..dash }, Some(FLAT), None, DT);
            assert!(c.pos.y >= 0.99);
        }
        let mut c = aloft(40.0);
        let mut far = 0.0f32;
        for _ in 0..2600 {
            c.step(&dash, None, None, DT);
            far = far.max(c.pos.with_y(0.0).length());
        }
        assert!(far < EDGE + 45.0, "{far}");
    }

    const BED: Rest = Rest { height: -11.0, up: Vec3::Y };

    #[test]
    fn she_dives_from_the_air_goes_about_below_and_leaps_out() {
        let dive = Helm { ahead: 1.0, pitch: -0.6, dives: true, ..manned() };
        for swift in [false, true] {
            let mut c = at_sea(30.0);
            let ahead = Helm { pitch: 0.0, hurry: swift, swift, ..dive };
            fly(&mut c, ahead, Some(BED), Some(0.0), 5.0);
            let mut dived = None;
            for _ in 0..400 {
                let felt = c.step(&Helm { hurry: swift, swift, ..dive }, Some(BED), Some(0.0), DT);
                dived = dived.or(felt.dived);
                assert!(c.pos.is_finite() && c.pos.y > BED.height - 0.01, "{:?}", c.pos);
            }
            assert!(dived.unwrap() > 12.0 && c.footing == Footing::Under && c.legs == 0.0 && !c.boost, "{dived:?} {c:?}");
            // Level, about 35 km/h.
            fly(&mut c, Helm { pitch: 0.0, ..dive }, Some(BED), Some(0.0), 6.0);
            assert!(c.footing == Footing::Under && (c.vel.length() - Feels::default().dives).abs() < 0.6, "{:?}", c.vel);
            // Bow up: out, and she flies.
            let mut rose = None;
            for _ in 0..300 {
                rose = rose.or(c.step(&Helm { pitch: 0.7, hurry: true, ..dive }, Some(BED), Some(0.0), DT).rose);
            }
            assert!(rose.unwrap() > 5.0 && c.footing == Footing::Air && c.pos.y > 4.0, "{rose:?} {:?}", c.pos);
        }
    }

    #[test]
    fn whoever_only_wants_to_land_or_skim_stays_above() {
        // "Down" held from high up until long after she floats, and then off along the water.
        let helm = Helm { dives: true, ..manned() };
        let mut c = Craft { footing: Footing::Air, ..Craft::resting(Vec3::Y * 20.0, 0.0) };
        fly(&mut c, Helm { rise: -1.0, ..helm }, Some(BED), Some(0.0), 12.0);
        assert_eq!(c.footing, Footing::Water);
        fly(&mut c, Helm { ahead: 1.0, ..helm }, Some(BED), Some(0.0), 5.0);
        assert!(c.footing == Footing::Water && c.vel.length() > 3.0);
        // A short touch of it does nothing either; let go and held, down she goes.
        fly(&mut c, Helm { rise: -1.0, ..helm }, Some(BED), Some(0.0), 0.2);
        fly(&mut c, helm, Some(BED), Some(0.0), 0.2);
        assert_eq!(c.footing, Footing::Water);
        fly(&mut c, Helm { rise: -1.0, ..helm }, Some(BED), Some(0.0), 1.0);
        assert_eq!(c.footing, Footing::Under);
        // Low over the sea, looking down at it a little.
        for hurry in [false, true] {
            let mut c = at_sea(12.0);
            fly(&mut c, Helm { ahead: 1.0, pitch: -0.30, hurry, swift: hurry, ..helm }, Some(BED), Some(0.0), 8.0);
            assert_ne!(c.footing, Footing::Under);
        }
    }

    #[test]
    fn from_the_edge_under_water_she_still_comes_out() {
        let helm = Helm { ahead: 1.0, dives: true, ..manned() };
        for hurry in [false, true] {
            let mut c = Craft { edge: 60.0, footing: Footing::Under, ..Craft::resting(Vec3::Y * -5.0, 0.0) };
            fly(&mut c, Helm { hurry, ..helm }, Some(BED), Some(0.0), 60.0);
            assert!(c.footing == Footing::Under && (60.0..85.0).contains(&c.pos.length()), "{}", c.pos);
            // Let go, and the current carries her in again.
            let mut idle = c;
            fly(&mut idle, Helm { ahead: 0.0, ..helm }, Some(BED), Some(0.0), 3.0);
            assert!(idle.pos.with_y(0.0).length() < c.pos.with_y(0.0).length() - 3.0);
            let rose = (0..300).any(|_| c.step(&Helm { pitch: 0.66, hurry, ..helm }, Some(BED), Some(0.0), DT).rose.is_some());
            assert!(rose, "hangs at {} with {}", c.pos, c.vel);
        }
    }

    #[test]
    fn from_afloat_she_goes_down_and_let_go_she_comes_up_softly() {
        let mut c = aloft(12.0);
        let helm = Helm { dives: true, ..manned() };
        let felt = fly(&mut c, Helm { rise: -1.0, ..helm }, Some(BED), Some(0.0), 0.0);
        assert!(felt.landed.is_none());
        c.footing = Footing::Water;
        c.pos.y = 0.0;
        fly(&mut c, helm, Some(BED), Some(0.0), 0.1);
        fly(&mut c, Helm { rise: -1.0, ..helm }, Some(BED), Some(0.0), 2.0);
        assert!(c.footing == Footing::Under && c.pos.y < -3.0, "{:?}", c.pos);
        fly(&mut c, helm, Some(BED), Some(0.0), 3.0);
        assert!(c.footing == Footing::Under && c.vel.y > 0.4 && c.vel.y < 1.0, "{:?}", c.vel);
        fly(&mut c, helm, Some(BED), Some(0.0), 14.0);
        assert!(c.footing == Footing::Water && c.pos.y.abs() < 0.03);
    }

    #[test]
    fn without_the_switch_or_the_will_she_stays_above() {
        let down = Helm { ahead: 1.0, pitch: -0.6, ..manned() };
        let mut c = aloft(30.0);
        fly(&mut c, down, Some(BED), Some(0.0), 12.0);
        assert!(c.pos.y > -0.05 && c.footing != Footing::Under);
        // Set down slowly she floats, though she could dive.
        let mut c = aloft(8.0);
        for _ in 0..600 {
            c.step(&Helm { rise: if c.footing == Footing::Air { -1.0 } else { 0.0 }, dives: true, ..manned() }, Some(BED), Some(0.0), DT);
        }
        assert_eq!(c.footing, Footing::Water);
        // In water too shallow to hide in she stays afloat.
        fly(&mut c, Helm { rise: -1.0, dives: true, ..manned() }, Some(Rest { height: -1.0, up: Vec3::Y }), Some(0.0), 2.0);
        assert_eq!(c.footing, Footing::Water);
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
