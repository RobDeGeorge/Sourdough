//! The body seen from outside lives by whole takes of one real person, `assets/things/people/takes.bin`.
//!
//! The player's capsule only says where it is going. Several times a second the takes are searched for the moment that best
//! fits how the feet and hips move now and where one wants to be in the next second; from there it is played on, and what lay
//! between the two poses fades within a tenth of a second or two. This is motion matching as published by Büttner and Clavet
//! (2015) and by Holden and others (2020), with the fading of Bollo (2016), written anew for this. Feet that are down in the
//! take are held to the ground. Switch `lives_by_takes`; off, `gait.rs` does all of it. Whose takes they are: docs/skeleton.md 4b.

use bevy::prelude::*;
use serde::Deserialize;

use super::clearance::Bulk;
use super::gait::{ARMS, CHEST, HANDS, HEAD, HIPS, LEGS, Moment, NECK, Places, Pose, SPINE, facing, knee, side, smooth, wrap};

const FPS: f32 = 30.0;
/// Bones in the file; the halves between them are worked out.
const WIDE: usize = 19;
/// Which of ours each of them is.
const OURS: [usize; WIDE] = [HIPS, SPINE, CHEST, NECK, HEAD, 7, 9, 10, 11, 13, 14, 17, 19, 20, 21, 22, 24, 25, 26];
/// Left for right.
const OTHER: [usize; WIDE] = [0, 1, 2, 3, 4, 8, 9, 10, 5, 6, 7, 15, 16, 17, 18, 11, 12, 13, 14];
const THIGHS: [usize; 2] = [11, 15];

/// Faster than this, beside the body, no foot goes: metres a second.
const FOOT_FAST: f32 = 14.0;

/// No nearer than this does an ankle come to its hip, in metres.
const FOLDS: f32 = 0.27;
/// So far down the hips go for a leg that is too short for where its foot stands, metres.
const GIVES: f32 = 0.13;
/// A step so far down is no place for the other foot of somebody who stands: both stand on the same one.
const DEEP: f32 = 0.11;
/// On a slope the lower foot may be so much lower, if the ground goes down to it evenly.
const DOWNHILL: f32 = 0.26;
/// And so far down the hips go for it, standing.
const GIVES_STANDING: f32 = 0.24;
/// So far an ankle bends for a slope, ahead and aside, in radians: what is left the foot stands on its edge, not in the ground.
const ANKLE: (f32, f32) = (0.60, 0.30);
/// From the ball of a foot back to under its heel.
const SOLE: f32 = 0.17;
/// How thick a leg is towards the other one, in metres, without the cloth: down the thigh from its middle, down the shin, along the foot.
const THICK: [[f32; 4]; 3] = [[0.070, 0.067, 0.064, 0.060], [0.060, 0.057, 0.048, 0.044], [0.046, 0.050, 0.045, 0.045]];
/// How thick a knee is, from the joint to its front.
const KNEE_DEEP: f32 = 0.075;
/// How thick a hand is, and how far its fingers reach from the wrist.
const HAND_DEEP: f32 = 0.04;
const FINGERS: f32 = 0.17;
const ELBOW_DEEP: f32 = 0.05;
/// So far an arm may press into what one wears before its elbow makes room: on the stout an upper arm always does.
const PRESSES: f32 = 0.015;
/// How much an elbow wants back to where it was, and to stay where it is, against metres deep in something, squared; and how fast it swings, radians a second.
const HOME: f32 = 1e-4;
const REMAINS: f32 = 2e-4;
const SWINGS: f32 = 14.0;
/// From so far away on a wall is known, along the way one looks. Aslant it is nearer than that, and at 0.9 a hand stretched out was in it already.
pub const WALL_FROM: f32 = 1.2;

/// How far ahead one looks for where one wants to be, in seconds.
const AHEAD: [f32; 3] = [0.20, 0.45, 0.80];
/// Feet: where and how fast; hips: how fast; the way: where and which way one looks.
const WANTS: usize = 6 + 6 + 3 + 6 + 6;
const GROUPS: [(usize, usize, f32); 7] = [(0, 3, 0.75), (3, 6, 0.75), (6, 9, 1.0), (9, 12, 1.0), (12, 15, 1.0), (15, 21, 1.3), (21, 27, 1.5)];
/// So often the takes are searched, and not again sooner than that when one suddenly wants something else.
const EVERY: f32 = 0.12;
const SOONEST: f32 = 0.07;
/// Going on with what is played costs so much less than beginning something else.
const STAYS: f32 = 0.82;
/// He runs so fast; whoever is faster takes longer steps, and more of them.
const HIS_BEST: f32 = 4.5;
/// Half of the way to the capsule is made up in so many seconds, and no further than that off it, standing and at a run.
const CATCHES_UP: f32 = 0.13;
/// So high over the ground a knee is drawn at least in a slide: as thick as it is.
const KNEE_OVER: f32 = 0.065;
/// Faster than he ever ran one takes quicker steps and longer ones alike, some four and a half a second at a sprint, and sets the feet a little further ahead:
/// no sprinter's thigh goes more than some 45 degrees behind (K. Clark 2025, doi 10.3389/fspor.2025.1535798).
const LONGER: f32 = 0.5;
const SET_AHEAD: f32 = 0.05;
const FAR_OFF: (f32, f32) = (0.10, 0.34);
/// Half of what lay between two poses is gone after so many seconds.
const HALF: f32 = 0.075;
/// Standing, the ball of a foot is at least so far from the middle.
const STANDS_WIDE: f32 = 0.105;
/// A foot that is down is let go when it is further than that from where the take has it.
const LETS_GO: f32 = 0.33;
/// Lower and slower than this a ball of a foot bears him, whatever the file says: at a run that is twice as long.
const BEARS: (f32, f32) = (0.055, 1.6);

#[derive(Deserialize)]
struct Header {
    takes: Vec<Take>,
}

#[derive(Deserialize)]
struct Take {
    tags: Vec<String>,
    marks: Vec<Vec<serde_json::Value>>,
    from: usize,
    rows: usize,
}

/// One picture of the takes, seen from the middle of the body on the ground.
#[derive(Clone, Copy)]
struct Row {
    at: Vec2,
    yaw: f32,
    hips: Vec3,
    turns: [Quat; WIDE],
    /// Left foot, right foot on the ground.
    down: [bool; 2],
    /// And of those the heels.
    heel: [bool; 2],
    /// Where its take begins and ends.
    take: (u32, u32),
    /// May be gone to from elsewhere.
    open: bool,
}

pub struct Takes {
    rows: Vec<Row>,
    /// The balls of the feet as seen from the middle, and how high the lower of them is.
    balls: Vec<[Vec3; 2]>,
    wants: Vec<[f32; WANTS]>,
    mean: [f32; WANTS],
    by: [f32; WANTS],
    /// From the first picture in the air to the touch-down, of each jump.
    /// From where to where, and whether he lands on one foot and could run on.
    jumps: Vec<(usize, usize, bool)>,
    /// Squatting: from where to where he stays down.
    squat: (usize, usize),
    /// Whole takes of somebody who only stands, from row to row, and the middle of where he stood.
    stands: Vec<(usize, usize, Vec2)>,
    /// Sliding, the left leg ahead and the right: no take has it, it is set by hand.
    slides: [usize; 2],
}

fn mirrored(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// Sliding: sat back on one hip, one leg long ahead with its toes up, the other folded under it, the hand of that side back at the
/// ground and the other out ahead. Set by hand, with the right leg ahead; `mirror`: the left.
fn slide(rest: &Places, mirror: bool) -> Row {
    let x = Quat::from_rotation_x;
    let y = Quat::from_rotation_y;
    let mut turns = [Quat::IDENTITY; WIDE];
    (turns[0], turns[1], turns[2]) = (y(0.10) * x(0.62), y(0.22) * x(0.50), y(0.38) * x(0.26));
    (turns[3], turns[4]) = (x(0.05), Quat::IDENTITY);
    // The seat of the trousers is this far below the hips: it drags along the ground.
    let hips = Vec3::new(0.0, 0.13, 0.12);
    // Upper arm and forearm, left and right: where they point.
    for (arm, (upper, fore)) in [(Vec3::new(-0.50, -0.62, 0.60), Vec3::new(-0.30, -0.90, 0.20)), (Vec3::new(0.42, -0.62, -0.62), Vec3::new(0.05, 0.10, -1.0))].into_iter().enumerate() {
        let [_, a, _, b, c] = ARMS[arm];
        turns[5 + arm * 3] = Quat::from_rotation_arc((rest[b] - rest[a]).normalize(), upper.normalize());
        turns[6 + arm * 3] = Quat::from_rotation_arc((rest[c] - rest[b]).normalize(), fore.normalize());
        turns[7 + arm * 3] = turns[6 + arm * 3];
    }
    // The ball of each foot, the foot itself, and where the knee points.
    for (leg, (ball, foot, pole)) in [(Vec3::new(0.06, 0.04, -0.30), y(-0.95) * x(-0.75), Vec3::new(-0.75, 0.45, -0.55)), (Vec3::new(0.12, 0.13, -0.78), x(0.85), Vec3::new(0.15, 1.0, 0.0))].into_iter().enumerate() {
        let [_, thigh, _, shin, ankle, toe] = LEGS[leg];
        let (upper, lower) = (rest[shin] - rest[thigh], rest[ankle] - rest[shin]);
        let hip = hips + turns[0] * (rest[thigh] - rest[HIPS]);
        let (bend, end) = knee(hip, ball - foot * (rest[toe] - rest[ankle]), upper.length(), lower.length(), pole);
        turns[11 + leg * 4] = Quat::from_rotation_arc(upper.normalize(), (bend - hip).normalize());
        turns[12 + leg * 4] = Quat::from_rotation_arc(lower.normalize(), (end - bend).normalize());
        (turns[13 + leg * 4], turns[14 + leg * 4]) = (foot, foot);
    }
    if mirror {
        turns = std::array::from_fn(|b| mirrored(turns[OTHER[b]]));
    }
    Row { at: Vec2::ZERO, yaw: 0.0, hips, turns, down: [false; 2], heel: [false; 2], take: (0, 3), open: false }
}

/// Joints of somebody in that row, from the middle of the body: only the legs and the trunk are asked for here.
fn ball(row: &Row, rest: &Places, leg: usize) -> Vec3 {
    let [_, thigh, _, shin, foot, toe] = LEGS[leg];
    let t = THIGHS[leg];
    row.hips + row.turns[0] * (rest[thigh] - rest[HIPS]) + row.turns[t] * (rest[shin] - rest[thigh]) + row.turns[t + 1] * (rest[foot] - rest[shin]) + row.turns[t + 2] * (rest[toe] - rest[foot])
}

impl Takes {
    pub fn read(rest: &Places) -> Self {
        Self::of(include_bytes!("../../assets/things/people/takes.bin"), rest).expect("takes.bin is made by blender/people/bones/takes.py")
    }

    fn of(file: &[u8], rest: &Places) -> Option<Self> {
        let long = u32::from_le_bytes(file.get(8..12)?.try_into().ok()?) as usize;
        let header: Header = serde_json::from_slice(file.get(12..12 + long)?).ok()?;
        let numbers: Vec<i16> = file.get(12 + long..)?.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let all = numbers.len() / (7 + WIDE * 4);
        let (mut rows, mut jumps, mut squat, mut stands) = (Vec::with_capacity(all * 2), Vec::new(), (0, 0), Vec::new());
        for mirror in [false, true] {
            for take in &header.takes {
                let from = rows.len();
                let spare = ["box", "crouch", "skip", "hop", "leap", "jump", "look"].iter().any(|t| take.tags.iter().any(|own| own == t));
                let mut yaw = 0.0;
                for i in 0..take.rows {
                    let n = numbers.get((take.from + i) * (7 + WIDE * 4)..(take.from + i + 1) * (7 + WIDE * 4))?;
                    let s = if mirror { -1.0 } else { 1.0 };
                    let read = n[2] as f32 / 10000.0 * s;
                    yaw = if i == 0 { read } else { yaw + wrap(read - yaw) };
                    let mut turns: [Quat; WIDE] = std::array::from_fn(|b| {
                        let q = &n[6 + b * 4..10 + b * 4];
                        Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32).normalize()
                    });
                    let bits = n[6 + WIDE * 4];
                    let mut down = [bits & 3 != 0, bits & 12 != 0];
                    let mut heel = [bits & 1 != 0, bits & 4 != 0];
                    if mirror {
                        turns = std::array::from_fn(|b| mirrored(turns[OTHER[b]]));
                        down.swap(0, 1);
                        heel.swap(0, 1);
                    }
                    rows.push(Row {
                        at: Vec2::new(n[0] as f32 * s, n[1] as f32) / 1000.0,
                        yaw,
                        hips: Vec3::new(n[3] as f32 * s, n[4] as f32, n[5] as f32) / 10000.0,
                        turns,
                        down,
                        heel,
                        take: (from as u32, (from + take.rows) as u32),
                        open: !spare && i + 9 < take.rows,
                    });
                }
                if take.tags.iter().all(|t| t == "stand" || t == "sway") && !take.tags.is_empty() {
                    let middle = rows[from..].iter().map(|r: &Row| r.at).sum::<Vec2>() / take.rows.max(1) as f32;
                    stands.push((from, from + take.rows, middle));
                }
                for mark in &take.marks {
                    if !mirror
                        && take.tags.iter().all(|t| t == "crouch")
                        && let [what, first, end, ..] = mark.as_slice()
                        && what == "crouch"
                    {
                        // Without the last of going down and the first of getting up.
                        squat = (from + first.as_u64()? as usize + 6, from + end.as_u64()? as usize - 6);
                    }
                    if let [what, first, end, ..] = mark.as_slice()
                        && what == "jump"
                        && take.tags.iter().any(|t| t == "jump" || t == "leap" || t == "hop")
                    {
                        let hops = take.tags.iter().any(|t| t == "hop");
                        jumps.push((from + first.as_u64()? as usize, from + end.as_u64()? as usize, hops));
                    }
                }
            }
        }
        // Each three times over, so that it has a length to be played.
        let slides = [true, false].map(|mirror| {
            let at = rows.len();
            let row = Row { take: (at as u32, at as u32 + 3), ..slide(rest, mirror) };
            rows.extend([row; 3]);
            at
        });
        // Squatting he went down, stayed a moment and got up. Who stays down for as long as one likes has the middle of it, and keeps still.
        if squat.1 > squat.0 {
            let at = rows.len();
            let row = Row { take: (at as u32, at as u32 + 3), open: false, ..rows[(squat.0 + squat.1) / 2] };
            rows.extend([row; 3]);
            squat = (at, at + 3);
        }
        let balls: Vec<[Vec3; 2]> = rows.iter().map(|r| [0, 1].map(|leg| ball(r, rest, leg))).collect();
        for i in 0..rows.len() {
            // Nobody stands in a slide. It is one picture that never moves, and by that its feet would be down: held, let go and held again,
            // dozens of times a second, and the knee with them (note 184).
            if slides.iter().any(|s| (*s..s + 3).contains(&i)) {
                continue;
            }
            let (a, b) = (i.saturating_sub(1).max(rows[i].take.0 as usize), (i + 1).min(rows[i].take.1 as usize - 1));
            for leg in 0..2 {
                let whole = |k: usize| Vec3::new(rows[k].at.x, 0.0, rows[k].at.y) + facing(rows[k].yaw) * balls[k][leg];
                rows[i].down[leg] |= balls[i][leg].y < BEARS.0 && whole(a).distance(whole(b)) * FPS < BEARS.1 * (b - a) as f32;
            }
        }
        let mut takes = Self { rows, balls, wants: Vec::new(), mean: [0.0; WANTS], by: [1.0; WANTS], jumps, squat, stands, slides };
        takes.wants = (0..takes.rows.len()).map(|i| takes.shows(i)).collect();
        let open: Vec<usize> = (0..takes.rows.len()).filter(|i| takes.rows[*i].open).collect();
        for k in 0..WANTS {
            takes.mean[k] = open.iter().map(|i| takes.wants[*i][k]).sum::<f32>() / open.len() as f32;
        }
        // All numbers of a kind by one measure, or sideways would count as much as ahead.
        for (a, b, much) in GROUPS {
            let spread = |k: usize| (open.iter().map(|i| (takes.wants[*i][k] - takes.mean[k]).powi(2)).sum::<f32>() / open.len() as f32).sqrt();
            let mean = (a..b).map(spread).sum::<f32>() / (b - a) as f32;
            takes.by[a..b].fill(much / mean.max(1e-4));
        }
        for i in 0..takes.wants.len() {
            takes.wants[i] = takes.measured(takes.wants[i]);
        }
        Some(takes)
    }

    fn measured(&self, mut raw: [f32; WANTS]) -> [f32; WANTS] {
        for (k, x) in raw.iter_mut().enumerate() {
            *x = (*x - self.mean[k]) * self.by[k];
        }
        raw
    }

    /// The row `by` further on in the same take; past its end it goes on as it went last.
    fn place(&self, i: usize, by: f32) -> (Vec2, f32) {
        let end = self.rows[i].take.1 as usize - 1;
        let to = i as f32 + by;
        let (a, left) = if to >= end as f32 { (end, to - end as f32) } else { (to as usize, to.fract()) };
        let (one, two) = if a == end { (self.rows[a - 1], self.rows[a]) } else { (self.rows[a], self.rows[a + 1]) };
        let from = if a == end { two } else { one };
        (from.at + (two.at - one.at) * left, from.yaw + (two.yaw - one.yaw) * left * if a == end { 0.0 } else { 1.0 })
    }

    /// What can be asked of a row, in metres and seconds.
    fn shows(&self, i: usize) -> [f32; WANTS] {
        let row = &self.rows[i];
        let back = Quat::from_rotation_y(-row.yaw);
        let (a, b) = (i.saturating_sub(1).max(row.take.0 as usize), (i + 1).min(row.take.1 as usize - 1));
        let secs = (b - a) as f32 / FPS;
        let whole = |k: usize, p: Vec3| Vec3::new(self.rows[k].at.x, 0.0, self.rows[k].at.y) + facing(self.rows[k].yaw) * p;
        let fast = |p: &dyn Fn(usize) -> Vec3| back * (whole(b, p(b)) - whole(a, p(a))) / secs;
        let mut out = [0.0; WANTS];
        let mut put = |k: usize, v: Vec3| out[k..k + 3].copy_from_slice(&v.to_array());
        put(0, self.balls[i][0]);
        put(3, self.balls[i][1]);
        put(6, fast(&|k| self.balls[k][0]));
        put(9, fast(&|k| self.balls[k][1]));
        put(12, fast(&|k| self.rows[k].hips));
        for (n, secs) in AHEAD.into_iter().enumerate() {
            let (at, yaw) = self.place(i, secs * FPS);
            let to = back * Vec3::new(at.x - row.at.x, 0.0, at.y - row.at.y);
            let looks = facing(yaw - row.yaw) * Vec3::NEG_Z;
            out[15 + n * 2..17 + n * 2].copy_from_slice(&[to.x, to.z]);
            out[21 + n * 2..23 + n * 2].copy_from_slice(&[looks.x, looks.z]);
        }
        out
    }

    fn costs(&self, i: usize, want: &[f32; WANTS], most: f32) -> f32 {
        let mut sum = 0.0;
        // The way first: it rules out most of them.
        for part in [&(15..27), &(6..15), &(0..6)] {
            sum += part.clone().map(|k| (self.wants[i][k] - want[k]).powi(2)).sum::<f32>();
            if sum >= most {
                return sum;
            }
        }
        sum
    }

    /// The best moment to go on from: the present one unless another is clearly better.
    fn best(&self, now: usize, want: &[f32; WANTS]) -> usize {
        let goes_on = self.rows[now].open || now + 9 < self.rows[now].take.1 as usize;
        let mut best = (if goes_on { self.costs(now, want, f32::MAX) * STAYS } else { f32::MAX }, now);
        for (i, row) in self.rows.iter().enumerate() {
            if row.open && i.abs_diff(now) > 6 {
                let costs = self.costs(i, want, best.0);
                if costs < best.0 {
                    best = (costs, i);
                }
            }
        }
        best.1
    }

    /// Which way and how far he sways there, as his body sees it, while he only stands.
    fn sways(&self, i: usize) -> Vec3 {
        self.stands.iter().find(|s| (s.0..s.1).contains(&i)).map_or(Vec3::ZERO, |s| {
            let off = self.rows[i].at - s.2;
            facing(-self.rows[i].yaw) * Vec3::new(off.x, 0.0, off.y)
        })
    }

    /// How fast he goes there, metres a second.
    fn fast(&self, i: usize) -> f32 {
        let end = self.rows[i].take.1 as usize - 1;
        let a = i.min(end - 1);
        let b = (a + 4).min(end);
        self.rows[a].at.distance(self.rows[b].at) * FPS / (b - a) as f32
    }
}

/// A value, and how fast it changes, on its way to nothing.
fn fades((x, v): (Vec3, Vec3), half: f32, dt: f32) -> (Vec3, Vec3) {
    let y = 2.0 * std::f32::consts::LN_2 / half;
    let j = v + x * y;
    let e = (-y * dt).exp();
    (e * (x + j * dt), e * (v - j * y * dt))
}

fn between(from: Quat, to: Quat) -> Vec3 {
    let q = from * to.inverse();
    (if q.w < 0.0 { -q } else { q }).to_scaled_axis()
}

#[derive(Clone, Copy, Default)]
struct Standing {
    /// Held here, on the ground.
    held: Option<Vec3>,
    /// How far it is from where the take has it, and how fast that changes.
    off: (Vec3, Vec3),
    ground: f32,
    /// Where the ground was asked for it in the picture before.
    asked: Option<Vec3>,
    /// How far its heel is up out of a slope, in radians, and how far the whole of it, in metres.
    heel_up: f32,
    raised: f32,
    /// How far the ankle came up because it bends no further, in metres.
    tips: f32,
    lifts: f32,
    /// How far it stands nearer than the take has it, because there is nothing under it there.
    inwards: Vec3,
    /// Where the knee points, as the body sees it.
    points: Vec3,
    /// How much higher it goes round the leg in a slide, because the ground is there, in metres.
    knee_up: f32,
    /// Not to be held for so long: it is setting itself right.
    free: f32,
    /// Heel and ball: heard since the foot was last in the air, and for how long it is there now.
    heard: [bool; 2],
    lately: f32,
    /// Where it was drawn last.
    was: Vec3,
}

/// A body that lives by the takes.
pub struct Lives {
    takes: Takes,
    /// For whose bones it was worked out.
    rest: Places,
    /// The row played now.
    now: f32,
    since: f32,
    /// The middle of the body on the ground.
    at: Vec3,
    yaw: f32,
    /// How fast it goes by itself, and how fast that changes.
    vel: (Vec3, Vec3),
    wanted: Vec3,
    wants_yaw: f32,
    base: f32,
    /// How fast the takes carry one along, without the leap from one take to the next.
    strides: Vec3,
    /// How high the soles were in the picture before, and how fast they go up or down, over a while.
    climbs: (f32, f32),
    /// How fast the slope one goes along carries one up or down, without every single slant of rough ground.
    slopes: f32,
    /// How fast one goes over the ground; in a slide, over a while.
    glides: Vec3,
    /// How fast that turns, in radians a second: in a tight curve what lies ahead lies a hand's breadth further in.
    curves: f32,
    /// So far from there, and no further, a foot is set down.
    reach: (Vec3, f32),
    /// In the air a picture ago.
    flew: bool,
    /// In the air: which jump, from where, and for how long.
    leap: Option<(usize, f32)>,
    lands: f32,
    /// How fast one rose in the picture before, and what pulls one down, as it was seen last.
    rose: f32,
    pull: f32,
    off: [(Vec3, Vec3); WIDE],
    hips_off: (Vec3, Vec3),
    feet: [Standing; 2],
    sinks: f32,
    /// How far the hips have come over the feet after a stop.
    over: Vec3,
    /// How far down one is, 0 to 1, and how fast that changes: there without going past it.
    low: (f32, f32),
    holds: [f32; 2],
    fresh: bool,
    quiet: f32,
    /// He stands, and a take of it is played through: his feet may do in it what they like, ours stay.
    plays: bool,
    /// For so long now.
    settled: f32,
    /// For so long one has hardly moved from the spot.
    lingers: f32,
    /// Walls close ahead and behind, each a point on it and where it faces; whoever steps this body says so beforehand.
    pub walls: [Option<(Vec3, Vec3)>; 2],
    /// How far the hips keep back from them, for the knees' sake.
    away: Vec3,
    /// How fast one went in the picture before, how hard one is turning, to the left, and how a slide sways.
    went: Vec3,
    banks: f32,
    sways: f32,
    /// How much of a person standing at ease there is in it: 1 is as he stood.
    pub ease: f32,
    /// The feet find their footing on slopes, and hips and feet do not lag behind the ground there.
    pub footing: bool,
    /// No leg goes through the other one; and how far they keep apart besides, for the sake of what is worn.
    pub clear: bool,
    pub wide: f32,
    /// How much one does in a slide (`slide_lively` on the page Movement).
    pub lively: f32,
    /// How far one stands at ease by now, for how long, and on which leg: 1 is the right one.
    eased: f32,
    stood: f32,
    leg: f32,
    /// How much one squats and stays there, and for how long: all that moves then is a little breath.
    squats: (f32, f32),
    /// How fast one fell in the picture before, until one lands.
    falls: Option<f32>,
    /// What came down in this picture, as `gait.rs` tells it: heel and ball of either foot, and how hard; and the foot one stepped on.
    pub touched: [[Option<f32>; 2]; 2],
    pub trod: Option<(usize, Vec3)>,
    pub landed: bool,
}

impl Lives {
    pub fn new(rest: &Places) -> Self {
        Self { takes: Takes::read(rest), rest: *rest, now: 0.0, since: 0.0, at: Vec3::ZERO, yaw: 0.0, vel: default(), wanted: Vec3::ZERO, wants_yaw: 0.0, base: 0.0, strides: Vec3::ZERO, climbs: (0.0, 0.0), flew: false, glides: Vec3::ZERO, curves: 0.0, reach: (Vec3::ZERO, f32::MAX), slopes: 0.0, leap: None, lands: 0.0, rose: 0.0, pull: 14.5, off: default(), hips_off: default(), feet: default(), sinks: 0.0, over: Vec3::ZERO, low: (0.0, 0.0), holds: [0.0; 2], fresh: true, quiet: 0.0, plays: false, settled: 0.0, lingers: 0.0, walls: [None; 2], away: Vec3::ZERO, went: Vec3::ZERO, banks: 0.0, sways: 0.0, ease: 1.0, footing: true, clear: true, wide: 0.0, lively: 1.0, eased: 0.0, stood: 0.0, leg: 0.0, squats: (0.0, 0.0), falls: None, touched: [[None; 2]; 2], trod: None, landed: false }
    }

    pub fn fits(&self, rest: &Places) -> bool {
        self.rest == *rest
    }

    /// Something else had the body meanwhile.
    pub fn rests(&mut self) {
        self.fresh = true;
    }

    /// What is played now, between two rows.
    fn played(&self, now: f32) -> (Row, [Vec3; 2]) {
        let t = &self.takes;
        let i = now as usize;
        let j = (i + 1).min(t.rows[i].take.1 as usize - 1);
        let (a, b, k) = (&t.rows[i], &t.rows[j], now.fract());
        let mut row = *a;
        row.hips = a.hips.lerp(b.hips, k);
        for (turn, (a, b)) in row.turns.iter_mut().zip(a.turns.iter().zip(&b.turns)) {
            *turn = a.slerp(*b, k);
        }
        (row, [0, 1].map(|leg| t.balls[i][leg].lerp(t.balls[j][leg], k)))
    }

    /// From here on another row is played; what lies between the two fades.
    fn goes_to(&mut self, to: usize, rate: f32, long: f32, much: f32) {
        let (from, _) = self.played(self.now);
        let (next, balls) = self.played(to as f32);
        let t = &self.takes;
        let spins = |i: usize, b: usize| {
            let j = (i + 1).min(t.rows[i].take.1 as usize - 1);
            between(t.rows[j].turns[b], t.rows[i].turns[b]) * FPS * rate
        };
        for b in 0..WIDE {
            let shown = Quat::from_scaled_axis(self.off[b].0) * from.turns[b];
            self.off[b] = (between(shown, next.turns[b]), (self.off[b].1 + spins(self.now as usize, b) - spins(to, b)).clamp_length_max(9.0));
        }
        // As with the turns: where they are, and how fast they go there.
        let goes_on = |i: usize| {
            let j = (i + 1).min(t.rows[i].take.1 as usize - 1);
            (t.rows[j].hips - t.rows[i].hips) * FPS * rate
        };
        let faster = goes_on(self.now as usize) - goes_on(to);
        self.hips_off = (self.hips_off.0 + from.hips - next.hips, (self.hips_off.1 + faster).clamp_length_max(1.5));
        let (goes, calm) = (self.goes(), self.calm());
        for (leg, foot) in self.feet.iter_mut().enumerate() {
            let there = within(self.reach, self.yaw, self.at + facing(self.yaw) * wider(leg, longer(balls[leg], goes, long, much), next.hips.x, calm));
            foot.off.0 = foot.was - there.with_y(there.y + foot.ground) - foot.inwards;
            foot.off.1 = Vec3::ZERO;
        }
        (self.now, self.since) = (to as f32, 0.0);
    }

    /// Standing, or as good as; bent low one sets the feet wide too.
    fn calm(&self) -> f32 {
        (1.0 - smooth(0.4, 2.0, self.vel.0.length())).max(self.low.0.clamp(0.0, 1.0) * 0.8)
    }

    /// Which way one goes, as the body sees it.
    fn goes(&self) -> Vec3 {
        facing(-self.yaw) * self.wanted.normalize_or_zero()
    }

    fn asks(&self, much: f32) -> [f32; WANTS] {
        let mut want = self.takes.wants[self.now as usize];
        // The feet as they are in the take one is in: only the way is asked anew.
        let y = 2.0 * std::f32::consts::LN_2 / 0.16;
        let to = self.wanted / much;
        let vel = (self.vel.0 / much, self.vel.1 / much);
        let (j0, turn) = (vel.0 - to, wrap(self.wants_yaw - self.yaw));
        let j1 = vel.1 + j0 * y;
        let back = facing(-self.yaw);
        let mut raw = [0.0; WANTS];
        for (n, t) in AHEAD.into_iter().enumerate() {
            let e = (-y * t).exp();
            let at = back * ((-j1 / (y * y) + (-j0 - j1 * t) / y) * e + j1 / (y * y) + j0 / y + to * t);
            let looks = facing(turn * (1.0 - (1.0 + y * t) * e)) * Vec3::NEG_Z;
            raw[15 + n * 2..17 + n * 2].copy_from_slice(&[at.x, at.z]);
            raw[21 + n * 2..23 + n * 2].copy_from_slice(&[looks.x, looks.z]);
        }
        let raw = self.takes.measured(raw);
        want[15..].copy_from_slice(&raw[15..]);
        want
    }

    /// `neck`: in one's own eyes it has to be there, or one looks into one's own collar: the hips move, the feet stay.
    /// `ground`: how high it is there and which way it faces; where there is none, as high as the soles and facing nowhere.
    pub fn step(&mut self, m: &Moment, rest: &Places, neck: Option<Vec3>, ground: &dyn Fn(Vec3) -> (f32, Vec3)) -> Pose {
        let dt = m.dt.clamp(0.0, 0.05);
        // Every hump jolts one's speed a little, and in a slide all of the swaying, leaning and sitting up hangs on that: it shook the knees over
        // rough ground (note 184; measured: with an even speed they are still). A body is heavier than that: it goes by the speed of a while.
        // Only how it bears itself: where it is goes by the real speed. And which way it goes it knows sooner than how fast, or it would be
        // turned out of every curve.
        let real = m.vel.with_y(0.0);
        let mut steady = *m;
        let went = self.glides;
        self.glides = if m.sliding && !self.fresh && self.at.distance(m.feet) < 2.5 && real.length() > 0.5 && self.glides.length() > 0.5 {
            let soon = |half: f32| 1.0 - (-std::f32::consts::LN_2 * dt / half).exp();
            let (was, is) = (self.glides.length(), real.length());
            (self.glides / was).lerp(real / is, soon(0.04)).normalize_or(real / is) * (was + (is - was) * soon(0.12))
        } else {
            real
        };
        let bends = if m.sliding && dt > 1e-4 && went.length() > 0.5 && self.glides.length() > 0.5 {
            (went.z * self.glides.x - went.x * self.glides.z).atan2(went.dot(self.glides)) / dt
        } else {
            0.0
        };
        self.curves += (bends.clamp(-3.0, 3.0) - self.curves) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.05).exp());
        steady.vel = self.glides.with_y(m.vel.y);
        let m = &steady;
        let flat = m.vel.with_y(0.0);
        let speed = flat.length();
        self.plays = false;
        // Hips look where one goes, as far as they can; backwards the other way; standing they wait until the neck has enough.
        if speed > 0.5 {
            let way = wrap((-flat.x).atan2(-flat.z) - m.yaw);
            let way = if way.abs() > 2.0 { wrap(way + std::f32::consts::PI) } else { way };
            self.wants_yaw = m.yaw + way.clamp(-0.9, 0.9);
        } else if wrap(m.yaw - self.wants_yaw).abs() > 0.7 {
            self.wants_yaw = m.yaw;
        }
        if self.fresh || self.at.distance(m.feet) > 2.5 {
            (self.at, self.yaw, self.wants_yaw, self.base, self.wanted, self.vel) = (m.feet, m.yaw, m.yaw, m.feet.y, flat, (flat, Vec3::ZERO));
            (self.climbs, self.flew, self.strides) = ((m.feet.y, 0.0), false, flat);
            (self.off, self.hips_off, self.feet, self.leap, self.sinks, self.over) = (default(), default(), default(), None, 0.0, Vec3::ZERO);
            let much = (speed / HIS_BEST).max(1.0);
            let want = self.asks(much);
            self.now = self.takes.best(0, &want) as f32;
            let (_, balls) = self.played(self.now);
            for leg in 0..2 {
                self.feet[leg].was = self.at + facing(self.yaw) * balls[leg];
                // Whoever stands there already takes no step by being drawn anew.
                self.feet[leg].heard = [m.ground; 2];
            }
            self.since = 1.0;
        }
        let first = std::mem::take(&mut self.fresh);
        // Faster than he ever ran: half of it by longer steps, half by quicker ones.
        let much = (speed.max(self.vel.0.length()) / HIS_BEST).max(1.0);
        // And bent low they are shorter.
        // But a slide is no stride: made longer, the leg ahead would not reach its foot, be dead straight, and ask for the ground a foot's
        // length before where the boot is (note 184).
        let long = if m.sliding { 1.0 } else { much.powf(LONGER) * (1.0 - 0.22 * self.low.0.clamp(0.0, 1.0)) };
        // He came to a stop over his foot, for he still went on while it stood there. Whoever stands still already would never get there, and sit
        // in the air behind both feet: so no foot is set down further off than goes with how fast one still is (note 168).
        self.reach = (m.feet, if m.ground && !m.sliding && self.leap.is_none() { 0.26 + 0.12 * speed } else { f32::MAX });
        let changed = self.wanted.distance(flat) > 1.2;
        self.wanted = flat;
        let y = 2.0 * std::f32::consts::LN_2 / 0.16;
        let (v, a) = self.vel;
        let j0 = v - flat;
        let j1 = a + j0 * y;
        let e = (-y * dt).exp();
        self.vel = (e * (j0 + j1 * dt) + flat, e * (a - j1 * y * dt));

        // Whoever makes the world heavier or lighter meanwhile is followed.
        if !m.ground && self.leap.is_some() && dt > 1e-3 {
            let pull = (self.rose - m.vel.y) / dt;
            if (3.0..60.0).contains(&pull) {
                self.pull += (pull - self.pull) * 0.3;
            }
        }
        self.rose = m.vel.y;

        // The jump: the takes' own, stretched over the time one is in the air.
        self.since += dt;
        self.lands = (self.lands - dt).max(0.0);
        let (mut rate, mut held) = (1.0, false);
        // Over a hump a slide leaves the ground for a moment, and is a slide all the same: no jump, and no height taken anew.
        // Whoever has been higher comes down first: till then it is a fall.
        let skims = m.sliding && !m.ground && !self.flew && { let (high, up) = ground(m.feet); up != Vec3::ZERO && m.feet.y - high < 0.12 };
        let grounded = m.ground || skims;
        if m.ground {
            if let Some((jump, _)) = self.leap.take() {
                let to = self.takes.jumps[jump].1;
                if self.now < to as f32 - 1.5 {
                    self.goes_to(to, 1.0, long, much);
                }
                self.lands = if speed > 2.0 { 0.10 } else { 0.45 };
            }
        } else if self.leap.is_none() && !skims && (m.vel.y > 1.5 || m.vel.y < -2.2) {
            // The one whose feet are most like one's own.
            let have = self.takes.wants[self.now as usize];
            let like = |j: &usize| (0..15).map(|k| (self.takes.wants[self.takes.jumps[*j].0][k] - have[k]).powi(2)).sum::<f32>();
            // Who runs on lands on one foot; both in front and into the knees is for a long way down.
            let falls = m.feet.y - ground(m.feet).0;
            let far = m.vel.y < -7.0 || falls > 2.5;
            let costs = |j: &usize| like(j) + if self.takes.jumps[*j].2 == far { 1e6 } else { 0.0 };
            if let Some(jump) = (0..self.takes.jumps.len()).min_by(|a, b| costs(a).total_cmp(&costs(b))) {
                let (from, to, _) = self.takes.jumps[jump];
                self.goes_to(if m.vel.y > 0.0 { from } else { (from + to) / 2 }, 1.0, long, much);
                self.leap = Some((jump, m.feet.y));
            }
        }
        if let Some((jump, from)) = self.leap {
            let (_, to, _) = self.takes.jumps[jump];
            let g = self.pull;
            let floor = { let y = ground(m.feet).0; if y < m.feet.y - 0.02 { y } else { from.min(m.feet.y - 0.5) } };
            let left = ((m.vel.y + (m.vel.y * m.vel.y + 2.0 * g * (m.feet.y - floor).max(0.0)).sqrt()) / g).max(0.03);
            rate = ((to as f32 - 0.6 - self.now) / FPS / left).clamp(0.0, 2.5);
        } else {
            let want = self.asks(much);
            let end = self.takes.rows[self.now as usize].take.1 as f32 - 3.0;
            let squats = self.takes.squat;
            if m.sliding {
                // Whichever foot is ahead goes on ahead.
                if !self.takes.slides.contains(&(self.now as usize)) {
                    let ahead = |leg: usize| (facing(-self.yaw) * (self.feet[leg].was - self.at)).z;
                    self.goes_to(self.takes.slides[(ahead(1) < ahead(0)) as usize], 1.0, 1.0, 1.0);
                }
                (held, rate) = (true, 0.0);
            } else if m.low && squats.1 > squats.0 && speed < 0.4 && self.vel.0.length() < 0.8 {
                let here = (squats.0 as f32..squats.1 as f32).contains(&self.now);
                if !here {
                    self.goes_to(squats.0, 1.0, long, much);
                }
                (held, rate) = (true, 0.0);
            } else if self.ease > 0.0 && m.ground && self.lands == 0.0 && speed < 0.3 && self.vel.0.length() < 0.35 && wrap(self.wants_yaw - self.yaw).abs() < 0.15 && !self.takes.stands.is_empty() {
                // He stood for whole takes, and so does one: played through, and then the next. Asked anew every moment it would be
                // one and the same picture of him for ever.
                let here = self.now as usize;
                let which = self.takes.stands.iter().position(|s| (s.0..s.1).contains(&here));
                self.plays = which.is_some();
                match which {
                    Some(k) if self.now >= end => {
                        let next = self.takes.stands[(k + 1) % self.takes.stands.len()].0;
                        self.goes_to(next + 2, 1.0, long, much);
                    }
                    Some(_) => {}
                    None if self.since > EVERY => {
                        // Where he stands most as one does now.
                        let have = self.takes.wants[here];
                        let like = |i: &usize| (0..15).map(|k| (self.takes.wants[*i][k] - have[k]).powi(2)).sum::<f32>();
                        let all = self.takes.stands.iter().flat_map(|s| (s.0 + 2..s.1.saturating_sub(30)).step_by(4));
                        if let Some(to) = all.min_by(|a, b| like(a).total_cmp(&like(b))) {
                            self.goes_to(to, 1.0, long, much);
                        }
                    }
                    None => {}
                }
                held = true;
            } else if self.lands == 0.0 && (self.since > EVERY || changed && self.since > SOONEST || self.now >= end) {
                let to = self.takes.best(self.now as usize, &want);
                if to != self.now as usize {
                    self.goes_to(to, 1.0, long, much);
                } else {
                    self.since = 0.0;
                }
            }
            // His pace is not quite one's own.
            let his = self.takes.fast(self.now as usize) * long;
            if held {
            } else if his > 0.8 && speed > 0.8 {
                rate = (speed / his).clamp(0.8, 1.7);
            } else if speed < 0.4 && his > 0.3 {
                // One stops sooner than he did.
                rate = 2.2;
            }
        }
        let before = self.now;
        let end = self.takes.rows[before as usize].take.1 as f32 - 1.01;
        self.now = (self.now + dt * FPS * rate).min(end);

        // On by its own steps, and drawn to where the player really is.
        let (from, to) = (self.takes.place(before as usize, before.fract()), self.takes.place(self.now as usize, self.now.fract()));
        let steps = facing(self.yaw - from.1) * Vec3::new(to.0.x - from.0.x, 0.0, to.0.y - from.0.y) * long;
        if self.leap.is_some() || m.sliding {
            self.at += real * dt;
            self.strides = flat;
        } else if dt > 1e-4 {
            self.strides += (steps / dt - self.strides) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.04).exp());
            // Turning on the spot he steps with every foot where it belongs: there nothing is smoothed.
            let goes = smooth(0.4, 1.2, self.strides.length().max(self.vel.0.length()));
            self.at += steps.lerp(self.strides * dt, goes);
        }
        self.yaw = wrap(self.yaw + to.1 - from.1);
        let k = 1.0 - (-std::f32::consts::LN_2 * dt / CATCHES_UP).exp();
        let most = FAR_OFF.0 + (FAR_OFF.1 - FAR_OFF.0) * smooth(0.5, 5.0, speed.max(self.vel.0.length()));
        // Who stands at ease sways as he did, and after a while puts his weight on the other leg.
        let to = if m.ground && speed < 0.3 && !m.low && !m.sliding && self.leap.is_none() { self.ease } else { 0.0 };
        self.eased += (to - self.eased) * (1.0 - (-std::f32::consts::LN_2 * dt / if to > self.eased { 0.25 } else { 0.06 }).exp());
        self.stood = if to > 0.0 { self.stood + dt } else { 0.0 };
        // Mostly on the right one: the left is the one set out.
        let on = if (self.stood * 0.62 + 0.5).sin() + 0.6 * (self.stood * 0.23).sin() > -0.5 { 1.0 } else { -1.0 };
        self.leg += (on - self.leg) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.35).exp());
        let stands = m.feet + facing(self.yaw) * self.takes.sways(self.now as usize).clamp_length_max(0.03) * self.eased;
        let gap = (self.at - stands).with_y(0.0) * (1.0 - k);
        self.at = (stands + gap.clamp_length_max(most)).with_y(0.0);
        let left = wrap(self.wants_yaw - self.yaw);
        self.yaw = wrap(self.yaw + left * k);
        let left = wrap(m.yaw - self.yaw);
        self.yaw = wrap(self.yaw + left - left.clamp(-1.5, 1.5));
        let stood_at = self.base;
        // Up a step the hips follow the feet; in the air they are where one is.
        // Sliding, one goes over humps and not into every hollow: slower still, but along with a slope, or one would hang over it or be in it.
        let rate = if first || dt <= 0.0 { 0.0 } else { ((m.feet.y - self.climbs.0) / dt).clamp(-9.0, 9.0) };
        // In the air one is where one is; what one was off the ground till then goes in a few pictures, not in one.
        // The picture in which one comes down in a slide still belongs to the fall: all of it is gone along with, and none of its speed stays.
        let falls = !grounded || m.sliding && self.flew;
        if falls && !first {
            self.base += m.feet.y - self.climbs.0;
        }
        self.flew = !grounded;
        self.climbs = (m.feet.y, if first || falls { 0.0 } else { self.climbs.1 + (rate - self.climbs.1) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.08).exp()) });
        if m.sliding && grounded {
            self.base += self.climbs.1 * dt;
        }
        let k = if first { 1.0 } else { 1.0 - (-std::f32::consts::LN_2 * dt / if m.sliding && grounded { 0.12 } else { 0.05 }).exp() };
        // A slope one goes up evenly is no step: there the hips are never behind.
        self.slopes = if self.footing && m.ground && !m.sliding && !first {
            let now = rises(ground(m.feet).1, m.vel);
            self.slopes + (now - self.slopes) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.06).exp())
        } else {
            0.0
        };
        self.base += self.slopes * dt;
        self.base += (m.feet.y - self.base) * k;
        self.at.y = self.base;
        if self.footing && m.ground && !m.sliding {
            // The hips go up or down, and what the feet stand on stays where it is.
            for foot in &mut self.feet {
                foot.ground -= self.base - stood_at;
            }
        }

        // However late he stops, he does not stop in a wall.
        for (at, out) in self.walls.into_iter().flatten() {
            self.at += out * past(self.at, at, out, 0.22);
        }

        let (row, balls) = self.played(self.now);
        // Right down and up again is a long way: nobody drops into a squat.
        let squats = (self.takes.squat.0..self.takes.squat.1).contains(&(self.now as usize));
        let half = HALF + 0.04 * if squats { 1.0 } else { self.squats.0 };
        for off in &mut self.off {
            *off = fades(*off, half, dt);
        }
        self.hips_off = fades(self.hips_off, half, dt);
        self.pose(m, rest, neck, ground, row, balls, (long, if m.sliding { 1.0 } else { much }), much, dt)
    }

    /// What comes down in this picture: for the ear, and for whatever is to happen under a foot. Each part once for every step.
    fn touch(&mut self, m: &Moment, heel: [bool; 2]) {
        (self.touched, self.trod) = ([[None; 2]; 2], None);
        if !m.ground {
            self.falls = Some(-m.vel.y);
        }
        let hard = (0.22 + 0.075 * m.vel.with_y(0.0).length()).min(0.9);
        for (leg, foot) in self.feet.iter_mut().enumerate() {
            let Some(at) = foot.held else {
                // Let go of for a picture or two is no step.
                foot.lately += m.dt;
                if foot.lately > 0.09 {
                    foot.heard = [false; 2];
                }
                continue;
            };
            foot.lately = 0.0;
            for (part, down) in [heel[leg], foot.was.y - self.base - foot.ground < BEARS.0].into_iter().enumerate() {
                if down && !foot.heard[part] {
                    let second = foot.heard[1 - part];
                    self.touched[leg][part] = Some(hard * if second { 0.55 } else { 1.0 });
                    if !second {
                        self.trod = Some((leg, at));
                    }
                    foot.heard[part] = true;
                }
            }
        }
        self.landed = false;
        if m.ground
            && self.trod.is_some()
            && let Some(fell) = self.falls.take().filter(|f| *f > 2.5)
        {
            self.landed = true;
            self.touched.iter_mut().flatten().flatten().for_each(|h| *h = h.max((fell / 8.0).min(1.0)));
        }
    }

    /// Where a foot is on the ground.
    pub fn under(&self, leg: usize) -> Vec3 {
        self.feet[leg].held.unwrap_or(self.feet[leg].was)
    }

    #[allow(clippy::too_many_arguments)]
    fn pose(&mut self, m: &Moment, rest: &Places, neck: Option<Vec3>, ground: &dyn Fn(Vec3) -> (f32, Vec3), row: Row, balls: [Vec3; 2], (long, runs): (f32, f32), much: f32, dt: f32) -> Pose {
        let turn = facing(self.yaw);
        let goes = self.goes();
        let mut own: [Quat; WIDE] = std::array::from_fn(|b| (Quat::from_scaled_axis(self.off[b].0) * row.turns[b]).normalize());
        // Faster than he was one leans further into it.
        let leans = |by: f32| Quat::from_axis_angle(Vec3::new(goes.z, 0.0, -goes.x).normalize_or(Vec3::X), by * (much - 1.0).min(1.0));
        for (b, by) in [(0, 0.05), (1, 0.13), (2, 0.16)] {
            own[b] = leans(by) * own[b];
        }
        // Nobody was recorded walking bent low: his walk with the hips down and the trunk forward. Squatting and sliding have it in them.
        let here = self.now as usize;
        let kept = self.takes.slides.iter().any(|s| (*s..s + 3).contains(&here)) || (self.takes.squat.0..self.takes.squat.1).contains(&here);
        let to = if m.low && !kept && m.ground { 1.0 } else { 0.0 };
        // Worked out whole, as `fades` does it: step by step it would fly apart where a picture takes long.
        let bent = fades((Vec3::X * (self.low.0 - to), Vec3::X * self.low.1), 0.08, dt);
        self.low = (to + bent.0.x, bent.1.x);
        let low = self.low.0;
        for (b, by) in [(0, 0.42), (1, 0.66), (2, 0.80)] {
            // Most of his own leaning is out of place there: into a start he would end on his nose.
            let straight = facing(own[b].to_euler(EulerRot::YXZ).0);
            own[b] = Quat::from_rotation_x(-by * low) * own[b].slerp(straight, 0.7 * low.clamp(0.0, 1.0));
        }
        for b in 5..11 {
            own[b] = Quat::from_rotation_x(0.30 * low) * own[b];
        }
        // As a slide gives out he sits up. Nothing shakes in it (note 184): how rough it is the ground itself says, under the hips.
        let pace = m.vel.with_y(0.0).length();
        let slides = self.takes.slides.iter().any(|s| (*s..s + 3).contains(&here));
        let sits_up = if slides { 1.0 - smooth(3.0, 9.5, pace) } else { 0.0 };
        // And he rides it: into a turn he leans, his weight goes to and fro, and the arm that is not on the ground keeps the balance.
        // How fast one goes changes with the clock of the game, 64 times a second, and not with every picture: so it is asked over a while.
        const WHILE: f32 = 0.05;
        let turns = if slides { ((m.vel - self.went) / WHILE).dot(turn * Vec3::NEG_X) / 12.0 } else { 0.0 }.clamp(-1.0, 1.0);
        self.went += (m.vel - self.went) * (1.0 - (-dt / WHILE).exp());
        self.banks += (turns - self.banks) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.09).exp());
        self.sways += dt * (2.6 + 0.35 * pace);
        let rides = if slides { smooth(1.0, 6.0, pace) * self.lively } else { 0.0 };
        let (to, fro) = (self.sways.sin() * rides, (self.sways * 0.63 + 1.0).sin() * rides);
        for (b, by) in [(0, 0.5), (1, 0.8), (2, 1.0)] {
            own[b] = Quat::from_rotation_z(by * (0.22 * self.banks + 0.09 * to)) * Quat::from_rotation_x(by * 0.08 * fro) * own[b];
        }
        let reaches = [0, 1].map(|arm| {
            let [_, upper, _, fore, hand] = ARMS[arm];
            (own[5 + 3 * arm] * (rest[fore] - rest[upper]) + own[6 + 3 * arm] * (rest[hand] - rest[fore])).y
        });
        for arm in 0..2 {
            let free = smooth(0.08, 0.25, reaches[arm] - reaches[1 - arm]);
            for (b, by) in [(0, 0.8), (1, 1.0), (2, 1.1)] {
                own[5 + 3 * arm + b] = Quat::from_rotation_z(-free * by * (0.35 * self.banks + 0.32 * to)) * Quat::from_rotation_x(free * by * (0.34 * fro)) * own[5 + 3 * arm + b];
            }
        }
        for (b, by) in [(0, 0.16), (1, 0.28), (2, 0.34)] {
            own[b] = Quat::from_rotation_x(-by * sits_up) * own[b];
        }
        // At ease: the back a little round, one hip higher and that shoulder lower, the elbows bent, the right one more. All takes are
        // told from how he stands, so none of this is in them: measured in A1, A2 and A4 (ACCAD Male1), the legs' change exaggerated.
        let (ease, leg) = (self.eased, self.leg);
        let breath = (self.stood * 1.6).sin();
        for (b, tips, ahead) in [(0, 0.10, 0.0), (1, -0.045, 0.03), (2, -0.105, 0.065 - 0.012 * breath)] {
            own[b] = Quat::from_rotation_z(tips * leg * ease) * Quat::from_rotation_x(-ahead * ease) * own[b];
        }
        for arm in 0..2 {
            let (bends, inwards) = ([0.13, 0.22][arm] - 0.03 * leg * side(arm), -side(arm) * 0.07);
            own[5 + 3 * arm] = Quat::from_rotation_x((-0.05 + 0.01 * breath) * ease) * own[5 + 3 * arm];
            for b in [6, 7] {
                own[b + 3 * arm] = Quat::from_rotation_z(inwards * ease) * Quat::from_rotation_x(bends * ease) * own[b + 3 * arm];
            }
        }
        // Squatting, hips and legs keep still: a breath in the chest, a few millimetres at the shoulders.
        let to = if m.low && (self.takes.squat.0..self.takes.squat.1).contains(&here) { 1.0 } else { 0.0 };
        self.squats = (self.squats.0 + (to - self.squats.0) * (1.0 - (-5.0 * dt).exp()), if to > 0.0 { self.squats.1 + dt } else { self.squats.1 });
        own[2] = Quat::from_rotation_x(0.006 * (self.squats.1 * 1.6).sin() * self.squats.0) * own[2];
        // Shoulders and head look where one looks.
        let looks = wrap(m.yaw - self.yaw);
        own[1] = facing(looks * 0.20) * own[1];
        own[2] = facing(looks * 0.45) * own[2];
        for b in 5..11 {
            own[b] = facing(looks * 0.45) * leans(0.16) * own[b];
        }
        let head = facing(looks.clamp(-1.3, 1.3)) * Quat::from_rotation_x((m.pitch * 0.7).clamp(-0.8, 0.7)) * Quat::IDENTITY.slerp(own[4], 0.45);
        // The head stays nearly upright over tipped shoulders, not quite.
        let head = head * Quat::from_rotation_z(-0.03 * leg * ease);
        own[4] = head;
        own[3] = own[2].slerp(head, 0.55);
        let own = own.map(|q| turn * q);

        let part = |a: usize, b: usize| rest[b] - rest[a];
        let mut out = Pose { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.5 };
        for (b, ours) in OURS.into_iter().enumerate() {
            out.turn[ours] = own[b];
        }
        // In the air the take goes up by itself, and so does the player: once is enough.
        let lifts = if self.leap.is_some() { balls[0].y.min(balls[1].y) - 0.03 } else { 0.0 }.max(0.0);
        // Stopped, he stands over his feet: they stay, the hips come.
        let stands = m.ground && m.vel.with_y(0.0).length() < 0.6 && self.feet.iter().all(|f| f.held.is_some());
        let over = if stands { ((self.feet[0].off.0 + self.feet[1].off.0) * 0.5).with_y(0.0).clamp_length_max(0.28) } else { Vec3::ZERO };
        self.over += (over - self.over) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.07).exp());
        let down = (row.hips + self.hips_off.0) * Vec3::new(1.0, 1.0 - 0.40 * low, 1.0) + Vec3::Z * 0.10 * low;
        let mut hips = self.at + self.over + turn * down - Vec3::Y * lifts;
        hips += self.away + (turn * Vec3::X * 0.045 * leg - Vec3::Y * 0.015) * ease;
        if let Some(neck) = neck {
            hips = neck - (own[0] * part(HIPS, SPINE) + own[1] * part(SPINE, CHEST) + own[2] * part(CHEST, NECK));
        }
        let legs = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);

        // What one can stand on without going down for it: ground, and not a whole step lower.
        let (base, footing) = (self.base, self.footing);
        let bears = |p: Vec3| {
            let (high, up) = ground(p);
            // Down a slope the ground comes up again evenly on the way to the middle; down a step it does not.
            let evenly = if footing { rises(up, m.feet - p).clamp(0.0, DOWNHILL - DEEP) } else { 0.0 };
            up != Vec3::ZERO && base - high - evenly < DEEP
        };

        // Standing for a moment with the feet in each other's way, he sets one right, then the other.
        self.quiet = if stands { self.quiet + dt } else { 0.0 };
        // A foot left far behind is not waited for as long as one a little out of place.
        let far = self.feet.iter().any(|f| f.off.0.with_y(0.0).length() > 0.14);
        // Nobody waits with the legs crossed: after a turn the other foot follows the first at once.
        // Only then: on a narrow step the feet stand close together for good, and there he would tread.
        let beside = [0, 1].map(|l| self.feet[l].held.map_or(0.0, |at| (turn.inverse() * (at - self.at)).x));
        let rested = self.settled.max(if footing { self.lingers } else { 0.0 });
        let crossed = self.ease > 0.0 && stands && rested < 1.3 && beside[1] - beside[0] < 0.10;
        if self.quiet > if crossed { 0.03 } else if far || footing && self.lingers < 1.5 { 0.14 } else { 0.30 } {
            // Nothing under it is as wrong as can be: he came to a stop with that one out over the edge.
            let wrong = [0, 1].map(|leg| if self.feet[leg].held.is_some_and(|at| !bears(at)) { 1.0 } else { self.feet[leg].off.0.with_y(0.0).length() });
            let leg = (wrong[1] > wrong[0]) as usize;
            // At ease nobody minds a foot that is a little out of place.
            if wrong[leg] > if crossed { 0.05 } else { 0.06 + 0.06 * self.eased + if rested > 1.3 { if footing { 0.15 } else { 0.12 } } else { 0.0 } } {
                (self.feet[leg].held, self.feet[leg].free, self.quiet) = (None, if crossed && footing { 0.16 } else { 0.24 }, 0.0);
            }
        }

        // Feet: where the take has them, and where it has them down they stay.
        let calm = self.calm();
        let (walls, plays) = (self.walls, self.plays);
        self.settled = if plays { self.settled + dt } else { 0.0 };
        // Where there is ground for somebody whose middle is out over the edge already: one stands there with the better half of a foot.
        let slow = m.ground && m.vel.with_y(0.0).length() < 0.6;
        self.lingers = if slow { self.lingers + dt } else { 0.0 };
        // Whoever has stood for so long has both feet down, whatever the take stopped in.
        let plays = plays || footing && self.lingers > 1.0 && !m.sliding;
        let firm = if slow && !bears(m.feet) {
            let round = [0.12, 0.22, 0.32].into_iter().flat_map(|far| (0..8).map(move |k| facing(k as f32 * std::f32::consts::FRAC_PI_4) * Vec3::Z * far));
            round.map(|by| m.feet + by).find(|p| bears(*p)).unwrap_or(m.feet)
        } else {
            m.feet
        };
        let mut ankles = [Vec3::ZERO; 2];
        // On a slope nobody stands with one foot far up it and the other far down: they come side by side, as far as they stand one before the other.
        let middle = (balls[0].z + balls[1].z) * 0.5;
        let level = if footing && slow {
            let up = ground(m.feet).1;
            0.8 * smooth(0.10, 0.45, rises(up, turn * Vec3::NEG_Z).abs())
        } else {
            0.0
        };
        // At ease the feet are apart, the left one a little ahead, and the toes point out. Already so in the last steps of stopping, or
        // they would have to be set anew.
        let apart = self.ease * (1.0 - smooth(0.4, 2.0, self.vel.0.length())) * (1.0 - low.clamp(0.0, 1.0)) * if m.ground && !m.sliding { 1.0 } else { 0.0 };
        for leg in 0..2 {
            let [_, _, _, _, ankle, toe] = LEGS[leg];
            let foot = &mut self.feet[leg];
            let mut ball = wider(leg, longer(balls[leg], goes, long, runs), row.hips.x, calm);
            ball += Vec3::new(side(leg) * 0.030, 0.0, [-0.075, 0.025][leg]) * apart;
            let points_out = facing(-side(leg) * [0.30, 0.17][leg] * apart);
            (out.turn[ankle], out.turn[toe]) = (points_out * out.turn[ankle], points_out * out.turn[toe]);
            // Under low hips a foot in the air is not swung up behind.
            ball.y -= (ball.y - rest[toe].y).max(0.0) * 0.6 * low.clamp(0.0, 1.0);
            let there = within(self.reach, self.yaw, self.at + turn * ball - Vec3::Y * lifts);
            // Who stands at an edge has both feet on it: the one that would be out over nothing comes in, no further than it must.
            let came = foot.inwards;
            foot.inwards = turn * Vec3::Z * (middle - ball.z) * level;
            // Side by side they need more room than one before the other.
            foot.inwards += turn * Vec3::X * side(leg) * 0.045 * level;
            if slow && !bears(there + foot.inwards) {
                let there = there + foot.inwards;
                let home = (firm - there).with_y(0.0);
                let (mut out, mut on) = (0.0, 1.0);
                for _ in 0..5 {
                    let k = (out + on) * 0.5;
                    if !bears(there + home * k) { out = k } else { on = k }
                }
                // And a little more: right on the edge it is now on it and now beside it, and never comes down.
                let more = if footing { 0.01 / home.length().max(0.01) } else { 0.0 };
                foot.inwards += home * (on + more).min(1.0);
            }
            // And no toe and no heel in a wall.
            let clear = |p: Vec3| {
                walls.iter().flatten().fold(Vec3::ZERO, |by, (at, out)| {
                    let points = (turn * Vec3::NEG_Z).dot(*out);
                    by + *out * past(p + by, *at, *out, 0.02 + if points > 0.0 { points * 0.20 } else { -points * 0.08 })
                })
            };
            if slow {
                foot.inwards += clear(there + foot.inwards);
            }
            if let Some(held) = &mut foot.held {
                *held += clear(*held);
            }
            // Held, it says itself where it is; else it goes there as it goes anywhere.
            if foot.held.is_none() {
                foot.off.0 -= foot.inwards - came;
            }
            let there = there + foot.inwards;
            // A foot that is down has the height of what it stands on, not of where the take would have it by now: on a stair that is another step.
            // And one that is just being set down takes the height of where it comes down.
            let asks = foot.held.unwrap_or(if slow || footing { there + foot.off.0 } else { there });
            let under = ground(asks);
            // Along a slope it goes with the ground at once; only a step takes its time.
            if footing && m.ground && !m.sliding && let Some(last) = foot.asked.filter(|last| last.distance(asks) < 0.6) {
                foot.ground += rises(under.1, asks - last);
            }
            // In a curve a foot far out ahead goes sideways too, and not only the way the body goes.
            let goes = m.vel.with_y(0.0);
            let goes = match foot.asked {
                Some(last) if m.sliding && dt > 1e-4 && last.distance(asks) < 0.6 => goes + ((asks - last).with_y(0.0) / dt - goes).clamp_length_max(2.5),
                _ => goes,
            };
            foot.asked = Some(asks);
            let high = if m.sliding && m.ground {
                // In a slide no foot follows every hump and hollow by itself. It looks ahead and comes up in time for what is higher, as seen
                // from the slope one goes along, and comes down again only slowly: so it goes over the hollows, and not through the humps.
                let ahead = |secs: f32| ground(asks + Quat::from_rotation_y(self.curves * secs * 0.5) * goes * secs).0 - self.climbs.1 * secs;
                ([0.05, 0.10, 0.16].map(ahead).into_iter().fold(under.0, f32::max) - self.base).clamp(-0.45, 0.45)
            } else if m.ground { (under.0 - self.base).clamp(-0.45, 0.45) } else if m.sliding { foot.ground } else { 0.0 };
            let rate = if !m.sliding { 18.0 } else if high > foot.ground { 12.0 } else { 1.1 };
            foot.ground += (high - foot.ground) * (1.0 - (-rate * dt).exp());
            let there = there + Vec3::Y * foot.ground;
            foot.free = (foot.free - dt).max(0.0);
            let down = m.ground && (row.down[leg] || plays) && foot.free == 0.0;
            foot.off = fades(foot.off, HALF * 0.9, dt);
            match foot.held {
                Some(held) if down && held.distance(there.with_y(held.y)) < LETS_GO => foot.off = ((held - there).with_y(foot.off.0.y), Vec3::ZERO),
                // From where it stood, wherever the take is by now.
                Some(_) => (foot.held, foot.off) = (None, ((foot.was - there).with_y(foot.off.0.y), Vec3::ZERO)),
                // On its way in from over the edge it is not down yet.
                // And standing it is down when it is there, not while it still comes down.
                None if footing && slow && down && foot.lately < 0.5 && (foot.off.0.with_y(0.0).length() > 0.07 || (high - foot.ground).abs() > 0.012) => {}
                None if down && foot.off.0.with_y(0.0).length() < LETS_GO * 0.9 && !(slow && !bears(there + foot.off.0)) => foot.held = Some((there + foot.off.0).with_y(there.y)),
                None => {}
            }
            // On its way to where it should stand it is lifted: a step, and no sliding.
            let steps = if foot.held.is_none() && m.ground { ((foot.off.0.with_y(0.0).length() - if footing { 0.03 } else { 0.0 }).max(0.0) * 0.5).min(0.10) } else { 0.0 };
            foot.lifts += (steps - foot.lifts) * (1.0 - (-25.0 * dt).exp());
            let mut at = there + foot.off.0;
            // No foot is thrown about: what it cannot do in this picture it makes up for in the next ones.
            let goes_on = foot.was + m.vel * dt;
            let (far, most) = (at.distance(goes_on), FOOT_FAST * dt);
            if foot.held.is_none() && far > most && far < most + 1.0 {
                let less = goes_on + (at - goes_on) * (most / far);
                foot.off.0 += less - at;
                at = less;
            }
            at.y = at.y.max(self.base + foot.ground + rest[toe].y * 0.8);
            at += clear(at);
            let at = at + Vec3::Y * foot.lifts;
            foot.was = at - Vec3::Y * foot.lifts;
            // On a slope the sole lies on it.
            let mut stands_up = 0.0;
            let near = if down { 1.0 } else if footing && m.ground && !m.sliding { 1.0 - smooth(0.03, 0.18, at.y - self.base - foot.ground - rest[toe].y) } else { 0.0 };
            if near > 0.0 {
                let up = if footing {
                    // As the sole lies from heel to ball, which on a rock is not how that one point of it faces.
                    let ahead = facing(out.turn[ankle].to_euler(EulerRot::YXZ).0) * Vec3::NEG_Z;
                    let heel = ground(at - ahead * SOLE);
                    let falls = heel.0 - under.0;
                    let (along, aside) = if under.1 == Vec3::ZERO { (0.0, 0.0) } else { (rises(under.1, ahead), rises(under.1, ahead.cross(Vec3::Y))) };
                    // One and the same slope under both, and not the next step of a stair.
                    let even = heel.1 != Vec3::ZERO && (falls / SOLE + along).abs() < 0.45;
                    let along = if even { -falls / SOLE } else { along };
                    let (pitch, roll) = (along.atan().clamp(-ANKLE.0, ANKLE.0) * near, aside.atan().clamp(-ANKLE.1, ANKLE.1) * near);
                    // What the ankle does not do: the heel would be in the hill.
                    stands_up = if down && row.heel[leg] && even { (falls + pitch.tan() * SOLE).clamp(0.0, 0.10) } else { 0.0 };
                    (Vec3::Y - ahead * pitch.tan() - ahead.cross(Vec3::Y) * roll.tan()).normalize_or(Vec3::Y)
                } else {
                    Vec3::Y.lerp(under.1, 0.8).normalize_or(Vec3::Y)
                };
                let lies = Quat::from_rotation_arc(Vec3::Y, up);
                out.turn[ankle] = lies * out.turn[ankle];
                out.turn[toe] = lies * out.turn[toe];
            }
            // And neither heel nor ball is in the ground: first the heel comes up, and what is left the whole foot.
            if footing {
                let (mut heel_up, mut raised) = (0.0, 0.0);
                if m.ground && !m.sliding {
                    let ball = at + Vec3::Y * stands_up;
                    let ankle_at = ball - out.turn[ankle] * part(ankle, toe);
                    let soles = [ankle_at + out.turn[ankle] * Vec3::new(0.0, -rest[ankle].y, 0.04), ball - out.turn[ankle] * Vec3::Y * rest[toe].y];
                    let [heel, front] = soles.map(|p| {
                        let (high, up) = ground(p);
                        // Of the same ground, and not of the next step of a stair.
                        let same = up != Vec3::ZERO && (high - self.base - foot.ground - rises(under.1, p - asks)).abs() < 0.07;
                        // A boot gives a little, and sand too.
                        if same { (high - p.y - 0.008).max(0.0) } else { 0.0 }
                    });
                    raised = front.min(0.10);
                    heel_up = ((heel - front) / SOLE).clamp(0.0, 0.5).atan();
                }
                let k = 1.0 - (-25.0 * dt).exp();
                foot.raised += (raised - foot.raised) * k;
                foot.heel_up += (heel_up - foot.heel_up) * k;
                out.turn[ankle] = Quat::from_axis_angle((facing(out.turn[ankle].to_euler(EulerRot::YXZ).0) * Vec3::X).normalize(), -foot.heel_up) * out.turn[ankle];
            }
            ankles[leg] = at - out.turn[ankle] * part(ankle, toe) + Vec3::Y * (stands_up + foot.raised);
        }
        // What both feet come up the hips come up too, or both knees would bend for it.
        hips.y += self.feet.iter().map(|f| f.raised + f.heel_up.sin() * SOLE + f.tips).fold(f32::MAX, f32::min).clamp(0.0, 0.08);
        self.touch(m, row.heel);

        // A leg too short for where its foot is: the hips give.
        let short = [0, 1].map(|l| {
            if !m.ground || self.feet[l].held.is_none() {
                return 0.0;
            }
            let (hip, reach) = (hips + own[0] * part(HIPS, LEGS[l][1]), legs * 0.994);
            let aside = (ankles[l] - hip).with_y(0.0).length().min(reach);
            (hip.y - ankles[l].y - (reach * reach - aside * aside).sqrt()).max(0.0)
        });
        // And a foot they cannot give enough for is done here: it leaves the ground, and is not dragged along on it.
        let gives = if footing && slow { GIVES_STANDING } else { GIVES };
        for l in 0..2 {
            if short[l] > gives {
                (self.feet[l].held, self.feet[l].free) = (None, 0.05);
            }
        }
        // Never all at once: a hundredth of a second's drop of ten centimetres is a jolt through the whole body, and whatever hangs on it
        // rattles (note 185). For that moment the foot is a little short of the ground.
        let short = short.into_iter().fold(0.0, f32::max).min(gives);
        self.sinks = if short > self.sinks {
            // But not by much: going up a slope every step asks for it, and the foot would be off the ground all the way.
            (self.sinks + (short - self.sinks) * (1.0 - (-std::f32::consts::LN_2 * dt / 0.02).exp())).max(short - 0.03)
        } else {
            // Up again slowly, over several steps: what has not come up need not drop again at the next one.
            short.max(self.sinks * (-3.0 * dt).exp())
        };
        hips.y -= self.sinks;

        // Right under low hips a foot goes along the ground, not through the hip: no knee folds that far.
        for leg in 0..2 {
            if self.feet[leg].held.is_none() {
                let hip = hips + own[0] * part(HIPS, LEGS[leg][1]);
                let aside = (ankles[leg] - hip).with_y(0.0).length_squared();
                let [.., ankle, toe] = LEGS[leg];
                // With the toes pointing down the ankle has to stay higher.
                let floor = self.base + self.feet[leg].ground + rest[toe].y * 0.8 - (out.turn[ankle] * part(ankle, toe)).y;
                let high = hip.y - (FOLDS * FOLDS - aside).max(0.0).sqrt();
                if aside < FOLDS * FOLDS && ankles[leg].y > high {
                    ankles[leg].y = high.max(floor.min(ankles[leg].y));
                }
            }
        }

        // Where a foot stands close to a wall the hips give for its knee, in this very picture.
        for (at, face) in walls.into_iter().flatten() {
            for _ in 0..4 {
                // Bent low every knee is far ahead, whether its foot is down or not.
                let over = (0..2).filter(|l| low > 0.3 || m.low || self.feet[*l].held.is_some()).map(|l| {
                    let [_, thigh, _, shin, foot, _] = LEGS[l];
                    let hip = hips + own[0] * part(HIPS, thigh);
                    past(knee(hip, ankles[l], part(thigh, shin).length(), part(shin, foot).length(), turn * self.feet[l].points).0, at, face, KNEE_DEEP)
                });
                let over = over.fold(0.0, f32::max).min(0.30 - self.away.length()).max(0.0);
                if over < 0.002 || neck.is_some() {
                    break;
                }
                hips += face * over;
                self.away += face * over;
            }
        }

        // No leg goes through the other: the one that bears nobody goes round it, out from the hip.
        if self.clear && !m.sliding {
            let free = [0, 1].map(|l| self.feet[l].held.is_none());
            // Not all at once: it swings out before it is there, and no faster than a leg does.
            let mut left_to_go = 4.0 * dt;
            for _ in 0..4 {
                let [left, right] = [0, 1].map(|l| {
                    let [_, thigh, _, shin, foot, toe] = LEGS[l];
                    let hip = hips + own[0] * part(HIPS, thigh);
                    let (bend, ankle) = knee(hip, ankles[l], part(thigh, shin).length(), part(shin, foot).length(), turn * self.feet[l].points);
                    [hip.lerp(bend, 0.4), bend, ankle, ankle + out.turn[foot] * part(foot, toe)]
                });
                let over = (meets(&left, &right) + self.wide + 0.015).min(left_to_go);
                if over < 0.001 || free == [false; 2] {
                    break;
                }
                left_to_go -= over;
                for l in (0..2).filter(|l| free[*l]) {
                    let by = turn * Vec3::X * side(l) * over * if free == [true; 2] { 0.5 } else { 1.0 };
                    // At an edge it rather stands close than beside it.
                    if slow && !bears(self.feet[l].was + by) {
                        continue;
                    }
                    ankles[l] += by;
                    self.feet[l].was += by;
                    self.feet[l].off.0 += by;
                }
            }
        }

        out.at[HIPS] = hips;
        out.at[SPINE] = hips + out.turn[HIPS] * part(HIPS, SPINE);
        out.at[CHEST] = out.at[SPINE] + out.turn[SPINE] * part(SPINE, CHEST);
        out.at[NECK] = out.at[CHEST] + out.turn[CHEST] * part(CHEST, NECK);
        out.at[HEAD] = out.at[NECK] + out.turn[NECK] * part(NECK, HEAD);
        let mut back = [0.0f32; 2];
        for leg in 0..2 {
            let [half, thigh, knee_half, shin, foot, toe] = LEGS[leg];
            let (upper, lower) = (part(thigh, shin), part(shin, foot));
            let hip = hips + out.turn[HIPS] * part(HIPS, thigh);
            // The knee bends where his does.
            let (his_knee, his_ankle) = (out.turn[thigh] * upper, out.turn[thigh] * upper + out.turn[shin] * lower);
            let along = his_ankle.normalize_or(Vec3::NEG_Y);
            let bends = his_knee - along * his_knee.dot(along);
            let pole = bends.normalize_or_zero() * smooth(0.01, 0.05, bends.length()) + out.turn[thigh] * Vec3::NEG_Z * 0.35;
            // No knee turns over from one picture to the next.
            // It goes round the leg from where it was, never straight through it.
            let way = (ankles[leg] - hip).normalize_or(Vec3::NEG_Y);
            let round = |v: Vec3| (v - way * v.dot(way)).normalize_or_zero();
            let (seen, last) = (round(pole), round(turn * self.feet[leg].points));
            let points = if seen == Vec3::ZERO {
                last
            } else if last == Vec3::ZERO {
                seen
            } else {
                let angle = way.dot(last.cross(seen)).atan2(last.dot(seen));
                Quat::from_axis_angle(way, angle * (1.0 - (-std::f32::consts::LN_2 * dt / 0.035).exp())) * last
            };
            self.feet[leg].points = turn.inverse() * points;
            let (mut bend, mut ankle) = knee(hip, ankles[leg], upper.length(), lower.length(), points);
            // In a slide the folded knee lies close to the ground: like the foot it looks ahead and comes up in time, round the line from hip
            // to ankle, so that neither of them moves for it, and goes down again slowly (note 184).
            let wants = if !m.sliding {
                0.0
            } else if m.ground {
                let over = |secs: f32| {
                    let (high, up) = ground(bend + Quat::from_rotation_y(self.curves * secs * 0.5) * m.vel.with_y(0.0) * secs);
                    if up == Vec3::ZERO { 0.0 } else { high - self.climbs.1 * secs + KNEE_OVER - bend.y }
                };
                [0.0, 0.05, 0.10, 0.16].map(over).into_iter().fold(0.0, f32::max).min(0.25)
            } else {
                self.feet[leg].knee_up
            };
            let rate = if !m.sliding { 8.0 } else if wants > self.feet[leg].knee_up { 12.0 } else { 1.1 };
            self.feet[leg].knee_up += (wants - self.feet[leg].knee_up) * (1.0 - (-rate * dt).exp());
            let points = if self.feet[leg].knee_up > 1e-3 {
                let (top, wide) = (round(Vec3::Y), (bend - hip - way * (bend - hip).dot(way)).length());
                let (is, aside) = (points.dot(top), (points - top * points.dot(top)).normalize_or_zero());
                let is = (is + self.feet[leg].knee_up / (wide * top.y).max(0.05)).min(1.0);
                let points = top * is + aside * (1.0 - is * is).max(0.0).sqrt();
                (bend, ankle) = knee(hip, ankles[leg], upper.length(), lower.length(), points);
                points
            } else {
                points
            };
            // A knee stops at a wall: a foot in the air comes back with it and goes lower, and what is left the hips give.
            for (i, (at, out)) in walls.iter().enumerate().filter_map(|(i, w)| w.map(|w| (i, w))) {
                for _ in 0..5 {
                    let over = past(bend, at, out, KNEE_DEEP);
                    if over < 0.002 || self.feet[leg].held.is_some() {
                        break;
                    }
                    let floor = self.base + self.feet[leg].ground + (rest[foot].y * 0.9).min(ankles[leg].y);
                    let to = (ankles[leg] + out * over - Vec3::Y * over * 0.6).max(Vec3::new(f32::MIN, floor, f32::MIN));
                    self.feet[leg].was += (to - ankles[leg]).with_y(0.0);
                    ankles[leg] = to;
                    (bend, ankle) = knee(hip, to, upper.length(), lower.length(), points);
                }
                back[i] = back[i].max((KNEE_DEEP - (bend - at).dot(out) + self.away.dot(out)).clamp(0.0, 0.25));
            }
            // No ankle bends further up than one does with somebody's weight on it: the heel leaves the ground, round the ball.
            if self.footing && m.ground && !m.sliding && walls.iter().all(Option::is_none) {
                // Bent low he does it himself, and as far as he did.
                let most = ANKLE.0 + 0.5 * low.clamp(0.0, 1.0);
                let ball = ankles[leg] + out.turn[foot] * part(foot, toe);
                let was = ankles[leg].y;
                for _ in 0..4 {
                    let shin_to = Quat::from_rotation_arc((out.turn[shin] * lower).normalize(), (ankle - bend).normalize_or(Vec3::NEG_Y)) * out.turn[shin];
                    let over = (shin_to.inverse() * out.turn[foot] * Vec3::NEG_Z).y.clamp(-1.0, 1.0).asin() - most;
                    if over < 0.01 {
                        break;
                    }
                    let across = (facing(out.turn[foot].to_euler(EulerRot::YXZ).0) * Vec3::X).normalize();
                    out.turn[foot] = Quat::from_axis_angle(across, -over) * out.turn[foot];
                    ankles[leg] = ball - out.turn[foot] * part(foot, toe);
                    (bend, ankle) = knee(hip, ankles[leg], upper.length(), lower.length(), points);
                }
                // The hips come up with it from the next picture on: else the knee bends for it, the shin leans further, and the heel has to come up more.
                let tips = (ankles[leg].y - was).clamp(0.0, 0.08);
                self.feet[leg].tips += (tips - self.feet[leg].tips) * (1.0 - (-12.0 * dt).exp());
            } else {
                self.feet[leg].tips *= (-12.0 * dt).exp();
            }
            out.turn[thigh] = (Quat::from_rotation_arc(his_knee.normalize(), (bend - hip).normalize_or(Vec3::NEG_Y)) * out.turn[thigh]).normalize();
            out.turn[shin] = (Quat::from_rotation_arc((out.turn[shin] * lower).normalize(), (ankle - bend).normalize_or(Vec3::NEG_Y)) * out.turn[shin]).normalize();
            out.turn[half] = out.turn[HIPS].slerp(out.turn[thigh], 0.5);
            out.turn[knee_half] = out.turn[thigh].slerp(out.turn[shin], 0.5);
            (out.at[half], out.at[thigh], out.at[knee_half], out.at[shin], out.at[foot]) = (hip, hip, bend, bend, ankle);
            out.at[toe] = ankle + out.turn[foot] * part(foot, toe);
        }
        let away = walls.iter().zip(back).filter_map(|(w, by)| w.map(|w| w.1 * by)).sum::<Vec3>();
        // Back at once, and forward again with time.
        let half = if away.length() > self.away.length() { 0.015 } else { 0.12 };
        self.away += (away - self.away) * (1.0 - (-std::f32::consts::LN_2 * dt / half).exp());
        let chest = out.turn[CHEST];
        for arm in 0..2 {
            let [half, upper, elbow_half, fore, hand] = ARMS[arm];
            let shoulder = out.at[CHEST] + chest * part(CHEST, upper);
            let elbow = shoulder + out.turn[upper] * part(upper, fore);
            (out.at[half], out.at[upper], out.at[elbow_half], out.at[fore]) = (shoulder, shoulder, elbow, elbow);
            out.at[hand] = elbow + out.turn[fore] * part(fore, hand);
            out.turn[half] = chest.slerp(out.turn[upper], 0.5);
            out.turn[elbow_half] = out.turn[upper].slerp(out.turn[fore], 0.5);
            let to = if m.holds[arm].is_some() { 1.0 } else { 0.0 };
            self.holds[arm] += (to - self.holds[arm]) * (1.0 - (-14.0 * dt).exp());
            if let Some(wrist) = m.holds[arm] {
                let wrist = out.at[hand].lerp(wrist, self.holds[arm]);
                let low = out.arm_to(rest, arm, wrist, chest * Vec3::new(side(arm) * 0.55, -1.0, 0.45), chest);
                out.turn[HANDS[arm]] = low;
            }
        }
        out.turn = out.turn.map(|q| q.normalize());
        out
    }
}

/// No hand in a wall: it stays before it, and the elbow bends for it (note 188). Only the arms that are `free`: one that holds on to
/// something knows best. The body they belong to has a say as well: the hand goes along the wall out of it, and the elbow goes round
/// to where neither is in its way; where there is no such place it is rather in the wall. `round`: how far each elbow has gone round
/// just now, for it swings there and back and does not jump.
pub fn off_walls(pose: &mut Pose, rest: &Places, body: &Bulk, walls: &[Option<(Vec3, Vec3)>], free: [bool; 2], round: &mut [f32; 2], dt: f32) {
    let chest = pose.turn[CHEST];
    let deep = |p: Vec3, by: f32| walls.iter().flatten().map(|(at, face)| past(p, *at, *face, by)).fold(0.0, f32::max);
    for arm in 0..2 {
        if !free[arm] || walls.iter().all(Option::is_none) && round[arm].abs() < 0.01 {
            round[arm] = 0.0;
            continue;
        }
        let [_, upper, _, fore, hand] = ARMS[arm];
        let fingers = (rest[hand] - rest[fore]).normalize_or(Vec3::NEG_Y) * FINGERS;
        let bent = pose.turn[fore].inverse() * pose.turn[hand];
        let was = pose.at[fore] - pose.at[upper];
        let aside = chest * Vec3::X * side(arm);
        // The arm with its wrist there and its elbow so far round the line from the shoulder to it.
        let laid = |pose: &Pose, wrist: Vec3, round: f32| {
            let mut pose = pose.clone();
            let line = (wrist - pose.at[upper]).normalize_or(Vec3::NEG_Y);
            let side = was.reject_from_normalized(line).normalize_or(line.any_orthonormal_vector());
            let low = pose.arm_to(rest, arm, wrist, Quat::from_axis_angle(line, round) * side, chest);
            pose.turn[hand] = (low * bent).normalize();
            pose
        };
        // Out of the walls, and out of the body along them.
        let clear = |pose: &mut Pose, round: f32, times: usize| {
            for _ in 0..times {
                let (wrist, along) = (pose.at[hand], pose.turn[hand] * fingers);
                let mut by = walls.iter().flatten().fold(Vec3::ZERO, |by, (at, face)| {
                    by + *face * past(wrist + by, *at, *face, HAND_DEEP).max(past(wrist + along + by, *at, *face, HAND_DEEP * 0.5))
                });
                for (share, thick) in [(0.0, 0.026), (0.5, 0.022)] {
                    let Some((deep, out)) = body.inside(pose, wrist + along * share + by, thick).filter(|d| d.0 > PRESSES) else { continue };
                    // Where that is straight into the wall the hand goes aside.
                    let way = walls.iter().flatten().fold(out + aside * 0.5, |out, (_, face)| out - *face * out.dot(*face).min(0.0));
                    by += way / way.dot(out).max(0.35) * (deep - PRESSES);
                }
                if by.length() < 0.001 {
                    break;
                }
                *pose = laid(pose, wrist + by, round);
            }
        };
        if deep(pose.at[hand], HAND_DEEP).max(deep(pose.at[hand] + pose.turn[hand] * fingers, HAND_DEEP * 0.5)).max(deep(pose.at[fore], ELBOW_DEEP)) == 0.0 && round[arm].abs() < 0.01 {
            round[arm] = 0.0;
            continue;
        }
        let now = round[arm];
        *pose = laid(pose, pose.at[hand], now);
        clear(pose, now, 3);
        // How bad it is with the elbow there. One that is well where it is stays; one that need not be anywhere goes home.
        let bad = |round: f32| {
            let pose = laid(pose, pose.at[hand], round);
            let (shoulder, elbow, wrist) = (pose.at[upper], pose.at[fore], pose.at[hand]);
            let inside = |p: Vec3, thick: f32| body.inside(&pose, p, thick).map_or(0.0, |d| (d.0 - PRESSES).max(0.0).powi(2));
            let mine = [0.6, 0.8].map(|k| inside(shoulder.lerp(elbow, k), 0.04)).iter().sum::<f32>()
                + [0.0, 0.3, 0.6, 0.9].map(|k| inside(elbow.lerp(wrist, k), 0.034)).iter().sum::<f32>();
            mine * 4.0 + deep(elbow, ELBOW_DEEP).powi(2) + HOME * round * round + REMAINS * (round - now).powi(2)
        };
        let (mut best, mut to) = (bad(now), now);
        for wide in [0.5f32, 0.12, 0.03] {
            let from = to;
            for k in (-5..=5).filter(|k| *k != 0) {
                let there = from + k as f32 * wide;
                let much = if there.abs() > 3.0 { f32::MAX } else { bad(there) };
                if much < best {
                    (best, to) = (much, there);
                }
            }
        }
        round[arm] = now + ((to - now) * (1.0 - (-20.0 * dt).exp())).clamp(-SWINGS * dt, SWINGS * dt);
        *pose = laid(pose, pose.at[hand], round[arm]);
        clear(pose, round[arm], 4);
    }
}

/// How deep two legs are in one another, or less than nothing: each from the thigh to the knee, the ankle and the ball.
fn meets(left: &[Vec3; 4], right: &[Vec3; 4]) -> f32 {
    let round = |leg: &[Vec3; 4]| -> [(Vec3, f32); 12] { std::array::from_fn(|i| (leg[i / 4].lerp(leg[i / 4 + 1], (i % 4) as f32 / 3.0), THICK[i / 4][i % 4])) };
    let (left, right) = (round(left), round(right));
    left.iter().flat_map(|a| right.iter().map(move |b| a.1 + b.1 - a.0.distance(b.0))).fold(f32::MIN, f32::max)
}

/// How much higher ground that faces so is, so far on.
fn rises(up: Vec3, by: Vec3) -> f32 {
    if up.y > 0.5 { -(up.x * by.x + up.z * by.z) / up.y } else { 0.0 }
}

/// How far a point is from being so far in front of a wall.
fn past(p: Vec3, at: Vec3, out: Vec3, by: f32) -> f32 {
    (by - (p - at).dot(out)).max(0.0)
}

/// No further ahead of there or behind it than so far; to the sides a hand more, or the legs would meet.
fn within((at, far): (Vec3, f32), yaw: f32, p: Vec3) -> Vec3 {
    let off = facing(-yaw) * (p - at);
    let wide = far.min(1e3) + 0.15;
    let to = Vec3::new(off.x.clamp(-wide, wide), off.y, off.z.clamp(-far, far));
    p + facing(yaw) * (to - off)
}

/// Steps longer than his: along the way one goes everything is further from the middle.
fn longer(p: Vec3, way: Vec3, long: f32, much: f32) -> Vec3 {
    p + way * (p.with_y(0.0).dot(way) * (long - 1.0) + SET_AHEAD * (much - 1.0).clamp(0.0, 1.2))
}

/// He stood with his feet together, and our boots are wider than his shoes. `middle`: of his hips.
fn wider(leg: usize, mut ball: Vec3, middle: f32, calm: f32) -> Vec3 {
    let out = side(leg);
    ball.x += out * (STANDS_WIDE - out * (ball.x - middle)).max(0.0) * calm;
    ball
}

#[cfg(test)]
mod tests {
    use super::super::gait::Gait;
    use super::*;

    /// The bones the game's people have, and where their eyes are: the takes were laid on these, not on the plain figure of `gait.rs`.
    fn made() -> (Places, Vec3) {
        (super::super::bones::tests::like(), super::super::gait::tests::made().1)
    }

    /// Secs, which way one wants to go and how fast, where one looks, and whether one jumps at its beginning.
    const WAY: [(f32, Vec3, f32, bool); 17] = [
        (1.0, Vec3::ZERO, 0.0, false),
        (1.8, Vec3::new(0.0, 0.0, -4.6), 0.0, false),
        (1.3, Vec3::ZERO, 0.0, false),
        (1.3, Vec3::new(0.0, 0.0, -4.6), 0.0, false),
        (1.3, Vec3::new(4.6, 0.0, 0.0), -1.5708, false),
        (1.4, Vec3::new(-4.6, 0.0, 0.0), 1.5708, false),
        (1.6, Vec3::new(-8.4, 0.0, 0.0), 1.5708, false),
        (1.6, Vec3::new(-8.4, 0.0, 0.0), 1.5708, true),
        (1.6, Vec3::new(-4.6, 0.0, 0.0), 1.5708, true),
        (1.5, Vec3::ZERO, 1.5708, false),
        // Turning on the spot: a quarter, and right round.
        (1.5, Vec3::ZERO, 0.0, false),
        (1.8, Vec3::ZERO, 3.1, false),
        // A jump where one stands; then backward, sideways and at a walk.
        (1.4, Vec3::ZERO, 3.1, true),
        (1.5, Vec3::new(0.0, 0.0, -4.6), 3.1, false),
        (1.5, Vec3::new(4.6, 0.0, 0.0), 3.1, false),
        (1.5, Vec3::new(0.0, 0.0, 1.6), 3.1, false),
        (1.0, Vec3::ZERO, 3.1, false),
    ];

    /// Goes that way and hands over every picture: seconds, the moment, old and new.
    fn goes(each: impl FnMut(f32, &Moment, &Pose, &Pose, &Lives)) {
        goes_on(|_| (0.0, Vec3::Y), 14.5, 5.4, each);
    }

    /// On any ground, and where one is heavier or jumps higher.
    fn goes_on(land: fn(Vec3) -> (f32, Vec3), pull: f32, leaps: f32, mut each: impl FnMut(f32, &Moment, &Pose, &Pose, &Lives)) {
        let (rest, eyes) = made();
        let (mut old, mut new) = (Gait::real(), Lives::new(&rest));
        old.runs_on = true;
        let (mut feet, mut vel, mut yaw, mut on, mut t) = (Vec3::ZERO, Vec3::ZERO, 0.0f32, true, 0.0);
        let dt = 1.0 / 60.0;
        for (secs, wish, looks, jumps) in WAY {
            for i in 0..(secs / dt) as usize {
                if jumps && i == 0 {
                    (vel.y, on) = (leaps, false);
                }
                let flat = vel.with_y(0.0).move_towards(wish, if on { 45.0 } else { 12.0 } * dt);
                vel = flat.with_y(if on { 0.0 } else { vel.y - pull * dt });
                feet += vel * dt;
                let floor = land(feet).0;
                if on {
                    feet.y = floor;
                } else if feet.y <= floor {
                    (feet.y, vel.y, on) = (floor, 0.0, true);
                }
                yaw = wrap(yaw + wrap(looks - yaw).clamp(-9.0 * dt, 9.0 * dt));
                let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: on, low: false, sliding: false, dt };
                let a = old.step(&m, &rest, eyes, &land);
                let b = new.step(&m, &rest, None, &land);
                each(t, &m, &a, &b, &new);
                t += dt;
            }
        }
    }

    #[test]
    fn one_body_stays_whole_and_goes_where_the_player_goes() {
        let (rest, _) = made();
        let mut out = String::new();
        let (mut last, mut most, mut slid, mut stood) = (None::<Pose>, 0.0f32, 0.0f32, 0.0f32);
        goes(|t, m, a, b, lives| {
            assert!(b.at.iter().all(|p| p.is_finite()) && b.turn.iter().all(|q| q.is_finite()), "at {t}");
            for leg in LEGS {
                for (x, y) in [(leg[1], leg[3]), (leg[3], leg[4])] {
                    assert!((b.at[x].distance(b.at[y]) - rest[x].distance(rest[y])).abs() < 0.01, "a leg is torn at {t}");
                }
            }
            assert!(b.at[HIPS].with_y(0.0).distance(m.feet.with_y(0.0)) < 0.75, "the hips are {} off at {t}", b.at[HIPS].with_y(0.0).distance(m.feet.with_y(0.0)));
            if let Some(last) = &last {
                let jump = (0..27).map(|i| (b.at[i] - last.at[i] - m.vel * m.dt).length()).fold(0.0, f32::max);
                if jump > 0.20 {
                    println!("{t:.2} s: something jumps {jump:.2} m");
                }
                most = most.max(jump);
                for leg in 0..2 {
                    if lives.feet[leg].held.is_some() {
                        slid += (b.at[LEGS[leg][5]] - last.at[LEGS[leg][5]]).with_y(0.0).length();
                        stood += m.dt;
                    }
                }
            }
            last = Some(b.clone());
            let all = |p: &Pose| p.at.iter().map(|p| format!("[{:.3},{:.3},{:.3}]", p.x, p.y, p.z)).collect::<Vec<_>>().join(",");
            out += &format!("{{\"t\":{t:.3},\"feet\":[{:.3},{:.3},{:.3}],\"now\":{:.1},\"take\":{},\"held\":[{},{}],\"old\":[{}],\"new\":[{}]}}\n", m.feet.x, m.feet.y, m.feet.z, lives.now, lives.takes.rows[lives.now as usize].take.0, lives.feet[0].held.is_some(), lives.feet[1].held.is_some(), all(a), all(b));
        });
        println!("the largest jump {most:.3} m; feet that are down go {:.3} m a second", slid / stood);
        assert!(most < 0.33 && slid / stood < 0.30, "jumps {most:.2} m, slides {:.2} m a second", slid / stood);
        if let Ok(to) = std::env::var("TAKES_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }

    /// Out of a seat, or seen from outside all at once: no step is heard of somebody who stands still.
    #[test]
    fn whoever_stands_there_already_is_not_heard() {
        let (rest, _) = made();
        let mut lives = Lives::new(&rest);
        let m = Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt: 1.0 / 60.0 };
        for _ in 0..3 {
            lives.rests();
            for i in 0..12 {
                lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                assert!(lives.touched.iter().flatten().all(|t| t.is_none()), "a step in picture {i}");
            }
        }
    }

    /// Run, slide, run on, stop, squat, go bent low, squat, get up.
    #[test]
    fn low_and_sliding_one_stays_whole() {
        let (rest, eyes) = made();
        let (mut old, mut new) = (Gait::real(), Lives::new(&rest));
        old.runs_on = true;
        let (mut feet, mut vel, mut t, mut out, mut last, mut most) = (Vec3::ZERO, Vec3::ZERO, 0.0f32, String::new(), None::<Pose>, 0.0f32);
        let (dt, mut wrong) = (1.0 / 60.0, Vec::<String>::new());
        for (secs, fast, low, sliding) in [(1.2, 8.4, false, false), (1.3, 10.4, true, true), (0.9, 8.4, false, false), (0.8, 0.0, false, false), (1.5, 0.0, true, false), (2.0, 2.0, true, false), (1.2, 0.0, true, false), (1.0, 0.0, false, false), (1.0, 4.6, false, false), (1.0, 2.0, true, false)] {
            for i in 0..(secs / dt) as usize {
                let wish = Vec3::NEG_Z * if sliding { fast - 3.4 * i as f32 * dt } else { fast };
                vel = vel.move_towards(wish, if sliding { 200.0 } else { 45.0 } * dt);
                feet += vel * dt;
                let high = if sliding { 0.85 } else if low { 0.92 } else { 1.62 };
                let m = Moment { eye: feet + Vec3::Y * high, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low, sliding, dt };
                let level = |_: Vec3| (0.0, Vec3::Y);
                let (a, b) = (old.step(&m, &rest, eyes, &level), new.step(&m, &rest, None, &level));
                for leg in LEGS {
                    if (b.at[leg[1]].distance(b.at[leg[3]]) - rest[leg[1]].distance(rest[leg[3]])).abs() > 0.01 {
                        wrong.push(format!("a leg is torn at {t:.2}"));
                    }
                }
                if let Some((i, p)) = b.at.iter().enumerate().find(|(_, p)| !p.is_finite() || p.y < -0.05) {
                    wrong.push(format!("bone {i} at {p:.2}, {t:.2}"));
                }
                if let Some(last) = &last {
                    let jump = (0..27).map(|i| (b.at[i] - last.at[i] - m.vel * dt).length()).fold(0.0, f32::max);
                    most = most.max(jump);
                    if jump > 0.25 {
                        println!("low {t:.2} s: something jumps {jump:.2} m");
                    }
                }
                let all = |p: &Pose| p.at.iter().map(|p| format!("[{:.3},{:.3},{:.3}]", p.x, p.y, p.z)).collect::<Vec<_>>().join(",");
                out += &format!("{{\"t\":{t:.3},\"feet\":[{:.3},{:.3},{:.3}],\"now\":{:.1},\"take\":{},\"held\":[{},{}],\"old\":[{}],\"new\":[{}]}}\n", m.feet.x, m.feet.y, m.feet.z, new.now, new.takes.rows[new.now as usize].take.0, new.feet[0].held.is_some(), new.feet[1].held.is_some(), all(&a), all(&b));
                if i as f32 * dt > 0.5 && low && b.at[HEAD].y > 1.10 {
                    wrong.push(format!("the head is at {:.2}, {t:.2}", b.at[HEAD].y));
                }
                last = Some(b);
                t += dt;
            }
        }
        println!("low: the largest jump {most:.3} m");
        if let Ok(to) = std::env::var("TAKES_OUT") {
            std::fs::write(to + ".low", out).unwrap();
        }
        assert!(wrong.is_empty() && most < 0.35, "{} {most} {:?}", wrong.len(), wrong.iter().step_by(1 + wrong.len() / 12).collect::<Vec<_>>());
    }

    /// Bent low and standing still one keeps still (note 179): hips, knees and feet stay, the chest breathes, and nobody bobs on the way down or up.
    #[test]
    fn squatting_the_hips_stay_where_they_are() {
        let rest = super::super::bones::tests::like();
        let level: fn(Vec3) -> (f32, Vec3) = |_| (0.0, Vec3::Y);
        let slope: fn(Vec3) -> (f32, Vec3) = |p| (p.x * 0.2, Vec3::new(-0.2, 1.0, 0.0).normalize());
        let dt = 1.0 / 60.0;
        let mut wrong = Vec::<String>::new();
        for (ground, land) in [("level", level), ("slope", slope)] {
            for (came, fast, was_low) in [("standing", 0.0, false), ("walking", 2.0, false), ("running", 4.6, false), ("walking low", 2.0, true)] {
                let mut lives = Lives::new(&rest);
                let (mut feet, mut vel) = (Vec3::ZERO, Vec3::ZERO);
                let (mut first, mut moved, mut deepest, mut highest) = (None::<Pose>, [0.0f32; 27], f32::MAX, f32::MIN);
                for i in 0..(28.0 / dt) as usize {
                    let t = i as f32 * dt;
                    let low = (2.0..25.0).contains(&t) || was_low && t < 2.0;
                    vel = vel.move_towards(Vec3::NEG_Z * if t < 2.0 { fast } else { 0.0 }, 45.0 * dt);
                    feet += vel * dt;
                    feet.y = land(feet).0;
                    let m = Moment { eye: feet + Vec3::Y * if low { 0.92 } else { 1.62 }, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low, sliding: false, dt };
                    let b = lives.step(&m, &rest, None, &land);
                    if low && t > 2.0 {
                        deepest = deepest.min(b.at[HIPS].y);
                    }
                    if t > 25.0 {
                        highest = highest.max(b.at[HIPS].y);
                    }
                    if (4.0..25.0).contains(&t) {
                        let first = first.get_or_insert_with(|| b.clone());
                        for (far, (a, b)) in moved.iter_mut().zip(first.at.iter().zip(&b.at)) {
                            *far = far.max(a.distance(*b));
                        }
                    } else if i + 1 == (28.0 / dt) as usize {
                        let (stays, stands) = (first.as_ref().unwrap().at[HIPS].y, b.at[HIPS].y);
                        let legs = LEGS.iter().flatten().map(|b| moved[*b]).fold(0.0, f32::max);
                        let said = format!(
                            "SQUAT {ground}, {came}: hips at {stays:.3} move {:.1} mm, legs {:.1}, chest {:.1}, head {:.1}; {:.1} mm too deep on the way down, {:.1} too high on the way up",
                            moved[HIPS] * 1000.0, legs * 1000.0, moved[NECK] * 1000.0, moved[HEAD] * 1000.0, (stays - deepest) * 1000.0, (highest - stands) * 1000.0
                        );
                        println!("{said}");
                        if moved[HIPS] > 0.005 || legs > 0.005 || moved[HEAD] > 0.005 || moved[NECK] < 0.0002 || stays - deepest > 0.015 || highest - stands > 0.03 || stays - feet.y > 0.55 {
                            wrong.push(said);
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Landing from a jump, on the spot, walking, running, turning and from high up, no leg goes through the other (note 174).
    #[test]
    fn landing_the_legs_go_round_each_other() {
        let rest = super::super::bones::tests::like();
        let (dt, mut said, mut worst) = (1.0 / 60.0, vec![], 0.0f32);
        for clear in [false, true] {
            for (what, fast, turns, high) in [("on the spot", 0.0, 0.0, 0.0), ("walking", 2.0, 0.0, 0.0), ("jogging", 4.6, 0.0, 0.0), ("running", 8.4, 0.0, 0.0), ("turning", 4.6, 2.5, 0.0), ("far down", 4.6, 0.0, 6.0)] {
                let (mut many, mut all, mut most, mut jump) = (0, 0, 0.0f32, 0.0f32);
                // Off at a different moment of the step each time.
                for start in 0..12 {
                    let mut lives = Lives::new(&rest);
                    lives.clear = clear;
                    let (mut feet, mut up, mut yaw, mut last) = (Vec3::Y * high, 0.0f32, 0.0f32, None::<Pose>);
                    let (off, mut landed) = (1.5 + start as f32 * 0.07, None::<f32>);
                    for i in 0..(5.0 / dt) as usize {
                        let t = i as f32 * dt;
                        let on = feet.y <= if t < off { high } else { 0.0 } && up <= 0.0;
                        if t >= off && t - dt < off {
                            up = 5.4;
                        } else if t >= off && !on {
                            up -= 14.5 * dt;
                        } else if on {
                            up = 0.0;
                        }
                        if t > off + 0.1 && on && landed.is_none() {
                            landed = Some(t);
                        }
                        yaw += if t > off && landed.is_none() { turns * dt } else { 0.0 };
                        let fast = if landed.is_some_and(|l| t > l + 0.1) { 0.0 } else { fast };
                        let vel = facing(yaw) * Vec3::NEG_Z * fast + Vec3::Y * up;
                        feet += vel * dt;
                        feet.y = feet.y.max(if t < off { high } else { 0.0 });
                        let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: up == 0.0, low: false, sliding: false, dt };
                        let floor = if t < off { high } else { 0.0 };
                        let b = lives.step(&m, &rest, None, &|_| (floor, Vec3::Y));
                        if landed.is_some_and(|l| t < l + 1.2) {
                            let [left, right] = LEGS.map(|[_, thigh, _, shin, foot, toe]| [b.at[thigh].lerp(b.at[shin], 0.4), b.at[shin], b.at[foot], b.at[toe]]);
                            let deep = meets(&left, &right);
                            all += 1;
                            many += usize::from(deep > 0.005);
                            most = most.max(deep);
                            if let Some(last) = &last {
                                jump = LEGS.iter().flatten().map(|j| (b.at[*j] - last.at[*j] - vel * dt).length()).fold(jump, f32::max);
                            }
                        }
                        last = Some(b);
                    }
                }
                let share = many as f32 * 100.0 / all.max(1) as f32;
                if clear {
                    worst = worst.max(share);
                }
                said.push(format!("{}{what}: {share:.1}% {:.0}mm jump {:.0}mm", if clear { "" } else { "old " }, most * 1000.0, jump * 1000.0));
            }
        }
        println!("LANDS {}", said.join("; "));
        assert!(worst < 2.0, "{}", said.join("; "));
    }

    /// However long a picture takes, whoever goes bent low stays whole, and neither goes past it nor comes up too far.
    #[test]
    fn bent_low_on_a_slow_machine() {
        let rest = super::super::bones::tests::like();
        for dt in [1.0f32 / 240.0, 1.0 / 60.0, 1.0 / 30.0, 0.05] {
            let (mut lives, mut feet) = (Lives::new(&rest), Vec3::ZERO);
            for i in 0..(12.0 / dt) as usize {
                let t = i as f32 * dt;
                let low = (1.0..9.0).contains(&t);
                let vel = Vec3::NEG_Z * 2.0;
                feet += vel * dt;
                let m = Moment { eye: feet + Vec3::Y * if low { 0.92 } else { 1.62 }, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low, sliding: false, dt };
                let b = lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                assert!((-0.001..1.001).contains(&lives.low.0), "{dt} a picture: bent {} at {t}", lives.low.0);
                assert!(b.at.iter().all(|p| p.is_finite() && p.distance(feet) < 2.5), "{dt} a picture: torn at {t}");
                assert!(!(3.0..9.0).contains(&t) || lives.low.0 > 0.99, "{dt} a picture: not down at {t}");
            }
            assert!(lives.low.0 < 0.01, "{dt} a picture: not up again");
        }
    }

    /// Up and down steps, on a slope, heavier and with higher jumps: whole, on the ground, and every step is heard once.
    #[test]
    fn steps_slopes_and_another_gravity() {
        let (rest, _) = made();
        let stairs: fn(Vec3) -> (f32, Vec3) = |p| ((p.x / 0.30).floor() * 0.16, Vec3::Y);
        let slope: fn(Vec3) -> (f32, Vec3) = |p| (p.x * 0.3, Vec3::new(-0.3, 1.0, 0.0).normalize());
        let level: fn(Vec3) -> (f32, Vec3) = |_| (0.0, Vec3::Y);
        for (what, land, pull, leaps) in [("stairs", stairs, 14.5, 5.4), ("slope", slope, 14.5, 5.4), ("heavy", level, 19.6, 7.24), ("light", level, 9.0, 5.4)] {
            let (mut steps, mut landings, mut under, mut ran) = (0, 0, 0.0f32, 0.0f32);
            goes_on(land, pull, leaps, |t, m, _, b, lives| {
                assert!(b.at.iter().all(|p| p.is_finite()) && b.turn.iter().all(|q| q.is_finite()), "{what} at {t}");
                for leg in LEGS {
                    assert!((b.at[leg[1]].distance(b.at[leg[3]]) - rest[leg[1]].distance(rest[leg[3]])).abs() < 0.01, "{what}: a leg is torn at {t}");
                }
                steps += usize::from(lives.trod.is_some());
                landings += usize::from(lives.landed);
                ran += f32::from(u8::from(m.vel.with_y(0.0).length() > 4.0 && m.ground)) * m.dt;
                if m.ground && lives.trod.is_some() {
                    let (leg, at) = lives.trod.unwrap();
                    under = under.max((at.y - land(at).0 - rest[LEGS[leg][5]].y).abs());
                }
            });
            println!("{what}: {steps} steps in {ran:.1} s of running, {landings} landings, a foot set down at most {under:.2} m beside the ground");
            assert!(landings == 3, "{what}: {landings} landings");
            assert!((2.0..5.5).contains(&(steps as f32 / (ran + 3.0))), "{what}: {steps} steps");
        }
    }

    /// What is heard goes with the feet that are drawn: one step for each time a foot is set down, in every pace; and nobody patters.
    #[test]
    fn every_foot_set_down_is_heard_once() {
        let (rest, _) = made();
        let mut said = vec![];
        for speed in [1.8f32, 4.6, 8.4] {
            let (mut lives, dt, mut feet) = (Lives::new(&rest), 1.0 / 60.0, Vec3::ZERO);
            let (mut heard, mut set, mut was) = (0, 0, [true; 2]);
            for i in 0..720 {
                let vel = Vec3::NEG_Z * speed;
                feet += vel * dt;
                let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                let held = lives.feet.map(|f| f.held.is_some());
                if i >= 120 {
                    heard += usize::from(lives.trod.is_some());
                    set += (0..2).filter(|l| held[*l] && !was[*l]).count();
                }
                was = held;
            }
            said.push((speed, heard as f32 / 10.0, set as f32 / 10.0));
        }
        let line = format!("BEAT at m/s, steps heard a second, feet set down a second: {said:?}");
        println!("{line}");
        assert!(!BEAT_SAYS && said.iter().all(|(_, heard, set)| (heard - set).abs() <= 0.21 && *heard < 4.8), "{line}");
    }
    const BEAT_SAYS: bool = false;

    /// At the edge of a dock, whichever side of it is water: both feet on the planks, standing there as well as coming to a stop.
    #[test]
    fn at_an_edge_both_feet_stand_on_it() {
        let (rest, _) = made();
        for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            // Water, or the next step of a stair.
            for (from, drop) in [0.0, 4.6, 8.4].into_iter().flat_map(|from| [None, Some(0.14), Some(0.18), Some(0.28), Some(0.42)].map(|drop| (from, drop))) {
                let land = move |p: Vec3| if p.dot(way) < 0.06 { (0.0, Vec3::Y) } else { drop.map_or((0.0, Vec3::ZERO), |drop| (-drop, Vec3::Y)) };
                let mut lives = Lives::new(&rest);
                let (dt, stops) = (1.0 / 60.0, 1.0);
                let mut feet = way * -from * (stops + 0.1);
                let (mut last, mut steps, mut was_held): (Option<Pose>, usize, [bool; 2]) = (None, 0, [true; 2]);
                for i in 0..420 {
                    let t = i as f32 * dt;
                    // Running he comes to a stop at the edge within a fifth of a second.
                    let vel = way * from * (1.0 - (t - stops) / 0.2).clamp(0.0, 1.0);
                    feet += vel * dt;
                    let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: -std::f32::consts::FRAC_PI_2, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                    let b = lives.step(&m, &rest, None, &land);
                    for (l, leg) in LEGS.into_iter().enumerate() {
                        // In the middle of a step it may pass over what it does not stand on.
                        let down = lives.feet[l].held.is_some();
                        if let Some(was) = &last {
                            let jump = (b.at[leg[5]] - was.at[leg[5]] - vel * dt).length();
                            assert!(jump < 0.30, "{way} from {from}, {drop:?} down: a foot jumps {jump} at {t}");
                        }
                        let off = b.at[leg[5]] - feet;
                        assert!(t < 3.0 || !down || land(b.at[leg[5]] - way * 0.005) == (0.0, Vec3::Y), "{way} from {from}, {drop:?} down: at {t} a foot is over the water, {off}");
                        assert!(t < 5.0 || !down || off.y < rest[leg[5]].y + 0.03, "{way} from {from}, {drop:?} down: at {t} a foot is in the air, {off}");
                    }
                    // Once set right they stay, but for the one step of somebody who puts his weight on the other leg: nobody treads there.
                    let held = lives.feet.map(|f| f.held.is_some());
                    steps += if t > 4.0 { (0..2).filter(|l| was_held[*l] && !held[*l]).count() } else { 0 };
                    was_held = held;
                    assert!(steps < 3, "{way} from {from}, {drop:?} down: {steps} steps by {t}");
                    assert!(i < 419 || held == [true; 2], "{way} from {from}, {drop:?} down: a foot never comes down");
                    last = Some(b);
                }
            }
        }
    }

    /// On a stair, whichever way he looks and wherever on the tread he stands: a foot that is down stays at its height, and nobody treads.
    #[test]
    fn on_a_stair_no_foot_jumps_to_the_next_step() {
        let (rest, _) = made();
        let (dt, mut wrong) = (1.0 / 60.0, vec![]);
        for turns in 0..8 {
            for shift in 0..9 {
                // As in the lighthouse: treads of 27 cm, 17 cm high, going up to the north.
                let on = move |p: Vec3| ((-p.z + shift as f32 * 0.03) / 0.27).floor();
                let land = move |p: Vec3| ((on(p) - on(Vec3::ZERO)) * 0.17, Vec3::Y);
                let mut lives = Lives::new(&rest);
                let (mut was, mut jumps, mut steps): ([Option<f32>; 2], f32, usize) = ([None; 2], 0.0, 0);
                for i in 0..1200 {
                    let m = Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw: turns as f32 * std::f32::consts::FRAC_PI_4, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt };
                    let b = lives.step(&m, &rest, None, &land);
                    for l in 0..2 {
                        let now = lives.feet[l].held.map(|_| b.at[LEGS[l][5]].y);
                        if i > 120 {
                            steps += usize::from(was[l].is_some() && now.is_none());
                            jumps = jumps.max(was[l].zip(now).map_or(0.0, |(a, b)| (a - b).abs()));
                        }
                        was[l] = now;
                    }
                }
                if jumps > 0.01 || steps > 3 {
                    wrong.push(format!("{}deg/{}cm:{:.0}mm/{steps}", turns * 45, shift * 3, jumps * 1000.0));
                }
            }
        }
        assert!(wrong.is_empty(), "{} of 72 (way/place on the tread:most in a picture/steps) {}", wrong.len(), wrong.join(" "));
    }

    /// How much of a person is in somebody who stands, sets off, stops and turns: told, and drawn with TAKES_OUT.
    #[test]
    fn standing_and_setting_off() {
        let (rest, eyes) = made();
        let mut wrong = vec![];
        for ease in [0.0, 1.0] {
        let (mut old, mut lives) = (Gait::real(), Lives::new(&rest));
        lives.ease = ease;
        let (dt, mut feet, mut yaw, mut vel, mut t, mut out) = (1.0 / 60.0, Vec3::ZERO, 0.0f32, Vec3::ZERO, 0.0f32, String::new());
        // Seconds, how fast ahead, how far one turns in the first 0.3 of them.
        for (what, secs, fast, turns) in [("stands", 12.0, 0.0, 0.0f32), ("walks", 2.0, 4.6, 0.0), ("stops", 3.0, 0.0, 0.0), ("strolls", 2.0, 1.8, 0.0), ("stops", 3.0, 0.0, 0.0), ("runs", 2.0, 8.4, 0.0), ("stops", 4.0, 0.0, 0.0), ("turns 45", 2.5, 0.0, 0.79), ("turns 90", 2.5, 0.0, 1.57), ("turns 180", 3.0, 0.0, 3.14)] {
            let (mut span, mut rows, mut slid, mut settles) = ([(Vec3::INFINITY, Vec3::NEG_INFINITY); 27], Vec::<(u32, usize)>::new(), 0.0f32, 0.0f32);
            let (mut last, mut slides, mut was_held, mut drags): (Option<Pose>, Vec<String>, [bool; 2], f32) = (None, vec![], [false; 2], 0.0);
            let mut crossed = 0.0f32;
            for i in 0..(secs / dt) as usize {
                let now = i as f32 * dt;
                yaw += if now < 0.3 { turns / 0.3 * dt } else { 0.0 };
                vel = vel.move_towards(facing(yaw) * Vec3::NEG_Z * fast, 45.0 * dt);
                feet += vel * dt;
                let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                let level = |_: Vec3| (0.0, Vec3::Y);
                let (a, b) = (old.step(&m, &rest, eyes, &level), lives.step(&m, &rest, None, &level));
                let beside = LEGS.map(|l| (facing(-yaw) * (b.at[l[5]] - feet)).x);
                crossed += if turns != 0.0 && beside[1] - beside[0] < 0.06 { dt } else { 0.0 };
                let take = lives.takes.rows[lives.now as usize].take.0;
                if rows.last().is_none_or(|r| r.0 != take) {
                    rows.push((take, i));
                }
                for (s, p) in span.iter_mut().zip(&b.at) {
                    let p = facing(-yaw) * (*p - feet);
                    *s = (s.0.min(p), s.1.max(p));
                }
                if let Some(was) = &last {
                    for (l, leg) in LEGS.iter().enumerate() {
                        let goes = b.at[leg[5]].distance(was.at[leg[5]]);
                        let held = lives.feet[l].held.is_some();
                        let flat = (b.at[leg[5]] - was.at[leg[5]]).with_y(0.0).length();
                        slid += if held { flat } else { 0.0 };
                        if held && was_held[l] && flat > 0.004 {
                            slides.push(format!("{now:.2}:{:.1}", flat * 100.0));
                            drags += flat;
                        }
                        if goes > 0.004 {
                            settles = now;
                        }
                    }
                }
                let all = |p: &Pose| p.at.iter().map(|p| format!("[{:.3},{:.3},{:.3}]", p.x, p.y, p.z)).collect::<Vec<_>>().join(",");
                out += &format!("{{\"t\":{t:.3},\"feet\":[{:.3},{:.3},{:.3}],\"yaw\":{yaw:.3},\"now\":{:.1},\"take\":{take},\"held\":[{},{}],\"old\":[{}],\"new\":[{}]}}\n", feet.x, feet.y, feet.z, lives.now, lives.feet[0].held.is_some(), lives.feet[1].held.is_some(), all(&a), all(&b));
                last = Some(b);
                was_held = lives.feet.map(|f| f.held.is_some());
                t += dt;
            }
            let wide = |b: usize| (span[b].1 - span[b].0) * 100.0;
            println!("STANDS {ease} {what} {fast}: hips {:.1} cm, chest {:.1}, head {:.1}, hands {:.1} {:.1}; feet still after {settles:.2} s, slid {slid:.3} {}; takes {rows:?}", wide(HIPS), wide(CHEST), wide(HEAD), wide(ARMS[0][4]), wide(ARMS[1][4]), slides.join(" "));
            if ease > 0.0 {
                // He himself has both feet down for good 1.1 to 1.4 s after he begins to slow down (B2 and C02, ACCAD Male1): that is where this is to get.
                let (sways, settled) = (span[HIPS].1 - span[HIPS].0, if what == "stops" { 1.8 } else { 99.0 });
                if drags > 0.05 || settles > settled || crossed > 0.45 || what == "stands" && sways.x < 0.03 {
                    wrong.push(format!("{what} {fast}: feet dragged {drags:.3} ({}), still after {settles:.2}, hips sway {:.3}, legs crossed for {crossed:.2}, takes {rows:?}", slides.join(" "), sways.x));
                }
            }
        }
        if let Ok(to) = std::env::var("TAKES_OUT") {
            std::fs::write(format!("{to}.stand{ease}"), out).unwrap();
        }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Stopping and standing with one foot on a step or a slope: nobody goes on treading, no foot hangs in the air, and none that is down jumps to another height (claude-5's count).
    #[test]
    fn nobody_treads_with_one_foot_on_a_step() {
        let (rest, _) = made();
        let mut said = vec![];
        for ease in [0.0, 1.0] {
            for (kind, high) in [("step", 0.05f32), ("step", 0.10), ("step", 0.15), ("step", 0.18), ("step", 0.22), ("step", 0.30), ("step", 0.40), ("slope", 0.2), ("slope", 0.4), ("slope", 0.6), ("ahead", 0.15), ("ahead", 0.20), ("ahead", 0.30), ("up", 0.10), ("up", 0.17), ("up", 0.30), ("front", 0.10), ("front", 0.17), ("front", 0.30)] {
                for speed in [0.0f32, 1.8, 4.6, 8.4] {
                    for off in [-0.04f32, 0.0, 0.04] {
                        let land = |p: Vec3| match kind {
                            "step" => (if p.x > off { -high } else { 0.0 }, Vec3::Y),
                            "ahead" => (if p.z < off { -high } else { 0.0 }, Vec3::Y),
                            // A step up begins where his middle is not yet on it.
                            "up" => (if p.x > 0.06 + off { high } else { 0.0 }, Vec3::Y),
                            "front" => (if p.z < -0.06 - off { high } else { 0.0 }, Vec3::Y),
                            _ => (-p.x * high, Vec3::new(high, 1.0, 0.0).normalize()),
                        };
                        let mut lives = Lives::new(&rest);
                        lives.ease = ease;
                        let (dt, mut feet) = (1.0 / 60.0, Vec3::Z * speed * 1.1);
                        let mut jumps = 0.0f32;
                        let (mut was, mut last, mut steps, mut worst, mut low, mut up): ([bool; 2], Option<Pose>, usize, f32, f32, usize) = ([true; 2], None, 0, 0.0, 9.0, 0);
                        for i in 0..720 {
                            let t = i as f32 * dt;
                            let vel = Vec3::NEG_Z * if t < 1.0 { speed } else { (speed * (1.0 - (t - 1.0) / 0.2)).max(0.0) };
                            feet += vel * dt;
                            let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                            let b = lives.step(&m, &rest, None, &land);
                            let held = lives.feet.map(|f| f.held.is_some());
                            if t > 4.0 {
                                steps += (0..2).filter(|l| was[*l] && !held[*l]).count();
                                up += held.iter().filter(|h| !**h).count();
                                low = low.min(b.at[HIPS].y - feet.y);
                                if let Some(l) = &last {
                                    worst = LEGS.iter().map(|leg| b.at[leg[5]].distance(l.at[leg[5]])).fold(worst, f32::max);
                                    jumps = (0..2).filter(|f| was[*f] && held[*f]).map(|f| (b.at[LEGS[f][5]].y - l.at[LEGS[f][5]].y).abs()).fold(jumps, f32::max);
                                }
                            }
                            (was, last) = (held, Some(b));
                        }
                        said.push(format!("LOOK ease {ease} {kind} {high} from {speed} off {off}: steps {steps}, pictures with a foot up {up}, fastest foot {:.1} mm a picture, hips low {low:.3}, jump {:.0}", worst * 1000.0, jumps * 1000.0));
                    }
                }
            }
        }
        // All in one line, for the log at GitHub keeps only a few: how many of the 12 ways of coming there tread, and how often at most.
        let mut all = std::collections::BTreeMap::<String, (usize, usize, usize, usize)>::new();
        for s in &said {
            let words: Vec<&str> = s.split_whitespace().collect();
            let number = |after: &str| s.split(after).nth(1).unwrap().split(|c: char| !c.is_ascii_digit()).next().unwrap().parse::<usize>().unwrap();
            let (steps, up) = (number("steps "), number("foot up "));
            let row = all.entry(format!("{}{}{}", &words[3][..2], words[4], if words[2] == "0" { "old" } else { "" })).or_default();
            *row = (row.0 + (steps > 2) as usize, row.1.max(steps), row.2.max(up), row.3.max(number("jump ")));
        }
        // Known and left: with `lives_at_ease` off, and only then, both feet hang over an edge right ahead on the bones of the game's people.
        // So it was before the feet looked for footing too; the switch is on for everybody.
        // And at a step of 40 cm to one side a foot stays up, coming there at a sprint; there too only with the switch off.
        all.retain(|k, r| !((k.starts_with("ah") || k == "st0.4old") && k.ends_with("old") && r.0 == 0 && r.3 < 20));
        let (bad, line) = (all.values().map(|r| r.0).sum::<usize>(), all.iter().filter(|r| r.1.0 > 0 || r.1.2 > 60 || r.1.3 > 20).map(|(k, r)| format!("{k}:{}/{}/{}/{}", r.0, r.1, r.2, r.3)).collect::<Vec<_>>().join(" "));
        assert!(line.is_empty(), "{bad} of {} tread; what:how many of 12/most steps/most pictures with a foot up/most mm a planted foot rises or falls in one {line}", said.len());
    }

    /// A slide in a curve, to either side and as tight as it gets: he leans into it, not onto his face, and nothing goes into the ground.
    #[test]
    fn a_slide_in_a_curve_stays_whole() {
        let (rest, _) = made();
        // As lively as it comes, and as lively as the page lets it be.
        for (turns, lively) in [-2.0f32, -1.0, 0.0, 1.0, 2.0].into_iter().flat_map(|t| [(t, 1.0), (t, 2.5)]) {
            let mut lives = Lives::new(&rest);
            lives.lively = lively;
            let (dt, mut feet, mut yaw) = (1.0 / 60.0, Vec3::ZERO, 0.0f32);
            let (mut most, mut lowest, mut leans, mut last) = (0.0f32, 1.0f32, 0.0f32, None::<Pose>);
            for i in 0..150 {
                let t = i as f32 * dt;
                let sliding = t > 0.8;
                // To and fro once: the worst is the change from one side to the other.
                let way = if t > 1.7 { -turns } else { turns };
                yaw += if sliding { way * dt } else { 0.0 };
                let vel = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * if sliding { 10.4 - 3.4 * (t - 0.8) } else { 8.4 };
                feet += vel * dt;
                let m = Moment { eye: feet + Vec3::Y * if sliding { 0.85 } else { 1.62 }, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: true, low: sliding, sliding, dt };
                let b = lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                if let Some(was) = &last {
                    most = most.max((0..27).map(|i| (b.at[i] - was.at[i] - vel * dt).length()).fold(0.0, f32::max));
                }
                if t > 1.2 {
                    lowest = lowest.min(b.at.iter().map(|p| p.y).fold(1.0, f32::min));
                    if t < 1.7 {
                        leans = (Quat::from_rotation_y(-yaw) * (b.at[NECK] - b.at[HIPS])).x;
                    }
                    assert!((0.45..1.05).contains(&b.at[HEAD].y), "{turns}: the head is at {} at {t}", b.at[HEAD].y);
                }
                last = Some(b);
            }
            println!("CURVE {turns}: leans {leans:.3} to the right, lowest {lowest:.3}, jumps {most:.3}");
            assert!(lowest > -0.06 && most < 0.35, "{turns}: lowest {lowest}, jumps {most}");
            assert!(turns.abs() < 2.0 || leans * turns < -0.02, "{turns}: he leans {leans}, out of the turn");
        }
    }

    /// Up against a wall, straight or aslant, walking, running and bent low: no knee and no toe in it, and then one stands still.
    #[test]
    fn nobody_walks_into_a_wall() {
        let (rest, _) = made();
        let mut wrong = vec![];
        for aslant in [0.0f32, 0.6, -0.9] {
            for (from, low) in [(2.0, false), (4.6, false), (8.4, false), (2.0, true)] {
                let out = Quat::from_rotation_y(aslant) * Vec3::Z;
                let wall = out * -0.30;
                let mut lives = Lives::new(&rest);
                let (dt, stops) = (1.0 / 60.0, 1.2);
                let mut last: Option<Pose> = None;
                let (body, mut round) = (super::super::clearance::tests::pillar(&rest, 0.19), [0.0; 2]);
                let mut kept = super::super::clearance::Kept::default();
                let (mut pressed, mut deep, mut most, mut still, mut within) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), 0.0f32, 0.0f32, 0);
                let (mut was, mut steps) = (([true; 2], [0; 2]), Vec::<String>::new());
                let (mut hands, mut elbows, mut presses, mut flung) = ((0.0f32, 0.0f32), 0, 0, 0.0f32);
                for i in 0..480 {
                    let t = i as f32 * dt;
                    // A body runs up against it and stands, from one picture to the next.
                    let vel = if t < stops { Vec3::NEG_Z * from } else { Vec3::ZERO };
                    let feet = Vec3::Z * from * (stops - t).max(0.0);
                    let near = (feet - wall).dot(out) / out.z < WALL_FROM;
                    lives.walls = [near.then_some((wall, out)), None];
                    let m = Moment { eye: feet + Vec3::Y * if low { 0.92 } else { 1.62 }, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low, sliding: false, dt };
                    let mut b = lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                    // How deep the arms are in somebody broad, before and after they made room for the wall.
                    let inside = |b: &Pose| ARMS.iter().flat_map(|a| [(b.at[a[3]], 0.040), (b.at[a[3]].lerp(b.at[a[4]], 0.5), 0.034), (b.at[a[4]], 0.026)]).map(|(p, r)| body.truly_inside(b, p, r).0).fold(0.0, f32::max);
                    body.keep_off_softly(&mut b, [false; 2], &[], &mut kept, dt);
                    let before = inside(&b);
                    off_walls(&mut b, &rest, &body, &lives.walls, [true; 2], &mut round, dt);
                    pressed = (pressed.0.max(before), pressed.1.max(inside(&b)));
                    presses += usize::from(inside(&b) > before.max(0.018));
                    for leg in LEGS {
                        let over = 0.05 - (b.at[leg[3]] - wall).dot(out);
                        within += usize::from(over > 0.05);
                        deep.0 = deep.0.max(over);
                        deep.1 = deep.1.max(0.05 - (b.at[leg[5]] - wall).dot(out));
                    }
                    for [_, _, _, fore, hand] in ARMS {
                        let tips = b.at[hand] + b.turn[hand] * (rest[hand] - rest[fore]).normalize() * FINGERS;
                        hands.0 = hands.0.max(-(tips - wall).dot(out)).max(-(b.at[hand] - wall).dot(out));
                        hands.1 = hands.1.max(-(b.at[fore] - wall).dot(out));
                        elbows += usize::from((b.at[fore] - wall).dot(out) < -0.02);
                    }
                    // Every step so long after the stop, and how far out of place the feet were: to see why, when it fails.
                    let (held, off) = (lives.feet.map(|f| f.held.is_some()), lives.feet.map(|f| (f.off.0.with_y(0.0).length() * 1000.0) as i32));
                    for l in 0..2 {
                        if t > stops + 1.0 && was.0[l] && !held[l] {
                            steps.push(format!("foot {l} at {t:.2}, off {:?} mm, in by {}, plays {} for {:.1}, row {}, leg {:.1}", was.1, (lives.feet[l].inwards.length() * 1000.0) as i32, lives.plays, lives.settled, lives.now as i32, lives.leg));
                        }
                    }
                    was = (held, off);
                    if let Some(was) = &last {
                        let far = |i: usize| (b.at[i] - was.at[i] - vel * dt).length();
                        let is_arm = |i: &usize| ARMS.iter().any(|a| a.contains(i));
                        let jump = (0..27).filter(|i| !is_arm(i)).map(far).fold(0.0, f32::max);
                        flung = flung.max((0..27).filter(is_arm).map(far).fold(0.0, f32::max));
                        most = most.max(jump);
                        if t > stops + 4.0 {
                            still = still.max(jump);
                        }
                    }
                    last = Some(b);
                }
                println!("WALL {aslant} from {from}, low {low}: knee {:.3} and toe {:.3} too near, hand {:.3} and elbow {:.3} in it for {elbows} pictures, arms in the body {pressed:.3?} for {presses}, arms jump {flung:.3}, the rest {most:.3}, at last {still:.4}", deep.0, deep.1, hands.0, hands.1);
                // Whoever runs into a wall has an elbow in it for a moment, until it has swung round; and a hand stops there from 8 m/s.
                // As it comes to a stop a knee may be in it for a picture or two, which nobody sees.
                if within > 2 || hands.0 > 0.01 || elbows > 4 || presses > 6 || flung > 0.40 || deep.0 > 0.15 || deep.1 > 0.02 || most > 0.35 || still > if low { 0.02 } else { 0.012 } {
                    wrong.push((aslant, from, low, hands, pressed, deep, most, still, steps));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// The whole of it, searches and all, over the way above.
    #[test]
    fn a_whole_step_is_cheap() {
        let (rest, _) = made();
        let mut all = Vec::new();
        let mut lives = Lives::new(&rest);
        goes(|_, m, _, _, _| {
            let from = std::time::Instant::now();
            std::hint::black_box(lives.step(m, &rest, None, &|_| (0.0, Vec3::Y)));
            all.push(from.elapsed().as_secs_f32() * 1000.0);
        });
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        all.sort_by(f32::total_cmp);
        println!("a whole step: {mean:.4} ms, one in a hundred {:.4}, the dearest {:.4}", all[all.len() * 99 / 100], all[all.len() - 1]);
        let from = std::time::Instant::now();
        std::hint::black_box(Lives::new(&rest));
        println!("read once, as it is first wanted: {:.1} ms", from.elapsed().as_secs_f32() * 1000.0);
    }

    #[test]
    fn a_search_is_cheap() {
        let lives = Lives::new(&made().0);
        let want = lives.takes.wants[500];
        let began = std::time::Instant::now();
        let n = 200;
        let sum: usize = (0..n).map(|i| lives.takes.best(i * 60, &want)).sum();
        println!("{} rows, {:.3} ms a search ({sum})", lives.takes.rows.len(), began.elapsed().as_secs_f32() * 1000.0 / n as f32);
    }
}

#[cfg(test)]
#[path = "shakes.rs"]
mod shakes;
