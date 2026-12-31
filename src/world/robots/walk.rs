//! A robot walks out of its bay when it is woken, and home when it has calmed down (note 128, the trial with one). Straight
//! ahead and backwards again, along a line on the laboratory's floor that is known to be free. Arithmetic, with tests; `step` in
//! `robots.rs` hangs the body on it. Switch `robots_walk`.
//!
//! A foot that carries stays where it was set down; it rolls over heel and toes, and slides nowhere. The hips go over the foot
//! that carries, sink a little at each landing, and the whole is quickest while both feet stand. All as heavy things do it.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::super::contact::Treads;
use super::super::hearing::happens;
use super::{Belongs, CHEST, HIPS, Hold, LEGS, MANY, Robot};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::switches::Switches;

/// The bay whose robot may, and how far out it comes.
pub(super) const WHO: &str = "Robot_4";
const OUT: f32 = 1.5;
/// Metres a second, and how quickly it gets there; seconds from one landing to the next, and the share of them on both feet.
const PACE: f32 = 0.44;
const GAINS: f32 = 0.55;
const STEP: f32 = 0.86;
const BOTH: f32 = 0.32;
const LIFTS: f32 = 0.065;
/// Radians the heel comes up before the foot leaves, and the toes before it lands.
const HEEL: f32 = 0.24;
const TOES: f32 = 0.13;
/// How far the hips go over the foot that carries, and how much lower they are than in standing.
const OVER: f32 = 0.05;
const LOW: f32 = 0.035;
/// The iron plate it stands on in the bay ends so far ahead, and is so high.
const PLATE: (f32, f32) = (0.50, 0.010);
/// Nearer than this to anything it does not go.
pub(super) const ROOM: f32 = 0.55;
/// From so near its feet darken the floor under them; in the bay the iron does.
const TREADS: f32 = 12.0;
/// Under the ankle, in the model: how high it is, and how far before and behind it the foot turns over its edge.
const ANKLE: f32 = 0.105;
const BALL: f32 = 0.15;
const BACK: f32 = 0.08;

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn floor(ahead: f32) -> f32 {
    if ahead > PLATE.0 { -PLATE.1 } else { 0.0 }
}

pub(super) struct Walk {
    /// Where its bay has it: between the feet, looking out.
    pub home: Transform,
    /// Metres ahead of that, and metres a second.
    pub ahead: f32,
    pace: f32,
    /// Where it is going, and whether anything is in its way.
    goal: f32,
    pub stuck: bool,
    /// Where each foot was last set down, metres ahead of its place in the bay.
    feet: [f32; 2],
    /// The step it takes: which foot, how much of it is over, where that foot will come down.
    step: Option<(usize, f32, f32)>,
    /// How large a step it is, 0 to 1: a small one is taken with a flat foot.
    large: f32,
    /// Which way each foot went last: true is out.
    out: [bool; 2],
    last: usize,
    /// How far the hips are over a foot, -1 to 1, and how much it walks, 0 to 1. Both follow slowly.
    over: f32,
    much: f32,
}

/// What of a step is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Heard {
    Leaves,
    Lands(usize),
}

impl Walk {
    pub fn new(home: Transform) -> Self {
        Self { home, ahead: 0.0, pace: 0.0, goal: 0.0, stuck: false, feet: [0.0; 2], step: None, large: 0.0, out: [true; 2], last: 1, over: 0.0, much: 0.0 }
    }

    /// Whoever waits for somebody to make way does not walk, and may aim.
    pub fn moving(&self) -> bool {
        self.step.is_some() || self.way() != 0.0 && !self.stuck || self.pace != 0.0
    }

    pub fn goes(&mut self, out: bool) {
        self.goal = if out { OUT } else { 0.0 };
    }

    /// The way it goes, or would: 1 out, -1 home, 0 when it is there.
    pub fn way(&self) -> f32 {
        let left = self.goal - self.ahead;
        if left.abs() > 0.004 { left.signum() } else { 0.0 }
    }

    /// How far it looks whether anything is in its way: no further than it still goes, or its own bay's back wall keeps it from
    /// coming home.
    fn looks(&self) -> f32 {
        ROOM.min((self.goal - self.ahead).abs())
    }

    /// Where it stands, for everything else that asks.
    pub fn stands(&self) -> Transform {
        let low = (self.feet[0].min(self.feet[1]) - PLATE.0 + 0.3) / 0.3;
        self.home * Transform::from_xyz(0.0, -PLATE.1 * smooth(0.0, 1.0, low), -self.ahead)
    }

    /// The body alone, a little later: where, and how fast.
    fn body(&self, (ahead, pace): (f32, f32), over: f32, dt: f32) -> (f32, f32) {
        let left = self.goal - ahead;
        let most = if self.stuck { 0.0 } else { (2.0 * GAINS * 0.7 * left.abs()).sqrt().min(PACE) };
        // Quickest while both feet stand, slowest over the one that carries.
        let want = most * left.signum() * (1.0 + 0.22 * (over * std::f32::consts::TAU).cos());
        let gains = if self.stuck { 3.0 } else { 1.0 } * GAINS * dt;
        let pace = pace + (want - pace).clamp(-gains, gains);
        if left.abs() < 0.004 && pace.abs() < 0.05 { (self.goal, 0.0) } else { (ahead + pace * dt, pace) }
    }

    /// Where the foot that leaves now, `over` of the step being over, should come down: half of the time it will stand it is
    /// behind the hips, and half before them.
    fn lands(&self, over: f32) -> f32 {
        const DT: f32 = 1.0 / 64.0;
        let mut at = (self.ahead, self.pace);
        let mut left = (1.0 - over) * STEP + (1.0 + BOTH) * STEP * 0.5;
        let mut k = over;
        while left > 0.0 {
            at = self.body(at, k, DT);
            k += DT / STEP;
            left -= DT;
        }
        at.0
    }

    /// Begin a step with this foot, if it would come down anywhere else than where it is.
    fn begin(&mut self, leg: usize, over: f32) {
        let goes = self.lands(over) - self.feet[leg];
        let far = goes.abs();
        self.step = (far > 0.012).then_some((leg, over, self.feet[leg]));
        if self.step.is_some() {
            self.out[leg] = goes > 0.0;
        }
        self.large = (far / 0.3).clamp(0.25, 1.0);
    }

    pub fn go_on(&mut self, dt: f32) -> Option<Heard> {
        if self.step.is_none() {
            // The one that is further from where it belongs; both the same, the other than last time.
            let far = |leg: usize| (self.feet[leg] - self.ahead).abs();
            let leg = if (far(0) - far(1)).abs() < 0.012 { 1 - self.last } else { (far(1) > far(0)) as usize };
            self.begin(leg, 0.0);
        }
        let over = self.step.map_or(0.5, |s| s.1);
        (self.ahead, self.pace) = self.body((self.ahead, self.pace), over, dt);
        let mut heard = None;
        let mut leans = 0.0;
        if let Some((leg, was, mut to)) = self.step {
            let now = was + dt / STEP;
            if was < BOTH && now >= BOTH {
                to = self.lands(now);
                heard = Some(Heard::Leaves);
            }
            // The other one carries, and it is to the left if this is the right one.
            leans = if leg == 1 { -1.0 } else { 1.0 };
            if now >= 1.0 {
                (self.feet[leg], self.last) = (to, leg);
                heard = Some(Heard::Lands(leg));
                self.begin(1 - leg, now - 1.0);
            } else {
                self.step = Some((leg, now, to));
            }
        }
        self.over += (leans - self.over) * (1.0 - (-6.5 * dt).exp());
        self.much += (self.step.is_some() as u8 as f32 - self.much) * (1.0 - (-3.5 * dt).exp());
        heard
    }

    /// Hips, seen from between the feet: aside, down, and a little ahead.
    pub fn hips(&self) -> Vec3 {
        Vec3::new(self.over * OVER, -LOW * self.much, -0.015 * self.much)
    }

    /// How far the left leg is before the right one, -1 to 1: arms and shoulders go against it.
    pub fn apart(&self) -> f32 {
        let z = [0, 1].map(|leg| self.foot(leg).0);
        ((z[0] - z[1]) / 0.5).clamp(-1.0, 1.0)
    }

    /// Metres ahead of the bay, metres up from its floor, and how far the toes are up.
    fn foot(&self, leg: usize) -> (f32, f32, f32) {
        let from = self.feet[leg];
        // Whoever goes backwards comes down with the toes first, and leaves with the heel.
        let (leaves, comes) = if self.out[leg] { (-HEEL, TOES) } else { (TOES, -HEEL * 0.8) };
        match self.step {
            Some((who, over, to)) if who == leg => {
                let k = ((over - BOTH) / (1.0 - BOTH)).max(0.0);
                let tips = if over < BOTH { leaves * smooth(0.0, BOTH, over) } else { leaves + (comes - leaves) * smooth(0.0, 0.8, k) };
                let at = from + (to - from) * smooth(0.0, 1.0, k);
                // Up quickly, down like something that weighs a good deal.
                let up = LIFTS * (k.powf(0.8) * std::f32::consts::PI).sin().max(0.0);
                (at, floor(from) + (floor(to) - floor(from)) * smooth(0.2, 0.8, k) + up, tips * self.large * self.much)
            }
            // It has just come down, and lays itself flat.
            Some((_, over, _)) if self.last == leg => (from, floor(from), comes * (1.0 - smooth(0.0, 0.22, over)) * self.much),
            _ => (from, floor(from), 0.0),
        }
    }

    /// Both ankles and how the feet are turned, seen from where it stands. `rest` are the ankles in the model.
    pub fn feet(&self, rest: [Vec3; 2]) -> [Transform; 2] {
        let here = self.stands().translation;
        let sunk = (self.home.rotation.inverse() * (here - self.home.translation)).y;
        [0, 1].map(|leg| {
            let (ahead, up, tips) = self.foot(leg);
            let turn = Quat::from_rotation_x(tips);
            // It turns over the edge that stays on the floor: the ball with the heel up, the heel with the toes up.
            let edge = Vec3::new(0.0, -ANKLE, if tips < 0.0 { -BALL } else { BACK });
            let at = rest[leg] + edge - turn * edge + Vec3::new(0.0, up - sunk, self.ahead - ahead);
            Transform::from_translation(at).with_rotation(turn)
        })
    }

    /// What keeps the light from the floor, and how large: heel and toes of each foot, less the higher they are, and softly the
    /// body above them.
    pub fn treads(&self, rest: [Vec3; 2]) -> [Vec4; 5] {
        const UP: f32 = 0.055;
        let (here, feet) = (self.stands(), self.feet(rest));
        let foot = |leg: usize, z: f32| {
            let at = here * feet[leg].transform_point(Vec3::new(0.0, UP - ANKLE, z));
            let high = (at.y - here.translation.y - UP).max(0.0);
            at.extend(0.115 * (1.0 - high / 0.10).clamp(0.0, 1.0))
        };
        let body = here.transform_point(Vec3::Y * 0.42).extend(0.25);
        [foot(0, BACK * 0.4), foot(0, -BALL), foot(1, BACK * 0.4), foot(1, -BALL), body]
    }

    /// It has fallen: it will stand up where it lies, on both feet.
    pub fn falls(&mut self) {
        *self = Self { ahead: self.ahead, goal: self.ahead, feet: [self.ahead; 2], ..Self::new(self.home) };
    }
}

/// Who walks, and where to.
pub(super) fn walk(time: Res<Time>, switches: Res<Switches>, space: SpatialQuery, ear: Single<&Transform, (With<PlayerCamera>, Without<Belongs>)>, mut robots: Query<&mut Robot>, mut treads: ResMut<Treads>, mut ui: MessageWriter<ToUi>) {
    treads.0.clear();
    for mut robot in &mut robots {
        if robot.walk.is_none() {
            continue;
        }
        let robot = &mut *robot;
        let quick = robot.quick();
        let whole = !robot.fallen && robot.fire > 0.5 && [HIPS, CHEST].iter().chain(LEGS.iter().flatten()).all(|p| robot.parts[*p].hold == Hold::Fast);
        let Some(walk) = &mut robot.walk else { continue };
        if whole && walk.ahead > 0.02 && ear.translation.distance(robot.stands.translation) < TREADS {
            treads.0.extend(walk.treads(ankles(&robot.rest)));
        }
        if !whole {
            if robot.fallen && walk.moving() {
                walk.falls();
                robot.stands = walk.stands();
            }
            continue;
        }
        // It walks or it aims, never both.
        if !robot.fight.arm_is_up() || walk.moving() {
            walk.goes(robot.fight.angry() && switches.on("robots_walk"));
        }
        let way = walk.way();
        walk.stuck = false;
        if way != 0.0 {
            let filter = SpatialQueryFilter::from_excluded_entities(robot.parts.iter().map(|p| p.body));
            let side = robot.stands.rotation * Vec3::NEG_Z * way;
            let from = robot.stands.transform_point(Vec3::Y * 0.95);
            let how = ShapeCastConfig::from_max_distance(walk.looks());
            walk.stuck = Dir3::new(side).is_ok_and(|side| space.cast_shape(&Collider::capsule(0.24, 0.8), from, Quat::IDENTITY, side, &how, &filter).is_some());
        }
        if !walk.moving() && walk.much < 0.001 {
            continue;
        }
        let heard = walk.go_on(time.delta_secs() * quick);
        robot.stands = walk.stands();
        match heard {
            Some(Heard::Leaves) => _ = ui.write(happens(&ear, "joint", robot.stands.transform_point(robot.rest[HIPS]), 0.3, 8.0)),
            Some(Heard::Lands(leg)) => {
                ui.write(happens(&ear, "touchdown", robot.stands.transform_point(robot.rest[LEGS[leg][2]]), 0.35, 12.0));
                // All that weight comes down on it.
                robot.pace.y -= 0.16;
                robot.parts[CHEST].speed.x -= 0.22;
            }
            None => {}
        }
    }
}

/// Ankles of the model.
pub(super) fn ankles(rest: &[Vec3; MANY]) -> [Vec3; 2] {
    LEGS.map(|[_, _, foot]| rest[foot])
}

#[cfg(test)]
mod tests {
    use super::super::{pose_on, tests::rest};
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    /// Out, there for a while, and home; `each` sees it after every tick.
    fn there_and_back(mut each: impl FnMut(f32, &Walk, Option<Heard>)) -> Walk {
        let mut walk = Walk::new(Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7)));
        for i in 0..(20.0 / DT) as usize {
            let t = i as f32 * DT;
            walk.goes(t < 9.0);
            let heard = walk.go_on(DT);
            each(t, &walk, heard);
        }
        walk
    }

    /// The back wall of its bay is nearer behind it than `ROOM`. Beyond where it goes nothing is in its way.
    #[test]
    fn its_own_bay_does_not_keep_it_from_coming_home() {
        const WALL: f32 = 0.10;
        let walk = there_and_back(|t, w, _| {
            if t > 9.0 && w.way() < 0.0 {
                assert!(w.looks() <= w.ahead + WALL, "sees the wall from {}", w.ahead);
            }
        });
        assert_eq!(walk.ahead, 0.0);
        let mut out = Walk::new(Transform::IDENTITY);
        out.goes(true);
        assert_eq!(out.looks(), ROOM, "on the way it looks as far as ever");
    }

    #[test]
    fn it_goes_out_and_comes_home_and_stands_there_as_before() {
        let (mut most, mut steps, mut stood) = (0.0_f32, 0, false);
        let walk = there_and_back(|t, w, heard| {
            most = most.max(w.ahead);
            steps += matches!(heard, Some(Heard::Lands(_))) as u32;
            stood |= t < 9.0 && t > 5.0 && !w.moving();
        });
        assert!((most - OUT).abs() < 0.02, "{most}");
        assert!(stood && !walk.moving(), "it stands out there, and again at home");
        assert!(walk.ahead == 0.0 && walk.feet.iter().all(|f| f.abs() < 0.013), "{} {:?}", walk.ahead, walk.feet);
        assert!((8..=18).contains(&steps), "{steps} steps");
        assert!(walk.stands().translation.distance(walk.home.translation) < 0.001);
    }

    #[test]
    fn a_foot_that_carries_does_not_slide_nor_sink() {
        let ankles = ankles(&rest());
        let mut had: [Option<Vec3>; 2] = [None; 2];
        there_and_back(|t, w, _| {
            for leg in [0, 1] {
                let (_, _, tips) = w.foot(leg);
                let ankle = w.stands() * w.feet(ankles)[leg];
                let edge = Vec3::new(0.0, -ANKLE, if tips < 0.0 { -BALL } else { BACK });
                let carries = w.step.is_none_or(|(who, over, _)| who != leg || over < BOTH);
                // The ball of the foot, as long as that is what it turns over.
                let ball = ankle.transform_point(Vec3::new(0.0, -ANKLE, -BALL));
                let holds = carries && tips <= 0.0;
                if let (true, Some(was)) = (holds, had[leg]) {
                    assert!(ball.distance(was) < 0.005, "at {t}: foot {leg} slid {}", ball.distance(was));
                }
                had[leg] = holds.then(|| had[leg].unwrap_or(ball));
                let low = ankle.transform_point(edge).y - w.home.translation.y;
                assert!(low > -PLATE.1 - 0.002 && (!carries || low < 0.002), "at {t}: foot {leg} at {low}");
            }
        });
    }

    #[test]
    fn its_legs_are_long_enough_and_nothing_jumps() {
        let rest = rest();
        let long = |[thigh, shin, foot]: [usize; 3]| (rest[shin] - rest[thigh]).length() + (rest[foot] - rest[shin]).length();
        let mut was: Option<Vec<Vec3>> = None;
        there_and_back(|t, w, _| {
            let at = pose_on(&rest, |_| Vec3::ZERO, w.hips(), w.feet(ankles(&rest)));
            for leg in LEGS {
                let far = at[leg[0]].translation.distance(at[leg[2]].translation);
                assert!(far < long(leg) - 0.004, "at {t}: {far} of {}", long(leg));
            }
            let now: Vec<Vec3> = at.iter().map(|p| (w.stands() * *p).translation).collect();
            if let Some(was) = &was {
                let (part, far) = now.iter().zip(was).map(|(a, b)| a.distance(*b)).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                assert!(far < 3.2 * DT, "at {t}: part {part} jumps {far}");
            }
            was = Some(now);
        });
    }

    #[test]
    fn its_hips_are_over_the_foot_that_carries() {
        there_and_back(|t, w, _| {
            if let Some((leg, over, _)) = w.step
                && (0.6..0.9).contains(&over)
            {
                let side = if leg == 1 { -1.0 } else { 1.0 };
                assert!(w.hips().x * side > 0.02, "at {t}: {}", w.hips().x);
            }
        });
    }

    #[test]
    fn a_foot_darkens_the_floor_only_where_it_touches() {
        let ankles = ankles(&rest());
        there_and_back(|t, w, _| {
            let dark = w.treads(ankles);
            assert!(dark[..4].iter().any(|d| d.w > 0.08), "at {t}: one of them always stands");
            if let Some((leg, over, _)) = w.step
                && (0.62..0.68).contains(&over)
                && w.large > 0.9
            {
                assert!(dark[leg * 2].w < 0.05, "at {t}: {dark:?}");
            }
        });
    }

    #[test]
    fn it_stops_before_whoever_stands_there_and_goes_on_when_they_leave() {
        let mut walk = Walk::new(Transform::IDENTITY);
        walk.goes(true);
        let mut goes = |walk: &mut Walk, seconds: f32, stuck: bool| {
            for _ in 0..(seconds / DT) as usize {
                walk.stuck = stuck;
                walk.go_on(DT);
            }
        };
        goes(&mut walk, 2.0, false);
        let was = walk.ahead;
        assert!(was > 0.3, "{was}");
        goes(&mut walk, 4.0, true);
        assert!(walk.ahead - was < ROOM * 0.5, "{was} {}", walk.ahead);
        let feet = walk.feet;
        assert!(walk.pace == 0.0 && feet.iter().all(|f| (f - walk.ahead).abs() < 0.05), "it waits on both feet: {feet:?} {}", walk.ahead);
        goes(&mut walk, 6.0, false);
        assert!((walk.ahead - OUT).abs() < 0.02);
        walk.falls();
        assert!(!walk.moving() && walk.feet == [walk.ahead; 2]);
    }
}
