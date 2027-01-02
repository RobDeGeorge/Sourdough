//! How the Skimmer rides: a sledge on four springs of air, a metre over the ground or the sea. Only the sum, without the game:
//! whoever calls it says how high the ground is under each spring. Unlike the ship (`flight.rs`) she goes where she is
//! steered and not where one looks, slides in curves, and flies only as far as a dune throws her.
//!
//! Her zero is on the ground under her middle when she stands. Her bow is -Z.

use bevy::prelude::*;

const G: f32 = 9.81;
/// Bow, stern, right float, left float. In balance about her middle, or she would creep.
pub const SPRINGS: [Vec3; 4] = [Vec3::new(0.0, 0.0, -1.9), Vec3::new(0.0, 0.0, 1.6), Vec3::new(1.1, 0.0, 0.15), Vec3::new(-1.1, 0.0, 0.15)];
/// How hard she is to tip over her bow, and over her side: metres squared, for every kilogram.
const HEAVY: Vec2 = Vec2::new(1.2, 0.4);
/// So far above a spring she still takes it for ground, metres; and the ground throws her up no faster than this, metres a second.
const CLIMBS: f32 = 0.5;
const THROWS: f32 = 12.0;
/// No faster up through the air than this for long, metres a second: two and a half metres high.
const LEAPS: f32 = 7.0;
/// Her fan is ready for another flight after she has ridden on her air for so long, seconds; and so long after a kick she heeds the bar more.
const READY: f32 = 0.30;
/// Space again so soon after a hop is meant for the fan, seconds.
const TWICE: f32 = 0.60;
const HEEDS: f32 = 0.5;
/// How fast a kick tips her bow up, radians a second: a touch, and she comes level by herself.
const REARS: f32 = 0.5;
/// No step of the sum is longer.
const STEP: f32 = 1.0 / 240.0;

/// What can be tried out while riding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// How high she rides, metres.
    pub high: f32,
    /// How stiff the springs are, and how much they swallow.
    pub stiff: f32,
    pub soft: f32,
    /// Metres a second, without and with the burner, and how long she takes to get there.
    pub fast: f32,
    pub burn: f32,
    pub eager: f32,
    /// How hard she brakes, metres a second for every second.
    pub brakes: f32,
    /// How fast the bow comes round, radians a second at a walk.
    pub turns: f32,
    /// How quickly a slide ends, with and without gas.
    pub grip: [f32; 2],
    /// Lean in a fast curve, radians, and the height of a hop.
    pub lean: f32,
    pub hop: f32,
    /// Her fan fired once more in the air (note 170): so many metres higher, so many metres a second faster the way she points, and so many
    /// times in one flight.
    pub kick: f32,
    pub kicks_on: f32,
    pub kicks: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self { high: 1.0, stiff: 7.0, soft: 0.5, fast: 25.0, burn: 38.0, eager: 1.24, brakes: 14.0, turns: 1.9, grip: [1.7, 3.6], lean: 0.6, hop: 1.5, kick: 1.5, kicks_on: 9.0, kicks: 1.0 }
    }
}

/// What the rider does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    /// -1 brakes and goes slowly back, 1 is full gas.
    pub gas: f32,
    /// The handlebar: -1 left, 1 right.
    pub turn: f32,
    pub burn: bool,
    /// Pressed down on the springs; let go she hops.
    pub press: bool,
    /// Somebody rides her: her engine runs.
    pub on: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Sledge {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Turned about y; bow up; right side up. And how fast each changes.
    pub heading: f32,
    pub nose: f32,
    pub roll: f32,
    spin: Vec3,
    /// How far her engine is up, 0 to 1, and how far she is pressed down.
    pub power: f32,
    pub pressed: f32,
    /// Seconds since a spring last bore her.
    pub aloft: f32,
    /// What a hop the rider meant gave her upwards, metres a second: that much more she may fly up.
    meant: f32,
    /// Kicks of this flight, and seconds since the last one; whether Space was down a tick ago; for how long she has ridden on her air.
    pub kicked: u32,
    pub since: f32,
    /// The press that goes on has kicked already.
    spent: bool,
    /// Seconds since the rider let go for a hop.
    hopped: f32,
    held: bool,
    rode: f32,
    /// What was under each spring at the last tick.
    under: Option<[f32; 4]>,
}

impl Sledge {
    /// Standing on level ground.
    pub fn resting(pos: Vec3, heading: f32) -> Self {
        Self { pos, vel: Vec3::ZERO, heading, nose: 0.0, roll: 0.0, spin: Vec3::ZERO, power: 0.0, pressed: 0.0, aloft: 0.0, meant: 0.0, kicked: 0, since: 60.0, hopped: 60.0, spent: false, held: false, rode: 0.0, under: None }
    }

    pub fn attitude(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.heading, self.nose, self.roll)
    }

    /// Where the springs will be a tick from now: there the ground is asked for.
    pub fn springs(&self, dt: f32) -> [Vec3; 4] {
        let turn = self.attitude();
        SPRINGS.map(|s| self.pos + self.vel * dt + turn * s)
    }

    /// Along the bow, level.
    pub fn fore(&self) -> Vec3 {
        Quat::from_rotation_y(self.heading) * Vec3::NEG_Z
    }

    /// Something solid at her side: out of it, and off it a little. Gives back how hard it was.
    pub fn bump(&mut self, normal: Vec3, deep: f32) -> f32 {
        let level = normal.with_y(normal.y.max(0.0)).normalize_or(Vec3::Y);
        self.pos += level * deep;
        let into = -self.vel.dot(level);
        if into <= 0.0 {
            return 0.0;
        }
        self.vel += level * into * 1.25;
        into
    }

    /// One tick. `under` is how high the ground or the sea is under each of `springs(dt)`, whichever is higher; `afloat` whether
    /// it is the sea. Gives back how hard she struck the ground, metres a second.
    pub fn step(&mut self, feel: &Feel, ride: Ride, under: [f32; 4], afloat: bool, dt: f32) -> f32 {
        if dt <= 0.0 {
            return 0.0;
        }
        // A cliff is no ground that rises: what stands so far above a spring is a wall, and her body's affair. And over an edge
        // she is thrown up as by a ramp at her pace, not as fast as the ground's height changes there.
        let was = self.under.unwrap_or(under);
        let reach = CLIMBS + (-self.vel.y * dt * 1.5).max(0.0);
        let throws = (self.vel.with_y(0.0).length() * 0.7 + 1.5).min(THROWS);
        let points = self.springs(dt);
        let under: [f32; 4] = std::array::from_fn(|k| if under[k] > points[k].y + reach { was[k].min(points[k].y) } else { under[k] });
        self.under = Some(under);
        let many = (dt / STEP).ceil().max(1.0);
        let small = dt / many;
        let mut struck = 0f32;
        for i in 0..many as usize {
            let along = (i as f32 + 1.0) / many;
            let floor = std::array::from_fn(|k| was[k].lerp(under[k], along));
            // The ground itself is where it is, and she never in it; only the speed it gives her has a limit.
            let rises = std::array::from_fn(|k| ((under[k] - was[k]) / dt).min(throws));
            struck = struck.max(self.small(feel, ride, floor, rises, afloat, small));
        }
        struck
    }

    fn small(&mut self, feel: &Feel, ride: Ride, floor: [f32; 4], rises: [f32; 4], afloat: bool, dt: f32) -> f32 {
        let near = |rate: f32| 1.0 - (-rate * dt).exp();
        self.power = (self.power + if ride.on { dt } else { -dt } / 1.5).clamp(0.0, 1.0);
        let up = self.power * self.power * (3.0 - 2.0 * self.power);
        let borne = self.aloft < 0.12;
        // Her engine off and all but standing she lies at anchor: she bobs, but neither the tide nor a slope takes her along.
        let moored = (!ride.on && self.power == 0.0 && borne && self.vel.with_y(0.0).length() < 0.4 && self.nose.abs().max(self.roll.abs()) < 0.5).then_some(self.pos);

        // Let go after pressing down: a hop, but only from the ground.
        // A press that kicked is spent, and does not press her down for a hop as well.
        self.spent &= ride.press;
        if ride.press && ride.on && !self.spent {
            self.pressed = (self.pressed + dt / 0.45).min(1.0);
        } else if self.pressed > 0.0 {
            if borne {
                self.meant = (2.0 * G * feel.hop).sqrt() * self.pressed * up;
                self.vel.y += self.meant;
                self.hopped = 0.0;
            }
            self.pressed = 0.0;
        }

        // Pressed anew in the air: her fan fires once more. What she fell with is gone, and what she rose with counts.
        let anew = !std::mem::replace(&mut self.held, ride.press) && ride.press;
        self.since += dt;
        self.hopped += dt;
        self.rode = if borne { self.rode + dt } else { 0.0 };
        if self.rode > READY {
            self.kicked = 0;
        }
        // Coming down her air begins to bear her well before she is down: that still counts as flying.
        // And two quick taps are a hop and the kick, however little the first one lifted her.
        let flies = !borne || self.hopped < TWICE || self.rode < READY && self.pos.y > floor.iter().sum::<f32>() / 4.0 + feel.high * up + 0.15;
        if anew && flies && ride.on && up > 0.9 && (self.kicked as f32) < feel.kicks.round() {
            self.vel.y = (self.vel.y.max(0.0).powi(2) + 2.0 * G * feel.kick).sqrt();
            self.meant = self.meant.max(self.vel.y);
            // Not past what the burner and one kick give together, or one could hop from kick to kick and never stop gaining.
            let fore = self.fore();
            let ahead = self.vel.dot(fore);
            self.vel += fore * (feel.burn.max(feel.fast) + feel.kicks_on - ahead).clamp(0.0, feel.kicks_on);
            self.spin.x += REARS;
            (self.kicked, self.since, self.rode) = (self.kicked + 1, 0.0, 0.0);
            (self.pressed, self.spent) = (0.0, true);
        }

        // Along her bow, and sideways.
        let (fore, side) = (self.fore(), Quat::from_rotation_y(self.heading) * Vec3::X);
        let (mut ahead, mut slide) = (self.vel.dot(fore), self.vel.dot(side));
        let holds = if borne { up } else { 0.25 * up };
        let gas = ride.gas.clamp(-1.0, 1.0);
        if gas > 0.0 {
            let most = if ride.burn { feel.burn.max(feel.fast) } else { feel.fast } * gas;
            // Never held back by gas: what the burner gave runs out by itself.
            ahead += (most - ahead).max(-ahead * 0.5) * near(1.0 / feel.eager) * holds;
        } else if gas < 0.0 {
            ahead = if ahead > 0.0 { (ahead + feel.brakes * gas * dt * holds).max(0.0) } else { ahead + (5.0 * gas - ahead) * near(1.2) * holds };
        } else {
            ahead -= ahead * near(0.4) * holds;
        }
        slide -= slide * near(feel.grip[usize::from(gas <= 0.0)]) * holds;
        // On her skids she soon stands; on the water she drifts.
        if borne && up < 0.5 {
            let rubs = if afloat { near(0.8) } else { near(6.0) } * (1.0 - 2.0 * up);
            ahead -= ahead * rubs;
            slide -= slide * rubs;
        }

        // The handlebar: slower the faster she goes. In the air it hardly helps.
        let pace = ahead.abs();
        let turn = ride.turn.clamp(-1.0, 1.0) * up;
        let wish = -turn * feel.turns / (1.0 + pace / 22.0) * if borne { 1.0 } else if self.since < HEEDS { 0.8 } else { 0.4 };
        self.spin.y += (wish - self.spin.y) * near(6.0);
        self.heading += self.spin.y * dt;
        self.vel = (fore * ahead + side * slide).with_y(self.vel.y);
        // Into the curve, by how fast it is taken.
        let lean = (-self.spin.y * ahead / 22.0).clamp(-1.0, 1.0) * feel.lean * up;

        // The springs. They only push.
        let goal = feel.high * up * (1.0 - 0.45 * self.pressed);
        let turned = self.attitude();
        let (k, d) = (feel.stiff * feel.stiff, 2.0 * feel.soft * feel.stiff);
        let (mut lift, mut tip, mut bank, mut bears) = (0.0, 0.0, 0.0, false);
        let mut struck = 0f32;
        for i in 0..4 {
            let arm = turned * SPRINGS[i];
            let wants = floor[i] + goal - SPRINGS[i].x * lean.tan() * up;
            let rate = self.vel.y - SPRINGS[i].z * self.spin.x + SPRINGS[i].x * self.spin.z;
            let push = (G + k * (wants - self.pos.y - arm.y) - d * (rate - rises[i])).clamp(0.0, 9.0 * G) * 0.25;
            bears |= push > 0.0;
            lift += push;
            tip -= push * SPRINGS[i].z / HEAVY.x;
            bank += push * SPRINGS[i].x / HEAVY.y;
        }
        self.aloft = if bears { 0.0 } else { self.aloft + dt };
        if bears && self.vel.y <= 0.0 {
            self.meant = 0.0;
        }
        self.vel.y += (lift - G) * dt;
        // On a slope what bears her pushes her down it a little; the engine holds against most of that.
        let leans = (turned * Vec3::Y).with_y(0.0);
        self.vel += leans * lift * dt * 0.25;
        self.spin.x += tip * dt;
        self.spin.z += bank * dt;
        if !bears {
            // Rough ground may lift her as fast as it must, but it doesn't throw her: past a good jump the way up is soon braked.
            self.vel.y -= (self.vel.y - LEAPS - self.meant).max(0.0) * near(8.0);
            // In the air she comes level by herself, slowly.
            self.spin.x -= (self.spin.x * 1.5 + self.nose * 5.0) * dt;
            self.spin.z -= (self.spin.z * 1.5 + self.roll * 8.0) * dt;
        }
        self.nose = (self.nose + self.spin.x * dt).clamp(-1.0, 1.0);
        self.roll = (self.roll + self.spin.z * dt).clamp(-1.0, 1.0);
        self.pos += self.vel * dt;
        if let Some(at) = moored {
            (self.pos.x, self.pos.z, self.vel.x, self.vel.z) = (at.x, at.z, 0.0, 0.0);
        }

        // Whatever the springs could not catch, her keel does: never into the ground.
        let turned = self.attitude();
        let sunk = (0..4).map(|i| (floor[i] - self.pos.y - (turned * SPRINGS[i]).y, rises[i])).max_by(|a, b| a.0.total_cmp(&b.0)).expect("four springs");
        if sunk.0 > 0.0 {
            self.pos.y += sunk.0;
            if self.vel.y < sunk.1 {
                struck = sunk.1 - self.vel.y;
                self.vel.y = sunk.1;
                self.vel *= Vec3::new(1.0 - 0.02 * struck.min(10.0), 1.0, 1.0 - 0.02 * struck.min(10.0));
            }
        }
        struck
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    fn go(s: &mut Sledge, ride: Ride, seconds: f32, dt: f32, ground: impl Fn(Vec3, f32) -> f32) -> (f32, f32) {
        let (mut lowest, mut struck, mut t) = (f32::MAX, 0f32, 0.0);
        while t < seconds - 1e-4 {
            t += dt;
            let under = s.springs(dt).map(|p| ground(p, t));
            struck = struck.max(s.step(&Feel::default(), ride, under, false, dt));
            for p in s.springs(0.0) {
                lowest = lowest.min(p.y - ground(p, t));
            }
            assert!(s.pos.is_finite() && s.vel.is_finite());
        }
        (lowest, struck)
    }

    const FLAT: fn(Vec3, f32) -> f32 = |_, _| 0.0;
    const IDLE: Ride = Ride { gas: 0.0, turn: 0.0, burn: false, press: false, on: true };
    const GAS: Ride = Ride { gas: 1.0, ..IDLE };

    fn riding() -> Sledge {
        let mut s = Sledge::resting(Vec3::ZERO, 0.0);
        go(&mut s, IDLE, 4.0, DT, FLAT);
        s
    }

    /// 31 December: parked half in the water at noon she was out of reach after a minute.
    #[test]
    fn parked_she_stays_where_she_is_afloat_and_on_a_slope() {
        for afloat in [true, false] {
            let mut s = Sledge::resting(Vec3::ZERO, 0.3);
            let mut t = 0.0;
            while t < 300.0 {
                t += DT;
                let under = s.springs(DT).map(|p| if afloat { 0.15 * (p.z * 0.6 + t).sin() + 0.05 * p.z } else { 0.2 * p.z });
                s.step(&Feel::default(), Ride::default(), under, afloat, DT);
            }
            assert!(s.pos.with_y(0.0).length() < 0.5, "afloat {afloat}: {:?}", s.pos);
            // And off she goes again with somebody on her.
            for _ in 0..(5.0 / DT) as usize {
                let under = s.springs(DT).map(|p| if afloat { 0.0 } else { 0.2 * p.z });
                s.step(&Feel::default(), GAS, under, afloat, DT);
            }
            assert!(s.pos.with_y(0.0).length() > 10.0, "afloat {afloat}: {:?}", s.pos);
        }
    }

    /// Her second ride, 31 December: against the cliff behind the beach, and 113 metres up into the air.
    #[test]
    fn a_cliff_stops_her_and_does_not_throw_her_into_the_sky() {
        for (burn, high, turn) in [(false, 8.0, 0.0), (true, 8.0, 0.0), (true, 1.9, 0.0), (true, 30.0, 0.3), (false, 3.0, -0.4)] {
            let mut s = riding();
            let (wall, mut top) = (-60.0, 0f32);
            for _ in 0..64 * 9 {
                let under = s.springs(DT).map(|p| {
                    // As the ray sees it, from 1.3 m above the spring down: from within the rock it finds itself at once.
                    if p.z > wall { 0.0 } else if p.y + 1.3 > high { high } else { p.y + 1.3 }
                });
                s.step(&Feel::default(), Ride { gas: 1.0, burn, turn, ..IDLE }, under, false, DT);
                // Her nose, as `ride` in skimmer.rs feels with it.
                let nose = s.pos + s.attitude() * Vec3::new(0.0, 0.45, -2.3);
                if nose.z < wall && nose.y < high {
                    s.bump(Vec3::Z, (wall - nose.z) * 0.35);
                }
                top = top.max(s.pos.y);
            }
            assert!(top < high.min(3.0) + 5.0, "{high} m high, burner {burn}: up to {top}");
        }
    }

    /// Boulders, a beach that gets steep, a rim she shoots over: at every pace and from every side she stays near the ground.
    #[test]
    fn whatever_the_ground_does_it_throws_her_no_higher_than_a_few_metres() {
        let boulder = |x: f32, z: f32, high: f32| (high * (1.0 - (Vec2::new(x, z + 60.0).length() / 3.0).powi(4))).max(0.0);
        let grounds: [(&str, Box<dyn Fn(Vec3) -> f32>); 4] = [
            ("boulder", Box::new(move |p| boulder(p.x, p.z, 1.6))),
            ("boulders", Box::new(move |p| (0..5).map(|i| boulder(p.x + i as f32 * 4.0 - 8.0, p.z + i as f32 * 9.0, 0.6 + 0.4 * i as f32)).fold(0.0, f32::max))),
            ("steep beach", Box::new(|p| ((-40.0 - p.z) * 0.7).clamp(0.0, 9.0))),
            ("steps", Box::new(|p| ((-40.0 - p.z) / 4.0).ceil().clamp(0.0, 6.0) * 0.45)),
        ];
        for (name, ground) in &grounds {
            for burn in [false, true] {
                for aim in [-0.5, -0.2, 0.0, 0.1, 0.3] {
                    let mut s = riding();
                    s.heading = aim;
                    s.pos.x = 55.0 * f32::tan(aim);
                    let mut top = 0f32;
                    for _ in 0..64 * 9 {
                        let under = s.springs(DT).map(|p| ground(p).min(p.y + 1.3));
                        s.step(&Feel::default(), Ride { gas: 1.0, burn, ..IDLE }, under, false, DT);
                        top = top.max(s.pos.y - ground(s.pos));
                        assert!(s.pos.is_finite());
                    }
                    assert!(top < 9.5, "{name}, burner {burn}, from {aim}: {top} m above the ground");
                }
            }
        }
    }

    #[test]
    fn she_rises_a_metre_stays_there_and_comes_down_again() {
        let mut s = riding();
        assert!((s.pos - Vec3::Y).length() < 0.02 && s.vel.length() < 0.01, "{s:?}");
        go(&mut s, Ride::default(), 3.0, DT, FLAT);
        assert!(s.pos.length() < 0.02 && s.nose.abs() + s.roll.abs() < 0.01, "{s:?}");
    }

    #[test]
    fn she_rides_the_waves_and_lies_along_a_slope() {
        let mut s = riding();
        let sea = |p: Vec3, t: f32| 0.4 * (p.x * 0.5 + t * 1.1).sin();
        go(&mut s, IDLE, 10.0, DT, sea);
        for i in 0..200 {
            // Its own clock goes on where the last stretch ended.
            let from = 10.0 + i as f32 * DT;
            go(&mut s, IDLE, DT, DT, |p, t| sea(p, from + t));
            let over = s.pos.y - sea(s.pos, from + DT);
            assert!((0.6..1.4).contains(&over), "{over}");
        }
        let mut s = riding();
        go(&mut s, IDLE, 3.0, DT, |p, _| -p.z * 0.3);
        assert!((s.nose - 0.3f32.atan()).abs() < 0.05, "{s:?}");
        // A gentle slide down, no more.
        assert!(s.vel.length() < 3.0, "{s:?}");
    }

    #[test]
    fn she_is_quick_and_the_burner_quicker() {
        let mut s = riding();
        go(&mut s, GAS, 2.0, DT, FLAT);
        assert!((18.0..22.0).contains(&s.vel.length()), "{}", s.vel.length());
        go(&mut s, Ride { burn: true, ..GAS }, 6.0, DT, FLAT);
        assert!((36.0..38.5).contains(&s.vel.length()), "{}", s.vel.length());
        go(&mut s, Ride { gas: -1.0, ..IDLE }, 3.5, DT, FLAT);
        assert!(s.vel.dot(s.fore()) < 0.5, "{}", s.vel);
    }

    #[test]
    fn a_curve_slides_and_leans_and_she_catches_herself() {
        for side in [1.0, -1.0] {
            let mut s = riding();
            go(&mut s, GAS, 4.0, DT, FLAT);
            go(&mut s, Ride { turn: side, ..GAS }, 1.2, DT, FLAT);
            // To the right the heading falls, and the right side goes down.
            assert!(s.heading * side < -0.6 && s.roll * side < -0.25 && s.roll.abs() < 0.8, "{s:?}");
            let off = |s: &Sledge| s.vel.with_y(0.0).normalize().dot(s.fore()).clamp(-1.0, 1.0).acos();
            assert!((0.15..0.9).contains(&off(&s)), "slides by {}", off(&s));
            go(&mut s, IDLE, 1.2, DT, FLAT);
            assert!(off(&s) < 0.1 && s.roll.abs() < 0.1, "{} {s:?}", off(&s));
        }
    }

    #[test]
    fn a_wall_throws_her_back_and_a_scrape_leaves_her_way() {
        let mut s = riding();
        s.vel = Vec3::new(5.0, 0.0, -20.0);
        assert!((s.bump(Vec3::NEG_X, 0.1) - 5.0).abs() < 1e-3 && s.vel.z == -20.0 && s.vel.x < 0.0);
        assert!((s.bump(Vec3::Z, 0.1) - 20.0).abs() < 1e-3 && s.vel.z > 0.0);
        assert_eq!(s.bump(Vec3::Z, 0.1), 0.0);
    }

    /// A hop, and Space again at `at` seconds after it, held or not; then again and again. How high she came, how fast, how many kicks.
    fn hops_and_kicks(feel: Feel, at: f32, hammers: bool, ride: Ride, seconds: f32) -> (f32, f32, u32, Sledge) {
        let (mut s, mut top, mut fast, mut all, mut was) = (riding(), 0f32, 0f32, 0, 0);
        for i in 0..(seconds / DT) as usize {
            let t = i as f32 * DT - 0.5;
            let press = t < 0.0 || t > at && (!hammers || (i / 4) % 2 == 0);
            s.step(&feel, Ride { press, ..ride }, [0.0; 4], i % 2 == 0, DT);
            all += u32::from(s.kicked > was);
            was = s.kicked;
            (top, fast) = (top.max(s.pos.y), fast.max(s.vel.with_y(0.0).length()));
        }
        (top, fast, all, s)
    }

    /// Let go just after it kicked, a press gives nothing more: not higher than held on.
    #[test]
    fn a_kick_is_no_hop_as_well() {
        let high = |lets_go: f32| {
            let (mut s, mut top) = (riding(), 0f32);
            for i in 0..160 {
                let t = i as f32 * DT;
                s.step(&Feel::default(), Ride { press: t < 0.1 || (0.2..lets_go).contains(&t), ..IDLE }, [0.0; 4], false, DT);
                top = top.max(s.pos.y);
            }
            top
        };
        assert!((high(0.25) - high(9.0)).abs() < 0.02, "{} and {}", high(0.25), high(9.0));
    }

    /// Two taps, as a hand does it: the first hardly lifts her, and the second kicks all the same. One alone does not, nor do two far apart.
    #[test]
    fn two_quick_taps_kick() {
        let taps = |apart: f32| {
            let (mut s, mut most) = (riding(), 0);
            for i in 0..128 {
                let t = i as f32 * DT;
                s.step(&Feel::default(), Ride { press: t < 0.1 || (apart..apart + 0.1).contains(&t), ..IDLE }, [0.0; 4], false, DT);
                most = most.max(s.kicked);
            }
            most
        };
        assert_eq!([0.2, 0.35, 0.6].map(taps), [1; 3]);
        assert_eq!([9.0, 1.2].map(taps), [0; 2]);
    }

    /// Note 170: Space in the air kicks her up and on, once in a flight.
    #[test]
    fn in_the_air_her_fan_kicks_her_on_once() {
        let feel = Feel::default();
        let (hop, still, none, _) = hops_and_kicks(feel, 9.0, false, IDLE, 1.2);
        let (high, fast, one, s) = hops_and_kicks(feel, 0.3, false, IDLE, 1.2);
        assert!(none == 0 && one == 1 && still < 0.1, "{none} {one} {still}");
        assert!((1.0..2.2).contains(&(high - hop)) && (8.0..10.5).contains(&fast), "{hop} and {high}, at {fast}");
        assert!(s.vel.dot(s.fore()) > 6.0, "not the way she points: {}", s.vel);
        // Held is a tap, and hammering gives no more than one; three if three are set.
        assert_eq!(hops_and_kicks(feel, 0.2, true, IDLE, 1.3).2, 1);
        assert_eq!(hops_and_kicks(Feel { kicks: 3.0, ..feel }, 0.2, true, IDLE, 1.6).2, 3);
        assert_eq!(hops_and_kicks(Feel { kicks: 0.0, ..feel }, 0.2, true, IDLE, 1.3).2, 0);
    }

    #[test]
    fn a_kick_takes_the_fall_away_and_tips_her_bow_up() {
        let mut s = riding();
        (s.pos.y, s.vel.y) = (20.0, 0.0);
        for _ in 0..64 {
            s.step(&Feel::default(), IDLE, [0.0; 4], false, DT);
        }
        assert!(s.vel.y < -8.0);
        s.step(&Feel::default(), Ride { press: true, ..IDLE }, [0.0; 4], false, DT);
        assert!(s.vel.y > 5.0, "{}", s.vel.y);
        let most = (0..24).map(|_| { s.step(&Feel::default(), Ride { press: true, ..IDLE }, [0.0; 4], false, DT); s.nose }).fold(0f32, f32::max);
        assert!((0.03..0.35).contains(&most), "{most}");
    }

    #[test]
    fn it_is_back_after_landing_and_not_there_standing() {
        // Standing, with the fan off or on, Space only presses her down.
        let mut s = Sledge::resting(Vec3::ZERO, 0.0);
        for i in 0..64 {
            s.step(&Feel::default(), Ride { press: i % 8 < 4, on: false, ..IDLE }, [0.0; 4], false, DT);
        }
        assert_eq!(s.kicked, 0);
        let mut s = riding();
        let (mut all, mut was) = (0, 0);
        // A hop and a kick, three times over, with time to land in between.
        for i in 0..(9.0 / DT) as usize {
            let t = (i as f32 * DT) % 3.0;
            s.step(&Feel::default(), Ride { press: t < 0.5 || (0.8..0.9).contains(&t) || (1.0..1.1).contains(&t), ..IDLE }, [0.0; 4], false, DT);
            all += u32::from(s.kicked > was);
            was = s.kicked;
        }
        assert_eq!(all, 3);
    }

    #[test]
    fn nobody_flies_by_hammering() {
        for ride in [IDLE, GAS, Ride { burn: true, ..GAS }] {
            let (top, fast, ..) = hops_and_kicks(Feel::default(), 0.0, true, ride, 30.0);
            assert!(top < 6.5 && fast < Feel::default().burn + Feel::default().kicks_on + 0.5, "{top} m high, {fast} m/s");
        }
    }

    #[test]
    fn she_hops_and_a_dune_throws_her() {
        let mut s = riding();
        go(&mut s, Ride { press: true, ..IDLE }, 0.6, DT, FLAT);
        assert!(s.pos.y < 0.7, "{}", s.pos.y);
        let mut top = 0f32;
        for _ in 0..128 {
            go(&mut s, IDLE, DT, DT, FLAT);
            top = top.max(s.pos.y);
        }
        assert!((1.6..2.9).contains(&top), "{top}");
        assert!((s.pos.y - 1.0).abs() < 0.1);
        // Nothing takes a hop away from who meant it, however high it is set: `skimmer.hop`.
        let (mut s, mut top) = (riding(), 0f32);
        let high = Feel { hop: 5.0, ..Feel::default() };
        for i in 0..192 {
            s.step(&high, Ride { press: i < 40, ..IDLE }, [0.0; 4], false, DT);
            top = top.max(s.pos.y);
        }
        assert!(top > 4.5, "{top}");
        // Off the top of a dune at speed there is air under her.
        let dune = |p: Vec3, _: f32| 2.5 * (-((p.z + 90.0) / 9.0).powi(2)).exp();
        let mut s = riding();
        let mut aloft = 0f32;
        for _ in 0..(7.0 / DT) as usize {
            go(&mut s, GAS, DT, DT, dune);
            aloft = aloft.max(s.aloft);
        }
        assert!(s.pos.z < -110.0 && aloft > 0.4, "{aloft} {s:?}");
        assert!((s.pos.y - 1.0).abs() < 0.1 && s.nose.abs() < 0.05, "{s:?}");
    }

    #[test]
    fn at_full_speed_over_rough_ground_she_is_never_in_it() {
        let rough = |p: Vec3, _: f32| 1.2 * (p.z * 0.21).sin() + 0.5 * (p.z * 0.9 + p.x).sin() + 0.8 * (p.x * 0.3).cos();
        let mut s = Sledge::resting(Vec3::Y * 2.5, 0.3);
        let (lowest, _) = go(&mut s, Ride { burn: true, ..GAS }, 20.0, DT, rough);
        assert!(lowest > -0.25, "{lowest}");
        assert!(s.vel.length() > 15.0, "{}", s.vel);
        assert!(s.nose.abs() < 1.0 && s.roll.abs() < 1.0);
    }

    #[test]
    fn slow_and_fast_computers_ride_the_same() {
        let end = |dt: f32| {
            let mut s = Sledge::resting(Vec3::ZERO, 0.0);
            let hills = |p: Vec3, _: f32| (p.z * 0.1).sin();
            go(&mut s, IDLE, 2.0, dt, hills);
            go(&mut s, GAS, 3.0, dt, hills);
            go(&mut s, Ride { turn: 0.6, ..GAS }, 1.0, dt, hills);
            s
        };
        let (slow, fast) = (end(1.0 / 30.0), end(1.0 / 120.0));
        assert!(slow.pos.distance(fast.pos) < 1.0 && (slow.heading - fast.heading).abs() < 0.03, "{slow:?} {fast:?}");
    }
}
