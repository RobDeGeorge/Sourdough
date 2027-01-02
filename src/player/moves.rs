//! Fast ways to get about for whoever sprints: sliding, going over things, and pulling oneself up on them (note 60).
//!
//! Without sprint only the second jump has a say (note 90), else one walks as `motion.rs` has it. Ctrl at a run is a slide: it keeps
//! the speed, gains downhill, and a jump out of it carries on. Space at a run, with something in the way, goes over
//! it or up on it; in the air one gets hold of any edge within reach. Whoever jumps along a wall runs on it for a while,
//! and Space goes off it; and once in every leap Space jumps again in the air (switch `wall_run`).

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use super::climb::{Cable, Climb};
use super::motion::{self, BODY_RADIUS, BOUGH, HALF_HEIGHT, LOW_HALF, Limbs, MOVABLE, Motion, Solids, walkable};
use crate::recipes::Recipe;

/// `assets/recipes/moves.json`. Metres, seconds, metres a second.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovesRecipe {
    /// A slide begins at this speed and ends below that one.
    pub slide_from: f32,
    pub slide_to: f32,
    /// What it gives at the start; all of it again only after `slide_rest` seconds.
    pub slide_push: f32,
    /// The push drives nobody past this speed, or hopping from slide to slide would go faster for ever.
    /// What a slope has given on top of it stays.
    pub slide_push_to: f32,
    pub slide_rest: f32,
    /// What it loses each second on the level, and the most it reaches downhill.
    pub slide_drag: f32,
    pub slide_most: f32,
    /// Downhill it loses less, by so much for each part of steepness (switch `slopes_pay`).
    pub slide_eases: f32,
    /// How far it can be steered in a second, in radians.
    pub slide_steer: f32,
    /// How much the body does on the way, seen from outside: 0 only leans into a curve, 1 sways and balances as well.
    pub slide_lively: f32,
    /// So many seconds a run goes on with Shift up, and out of a slide (switch `runs_through`): time for a finger to get from key to key.
    pub runs_on: f32,
    pub after_slide: f32,
    /// The lowest thing worth climbing, above the soles, and the highest edge the hands reach.
    pub low: f32,
    pub reach: f32,
    /// Up to so high Space goes over or up on it straight from the ground.
    pub vault: f32,
    /// How far ahead it is seen.
    pub ahead: f32,
    /// A thing this thin is gone over; one that is longer is climbed on to.
    pub thin: f32,
    /// Seconds to pull oneself up, and that many more for each metre.
    pub climb: f32,
    pub climb_more: f32,
    /// What is left of the speed on top.
    pub climb_keeps: f32,
    /// The same at a run (switch `quick_hands`): seconds, and what is left of the speed; and for an edge so high that one would hang from it.
    pub climb_quick: f32,
    pub climb_quick_keeps: f32,
    pub catch: f32,
    pub catch_keeps: f32,
    /// A wall is run along from this speed on. One is brought up to `wall_speed` there; who is faster stays so.
    pub wall_from: f32,
    pub wall_speed: f32,
    /// So many seconds at most, and what one sinks by meanwhile, in metres a second each second.
    pub wall_time: f32,
    pub wall_fall: f32,
    /// A jump off it: away from the wall, and up.
    pub wall_off: f32,
    pub wall_up: f32,
    /// Straight up a wall (switch `wall_climb`): so high the hands get over the ground one came from, in metres; how fast it goes at first;
    /// and how hard one pushes off it.
    pub scale_high: f32,
    pub scale_fast: f32,
    pub scale_off: f32,
    /// On rock steeper than the first, in degrees, whoever stands still slips, and below the second holds again; 90 is never (`slips.rs`).
    pub slips_from: f32,
    pub slips_hold: f32,
    /// The second jump, in the air: up at this speed.
    pub second: f32,
    /// Space counts so many seconds after an edge, and so many before landing (switch `forgiving_jumps`).
    pub late: f32,
    pub early: f32,
    /// Hanging from an edge (switch `hangs`): how high above the soles the hands lie, how fast one gets along it sideways, and seconds to
    /// pull oneself up.
    pub hands: f32,
    pub sidles: f32,
    pub pulls: f32,
    /// Up and down a ladder, and a rope (switch `climbs`), in metres a second; sprinting half as much again.
    pub ladder: f32,
    pub rope: f32,
    /// Along a cable (switch `zip_lines`): so fast on the level, and what it loses each second.
    pub zip_least: f32,
    pub zip_drag: f32,
    /// Walking, running and crouching.
    pub walk: f32,
    pub run: f32,
    pub crouched: f32,
    /// Off the ground at this speed, and what pulls one down again, in metres a second each second.
    pub jump: f32,
    pub gravity: f32,
    /// This share of it near the top of a leap, while one goes up or down slower than `hangs_under`: 1 is no different, 0.5 floats.
    pub hangs: f32,
    pub hangs_under: f32,
    /// How quickly speed and way change on the ground and in the air, in metres a second each second.
    pub grips: f32,
    pub steers: f32,
    /// In the air: how far beside an edge the head still slips past it, in metres (switch `rounds_corners`).
    pub head_rounds: f32,
    /// A sprinter who lands faster than they run loses so much of it a second (switch `keeps_speed`), and no wall brings anybody past
    /// `most`. What a steep slope has given on top of that goes sooner.
    pub fades: f32,
    pub most: f32,
    /// How far a sprinter turns in the air in a second, in radians; less the faster they are (switch `steers_air`).
    pub turns: f32,
}

impl MovesRecipe {
    pub fn limbs(&self) -> Limbs {
        Limbs { walk: self.walk, run: self.run, crouched: self.crouched, jump: self.jump, gravity: self.gravity, hangs: self.hangs, hangs_under: self.hangs_under, grips: self.grips, steers: self.steers, head_rounds: self.head_rounds, ..Limbs::default() }
    }
}

impl Default for MovesRecipe {
    fn default() -> Self {
        let limbs = Limbs::default();
        Self {
            slide_from: 6.0,
            slide_to: 3.0,
            slide_push: 2.0,
            slide_push_to: 10.4,
            slide_rest: 1.6,
            slide_drag: 3.4,
            slide_most: 17.0,
            slide_eases: 2.0,
            slide_steer: 1.5,
            slide_lively: 1.0,
            runs_on: 0.35,
            after_slide: 0.4,
            low: 0.5,
            reach: 1.95,
            vault: 1.3,
            ahead: 1.4,
            thin: 1.1,
            climb: 0.2,
            climb_more: 0.22,
            climb_keeps: 0.7,
            climb_quick: 0.35,
            climb_quick_keeps: 0.9,
            catch: 0.45,
            catch_keeps: 0.72,
            wall_from: 5.0,
            wall_speed: 9.4,
            wall_time: 1.5,
            wall_fall: 3.6,
            wall_off: 4.6,
            wall_up: 5.2,
            scale_high: 4.2,
            scale_fast: 5.5,
            scale_off: 5.0,
            slips_from: 38.0,
            slips_hold: 34.0,
            second: 5.0,
            late: 0.12,
            early: 0.15,
            hands: 2.0,
            sidles: 0.8,
            pulls: 0.6,
            ladder: 1.7,
            rope: 1.1,
            zip_least: 9.0,
            zip_drag: 1.0,
            walk: limbs.walk,
            run: limbs.run,
            crouched: limbs.crouched,
            jump: limbs.jump,
            gravity: limbs.gravity,
            hangs: limbs.hangs,
            hangs_under: limbs.hangs_under,
            grips: limbs.grips,
            steers: limbs.steers,
            head_rounds: 0.16,
            fades: 3.0,
            most: 13.0,
            turns: 1.92,
        }
    }
}

impl Recipe for MovesRecipe {
    const NAME: &'static str = "moves";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        vec![
            (&mut self.slide_from, 3.0, 12.0),
            (&mut self.slide_to, 0.5, 6.0),
            (&mut self.slide_push, 0.0, 8.0),
            (&mut self.slide_push_to, 3.0, 20.0),
            (&mut self.slide_rest, 0.0, 10.0),
            (&mut self.slide_drag, 0.2, 20.0),
            (&mut self.slide_most, 6.0, 30.0),
            (&mut self.slide_eases, 0.0, 4.0),
            (&mut self.slide_steer, 0.0, 8.0),
            (&mut self.slide_lively, 0.0, 2.5),
            (&mut self.runs_on, 0.0, 1.0),
            (&mut self.after_slide, 0.0, 1.5),
            (&mut self.low, 0.45, 1.0),
            (&mut self.reach, 1.0, 2.6),
            (&mut self.vault, 0.6, 1.8),
            (&mut self.ahead, 0.5, 2.5),
            (&mut self.thin, 0.2, 2.5),
            (&mut self.climb, 0.05, 1.5),
            (&mut self.climb_more, 0.0, 1.0),
            (&mut self.climb_keeps, 0.0, 1.0),
            (&mut self.climb_quick, 0.1, 1.5),
            (&mut self.climb_quick_keeps, 0.0, 1.0),
            (&mut self.catch, 0.1, 2.0),
            (&mut self.catch_keeps, 0.0, 1.0),
            (&mut self.wall_from, 2.0, 12.0),
            (&mut self.wall_speed, 3.0, 16.0),
            (&mut self.wall_time, 0.2, 6.0),
            (&mut self.wall_fall, 0.0, 20.0),
            (&mut self.wall_off, 0.0, 12.0),
            (&mut self.wall_up, 0.0, 10.0),
            (&mut self.scale_high, 2.2, 8.0),
            (&mut self.scale_fast, 1.0, 14.0),
            (&mut self.scale_off, 0.0, 12.0),
            (&mut self.slips_from, 20.0, 90.0),
            (&mut self.slips_hold, 15.0, 90.0),
            (&mut self.second, 0.0, 10.0),
            (&mut self.late, 0.0, 0.4),
            (&mut self.early, 0.0, 0.4),
            (&mut self.hands, 1.8, 2.3),
            (&mut self.sidles, 0.0, 3.0),
            (&mut self.pulls, 0.2, 2.0),
            (&mut self.ladder, 0.3, 6.0),
            (&mut self.rope, 0.3, 6.0),
            (&mut self.zip_least, 1.0, 20.0),
            (&mut self.zip_drag, 0.0, 10.0),
            (&mut self.walk, 1.0, 10.0),
            (&mut self.run, 2.0, 20.0),
            (&mut self.crouched, 0.5, 6.0),
            (&mut self.jump, 2.0, 14.0),
            (&mut self.gravity, 3.0, 40.0),
            (&mut self.hangs, 0.2, 1.0),
            (&mut self.hangs_under, 0.0, 4.0),
            (&mut self.grips, 8.0, 120.0),
            (&mut self.steers, 0.0, 60.0),
            (&mut self.head_rounds, 0.0, 0.3),
            (&mut self.fades, 0.2, 60.0),
            (&mut self.most, 8.0, 30.0),
            (&mut self.turns, 0.0, 8.0),
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Doing {
    #[default]
    Nothing,
    Sliding,
    /// Up along the first of these and along the second, given for the soles; then on at that velocity. `past` it, or up on it; `quick`
    /// for whoever came at a run.
    Over { from: Vec3, by: Vec3, to: Vec3, done: f32, takes: f32, then: Vec3, edge: Vec3, past: bool, quick: bool },
    /// Along a wall that looks this way, for so many seconds more.
    Along { out: Vec3, left: f32 },
    /// Straight up a wall on hands and feet: where it was met, with the height of the soles then, and which way it is; how high the soles may
    /// get; for how long one slips already, and for how long one has not gone on ahead.
    Scales { at: Vec3, into: Vec3, goal: f32, slips: f32, away: f32 },
    /// By the hands from this edge, whose wall is that way, for so many seconds already.
    Hangs { edge: Vec3, into: Vec3, long: f32 },
    /// On a ladder or a rope, on this side of it. Whoever got on to it off the floor above `waits`: ahead is not up yet, for that key
    /// is still down from walking there.
    Climbs { on: Climb, out: Vec3, waits: bool },
    /// By both hands along a cable, this fast: less than 0 is towards its first end. For so many seconds already.
    Glides { on: Cable, fast: f32, long: f32 },
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Moves {
    doing: Doing,
    /// Low because of what was done and not by one's own wish: up again as soon as there is room.
    bent: bool,
    /// Seconds since the last slide, and for how long a Ctrl in the air still counts.
    rested: f32,
    wants: f32,
    /// How fast one was a moment ago: whoever climbs a wall has just run into it.
    had: Vec3,
    /// Since the feet were last on the ground: which way the last wall looked, how high the feet were at the first one,
    /// and whether the second jump is gone.
    last_wall: Option<Vec3>,
    caught: Option<f32>,
    leapt: bool,
    /// Seconds since the second jump.
    leapt_for: f32,
    /// Seconds since the feet went off an edge; `NEVER` after a jump.
    off: f32,
    /// A Space that waits for the ground: for how many seconds more.
    early: Option<f32>,
    /// Seconds since one let go of an edge.
    let_go: f32,
    /// An edge with no way up, and for how long that is remembered: to look costs some hundred questions.
    no_way: (Vec3, f32),
    /// Seconds since one let go of a ladder or a rope, and whether that was in this same leap.
    off_it: f32,
    /// Off a cable with a jump to the side, and neither on the ground nor on anything else since.
    slung: bool,
    dropped: bool,
    /// Seconds in the air.
    aloft: f32,
    /// Seconds since one jumped off a wall.
    off_wall: f32,
    /// Space was pressed while going up on something: off the top with a jump.
    springs: bool,
    /// Whether the feet were on the ground a tick ago, and which way up it was there, under the middle of the body.
    stood: bool,
    lies: Vec3,
    /// In the air: from where one has not got away, and for how many seconds.
    still: (Vec3, f32),
    /// So many seconds more one runs without Shift, and whether it has been up since the slide began.
    runs: f32,
    shift_up: bool,
    /// How high the soles were when they last stood, and which way the wall looked that one has gone up since.
    floor: f32,
    scaled: Option<Vec3>,
    /// Standing on rock too steep for that.
    pub slip: super::slips::Slips,
}

impl Default for Moves {
    fn default() -> Self {
        Self { doing: Doing::Nothing, bent: false, rested: 60.0, wants: 0.0, had: Vec3::ZERO, last_wall: None, caught: None, leapt: false, leapt_for: NEVER, off: NEVER, early: None, let_go: NEVER, no_way: (Vec3::ZERO, 0.0), slung: false, off_it: NEVER, dropped: false, aloft: 0.0, off_wall: NEVER, springs: false, stood: false, lies: Vec3::Y, still: (Vec3::ZERO, 0.0), slip: default(), runs: 0.0, shift_up: false, floor: f32::MIN, scaled: None }
    }
}

/// Seconds after which no edge counts any more.
const NEVER: f32 = 60.0;
/// A Ctrl pressed in the air counts until landing, and for so long after it.
const EARLY: f32 = 0.9;
/// What a wall takes of the speed is forgotten so quickly, in metres a second each second.
const FORGETS: f32 = 10.0;
/// Past a thing one has gone over, the feet are brought down at this speed.
const DOWN: f32 = 2.5;
/// So far from the body a wall is still caught, and still held.
const CATCHES: f32 = 0.30;
const HOLDS: f32 = 0.50;
/// Not the same edge again at once, after one has let go of it.
const AGAIN: f32 = 0.45;
/// Seconds in the air: later than this one has jumped off a floor and not walked off it.
const STEPS_OFF: f32 = 0.5;
/// How straight a sprinter must come at a wall to hold on to its edge: within 37 degrees.
const STRAIGHT: f32 = 0.8;
/// Whoever falls faster than this no longer holds on.
const TEARS: f32 = 10.0;
/// So long one must have been in the air: over a threshold or down a step nobody reaches for the door frame.
const REACHES: f32 = 0.25;
/// So deep an edge must be for the hands; the trim of a door is not.
const DEEP: f32 = 0.10;
/// Whoever is further than this from where a move has them was put elsewhere meanwhile: through a portal, or home. The move is over.
const ELSEWHERE: f32 = 1.5;
/// So long one hangs before going on forward pulls one up; Space does it at once.
const GATHERS: f32 = 0.45;
/// Where there is no way up, or none any more, one lets go by oneself after so many seconds.
const GIVES_UP: f32 = 1.0;
/// Whoever is in the air and has not got this far, in metres, for so many seconds is wedged there.
const STUCK: (f32, f32) = (0.03, 0.5);
/// So far before a ladder one's middle is, and beside a rope; and so near to that place one gets hold of it.
const BEFORE: f32 = 0.45;
const BESIDE: f32 = 0.30;
const GRABS: f32 = 0.45;
/// How straight one walks at a ladder to go up it, and not by: within 40 degrees.
const MEANT: f32 = 0.76;
/// The soles of whoever is as high as they get, below the top of a ladder; and how far up one holds on to a rope's end.
const TOPMOST: f32 = 1.0;
/// No faster than this to where one belongs on it, in metres a second.
const SETTLES: f32 = 3.0;
/// How straight one must go at a wall to go up it, and not along it: within 30 degrees.
const UPRIGHT: f32 = 0.866;
/// Out of strength one slips down the wall for so long, and is off it then; and so long one may look round for the jump.
const SLIPS: f32 = 0.5;
const LOOKS_ROUND: f32 = 0.25;
/// Going up over an edge, the hands are off it again once one is so far.
const HANDS_OFF: f32 = 0.65;
/// So long after a jump off a wall, a ladder or an edge the way turns only slowly, or whoever still looks along the wall is back at it at once.
const LEAVES: f32 = 0.5;
/// Further round than this is no turn: it brakes. In radians.
const ROUNDS: f32 = 1.75;
/// Above `most`, so much more of the speed goes each second for each metre a second.
const SHEDS: f32 = 4.0;
/// So far beside a cable the hands still get hold of it, and so far before its end they let go.
const HOOKS: f32 = 0.45;
const ENDS: f32 = 0.9;
/// To the side with a jump off it, in metres a second.
const ASIDE: f32 = 4.0;
/// A cable hangs from a gate so far beyond its end; and so far to the side one is clear of its posts, body and all.
const GATE: f32 = 0.5;
const CLEARS: f32 = 1.9;
/// So long after the hands got hold of it Space does nothing, in seconds.
const GETS_HOLD: f32 = 0.25;
/// Round a rope, radians a second.
const ROUND: f32 = 1.6;
/// No wall is caught higher than this above the first one of the same leap, or one climbs without end between two.
/// The run along the first and the jump off it lift one 1.6 m: with less, the next is caught only on the way down.
const HIGHER: f32 = 1.8;

/// What is asked for in this tick.
#[derive(Clone, Copy)]
pub struct Ask {
    /// Where to, on the level; at most 1 long.
    pub way: Vec3,
    pub sprint: bool,
    pub jump: bool,
    pub crouch: bool,
    /// Whether walls and air carry one: the switch `wall_run`.
    pub air: bool,
    /// Whether one holds on to edges: the switch `hangs`.
    pub hangs: bool,
    /// The ladder or rope close by, and the keys as such: to the right, and ahead. On it ahead is up, wherever one looks.
    pub climb: Option<Climb>,
    /// The cable close by.
    pub cable: Option<Cable>,
    pub keys: Vec2,
    pub flow: Flow,
}

/// What keeps one going from move to move, each with its switch: `keeps_speed`, `steers_air`, `slides_leap`, `quick_hands`, `slopes_pay`, `walls_hold`, `falls_softly`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    /// What a slide, a wall or a slope has given is not gone on landing.
    pub keeps: bool,
    /// In the air the way turns, and the speed stays.
    pub turns: bool,
    /// Space counts for whoever slid off an edge.
    pub leaps: bool,
    /// Where one can go through beneath an edge, as at a door, one jump does not take hold of it; the second jump of a leap says that one wants up.
    pub unders: bool,
    /// At a run the hands are quick: up on a thing in no time, over a high edge without hanging there, and Space meanwhile is kept.
    pub hands: bool,
    /// Downhill a slide hardly rubs.
    pub slopes: bool,
    /// Once on a wall, going on is enough; Shift need not be held.
    pub walls: bool,
    /// Over an edge one falls, and is not thrown down for rolling over its rim.
    pub rims: bool,
    /// Shift pressed anew in a slide gets one up and running.
    pub through: bool,
    /// Whoever jumps straight at a wall and goes on ahead goes up it.
    pub scales: bool,
}

/// The solid world for a body that stands, and for one that is low.
pub struct Both<'a, 'w, 's> {
    pub tall: Solids<'a, 'w, 's>,
    pub low: Solids<'a, 'w, 's>,
}

impl Moves {
    pub fn sliding(&self) -> bool {
        self.doing == Doing::Sliding
    }

    /// Which way the wall looks that one runs along.
    pub fn wall(&self) -> Option<Vec3> {
        if let Doing::Along { out, .. } = self.doing { Some(out) } else { None }
    }

    /// The edge one goes up over, as long as hands would lie on it, and which way one goes there.
    pub fn edge(&self) -> Option<(Vec3, Vec3)> {
        match self.doing {
            Doing::Over { by, to, done, edge, .. } if done < HANDS_OFF => Some((edge, (to - by).with_y(0.0).normalize_or_zero())),
            Doing::Hangs { edge, into, .. } => Some((edge, into)),
            _ => None,
        }
    }

    /// The wall one goes up: where it was met, at the height of the soles then, and which way it is.
    pub fn scaling(&self) -> Option<(Vec3, Vec3)> {
        if let Doing::Scales { at, into, .. } = self.doing { Some((at, into)) } else { None }
    }

    /// Whether what one does takes both hands: hanging from an edge, and getting up on one that is higher than the chest.
    pub fn both_hands(&self) -> bool {
        match self.doing {
            Doing::Hangs { .. } | Doing::Scales { .. } => true,
            Doing::Over { from, edge, past: false, .. } => edge.y - from.y > 1.3,
            _ => false,
        }
    }

    /// How far one has pulled oneself up by both hands, so many seconds before the tick that was last: the body is drawn between two.
    pub fn pulled(&self, ago: f32) -> Option<f32> {
        match self.doing {
            Doing::Over { done, takes, .. } if self.both_hands() => Some((done - ago / takes).max(0.0)),
            _ => None,
        }
    }

    /// How one slips down steep rock, if one does: which way, how fast, and for how long already.
    pub fn slips(&self) -> Option<super::slips::Slipping> {
        self.slip.now()
    }

    /// Whether one hangs by the hands.
    pub fn hanging(&self) -> bool {
        matches!(self.doing, Doing::Hangs { .. })
    }

    /// In the middle of getting up over an edge so high.
    #[cfg(test)]
    pub fn getting_up(high: f32) -> Self {
        let to = Vec3::new(0.0, high, -0.5);
        Self { doing: Doing::Over { from: Vec3::ZERO, by: Vec3::Y * high, to, done: 0.0, takes: 0.45, then: Vec3::ZERO, edge: Vec3::Y * high, past: false, quick: true }, ..default() }
    }

    /// So far of the way up over an edge so high, which takes so many seconds.
    #[cfg(test)]
    pub fn pulling(high: f32, done: f32, takes: f32) -> Self {
        let mut moves = Self::getting_up(high);
        if let Doing::Over { done: d, takes: t, .. } = &mut moves.doing {
            (*d, *t) = (done, takes);
        }
        moves
    }

    #[cfg(test)]
    pub fn at_an_edge() -> Self {
        Self { doing: Doing::Hangs { edge: Vec3::Y * 2.0, into: Vec3::NEG_Z, long: 0.0 }, ..default() }
    }

    #[cfg(test)]
    pub fn on_a_cable() -> Self {
        Self { doing: Doing::Glides { on: Cable([Vec3::new(-9.0, 2.0, 1.0), Vec3::new(9.0, 2.0, 1.0)]), fast: 8.0, long: 1.0 }, ..default() }
    }

    #[cfg(test)]
    pub fn on_a_ladder() -> Self {
        let on = Climb { foot: Vec3::ZERO, top: Vec3::Y * 3.0, into: Vec3::X, rung: 0.28 };
        Self { doing: Doing::Climbs { on, out: Vec3::NEG_X, waits: false }, ..default() }
    }

    /// The ladder or rope one is on, and on which side of it.
    pub fn climbing(&self) -> Option<(Climb, Vec3)> {
        if let Doing::Climbs { on, out, .. } = self.doing { Some((on, out)) } else { None }
    }

    /// The cable one slides along, and how fast: less than 0 is towards its first end.
    pub fn gliding(&self) -> Option<(Cable, f32)> {
        if let Doing::Glides { on, fast, .. } = self.doing { Some((on, fast)) } else { None }
    }

    /// How far one has got over something, from 0 to 1, and whether one goes past it (a vault) or up on it.
    pub fn over(&self) -> Option<(f32, bool)> {
        if let Doing::Over { done, past, .. } = self.doing { Some((done, past)) } else { None }
    }

    /// Whether one goes up as fast as a runner does: poses take less time for it.
    pub fn quick(&self) -> bool {
        matches!(self.doing, Doing::Over { quick: true, .. })
    }

    /// Seconds since the second jump, until one touches the ground or an edge.
    pub fn second(&self) -> Option<f32> {
        self.leapt.then_some(self.leapt_for)
    }

    /// Whether a slide, a wall, an edge, a ladder or a cable has the body.
    pub fn busy(&self) -> bool {
        self.doing != Doing::Nothing
    }

    /// Low out of a slide, and only until there is room to stand up.
    pub fn bent(&self) -> bool {
        self.bent
    }

    /// Somebody else decides now where the body is.
    pub fn stop(&mut self) {
        self.doing = Doing::Nothing;
        self.wants = 0.0;
        (self.last_wall, self.caught, self.leapt) = (None, None, false);
        // What one did a tick ago says nothing any more: one may come falling out of a portal.
        (self.off, self.early, self.springs, self.stood) = (NEVER, None, false, false);
    }

    /// One is somewhere else at once and goes on as before: `m` is there already, at its speed (the hop glass, note 180). A slide goes on with what
    /// it has left and gets no new push; off a wall, an edge or a ladder one falls.
    pub fn hops(&mut self, m: &Motion, was_low: bool) {
        let (slides, wants) = (self.sliding() && m.low, self.wants);
        self.stop();
        (self.wants, self.had) = (wants, m.vel.with_y(0.0));
        // Set down low only because something hangs over the place: up again as soon as there is room.
        self.bent |= m.low && !was_low;
        if slides {
            (self.doing, self.bent) = (Doing::Sliding, true);
        }
    }

    /// Whether one runs in this tick: with Shift, and a moment without it as long as one goes on ahead (note 181).
    pub fn runs_on(&mut self, m: &Motion, shift: bool, way: Vec3, r: &MovesRecipe, dt: Duration) -> bool {
        let flat = m.vel.with_y(0.0);
        if self.sliding() {
            self.runs = r.after_slide;
            return shift;
        }
        if shift {
            self.runs = if flat.length() > r.walk * 1.05 { r.runs_on } else { 0.0 };
            return true;
        }
        self.runs = if way.dot(flat) > 0.0 && (!m.low || self.bent) { self.runs - dt.as_secs_f32() } else { 0.0 };
        self.runs > 0.0
    }

    /// Whether Space counts in this tick. A moment after an edge it is still a jump from the ground, and a moment before
    /// landing it waits for the ground instead of being the weaker jump in the air. Should the ground not come after all, for
    /// there is an edge or a wall, it counts in the air at once: no press is ever lost.
    pub fn press(&mut self, m: &mut Motion, solids: &Both, pressed: bool, surface: Option<f32>, r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        if m.ground.is_some() {
            let jump = pressed || self.early.is_some();
            (self.off, self.early) = (if jump { NEVER } else { 0.0 }, None);
            return jump;
        }
        self.off += secs;
        let free = match self.doing {
            Doing::Nothing => !m.low,
            Doing::Sliding => true,
            _ => false,
        };
        if !free {
            return self.early.take().is_some() || pressed;
        }
        if pressed && self.off <= r.late && m.vel.y < 1.0 {
            (m.ground, m.vel.y) = (Some(Vec3::Y), 0.0);
            (self.off, self.early) = (NEVER, None);
            return true;
        }
        let left = match self.early {
            Some(left) => left - secs,
            None if pressed && r.early > 0.0 => r.early,
            None => return pressed,
        };
        // Where the feet are to come down it must not be deep: there one swims.
        let falls = left.max(0.0);
        let reach = -m.vel.y * falls + 0.5 * m.limbs.gravity * falls * falls + 0.1;
        let body = if m.low { &solids.low } else { &solids.tall };
        let lands = left > -0.1
            && m.vel.y <= 0.0
            && body.ground_below(m.pos, reach).is_some_and(|(drop, _)| surface.is_none_or(|s| s - (m.feet().y - drop) < 0.6));
        self.early = lands.then_some(left);
        !lands
    }

    /// One tick. False when nothing of this is going on, and the body walks.
    pub fn advance(&mut self, m: &mut Motion, solids: &Both, ask: Ask, r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        self.rested += secs;
        self.let_go += secs;
        self.no_way.1 -= secs;
        self.off_it += secs;
        self.off_wall += secs;
        self.dropped &= m.ground.is_none();
        self.slung &= m.ground.is_none() && self.doing == Doing::Nothing;
        self.leapt_for += secs;
        self.aloft = if m.ground.is_none() { self.aloft + secs } else { 0.0 };
        self.wants = match m.ground.is_none() {
            true if ask.crouch => EARLY,
            true => self.wants,
            false => (self.wants - secs).max(0.0),
        };
        if ask.flow.rims {
            if m.ground.is_some() {
                let from = m.feet() + Vec3::Y * 0.3;
                if let Some(hit) = solids.low.query.spatial_query.cast_ray(from.real(), Dir3::NEG_Y, 0.6, true, solids.low.filter).filter(|h| h.distance > 0.0 && h.normal.f32().y > 0.3) {
                    self.lies = hit.normal.f32();
                }
            } else if self.stood && m.vel.y < 0.0 {
                let slope = -(self.lies.x * m.vel.x + self.lies.z * m.vel.z) / self.lies.y;
                m.vel.y = m.vel.y.max(slope.min(0.0));
            }
            self.stood = m.ground.is_some();
        }
        let (now, had) = (m.vel.with_y(0.0), self.had.clamp_length_max((self.had.length() - FORGETS * secs).max(0.0)));
        self.had = if now.length() >= had.length() { now } else { had };
        self.bent &= m.low;
        match self.doing {
            Doing::Over { from, by, to, done, takes, then, edge, past, quick } => {
                self.springs |= ask.jump && ask.flow.hands;
                let done = (done + secs / takes).min(1.0);
                let feet = from.lerp(by, done).lerp(by.lerp(to, done), done);
                if m.feet().distance(feet) > ELSEWHERE {
                    (self.doing, self.springs) = (Doing::Nothing, false);
                    return false;
                }
                m.pos = feet + Vec3::Y * m.half();
                (m.vel, m.ground) = (then, None);
                self.doing = if done < 1.0 { Doing::Over { from, by, to, done, takes, then, edge, past, quick } } else { Doing::Nothing };
                if done >= 1.0 && std::mem::take(&mut self.springs) {
                    if past {
                        // In the air behind it: there it waits for the ground, as any Space does just before landing.
                        self.early = Some(r.early);
                    } else if m.rise(&solids.low) {
                        (self.bent, self.leapt, self.last_wall, self.caught) = (false, false, None, None);
                        m.vel.y = m.limbs.jump;
                    }
                }
                return true;
            }
            Doing::Sliding => return self.slide(m, solids, ask, r, dt),
            Doing::Along { out, left } => return self.along(m, solids, ask, (out, left), r, dt),
            Doing::Scales { at, into, goal, slips, away } => return self.scale(m, solids, ask, (at, into, goal, slips, away), r, dt),
            Doing::Hangs { edge, into, long } => return self.hang(m, solids, ask, (edge, into, long), r, dt),
            Doing::Climbs { out, waits, .. } => return self.climb(m, solids, ask, (out, waits), r, dt),
            Doing::Glides { fast, long, .. } => return self.glide(m, solids, ask, (fast, long), r, dt),
            Doing::Nothing => {}
        }
        if self.hooks(m, solids, ask, r) {
            return true;
        }
        if self.grips(m, solids, ask) {
            return true;
        }
        if self.bent && m.rise(&solids.low) {
            self.bent = false;
        }
        if m.ground.is_some() {
            (self.last_wall, self.caught, self.leapt) = (None, None, false);
            (self.floor, self.scaled) = (m.feet().y, None);
        } else {
            // Nor from higher than one is by now: after a fall, a portal or the hop glass.
            self.floor = self.floor.min(m.feet().y);
        }
        // By how fast one goes and not by the key: whoever lets go of Shift a moment before Ctrl (0.24 s from a full run) slides
        // as well, at the speed of before (note 137). A wall in between has the last word.
        let flat = m.vel.with_y(0.0);
        let fast = if flat.length() > r.slide_to && self.had.dot(flat) > 0.9 * self.had.length() * flat.length() { self.had.length().max(flat.length()) } else { flat.length() };
        if !m.low && m.ground.is_some() && (ask.crouch || self.wants > 0.0) && fast >= r.slide_from {
            let push = r.slide_push * (self.rested / r.slide_rest.max(0.01)).min(1.0);
            m.vel = flat.normalize() * (fast + push).min(r.slide_push_to.max(fast));
            m.crouch();
            (self.doing, self.bent, self.wants, self.shift_up) = (Doing::Sliding, true, 0.0, false);
            return self.slide(m, solids, Ask { crouch: false, ..ask }, r, dt);
        }
        if !ask.sprint && m.ground.is_some() {
            // Too slow for it on landing: no slide out of the blue once one runs again.
            self.wants = 0.0;
        }
        if self.sets_up(m, solids, ask, r) {
            return true;
        }
        if !ask.sprint && self.catches(m, solids, ask, r) {
            return true;
        }
        if m.low || !ask.sprint {
            // Whoever fell off an edge crouching stands up for it, if there is room.
            if m.ground.is_none() && ask.jump && ask.air && !self.leapt && m.rise(&solids.low) {
                self.leap(m, ask, r);
            }
            return false;
        }
        // From the ground only when asked to, in the air by itself, once one no longer shoots up.
        // Still shooting up: only what is low, and only if one would run into it. The jump came too early for the hands, and it would end there.
        let rises = m.ground.is_none() && m.vel.y >= 2.5;
        let high = if m.ground.is_some() || rises { r.vault } else { r.reach };
        // In the air the feet are nearly as high already, and what is left of it stops one all the same.
        let least = if m.ground.is_none() && ask.flow.hands { 0.05 } else { r.low };
        // Whoever comes off a wall at a slant gets up with all of the speed, and not with what of it points ahead.
        let comes = if ask.flow.hands && self.had.dot(ask.way) > 0.5 * self.had.length() * ask.way.length() { ask.way.normalize_or_zero() * self.had.length() } else { self.had };
        // Whoever has pressed Ctrl wants to go under, and not up.
        if (if m.ground.is_some() { ask.jump } else { (!rises || ask.flow.hands) && self.wants == 0.0 })
            && let Some(mut over) = over(m, comes, &solids.low, ask.way, (least, high), r)
            && (!(rises || over_edge(&over) < m.feet().y + r.low) || m.ground.is_some() || hits(m, &over))
        {
            if let Doing::Over { past: false, takes, then, quick, .. } = &mut over
                && ask.flow.hands
                && comes.dot(ask.way) >= r.slide_from
            {
                (*takes, *quick) = (takes.min(r.climb_quick), true);
                *then *= r.climb_quick_keeps / r.climb_keeps.max(0.01);
            }
            m.crouch();
            (self.doing, self.bent, self.springs) = (over, true, false);
            return self.advance(m, solids, Ask { jump: false, crouch: false, ..ask }, r, dt);
        }
        if !ask.air || m.ground.is_some() || self.wants > 0.0 {
            return self.catches(m, solids, ask, r);
        }
        // Not the same wall twice in one leap, or one would climb it hop by hop; and the second jump does not come back.
        let feet = m.feet().y;
        if flat.length() >= r.wall_from
            && let Some(out) = beside(m, &solids.tall, flat.normalize(), CATCHES)
            && self.last_wall.is_none_or(|last| last.dot(out) < 0.8)
            && self.caught.is_none_or(|first| feet <= first + HIGHER)
            && flat.normalize().dot(out).abs() < 0.75
            && solids.tall.clearance(m.pos, Vec3::NEG_Y, 0.4) > 0.35
        {
            m.vel.y = m.vel.y.clamp(-0.5, 2.6);
            (self.doing, self.last_wall) = (Doing::Along { out, left: r.wall_time }, Some(out));
            self.caught.get_or_insert(feet);
            return self.along(m, solids, Ask { jump: false, ..ask }, (out, r.wall_time), r, dt);
        }
        // A wall one meets at a slant is run along; only whoever comes straight at it holds on to its edge.
        if self.catches(m, solids, ask, r) {
            return true;
        }
        if ask.jump && !self.leapt {
            self.leap(m, ask, r);
        }
        false
    }

    /// Once more, in the air. It may go another way than the first one did.
    fn leap(&mut self, m: &mut Motion, ask: Ask, r: &MovesRecipe) {
        (self.leapt, self.leapt_for) = (true, 0.0);
        let flat = m.vel.with_y(0.0);
        // Only a sprinter gets speed from it.
        let least = if ask.sprint { r.wall_from } else { 0.0 };
        let way = if ask.way.length() > 0.3 { ask.way.normalize() * flat.length().max(least) } else { flat };
        m.vel = way.with_y(r.second);
    }

    /// In the air and going straight at a wall one goes up it, by as much as is left of one's strength: that is counted from where one last
    /// stood and comes back only there, and no wall is gone up twice.
    fn sets_up(&mut self, m: &mut Motion, solids: &Both, ask: Ask, r: &MovesRecipe) -> bool {
        if !ask.flow.scales || m.ground.is_some() || m.low || m.flung || ask.crouch || self.wants > 0.0 || m.vel.y < -TEARS || self.let_go < AGAIN || self.off_wall < 0.2 || self.slung {
            return false;
        }
        let Some((into, far)) = upright(m, &solids.tall, ask.way, CATCHES, &[0.5, 1.2, 1.85]) else { return false };
        let same = |wall: Option<Vec3>| wall.is_some_and(|out| out.dot(into) < -0.8);
        let feet = m.feet().y;
        // From there and nowhere else, or one got up between two walls for ever.
        let goal = self.floor + r.scale_high - r.hands;
        if ask.way.normalize_or_zero().dot(into) < UPRIGHT || same(self.scaled) || same(self.last_wall) || goal - feet < 0.2 {
            return false;
        }
        (self.scaled, self.last_wall, self.early) = (Some(-into), Some(-into), None);
        self.doing = Doing::Scales { at: m.feet() + into * far, into, goal, slips: 0.0, away: 0.0 };
        true
    }

    /// Up it quick at first and then slower; over its edge as soon as the hands have it; out of strength one slips, and is off it.
    fn scale(&mut self, m: &mut Motion, solids: &Both, ask: Ask, (at, into, goal, slips, away): (Vec3, Vec3, f32, f32, f32), r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        self.doing = Doing::Nothing;
        if m.feet().with_y(0.0).distance(at.with_y(0.0)) > ELSEWHERE {
            return false;
        }
        if ask.jump {
            // Where one looks, and that is never into the wall.
            let way = ask.way.normalize_or(-into);
            let way = (way - into * 2.0 * way.dot(into).max(0.0)).normalize_or(-into);
            m.vel = (way - into * 0.25).normalize() * r.scale_off + Vec3::Y * r.wall_up;
            self.off_wall = 0.0;
            return false;
        }
        let away = if ask.way.dot(into) < 0.5 { away + secs } else { 0.0 };
        if ask.crouch || away > LOOKS_ROUND {
            self.let_go = 0.0;
            m.vel = Vec3::ZERO;
            return false;
        }
        if let Some((edge, into)) = ledge(m.feet(), &solids.tall, into, r).filter(|_| away == 0.0)
            && let Some((by, to, _)) = pulls_up(m.feet(), edge, into, &solids.low)
        {
            m.crouch();
            (self.doing, self.bent, self.springs) = (Doing::Over { from: m.feet(), by, to, done: 0.0, takes: r.catch, then: into * if ask.sprint { r.run * r.catch_keeps } else { r.walk }, edge, past: false, quick: true }, true, false);
            return true;
        }
        // No way up just there, but further along: one holds on, and goes there hand over hand.
        if let Some((edge, into)) = ledge(m.feet(), &solids.tall, into, r).filter(|_| ask.hangs && away == 0.0)
            && fits(&solids.tall, hung(edge, into, r), HALF_HEIGHT)
            && leads_up(edge, into, solids, r)
        {
            (self.doing, self.early, self.last_wall, self.caught, self.leapt) = (Doing::Hangs { edge, into, long: 0.0 }, None, None, None, false);
            m.vel = Vec3::ZERO;
            return true;
        }
        let Some((into, _)) = upright(m, &solids.tall, into, HOLDS, &[0.5, 1.2]) else {
            // The wall ends, and there is nothing to stand on: what is left of the way up carries one on.
            m.vel = into * 1.5 + Vec3::Y * m.vel.y.min(2.5);
            return false;
        };
        let done = ((m.feet().y - at.y) / (goal - at.y).max(0.01)).clamp(0.0, 1.0);
        let rises = slips == 0.0 && done < 0.99;
        let up = if rises { (r.scale_fast * (1.0 - 0.75 * done)).max(0.8) } else { -(4.0 * (slips + secs)).min(1.6) };
        let (pos, _) = solids.tall.slide(m.pos, into * 0.8 + Vec3::Y * up, dt, false);
        // Something hangs over it, and there is no way on.
        let held = rises && pos.y - m.pos.y < 0.3 * up * secs;
        let slips = if rises && !held { 0.0 } else { slips + secs };
        (m.pos, m.ground, m.vel) = (pos, None, Vec3::Y * if held { 0.0 } else { up });
        if slips > SLIPS || !rises && solids.tall.ground_below(pos, 0.08).is_some() {
            self.let_go = 0.0;
            return true;
        }
        self.doing = Doing::Scales { at, into, goal, slips, away };
        true
    }

    /// Whoever comes down past an edge within reach and goes towards it holds on.
    fn catches(&mut self, m: &mut Motion, solids: &Both, ask: Ask, r: &MovesRecipe) -> bool {
        if !ask.hangs || ask.crouch || m.low || m.ground.is_some() || self.wants > 0.0 || self.let_go < AGAIN || self.aloft < REACHES || !(-TEARS..1.0).contains(&m.vel.y) {
            return false;
        }
        let Some((edge, into)) = ledge(m.feet(), &solids.tall, ask.way, r) else { return false };
        if ask.sprint && ask.way.normalize_or_zero().dot(into) < STRAIGHT {
            return false;
        }
        // With the feet on the ground nobody hangs, and there must be room for the body.
        let feet = hung(edge, into, r);
        if !fits(&solids.tall, feet, HALF_HEIGHT) || solids.tall.clearance(feet + Vec3::Y * HALF_HEIGHT, Vec3::NEG_Y, 0.2) < 0.1 {
            return false;
        }
        // Through a door one wants in, and not up on the roof over it (note 176).
        if ask.flow.unders && !self.leapt {
            let middle = feet + Vec3::Y * HALF_HEIGHT;
            let drop = solids.tall.clearance(middle, Vec3::NEG_Y, 1.3);
            if drop < 1.3 && solids.tall.clearance(middle - Vec3::Y * (drop - 0.2), into, 1.0) > 0.95 {
                return false;
            }
        }
        // Nor does anybody hold on where there is no way up: they would only hang there (note 173).
        if self.no_way.1 > 0.0 && self.no_way.0.distance(edge) < 0.5 {
            return false;
        }
        if !leads_up(edge, into, solids, r) {
            self.no_way = (edge, 0.33);
            return false;
        }
        // Whoever comes at a run and wants on does not hang there first.
        let (fast, on) = (self.had.dot(into), ask.way.dot(into));
        if ask.sprint && ask.flow.hands && fast >= r.slide_from && on > STRAIGHT && let Some((by, to, _)) = pulls_up(m.feet(), edge, into, &solids.low) {
            let then = ask.way.normalize() * fast * r.catch_keeps;
            m.crouch();
            (self.doing, self.bent, self.springs) = (Doing::Over { from: m.feet(), by, to, done: 0.0, takes: r.catch, then, edge, past: false, quick: true }, true, ask.jump);
            (self.early, self.last_wall, self.caught, self.leapt) = (None, None, None, false);
            return true;
        }
        (self.doing, self.early) = (Doing::Hangs { edge, into, long: 0.0 }, None);
        (self.last_wall, self.caught, self.leapt) = (None, None, false);
        m.vel = Vec3::ZERO;
        true
    }

    fn hang(&mut self, m: &mut Motion, solids: &Both, ask: Ask, (edge, into, long): (Vec3, Vec3, f32), r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        // Right is right along the edge, wherever one looks; then it is neither up nor away from the wall.
        let aside = sideways(ask.way, ask.keys, into);
        let ahead = if aside.is_some() && ask.keys.y == 0.0 { 0.0 } else { ask.way.dot(into) };
        let lets_go = |moves: &mut Self| (moves.doing, moves.let_go) = (Doing::Nothing, 0.0);
        if m.feet().distance(hung(edge, into, r)) > ELSEWHERE {
            lets_go(self);
            return false;
        }
        (m.vel, m.ground) = (Vec3::ZERO, None);
        if ask.jump && ask.way.dot(into) < -0.3 {
            lets_go(self);
            m.vel = ask.way.normalize() * r.wall_off + Vec3::Y * r.wall_up;
            return false;
        }
        if ask.crouch || ahead < -0.5 && long > 0.25 {
            lets_go(self);
            return false;
        }
        // Something may stand there by now. Then Space lets go as well, and after a moment one does by oneself.
        // Not where there is a way up further along: a look that way twice a second is enough.
        let looks = long >= GIVES_UP && (long * 2.0).floor() > ((long - secs) * 2.0).floor();
        if ask.jump && pulls_up(hung(edge, into, r), edge, into, &solids.low).is_none() || looks && !leads_up(edge, into, solids, r) {
            lets_go(self);
            return false;
        }
        // The body swings in under the hands, and does not jump there.
        let to = hung(edge, into, r) + Vec3::Y * HALF_HEIGHT;
        m.pos = m.pos.move_towards(to, (2.5 + 10.0 * m.pos.distance(to)) * secs);
        let there = m.pos.distance(to) < 0.05;
        if there && (ask.jump || ahead > 0.6 && long > GATHERS) {
            if let Some((by, to, on)) = pulls_up(m.feet(), edge, into, &solids.low) {
                let from = m.feet();
                m.crouch();
                (self.doing, self.bent) = (Doing::Over { from, by, to, done: 0.0, takes: r.pulls, then: into * on, edge, past: false, quick: false }, true);
                self.springs = false;
                return true;
            }
        }
        // Hand over hand along it, as far as it goes and there is room.
        let along = Vec3::Y.cross(into);
        let step = aside.unwrap_or(along * ask.way.dot(along)) * r.sidles * secs;
        let (mut edge, mut into) = (edge, into);
        if there && step.length() > 1e-4 {
            let feet = m.feet() + step;
            // As far as the hand reaches there must be an edge, not only under the middle.
            let reach = step.normalize() * 0.24;
            if let Some(next) = ledge(feet, &solids.tall, into, r).filter(|(at, _)| (at.y - edge.y).abs() < 0.12)
                && ledge(feet + reach, &solids.tall, into, r).is_some()
                && fits(&solids.tall, hung(next.0, next.1, r), HALF_HEIGHT)
            {
                (edge, into) = next;
            }
        }
        self.doing = Doing::Hangs { edge, into, long: long + secs };
        true
    }

    /// Between a post, a brace and a roof one can come to rest with no ground under the feet. After a moment one is put beside it: the
    /// nearest place with room for the body from where one falls or stands, and never through anything. Whether that happened.
    pub fn frees(&mut self, m: &mut Motion, solids: &Solids, dt: Duration) -> bool {
        if m.ground.is_some() || m.pos.distance(self.still.0) > STUCK.0 {
            self.still = (m.pos, 0.0);
            return false;
        }
        self.still.1 += dt.as_secs_f32();
        if self.still.1 < STUCK.1 {
            return false;
        }
        self.still.1 = 0.0;
        let Some(to) = solids.way_out(m.pos, m.half()) else { return false };
        (m.pos, m.vel, self.still.0) = (to, Vec3::ZERO, to);
        true
    }

    /// Whoever walks straight at a ladder, or off the floor above one, gets on it; a rope one jumps at.
    fn grips(&mut self, m: &mut Motion, solids: &Both, ask: Ask) -> bool {
        let Some(on) = ask.climb else { return false };
        if ask.crouch || m.low || self.wants > 0.0 || self.off_it < AGAIN || !(-TEARS..2.5).contains(&m.vel.y) {
            return false;
        }
        let feet = m.feet();
        let middle = on.at(m.pos.y);
        let off = (m.pos - middle).with_y(0.0);
        let out = if on.rope() { off.try_normalize().unwrap_or(-ask.way.normalize_or(Vec3::X)) } else { -on.into };
        let to = (middle + out * if on.rope() { BESIDE } else { BEFORE }).with_y(feet.y);
        if off.dot(out) < 0.0 || to.distance(feet) > GRABS || feet.y > on.top.y + 0.15 || m.pos.y + 0.8 < on.foot.y {
            return false;
        }
        // Ahead and towards it. Sideways or backwards against a ladder is only walking into it.
        let comes = ask.way.dot(-out) > MEANT && (on.rope() || ask.keys.y > 0.1);
        let holds = match (on.rope(), m.ground.is_some()) {
            // Who runs and jumps past a rope is not stopped by it, only who runs at it.
            (true, grounded) => !grounded && feet.y < on.top.y - 1.2 && (comes || !self.dropped && !ask.sprint),
            (false, true) => comes && feet.y < on.top.y - TOPMOST,
            // Off the floor above, backwards or ahead: nobody means to fall down beside a ladder. Who runs or jumps off does.
            (false, false) => comes || !self.dropped && !ask.sprint && self.aloft < STEPS_OFF && m.vel.y <= 0.0 && feet.y > on.top.y - TOPMOST,
        };
        if !holds || !fits(&solids.tall, feet.with_x(to.x).with_z(to.z), HALF_HEIGHT) {
            return false;
        }
        (self.doing, self.early) = (Doing::Climbs { on, out, waits: !on.rope() && !comes }, None);
        (self.last_wall, self.caught, self.leapt) = (None, None, false);
        // Out of the cannon or a portal: that flight ends here.
        (m.vel, m.ground, m.flung) = (Vec3::ZERO, None, false);
        true
    }

    /// Whoever jumps at a cable and goes its way holds on to it, and keeps their speed. Who only crosses under it does not.
    fn hooks(&mut self, m: &mut Motion, solids: &Both, ask: Ask, r: &MovesRecipe) -> bool {
        let Some(on) = ask.cable else { return false };
        if ask.crouch || m.low || m.ground.is_some() || self.wants > 0.0 || self.off_it < AGAIN {
            return false;
        }
        let hands = m.feet() + Vec3::Y * r.hands;
        let (far, along) = (on.nearest(hands), on.along());
        let off = on.at(far) - hands;
        let way = ask.way.dot(along.with_y(0.0).normalize_or_zero());
        if off.with_y(0.0).length() > HOOKS || !(-0.3..0.45).contains(&off.y) || way.abs() < MEANT {
            return false;
        }
        let left = if way > 0.0 { on.long() - far } else { far };
        if left < 2.0 * ENDS || !fits(&solids.tall, on.at(far) - Vec3::Y * r.hands, HALF_HEIGHT) {
            return false;
        }
        let fast = (m.vel.dot(along) * way.signum()).max(0.0) * way.signum();
        (self.doing, self.early) = (Doing::Glides { on, fast, long: 0.0 }, None);
        (self.last_wall, self.caught, self.leapt) = (None, None, false);
        (m.ground, m.flung) = (None, false);
        true
    }

    /// Along a cable. It gets faster downhill, and on the level as fast as a good run. Space goes off it with all the speed, Ctrl lets go,
    /// and so do the hands just before its end.
    fn glide(&mut self, m: &mut Motion, solids: &Both, mut ask: Ask, (fast, long): (f32, f32), r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        // The second Space of whoever jumped at it with two is no wish to leave.
        ask.jump &= long > GETS_HOLD;
        let lets_go = |moves: &mut Self| (moves.doing, moves.off_it) = (Doing::Nothing, 0.0);
        let hands = m.feet() + Vec3::Y * r.hands;
        let Some(on) = ask.cable.filter(|on| on.at(on.nearest(hands)).distance(hands) < ELSEWHERE) else {
            lets_go(self);
            return false;
        };
        let along = on.along();
        let way = if fast != 0.0 { fast.signum() } else if ask.way.dot(along) < 0.0 { -1.0 } else { 1.0 };
        let down = -along.y * way;
        let mut speed = fast.abs() + (down * m.limbs.gravity - r.zip_drag) * secs;
        if down > -0.02 && speed < r.zip_least {
            speed = (speed + r.grips * 0.25 * secs).min(r.zip_least);
        }
        speed = speed.min(r.most.max(fast.abs()));
        let goes = along * way * speed.max(0.0);
        let far = on.nearest(hands);
        let left = if way > 0.0 { on.long() - far } else { far };
        // Uphill until it is all gone, and then one drops.
        if ask.jump || ask.crouch || left < ENDS || speed <= 0.3 && down <= -0.02 {
            lets_go(self);
            // Off to the side one wants to go, or else to the right: straight up the cable would go through the body.
            let right = along.with_y(0.0).normalize_or_zero().cross(Vec3::Y) * way;
            let side = if ask.way.dot(right) < -0.05 { -right } else { right };
            // Too late to get past the gate's posts: then it is as at the end, on between them with all the speed, and no hop up into the beam.
            let past = ASIDE * (left + GATE) > CLEARS * goes.with_y(0.0).length();
            self.slung = ask.jump && past;
            m.vel = if self.slung { goes.with_y(r.wall_up + goes.y.max(0.0)) + side * ASIDE } else { goes };
            return false;
        }
        // The body swings in under the hands while it goes along.
        let swings = (hands - on.at(far)) * (-10.0 * secs).exp();
        let feet = on.at(far) + goes * secs + swings - Vec3::Y * r.hands;
        if !fits(&solids.tall, feet, HALF_HEIGHT) {
            lets_go(self);
            m.vel = goes * 0.3;
            return false;
        }
        m.pos = feet + Vec3::Y * HALF_HEIGHT;
        (m.vel, m.ground) = (goes, None);
        self.doing = Doing::Glides { on, fast: way * speed, long: long + secs };
        true
    }

    /// Whoever walked off the floor above goes on down for as long as they hold that key.
    /// Ahead is up and back is down. Ctrl lets go, Space goes off it; at a ladder's top ahead goes on to the floor there.
    fn climb(&mut self, m: &mut Motion, solids: &Both, ask: Ask, (out, waits): (Vec3, bool), r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        let feet = m.feet();
        let on = ask.climb.filter(|on| (on.at(m.pos.y) - m.pos).with_y(0.0).length() < ELSEWHERE && feet.y < on.top.y + ELSEWHERE && m.pos.y > on.foot.y - ELSEWHERE);
        let lets_go = |moves: &mut Self| (moves.doing, moves.off_it, moves.dropped) = (Doing::Nothing, 0.0, true);
        let Some(on) = on else {
            lets_go(self);
            return false;
        };
        (m.vel, m.ground) = (Vec3::ZERO, None);
        let out = if on.rope() { out } else { -on.into };
        let waits = waits && ask.keys.length() > 0.1 && ask.way.dot(-out) <= MEANT;
        let goes = if waits { -1.0 } else if ask.keys.y.abs() > 0.1 { ask.keys.y.clamp(-1.0, 1.0) } else { 0.0 };
        // Space on the way up a ladder is no wish to fall off it, unless one looks away from it.
        if ask.jump && (on.rope() || goes <= 0.0 || ask.way.dot(out) > 0.3) {
            let way = if ask.way.dot(out) > -0.3 && ask.way.length() > 0.3 || on.rope() && ask.way.length() > 0.3 { ask.way.normalize() } else { out };
            lets_go(self);
            m.vel = way * r.wall_off + Vec3::Y * r.wall_up * 0.8;
            return false;
        }
        let stands = solids.tall.clearance(m.pos, Vec3::NEG_Y, 0.2) < 0.06;
        if ask.crouch || goes <= 0.0 && stands {
            lets_go(self);
            return false;
        }
        // Round a rope with the keys to the sides.
        let round = Quat::from_rotation_y(if on.rope() { ask.keys.x * ROUND * secs } else { 0.0 }) * out;
        let pace = if on.rope() { r.rope } else { r.ladder } * if ask.sprint { 1.5 } else { 1.0 };
        // On a rope the hands hold on below its end, on a ladder at its foot above the ground.
        let (low, high) = if on.rope() { (on.foot.y - 1.0, on.top.y - r.hands) } else { (on.foot.y - 0.5, on.top.y - TOPMOST) };
        let wish = feet.y + goes * pace * secs;
        let y = if wish > high { high.max(feet.y - SETTLES * secs).min(feet.y.max(high)) } else { wish.max(low).min(feet.y + SETTLES * secs) };
        let place = |out: Vec3, y: f32| (on.at(y + HALF_HEIGHT) + out * if on.rope() { BESIDE } else { BEFORE }).with_y(y);
        let near = |to: Vec3| feet.with_y(to.y).move_towards(to, SETTLES * 0.5 * secs);
        // Where there is no room one stays: under a roof, and beside a wall.
        let free = |feet: &Vec3| fits(&solids.tall, *feet, HALF_HEIGHT);
        let to = [(round, y), (out, y), (out, feet.y)].into_iter().map(|(out, y)| (near(place(out, y)), out)).find(|(to, _)| free(to));
        let (to, out) = to.unwrap_or((feet, out));
        m.pos = to + Vec3::Y * HALF_HEIGHT;
        self.doing = Doing::Climbs { on, out, waits };
        if !on.rope() && goes > 0.0 && to.y > high - 0.02 && let Some(over) = off_top(&on, to, &solids.low, r) {
            m.crouch();
            (self.doing, self.bent, self.springs) = (over, true, false);
        }
        true
    }

    /// Along a wall. It carries for a while, less and less; a jump goes off it.
    fn along(&mut self, m: &mut Motion, solids: &Both, ask: Ask, (out, left): (Vec3, f32), r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        self.doing = Doing::Nothing;
        let flat = m.vel.with_y(0.0);
        let out = beside(m, &solids.tall, (flat - out * flat.dot(out)).normalize_or_zero(), HOLDS);
        let Some(out) = out.filter(|_| (ask.sprint || ask.flow.walls) && ask.air && left > 0.0) else { return false };
        let way = (flat - out * flat.dot(out)).normalize_or_zero();
        let speed = flat.length().max(flat.length().min(r.wall_speed) + 6.0 * secs).min(r.wall_speed.max(flat.length()));
        self.last_wall = Some(out);
        if ask.jump {
            // From wall to wall one gets faster, and not without end.
            let most = if ask.flow.keeps { (r.most.max(flat.length()).powi(2) - r.wall_off.powi(2)).max(0.0).sqrt() } else { f32::MAX };
            m.vel = way * speed.min(most) + out * r.wall_off + Vec3::Y * r.wall_up;
            self.off_wall = 0.0;
            return false;
        }
        // Whoever turns away or lets go falls, and Ctrl lets go for a slide.
        if ask.crouch || ask.way.dot(way) < 0.2 {
            return false;
        }
        let rise = (m.vel.y - r.wall_fall * secs).max(-4.0);
        let (pos, _) = solids.tall.slide(m.pos, way * speed - out * 1.5 + Vec3::Y * rise, dt, false);
        let got = (pos - m.pos).dot(way);
        (m.pos, m.ground) = (pos, None);
        m.vel = way * (got / secs).clamp(0.0, speed) + Vec3::Y * rise;
        // Something in the way, or the ground: from here on one walks or falls.
        if got > 0.5 * speed * secs && (rise > 0.0 || solids.tall.ground_below(pos, 0.08).is_none()) {
            self.doing = Doing::Along { out, left: left - secs };
        }
        true
    }

    fn slide(&mut self, m: &mut Motion, solids: &Both, ask: Ask, r: &MovesRecipe, dt: Duration) -> bool {
        let secs = dt.as_secs_f32();
        self.rested = 0.0;
        let mut flat = m.vel.with_y(0.0);
        self.shift_up |= !ask.sprint;
        if ask.flow.through && self.shift_up && ask.sprint && m.ground.is_some() && ask.way.dot(flat) > 0.0 && m.rise(&solids.low) {
            (self.doing, self.bent) = (Doing::Nothing, false);
            return false;
        }
        if ask.jump && m.ground.is_some() && m.rise(&solids.low) {
            (self.doing, self.bent) = (Doing::Nothing, false);
            motion::advance(m, &solids.tall, flat, true, dt);
            return true;
        }
        if ask.jump && ask.flow.leaps && ask.air && m.ground.is_none() && !self.leapt && m.rise(&solids.low) {
            (self.doing, self.bent) = (Doing::Nothing, false);
            self.leap(m, ask, r);
            return false;
        }
        if let Some(up) = m.ground {
            // How steeply it goes down that way: 0.26 at 15 degrees.
            let down = if ask.flow.slopes { up.with_y(0.0).dot(flat.normalize_or_zero()).max(0.0) } else { 0.0 };
            let drag = r.slide_drag * (1.0 - r.slide_eases * down).max(0.1);
            flat += up.with_y(0.0) * up.y * m.limbs.gravity * secs;
            let speed = flat.length();
            // Whoever is faster already is not held back, only not driven further.
            flat = flat.normalize_or_zero() * (speed - drag * secs).clamp(0.0, r.slide_most.max(m.vel.with_y(0.0).length()));
        }
        if ask.way.length() > 0.1 && flat.length() > 0.1 {
            // Backwards is no steering: that only brakes.
            let turn = flat.xz().angle_to(ask.way.xz());
            if turn.abs() < 2.0 {
                let turn = turn.clamp(-r.slide_steer * secs, r.slide_steer * secs);
                flat = Quat::from_rotation_y(-turn) * flat;
            } else {
                flat = flat.move_towards(Vec3::ZERO, 2.0 * r.slide_drag * secs);
            }
        }
        // At its own velocity: `advance` has nothing left to pull at.
        m.vel = flat.with_y(m.vel.y);
        motion::advance(m, &solids.low, flat, false, dt);
        if ask.crouch || m.vel.with_y(0.0).length() < r.slide_to {
            self.doing = Doing::Nothing;
            self.bent = !m.rise(&solids.low);
        }
        true
    }
}

/// A wall straight ahead that one can go up: which way it is, and how far off its face. Upright at all these heights over the soles, as
/// wide as the shoulders, and it does not give when pushed: no post, no thin trunk, no dome.
fn upright(m: &Motion, tall: &Solids, way: Vec3, far: f32, heights: &[f32]) -> Option<(Vec3, f32)> {
    let way = Dir3::new(way.with_y(0.0)).ok()?;
    let mut firm = tall.filter.clone();
    firm.mask = LayerMask(firm.mask.0 & !MOVABLE.0);
    let aside = way.cross(Vec3::Y) * 0.28;
    let meets = |from: Vec3| {
        let hit = tall.query.spatial_query.cast_ray(from.real(), way, (BODY_RADIUS + far).real(), true, &firm)?;
        let out = hit.normal.f32();
        (hit.distance > 0.0 && out.y.abs() < 0.25).then_some((-out.with_y(0.0).normalize_or_zero(), hit.distance.f32()))
    };
    let (into, off) = meets(m.feet() + Vec3::Y * 1.2)?;
    let all = heights.iter().all(|up| meets(m.feet() + Vec3::Y * *up).is_some_and(|w| w.0.dot(into) > 0.9 && (w.1 - off).abs() < 0.25));
    let wide = [aside, -aside].into_iter().all(|by| meets(m.feet() + Vec3::Y * 1.2 + by).is_some_and(|w| w.0.dot(into) > 0.9));
    (all && wide).then_some((into, off))
}

/// A wall beside whoever moves that way, no further off than that: which way it looks. Upright, higher than the body's
/// middle and long enough to run on, so no trunk and no post; and nothing that gives when pushed.
fn beside(m: &Motion, tall: &Solids, way: Vec3, far: f32) -> Option<Vec3> {
    let mut firm = tall.filter.clone();
    firm.mask = LayerMask(firm.mask.0 & !MOVABLE.0);
    let right = way.cross(Vec3::Y);
    [right, -right].into_iter().find_map(|side| {
        let side = Dir3::new(side).ok()?;
        let looks = |from: Vec3, far: f32| {
            let hit = tall.query.spatial_query.cast_ray(from.real(), side, (BODY_RADIUS + far).real(), true, &firm)?;
            let out = hit.normal.f32();
            (hit.distance > 0.0 && out.y.abs() < 0.3).then_some(out.with_y(0.0).normalize_or_zero())
        };
        let out = looks(m.feet() + Vec3::Y * 0.4, far)?;
        looks(m.feet() + Vec3::Y * 1.2, far + 0.15)?;
        looks(m.feet() + Vec3::Y * 0.8 + way * 0.7, far + 0.5)?;
        Some(out)
    })
}

/// From the top of a ladder on to the floor behind it, if there is one.
fn off_top(on: &Climb, feet: Vec3, low: &Solids, r: &MovesRecipe) -> Option<Doing> {
    let up = |far: f32| on.top + on.into * far + Vec3::Y * 0.04;
    let (by, to) = (up(-BEFORE), up(BODY_RADIUS + 0.15));
    let floor = low.query.spatial_query.cast_ray((to + Vec3::Y * 0.4).real(), Dir3::NEG_Y, 0.7, true, low.filter).filter(|h| h.distance > 0.01 && walkable(h.normal.f32()))?;
    let to = to.with_y(to.y + 0.44 - floor.distance.f32());
    let by = by.with_y(by.y.max(to.y));
    let clear = (0..=8).all(|i| fits(low, by.lerp(to, i as f32 / 8.0), LOW_HALF)) && fits(low, feet.lerp(by, 0.5), LOW_HALF);
    clear.then(|| Doing::Over { from: feet, by, to, done: 0.0, takes: r.pulls * 1.4, then: on.into * 1.5, edge: on.top, past: false, quick: false })
}

/// From there up over an edge that the hands hold: by where, and to where, if there is room for a low body all the way. And how fast one
/// goes on from there when nobody asks: on a bough not at all. A roof goes on rising behind its eaves, and one goes up along it.
fn pulls_up(from: Vec3, edge: Vec3, into: Vec3, low: &Solids) -> Option<(Vec3, Vec3, f32)> {
    const STEEPEST: f32 = 0.25;
    let up = |far: f32, rise: f32| (edge + into * far).with_y(edge.y + 0.04 + rise);
    let clear = |(by, to): &(Vec3, Vec3)| (0..=8).all(|i| fits(low, by.lerp(*to, i as f32 / 8.0), LOW_HALF)) && fits(low, from.lerp(*by, 0.5), LOW_HALF);
    let far = BODY_RADIUS + 0.1;
    if let Some((begins, ends, top)) = bough(edge, into, far, low) {
        // So far past its edge there is no bough any more, and one fell down behind it: on to its middle, or wherever on it there is room.
        let on_it = |share: f32| (up(-BODY_RADIUS - 0.04, top), up(begins + (ends - begins) * share, top));
        return [0.5, 0.25, 0.75].into_iter().map(on_it).find(clear).map(|(by, to)| (by, to, 0.0));
    }
    let over = up(far, STEEPEST);
    let top = low.query.spatial_query.cast_ray(over.real(), Dir3::NEG_Y, (STEEPEST + 0.04).real(), true, low.filter);
    let rise = top.filter(|h| h.distance > 0.01 && walkable(h.normal.f32())).map_or(0.0, |h| (STEEPEST + 0.04 - h.distance.f32()).max(0.0));
    Some((up(-BODY_RADIUS - 0.04, 0.0), up(far, rise))).filter(clear).map(|(by, to)| (by, to, 1.5))
}

/// Of a bough behind that edge which is narrower than `past`: where it begins and ends that way, and its highest there, over the edge.
fn bough(edge: Vec3, into: Vec3, past: f32, low: &Solids) -> Option<(f32, f32, f32)> {
    const STEP: f32 = 0.02;
    const OVER: f32 = 0.25;
    let only = low.filter.clone().with_mask(BOUGH);
    let high = |far: f32| {
        let hit = low.query.spatial_query.cast_ray((edge + into * far + Vec3::Y * OVER).real(), Dir3::NEG_Y, (2.0 * OVER).real(), true, &only)?;
        Some((far, OVER - hit.distance.f32()))
    };
    let all: Vec<_> = (0..=(past / STEP).round() as usize).map(|i| high(i as f32 * STEP)).collect();
    let from = all.iter().take(5).position(|h| h.is_some())?;
    let on: Vec<_> = all[from..].iter().map_while(|h| *h).collect();
    let top = on.iter().fold(f32::MIN, |most, h| most.max(h.1));
    // One that only passes below the edge of a rock is not what the hands hold.
    (from + on.len() < all.len() && top > -0.05).then(|| (on[0].0, on[on.len() - 1].0, top))
}

/// Hanging from an edge: which way along it, and how briskly, whoever presses right or left means. None without either key.
fn sideways(way: Vec3, keys: Vec2, into: Vec3) -> Option<Vec3> {
    if keys.x.abs() < 0.1 {
        return None;
    }
    // Right of the eye, out of where one wants to and the keys; and right as one sees it who faces the wall.
    let eyes_right = (way * keys.x + way.cross(Vec3::Y) * keys.y).normalize_or_zero();
    let right = into.cross(Vec3::Y);
    // Only with the back to the wall it is the other way round.
    Some(right * if eyes_right.dot(right) < -0.3 { -keys.x } else { keys.x }.clamp(-1.0, 1.0))
}

/// Whether whoever hangs there gets up at all: at that place, or hand over hand to one side, as round the boulder on the lap's second step.
fn leads_up(edge: Vec3, into: Vec3, solids: &Both, r: &MovesRecipe) -> bool {
    /// As far as anybody would go to see, in metres, and as closely as the hands ask on the way.
    const AS_FAR: f32 = 4.0;
    const EVERY: f32 = 0.24;
    let up = |edge: Vec3, into: Vec3| pulls_up(hung(edge, into, r), edge, into, &solids.low).is_some();
    up(edge, into)
        || [1.0, -1.0].into_iter().any(|side| {
            let mut at = (edge, into);
            (0..(AS_FAR / EVERY) as usize).any(|_| {
                let feet = hung(at.0, at.1, r) + Vec3::Y.cross(at.1) * side * EVERY;
                let next = ledge(feet, &solids.tall, at.1, r).filter(|n| (n.0.y - at.0.y).abs() < 0.12 && fits(&solids.tall, hung(n.0, n.1, r), HALF_HEIGHT));
                // Where it ends there is nothing more to see on this side.
                at = next.unwrap_or(at);
                next.is_some() && up(at.0, at.1)
            })
        })
}

/// Where the soles are of whoever hangs from there.
fn hung(edge: Vec3, into: Vec3, r: &MovesRecipe) -> Vec3 {
    edge - into * (BODY_RADIUS + 0.04) - Vec3::Y * r.hands
}

/// Whether a body half so high has room with its soles there.
fn fits(solids: &Solids, feet: Vec3, half: f32) -> bool {
    solids.query.spatial_query.shape_intersections(solids.shape, (feet + Vec3::Y * (half + 0.02)).real(), Quat::IDENTITY, solids.filter).is_empty()
}

/// An edge that way which the hands reach from there: a place on it, and which way its wall is. The wall is upright, the top nearly
/// level, and neither gives when pushed.
fn ledge(feet: Vec3, tall: &Solids, way: Vec3, r: &MovesRecipe) -> Option<(Vec3, Vec3)> {
    const LOWEST: f32 = 1.15;
    let way = way.with_y(0.0);
    if way.length() < 0.3 {
        return None;
    }
    let way = way.normalize();
    let mut firm = tall.filter.clone();
    firm.mask = LayerMask(firm.mask.0 & !MOVABLE.0);
    let ray = |from: Vec3, dir: Dir3, far: f32| tall.query.spatial_query.cast_ray(from.real(), dir, far.real(), true, &firm).filter(|h| h.distance > 0.01);
    let highest = r.hands + 0.12;
    let (out, top) = (0..=8).map(|i| BODY_RADIUS + 0.05 + i as f32 * 0.05).find_map(|out| {
        let hit = ray(feet + way * out + Vec3::Y * highest, Dir3::NEG_Y, highest - LOWEST)?;
        (hit.normal.f32().y > 0.8).then_some((out, highest - hit.distance.f32()))
    })?;
    let behind = ray(feet + way * (out + DEEP) + Vec3::Y * highest, Dir3::NEG_Y, highest - LOWEST)?;
    if (highest - behind.distance.f32() - top).abs() > 0.08 {
        return None;
    }
    let from = feet + Vec3::Y * (top - 0.10);
    let ahead = Dir3::new(way).ok()?;
    let face = ray(from, ahead, out + 0.1)?;
    // Thin boards may stand out over the beam that holds them: then the hands hold their edge, and are not in the wood.
    let lip = ray(from + Vec3::Y * 0.07, ahead, out + 0.1).map_or(face.distance.f32(), |h| h.distance.f32().min(face.distance.f32()));
    let normal = face.normal.f32();
    let into = -normal.with_y(0.0).normalize_or_zero();
    (normal.y.abs() < 0.35 && into.dot(way) > 0.6).then(|| ((from + way * lip).with_y(feet.y + top), into))
}

/// A sprinter keeps what a slide, a wall or a slope has given: in the air all of it, on the ground for a while. Gives the velocity to
/// wish for; where the speed is to stay as it is, the body has it at once, so that nothing is left to pull at.
pub fn carried(m: &mut Motion, moves: &Moves, ask: Ask, wish: Vec3, r: &MovesRecipe, dt: Duration) -> Vec3 {
    let (flat, level, secs) = (m.vel.with_y(0.0), wish.with_y(0.0), dt.as_secs_f32());
    let (speed, wanted) = (flat.length(), level.length());
    // Straight off a cable it goes to the side first, whatever key is still down: pulled ahead at once one would end at the gate's post.
    if moves.slung && moves.off_it < LEAVES && m.ground.is_none() && speed > 0.1 {
        return flat;
    }
    if !ask.sprint || wanted < 0.1 || speed < 0.1 {
        return wish;
    }
    let angle = flat.xz().angle_to(level.xz());
    let turned = |by: f32| Quat::from_rotation_y(-angle.clamp(-by * secs, by * secs)) * (flat / speed);
    let (way, speed) = if m.ground.is_some() {
        // Not where something else slows one down, such as water.
        if !ask.flow.keeps || m.low || speed <= wanted || flat.dot(level) <= 0.0 || wanted < 0.85 * r.run {
            return wish;
        }
        let goes = r.fades + SHEDS * (speed - r.most).max(0.0);
        (turned(m.limbs.grips / speed), (speed - goes * secs).clamp(wanted, r.slide_most.max(wanted)))
    } else if ask.flow.turns && !m.low && !m.flung && angle.abs() < ROUNDS && moves.off_wall.min(moves.off_it).min(moves.let_go) > LEAVES {
        // Up to a run one gets faster as well, by as much as one goes that way already.
        let gains = if speed < wanted { (r.steers * angle.cos().max(0.0) * secs).min(wanted - speed) } else { 0.0 };
        (turned(r.turns * (r.run / speed).min(1.0)), speed + gains)
    } else {
        return if flat.dot(level) > 0.0 && speed > wanted { level / wanted * speed } else { wish };
    };
    m.vel = (way * speed).with_y(m.vel.y);
    way * speed
}

/// How high the edge is that one goes over.
fn over_edge(over: &Doing) -> f32 {
    if let Doing::Over { edge, .. } = over { edge.y } else { f32::MAX }
}

/// Whether who is in the air runs into this before the feet are as high as it is.
fn hits(m: &Motion, over: &Doing) -> bool {
    let Doing::Over { edge, .. } = over else { return false };
    let (far, flat) = ((*edge - m.feet()).with_y(0.0), m.vel.with_y(0.0));
    let t = ((far.length() - BODY_RADIUS) / flat.dot(far.normalize_or_zero()).max(0.1)).max(0.0);
    m.feet().y + (m.vel.y - 0.5 * m.limbs.gravity * t) * t < edge.y
}

/// Something in the way that one can get over, or up on.
fn over(m: &Motion, had: Vec3, low: &Solids, way: Vec3, (least, high): (f32, f32), r: &MovesRecipe) -> Option<Doing> {
    let way = way.with_y(0.0);
    if way.length() < 0.3 {
        return None;
    }
    let way = way.normalize();
    let feet = m.feet();
    let space = &low.query.spatial_query;
    // What gives when pushed does not hold still for it.
    let mut firm = low.filter.clone();
    firm.mask = LayerMask(firm.mask.0 & !MOVABLE.0);
    let ray = |from: Vec3, dir: Dir3, far: f32| space.cast_ray(from.real(), dir, far.real(), true, &firm);
    let free = |feet: Vec3| space.shape_intersections(low.shape, (feet + Vec3::Y * (LOW_HALF + 0.02)).real(), Quat::IDENTITY, low.filter).is_empty();
    let along = Dir3::new(way).ok()?;

    let ahead = if m.ground.is_some() { r.ahead } else { r.ahead.min(0.8) };
    let steps = (ahead / 0.1) as usize;
    let (out, top) = (3..=steps).map(|i| i as f32 * 0.1).find_map(|out| {
        let hit = ray(feet + way * out + Vec3::Y * (high + 0.05), Dir3::NEG_Y, high + 0.05 - least)?;
        // It began inside: too high.
        (hit.distance.f32() > 0.01 && walkable(hit.normal.f32())).then_some((out, high + 0.05 - hit.distance.f32()))
    })?;
    // A hill rises too, and so do stairs: only what stands upright is in the way.
    let face = ray(feet + Vec3::Y * (top - 0.12).max(top * 0.5), along, out + 0.1);
    let foot = ray(feet + Vec3::Y * (top * 0.25), along, out + 0.1);
    if face.is_some_and(|f| walkable(f.normal.f32())) {
        return None;
    }
    let face = face.map_or(out - 0.05, |f| f.distance.f32());
    if foot.is_some_and(|f| walkable(f.normal.f32()) || f.distance.f32() < face - 0.35 * top.max(1.0)) {
        return None;
    }
    let top_at = |far: f32| (feet + way * far).with_y(feet.y + top + 0.04);
    // What is left of a wall, and not the next of some stairs: before it the ground is far below.
    if top < r.low && ray(top_at(face - 0.35), Dir3::NEG_Y, r.low + 0.04).is_some() {
        return None;
    }
    let grips = top_at(face) - Vec3::Y * 0.04;
    let by = top_at((face - BODY_RADIUS - 0.03).max(0.0));

    let speed = had.dot(way).max(0.0);
    let clear = |to: Vec3| {
        let parts = |a: Vec3, b: Vec3| (1..=(a.distance(b) / 0.2).ceil() as usize).map(move |i| a.move_towards(b, i as f32 * 0.2));
        parts(feet, by).chain(parts(by, to)).all(free)
    };
    // On a bough one stays, and comes to its middle: 40 cm past the edge there often is none any more, nor does a sprinter mean to go over it.
    let mut only = firm.clone();
    only.mask = LayerMask(only.mask.0 & BOUGH.0);
    let on_wood = (0..5).any(|i| space.cast_ray((top_at(face + i as f32 * 0.02) + Vec3::Y * 0.2).real(), Dir3::NEG_Y, 0.3, true, &only).is_some());
    if let Some((begins, ends, rise)) = bough(grips, way, BODY_RADIUS + 0.1, low) {
        let (by, takes) = (by + Vec3::Y * rise.max(0.0), r.climb + r.climb_more * top);
        let clear = |to: &Vec3| {
            let parts = |a: Vec3, b: Vec3| (1..=(a.distance(b) / 0.2).ceil() as usize).map(move |i| a.move_towards(b, i as f32 * 0.2));
            parts(feet, by).chain(parts(by, *to)).all(free)
        };
        let to = [0.5, 0.25, 0.75].into_iter().map(|share| top_at(face + begins + (ends - begins) * share) + Vec3::Y * rise).find(clear)?;
        return Some(Doing::Over { from: feet, by, to, done: 0.0, takes, then: Vec3::ZERO, edge: grips, past: false, quick: false });
    }
    // Past it, with room to come down there?
    let past = top_at(face + r.thin + BODY_RADIUS + 0.05);
    let drops = |far: f32| ray(top_at(far) + Vec3::Y * 0.05, Dir3::NEG_Y, 0.45).is_none();
    if top <= r.vault && !on_wood && drops(face + r.thin) && drops(face + r.thin + BODY_RADIUS) && clear(past) {
        // As soon as the body is past the far edge, and not later.
        let edge = (1..).map(|i| face + i as f32 * 0.05).take_while(|f| *f < face + r.thin).find(|f| drops(*f)).unwrap_or(face + r.thin);
        let to = top_at(edge + BODY_RADIUS + 0.05);
        let speed = speed.max(4.5);
        return Some(Doing::Over { from: feet, by, to, done: 0.0, takes: (feet.distance(by) + by.distance(to)) / speed / 1.1, then: way * speed - Vec3::Y * DOWN, edge: grips, past: true, quick: false });
    }
    let to = top_at(face + BODY_RADIUS + 0.1);
    clear(to).then(|| Doing::Over { from: feet, by, to, done: 0.0, takes: r.climb + r.climb_more * top, then: if on_wood { Vec3::ZERO } else { way * speed * r.climb_keeps }, edge: grips, past: false, quick: false })
}

#[cfg(test)]
mod tests {
    use super::super::motion::tests::{TICK, block, ramp, world};
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    const RUN: f32 = 8.4;

    /// Some seconds at a run towards +X; `keys` says in each tick which of jump and crouch goes down.
    fn run(app: &mut App, feet: Vec3, seconds: f32, sprint: bool, keys: impl Fn(&Motion, usize) -> (bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        leap(app, feet, seconds, sprint, false, keys)
    }

    /// The same, where walls and air carry one too.
    fn leap(app: &mut App, feet: Vec3, seconds: f32, sprint: bool, air: bool, keys: impl Fn(&Motion, usize) -> (bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        steered(app, feet, seconds, sprint, air, move |m, _, i| {
            let (jump, crouch) = keys(m, i);
            (Vec3::X, jump, crouch)
        })
    }

    /// The same, for whoever looks where they go: which way, jump and crouch.
    fn steered(app: &mut App, feet: Vec3, seconds: f32, sprint: bool, air: bool, keys: impl Fn(&Motion, &Moves, usize) -> (Vec3, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        timed(app, feet, seconds, (sprint, air, false), keys)
    }

    /// The same, and whether Space is forgiven a moment.
    fn timed(app: &mut App, feet: Vec3, seconds: f32, how: (bool, bool, bool), keys: impl Fn(&Motion, &Moves, usize) -> (Vec3, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        flows(app, feet, seconds, how, FLOWS, keys)
    }

    const FLOWS: Flow = Flow { keeps: true, turns: true, leaps: true, unders: false, hands: true, slopes: true, walls: true, rims: true, through: true, scales: false };

    /// The same, with these switches.
    fn flows(app: &mut App, feet: Vec3, seconds: f32, how: (bool, bool, bool), flow: Flow, keys: impl Fn(&Motion, &Moves, usize) -> (Vec3, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        held(app, feet, seconds, how, usize::MAX, flow, keys)
    }

    /// The same, with Shift held for so many ticks.
    fn held(app: &mut App, feet: Vec3, seconds: f32, (sprint, air, kind): (bool, bool, bool), shift: usize, flow: Flow, keys: impl Fn(&Motion, &Moves, usize) -> (Vec3, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let (mut m, mut moves, r) = (Motion::standing_at(feet), Moves::default(), MovesRecipe::default());
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                m.vel = if sprint { Vec3::X * RUN } else { Vec3::X * 4.6 };
                (0..(seconds / TICK.as_secs_f32()) as usize)
                    .map(|i| {
                        let (way, jump, crouch) = keys(&m, &moves, i);
                        let sprint = sprint && i < shift;
                        let jump = if kind { moves.press(&mut m, &both, jump, None, &r, TICK) } else { jump };
                        let ask = Ask { way, sprint, jump, crouch, air, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow };
                        if !moves.advance(&mut m, &both, ask, &r, TICK) {
                            let wish = way * if m.low { 2.0 } else if sprint { RUN } else { 4.6 };
                            let wish = carried(&mut m, &moves, ask, wish, &r, TICK);
                            let solids = if m.low { &both.low } else { &both.tall };
                            motion::advance(&mut m, solids, wish, jump, TICK);
                        }
                        (m, moves)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    fn wall(high: f32, long: f32) -> (Collider, Transform) {
        block(Vec3::new(long, high, 6.0), Vec3::new(long / 2.0, high / 2.0, 0.0))
    }

    /// A slide from a full run, how far and how long; a jump on the spot, how high and how long.
    fn measured(r: MovesRecipe) -> [f32; 4] {
        let mut app = world([block(Vec3::new(200.0, 1.0, 20.0), Vec3::new(0.0, -0.5, 0.0))]);
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let stands = || {
                    let mut m = Motion::standing_at(Vec3::new(-50.0, 0.0, 0.0));
                    m.limbs = r.limbs();
                    (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                    (m, Moves::default())
                };
                let (mut m, mut moves) = stands();
                let (from, mut ticks) = (m.pos.x, 0);
                m.vel = Vec3::X * r.run;
                let ask = Ask { way: Vec3::X, sprint: true, jump: false, crouch: false, air: true, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
                while moves.advance(&mut m, &both, Ask { crouch: ticks == 0, ..ask }, &r, TICK) && moves.sliding() && ticks < 2000 {
                    ticks += 1;
                }
                let far = m.pos.x - from;
                let (mut up, _) = stands();
                let (low, mut high, mut long) = (up.pos.y, 0.0_f32, 0);
                while long == 0 || (up.ground.is_none() && long < 2000) {
                    motion::advance(&mut up, &both.tall, Vec3::ZERO, long == 0, TICK);
                    (high, long) = (high.max(up.pos.y - low), long + 1);
                }
                [far, ticks as f32 * TICK.as_secs_f32(), high, long as f32 * TICK.as_secs_f32()]
            })
            .unwrap()
    }

    #[test]
    fn what_is_moved_on_the_page_reaches_the_body_as_the_page_says() {
        use super::super::movement::{Movement, leap, slide};
        let mut page = Movement::default();
        let usual = measured(page.now());
        for (name, to) in [("slide_drag", 8.0), ("slide_push", 0.0), ("jump", 7.6), ("gravity", 20.0)] {
            let before = measured(page.now());
            page.put(name, to, 0.0);
            assert_ne!(before, measured(page.now()), "{name}");
        }
        let moved = measured(page.now());
        assert!(moved[0] < 0.6 * usual[0], "{usual:?} {moved:?}");
        for (r, was) in [(MovesRecipe::default(), usual), (page.now(), moved)] {
            let ((far, slides), (high, flies)) = (slide(&r), leap(&r));
            for (says, is, off) in [(far, was[0], 0.1), (slides, was[1], 0.1), (high, was[2], 0.1), (flies, was[3], 0.1)] {
                assert!((says - is).abs() < off * is, "the page says {says}, it is {is}: {was:?}");
            }
        }
    }

    #[test]
    fn a_slide_keeps_its_speed_for_a_while_and_then_one_runs_on() {
        let path = run(&mut world([]), Vec3::X * -15.0, 3.0, true, |_, i| (false, i == 0));
        assert!(path[0].1.sliding() && path[0].0.low);
        let half = path[32].0;
        assert!(half.vel.length() > RUN - 0.2 && half.low, "{half:?}");
        let ends = path.iter().position(|(_, s)| !s.sliding()).unwrap() as f32 * TICK.as_secs_f32();
        assert!((1.5..2.8).contains(&ends), "it lasted {ends} s");
        let end = path.last().unwrap().0;
        assert!(!end.low && end.vel.length() > RUN - 0.1, "{end:?}");
        assert!(path.iter().all(|(m, _)| m.feet().y.abs() < 0.05));
    }

    #[test]
    fn downhill_it_gains_and_uphill_it_loses() {
        let speed_after = |degrees: f32, from: Vec3| run(&mut world([ramp(degrees)]), from, 0.7, true, |_, i| (false, i == 0)).last().unwrap().0.vel.with_y(0.0).length();
        // The ramp rises towards +X; turned round it falls that way.
        let down = {
            let turn = Quat::from_rotation_z(-20f32.to_radians());
            let slope = (Collider::cuboid(30.0, 1.0, 6.0), Transform::from_translation(turn * Vec3::new(0.0, -0.5, 0.0) + Vec3::Y * 8.0).with_rotation(turn));
            let feet = turn * Vec3::X * -12.0 + Vec3::Y * 8.05;
            run(&mut world([slope]), feet, 1.0, true, |_, i| (false, i == 0)).last().unwrap().0
        };
        assert!(down.low && down.vel.with_y(0.0).length() > RUN + 2.5, "{down:?}");
        assert!(speed_after(20.0, Vec3::X * 1.0 + Vec3::Y * 0.45) < RUN - 1.0);
    }

    #[test]
    fn a_jump_out_of_a_slide_carries_on() {
        let path = run(&mut world([]), Vec3::X * -15.0, 0.6, true, |_, i| (i == 15, i == 0));
        let air = path[30].0;
        assert!(air.ground.is_none() && !air.low && air.vel.with_y(0.0).length() > RUN + 0.5, "{air:?}");
    }

    #[test]
    fn hopping_from_slide_to_slide_does_not_go_on_for_ever_faster() {
        let path = run(&mut world([]), Vec3::X * -18.0, 3.6, true, |m, i| (m.low && i % 8 == 0, m.ground.is_some() && !m.low));
        let most = path.iter().fold(0.0f32, |most, (m, _)| most.max(m.vel.with_y(0.0).length()));
        assert!(most < RUN + 3.5, "{most}");
    }

    #[test]
    fn under_a_beam_one_stays_low_until_there_is_room() {
        let beam = block(Vec3::new(9.0, 0.4, 6.0), Vec3::new(4.5, 1.4, 0.0));
        let path = run(&mut world([beam]), Vec3::X * -3.0, 6.0, true, |_, i| (false, i == 0));
        assert!(path.iter().filter(|(m, _)| (0.0..9.0).contains(&m.pos.x)).all(|(m, _)| m.low));
        let end = path.last().unwrap().0;
        assert!(end.pos.x > 9.3 && !end.low, "{end:?}");
    }

    #[test]
    fn over_a_low_wall_without_losing_speed() {
        for high in [0.7, 1.0, 1.25] {
            let path = run(&mut world([wall(high, 0.3)]), Vec3::X * -4.0, 1.4, true, |m, _| (m.pos.x > -1.3 && m.pos.x < 0.0 && m.ground.is_some(), false));
            let end = path.last().unwrap().0;
            assert!(end.pos.x > 3.0 && !end.low && end.feet().y < 0.05, "{high}: {end:?}");
            let most = path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
            assert!((high..high + 0.15).contains(&most), "{high}: {most}");
            // No leap from one tick to the next.
            assert!(path.windows(2).all(|p| p[0].0.feet().distance(p[1].0.feet()) < 0.35), "{high}");
        }
    }

    /// However early the jump before it comes: nobody hangs in the air at a trunk (1 January, 8.4 to 2.1 m/s at the first one of the lap).
    #[test]
    fn a_jump_too_early_for_the_hands_does_not_end_at_the_wall() {
        for (high, long) in [(0.7, 0.3), (0.9, 0.44), (1.25, 0.3), (1.2, 6.0)] {
            for from in (6..20).map(|i| i as f32 * 0.2) {
                let goes = |hands: bool| {
                    let path = flows(&mut world([wall(high, long)]), Vec3::X * -7.0, 1.7, (true, true, true), Flow { hands, ..FLOWS }, move |m, _, _| (Vec3::X, m.pos.x > -from && m.pos.x < 0.0 && m.ground.is_some(), false));
                    path.iter().map(|(m, _)| m).filter(|m| (-from..1.5).contains(&m.pos.x)).map(level).fold(f32::MAX, f32::min)
                };
                assert!(goes(true) > 6.0, "{high} m, {long} long, jumped {from:.1} m before it: down to {} m/s, and {} with the switch off", goes(true), goes(false));
            }
        }
    }

    /// Jumping up some stairs at a run one lands on them, and does not climb over every step.
    #[test]
    fn stairs_met_in_the_air_are_still_no_walls() {
        let steps = (0..12).map(|i| block(Vec3::new(0.3, 0.17 * (i + 1) as f32, 6.0), Vec3::new(0.15 + 0.3 * i as f32, 0.085 * (i + 1) as f32, 0.0)));
        let mut app = world(steps.collect::<Vec<_>>());
        for from in (0..12).map(|i| i as f32 * 0.25) {
            let path = flows(&mut app, Vec3::X * -6.0, 1.2, (true, true, true), FLOWS, move |m, _, _| (Vec3::X, m.pos.x > -from && m.ground.is_some(), false));
            assert!(path.iter().all(|(_, s)| s.over().is_none()), "jumped {from:.2} m before them");
        }
    }

    /// Up on a deck at a slant, as off the wall before it, and on with the speed one came with (10.4 to 3.2 m/s, 1 January).
    #[test]
    fn at_a_slant_up_on_a_deck_the_speed_goes_on() {
        let slant = Vec3::new(0.64, 0.0, 0.77).normalize();
        let path = flows(&mut world([wall(1.25, 6.0)]), Vec3::new(-5.0, 0.0, -5.0), 1.8, (true, true, true), FLOWS, move |m, _, _| {
            (if m.pos.x < -1.3 { slant } else { Vec3::X }, m.pos.x > -1.2 && m.pos.x < 0.0 && m.ground.is_some(), false)
        });
        let on: Vec<_> = path.iter().filter(|(m, _)| (0.3..2.0).contains(&m.pos.x)).map(|(m, _)| (level(m), m.feet().y)).collect();
        assert!(!on.is_empty() && on.iter().all(|(fast, high)| *fast > 6.5 && *high > 1.2), "{on:?}");
    }

    #[test]
    fn up_on_to_a_wall_that_a_jump_alone_does_not_clear() {
        for (high, gets_up) in [(1.2, true), (2.0, true), (2.7, true), (3.6, false)] {
            let path = run(&mut world([wall(high, 6.0)]), Vec3::X * -3.0, 2.0, true, |m, _| (m.pos.x > -1.2 && m.ground.is_some() && m.feet().y < 0.1, false));
            let up = path.iter().any(|(m, _)| m.ground.is_some() && (m.feet().y - high).abs() < 0.05 && !m.low);
            assert_eq!(up, gets_up, "{high}: {:?}", path.last());
        }
    }

    #[test]
    fn whoever_walks_against_an_edge_out_of_reach_of_the_feet_hangs_from_it_and_gets_up() {
        let path = steered(&mut world([wall(2.6, 6.0)]), Vec3::X * -1.6, 3.5, false, false, |m, _, _| (if m.pos.x < 1.0 { Vec3::X } else { Vec3::ZERO }, m.pos.x > -0.8 && m.ground.is_some() && m.feet().y < 0.1, false));
        let hangs: Vec<_> = path.iter().filter(|(_, s)| s.hanging()).collect();
        assert!(hangs.len() > 20, "{} ticks, {:?}", hangs.len(), path.last());
        assert!(hangs.iter().skip(20).all(|(m, _)| (m.feet().y - 0.6).abs() < 0.03 && (m.pos.x + BODY_RADIUS + 0.04).abs() < 0.03), "{:?}", hangs.last());
        assert!(path.windows(2).all(|p| p[0].0.feet().distance(p[1].0.feet()) < 0.2), "it jumped");
        let end = path.last().unwrap().0;
        assert!(end.ground.is_some() && !end.low && (end.feet().y - 2.6).abs() < 0.05, "{end:?}");
    }

    /// Filmed on 2 January: 8 of 8 who pulled themselves up on to a bough fell down behind it.
    #[test]
    fn whoever_pulls_up_on_to_a_bough_stands_on_it_however_thin() {
        // Narrower than the hands want (`DEEP`) nobody hangs from it.
        for wide in [0.2, 0.25, 0.3, 0.39, 0.6] {
            let mut app = world([]);
            app.world_mut().spawn((RigidBody::Static, Collider::cuboid(wide, 0.3, 6.0), Transform::from_xyz(wide / 2.0, 3.85, 0.0), CollisionLayers::new(BOUGH, LayerMask::ALL)));
            (0..5).for_each(|_| app.update());
            // The key goes up as soon as one is on the way, and stays up.
            let up = std::sync::atomic::AtomicBool::new(false);
            let path = steered(&mut app, Vec3::new(-0.45, 3.4, 0.0), 5.0, false, false, move |m, _, _| {
                let up = up.fetch_or(m.low, std::sync::atomic::Ordering::Relaxed) || m.low;
                (if up { Vec3::ZERO } else { Vec3::X }, false, false)
            });
            assert!(path.iter().any(|(_, s)| s.hanging()), "{wide}: never hung: {:?}", path.last());
            let end = path.last().unwrap().0;
            assert!(end.ground.is_some() && !end.low && (end.feet().y - 4.0).abs() < 0.06 && (-0.1..wide + 0.1).contains(&end.pos.x), "{wide}: {:.2?}", path.iter().step_by(8).map(|(m, _)| m.feet()).collect::<Vec<_>>());
        }
    }

    /// At a sprint it is another way up than from hanging, and 8 of 8 went on falling.
    #[test]
    fn a_sprinter_comes_to_stand_on_a_bough_too() {
        for wide in [0.12, 0.2, 0.3, 0.6] {
            for from in [3.4, 2.8, 2.4] {
                let mut app = world([]);
                app.world_mut().spawn((RigidBody::Static, Collider::cuboid(wide, 0.3, 6.0), Transform::from_xyz(wide / 2.0, 3.85, 0.0), CollisionLayers::new(BOUGH, LayerMask::ALL)));
                (0..5).for_each(|_| app.update());
                let up = std::sync::atomic::AtomicBool::new(false);
                let path = steered(&mut app, Vec3::new(-1.2, from, 0.0), 4.0, true, true, move |m, _, _| {
                    let up = up.fetch_or(m.low, std::sync::atomic::Ordering::Relaxed) || m.low;
                    (if up { Vec3::ZERO } else { Vec3::X }, false, false)
                });
                let end = path.last().unwrap().0;
                assert!(end.ground.is_some() && !end.low && (end.feet().y - 4.0).abs() < 0.06 && (-0.1..wide + 0.1).contains(&end.pos.x), "{wide} from {from}: {:.2?}", path.iter().step_by(8).map(|(m, _)| m.feet()).collect::<Vec<_>>());
            }
        }
    }

    /// The same pace along an edge however much aslant one looks at it (note 172).
    #[test]
    fn right_is_right_along_an_edge() {
        let into = Vec3::X;
        for turned in -18..=18 {
            let ahead = Quat::from_rotation_y((turned as f32 * 10.0).to_radians()) * into;
            for keys in [Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 0.0), Vec2::new(1.0, -1.0)] {
                let way = (ahead * keys.y + ahead.cross(Vec3::Y) * keys.x).normalize();
                let goes = sideways(way, keys, into).unwrap();
                assert!((goes.length() - 1.0).abs() < 1e-3 && goes.dot(into).abs() < 1e-3);
                let faces = (turned as f32 * 10.0).abs() <= 90.0;
                let back = (turned as f32 * 10.0).abs() >= 120.0;
                assert!(!faces || goes.z * keys.x > 0.9, "{turned} {keys}: {goes}");
                assert!(!back || goes.z * keys.x < -0.9, "{turned} {keys}: {goes}");
            }
            assert!(sideways(ahead, Vec2::Y, into).is_none());
        }
    }

    /// Claude-5's find: from wall to wall one must not get higher than one wall lets one.
    #[test]
    fn no_row_of_walls_is_gone_up_further_than_one() {
        let tower = |far: f32| (Collider::cylinder(far, 20.0), Transform::from_xyz(far, 10.0, 0.0));
        let wall = || block(Vec3::new(3.0, 20.0, 12.0), Vec3::new(1.5, 10.0, 0.0));
        let corner = vec![wall(), block(Vec3::new(12.0, 20.0, 3.0), Vec3::new(-6.0, 10.0, 2.5))];
        let facing = vec![wall(), block(Vec3::new(3.0, 20.0, 12.0), Vec3::new(-4.1, 10.0, 0.0))];
        for (what, solids, other) in [("a corner", corner, Vec3::Z), ("two walls", facing, Vec3::NEG_X), ("a tower", vec![tower(3.0)], Vec3::ZERO)] {
            for every in [7, 20, 35] {
                let path = flows(&mut world(solids.clone()), Vec3::X * -1.2, 8.0, (true, true, true), Flow { scales: true, ..FLOWS }, move |m, _, i| {
                    let round = (Vec3::new(3.0, 0.0, 0.0) - m.pos).with_y(0.0).normalize_or(Vec3::X);
                    let way = if other == Vec3::ZERO { (round + round.cross(Vec3::Y) * 0.5).normalize() } else if (i / every) % 2 == 0 { Vec3::X } else { other };
                    (way, i % every == 0, false)
                });
                let high = path.iter().filter(|(_, s)| s.scaling().is_some()).map(|(m, _)| m.feet().y).fold(0.0, f32::max);
                assert!(high < 2.35, "{what}, every {every}: {high}");
            }
        }
    }

    /// The owner's wall (note 172): 4 m up to an edge with the boulder close behind it, from the grass below the steps.
    #[test]
    fn a_climb_ends_hanging_where_the_way_up_is_further_along() {
        let solids = [block(Vec3::new(3.0, 4.0, 10.0), Vec3::new(1.5, 2.0, 0.0)), block(Vec3::new(1.15, 1.3, 3.0), Vec3::new(0.92, 4.65, 0.0))];
        let path = flows(&mut world(solids), Vec3::X * -2.5, 7.0, (true, true, true), Flow { scales: true, ..FLOWS }, |m, s, i| {
            let way = if s.hanging() && m.pos.z < 2.0 { Vec3::Z } else { Vec3::X };
            (if m.ground.is_some() && m.feet().y > 3.0 { Vec3::ZERO } else { way }, i > 5 && m.pos.x > -1.3 && m.ground.is_some() && m.feet().y < 0.5, false)
        });
        assert!(path.iter().any(|(_, s)| s.scaling().is_some()) && path.iter().any(|(_, s)| s.hanging()), "{:?}", path.last());
        assert!(path.iter().any(|(m, _)| m.ground.is_some() && m.feet().y > 3.95), "{:?}", path.last());
    }

    /// The lap's second step: a boulder stands close behind the edge, and one gets up only to the right of it.
    #[test]
    fn a_boulder_behind_the_edge_is_gone_round_hand_over_hand() {
        let run = |boulder: f32, aside: bool| {
            let solids = [wall(2.6, 6.0), block(Vec3::new(1.15, 1.3, 2.0 * boulder), Vec3::new(0.92, 3.25, 0.0))];
            steered(&mut world(solids), Vec3::X * -1.6, 7.0, false, false, move |m, s, _| {
                let way = if s.hanging() && aside && m.pos.z < boulder + 0.6 { Vec3::Z } else { Vec3::X };
                (if m.ground.is_some() && m.feet().y > 2.0 { Vec3::ZERO } else { way }, m.pos.x > -0.8 && m.ground.is_some() && m.feet().y < 0.1, false)
            })
        };
        let path = run(1.2, true);
        assert!(path.iter().any(|(m, _)| m.ground.is_some() && m.feet().y > 2.55), "{:?}", path.last());
        // Straight on one stays on the edge, and does not get through the stone.
        let path = run(1.2, false);
        assert!(path.iter().filter(|(_, s)| s.hanging()).count() > 250 && path.iter().all(|(m, _)| m.ground.is_none() || m.feet().y < 0.1), "{:?}", path.last());
        // From one end to the other there is no way up: then nobody holds on.
        assert!(run(3.2, true).iter().all(|(_, s)| !s.hanging()));
    }

    #[test]
    fn from_an_edge_one_lets_go_goes_along_it_and_pushes_off() {
        let far = |after: fn(usize) -> (Vec3, bool, bool)| {
            let path = steered(&mut world([wall(4.0, 6.0)]), Vec3::new(-0.45, 3.4, 0.0), 4.0, false, false, move |_, s, i| {
                let hung = if let Doing::Hangs { long, .. } = s.doing { (long * 64.0) as usize } else { 0 };
                if s.let_go < 10.0 || hung > 20 { after(i) } else if hung == 0 { (Vec3::X, false, false) } else { (Vec3::ZERO, false, false) }
            });
            assert!(path.iter().any(|(_, s)| s.hanging()), "never hung: {:?}", path.last());
            path
        };
        let lets = far(|_| (Vec3::ZERO, false, true));
        assert!(lets.last().unwrap().0.feet().y < 0.05);
        // The wall ends 3 m to the side: there it is over.
        let aside = far(|_| (Vec3::Z, false, false)).last().copied().unwrap();
        assert!(aside.1.hanging() && (1.5..2.9).contains(&aside.0.pos.z), "{:?}", aside.0);
        let off = far(|_| (Vec3::NEG_X, true, false));
        assert!(off.iter().any(|(m, _)| m.pos.x < -2.0 && m.feet().y > 1.0), "{:?}", off.last());
    }

    #[test]
    fn nobody_hangs_from_a_slope_or_with_the_feet_on_the_ground() {
        for solid in [wall(1.8, 6.0), ramp(35.0)] {
            let path = steered(&mut world([solid]), Vec3::X * -1.6, 3.0, false, false, |m, _, _| (Vec3::X, m.ground.is_some(), false));
            assert!(path.iter().all(|(_, s)| !s.hanging()));
        }
    }

    #[test]
    fn nobody_reaches_for_an_edge_from_a_threshold_or_for_the_trim_of_a_door() {
        // Put down a hand over the floor, before a shelf that the hands would reach.
        let path = steered(&mut world([wall(2.1, 6.0)]), Vec3::new(-0.6, 0.25, 0.0), 2.0, false, false, |_, _, _| (Vec3::X, false, false));
        assert!(path.iter().all(|(m, s)| !s.hanging() && m.feet().y < 0.3), "{:?}", path.last());
        // A board 4 cm thick on a high wall; one jumps at it.
        let board = block(Vec3::new(0.04, 0.12, 6.0), Vec3::new(-0.02, 2.54, 0.0));
        let path = steered(&mut world([wall(4.0, 6.0), board]), Vec3::X * -1.2, 2.0, false, false, |m, _, _| (Vec3::X, m.ground.is_some(), false));
        assert!(path.iter().all(|(_, s)| !s.hanging()));
    }

    /// A shed's roof that rises by 17 degrees behind its eaves, as at the smithy; the post stands behind them.
    fn eaves(front: f32) -> [(Collider, Transform); 2] {
        let roof = [(0.0, front), (0.0, front - 0.14), (3.0, front + 0.92), (3.0, front + 0.78)];
        let corners: Vec<_> = roof.iter().flat_map(|(x, y)| [-3.0, 3.0].map(|z| Vec3::new(*x, *y, z).real())).collect();
        [(Collider::convex_hull(&corners).unwrap(), Transform::IDENTITY), block(Vec3::new(0.2, 2.6, 0.2), Vec3::new(0.55, 1.3, 0.0))]
    }

    /// Note 173: under the eaves of the smithy the owner hung by one hand, and Space did nothing.
    #[test]
    fn up_over_the_eaves_of_a_roof_and_nobody_stays_hanging_there() {
        for front in [2.6, 2.7, 2.82, 3.0] {
            let mut up = 0;
            for from in [-1.0, -0.9, -0.8] {
                // Stands still before the eaves, jumps, and only then goes towards them. Whoever runs may as well pass beneath.
                let path = steered(&mut world(eaves(front)), Vec3::new(from, 0.0, 0.1), 5.0, false, false, |m, s, i| {
                    (if i > 40 && (m.feet().y > 0.6 || s.busy()) && m.pos.x < 0.8 { Vec3::X } else { Vec3::ZERO }, i >= 40 && m.ground.is_some() && m.feet().y < 0.1, false)
                });
                up += path.iter().any(|(m, _)| m.ground.is_some() && m.feet().y > front) as usize;
                for (path, how) in [(path, "close by"), (steered(&mut world(eaves(front)), Vec3::new(from - 1.0, 0.0, 0.1), 5.0, true, false, |m, _, _| (Vec3::X, m.ground.is_some() && m.feet().y < 0.1, false)), "at a run")] {
                    let longest = path.split(|(_, s)| !s.hanging()).map(|p| p.len()).max().unwrap_or(0);
                    assert!(longest < 70, "{front} from {from}, {how}: hung for {longest} ticks");
                }
            }
            assert!(up > 0 || front > 2.9, "{front}: nobody got up");
        }
    }

    #[test]
    fn nobody_holds_on_to_an_edge_with_no_room_over_it() {
        let over = block(Vec3::new(6.0, 0.2, 6.0), Vec3::new(3.0, 2.6 + 0.7, 0.0));
        for sprint in [false, true] {
            let path = steered(&mut world([wall(2.6, 6.0), over.clone()]), Vec3::X * -1.6, 4.0, sprint, false, |m, _, _| (Vec3::X, m.ground.is_some(), false));
            assert!(path.iter().all(|(_, s)| !s.hanging()), "sprint {sprint}");
        }
    }

    /// Note 176: with one jump through a door nobody holds on to the little roof over it; with the second jump one does, and gets up on it.
    /// Where there is a wall beneath, one jump is enough as ever.
    #[test]
    fn through_a_door_one_goes_in_and_not_up() {
        for (open, twice, up) in [(true, false, false), (true, true, true), (false, false, true)] {
            let roof = block(Vec3::new(1.2, 0.15, 3.0), Vec3::new(0.6, 2.60, 0.0));
            let solids = if open { vec![roof] } else { vec![roof, block(Vec3::new(1.2, 2.5, 3.0), Vec3::new(0.6, 1.25, 0.0))] };
            let flow = Flow { unders: true, ..FLOWS };
            let path = flows(&mut world(solids), Vec3::X * -0.9, 4.0, (false, true, true), flow, move |m, s, i| {
                let go = i > 40 && (m.feet().y > 0.6 || s.busy()) && m.pos.x < 0.5;
                let again = twice && m.ground.is_none() && m.vel.y < 1.0 && m.feet().y > 0.6 && s.second().is_none();
                (if go { Vec3::X } else { Vec3::ZERO }, i == 41 || i > 41 && again, false)
            });
            assert_eq!(path.iter().any(|(m, _)| m.ground.is_some() && m.feet().y > 2.6), up, "open {open}, twice {twice}: {:?}", path.last());
            assert!(up || path.iter().all(|(_, s)| !s.hanging()), "open {open}, twice {twice}: holds on");
        }
    }

    /// Something has come over the edge one already hangs from: Space lets go at once, and else one does by oneself.
    #[test]
    fn with_no_way_up_any_more_one_lets_go() {
        let over = block(Vec3::new(6.0, 0.2, 6.0), Vec3::new(3.0, 4.0 + 0.7, 0.0));
        for (way, press, ticks) in [(Vec3::ZERO, usize::MAX, 70), (Vec3::X, usize::MAX, 70), (Vec3::ZERO, 10, 11), (Vec3::X, 10, 11)] {
            let hung = world([wall(4.0, 6.0), over.clone()])
                .world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                    let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                    let (r, edge) = (MovesRecipe::default(), Vec3::Y * 4.0);
                    let mut m = Motion { ground: None, ..Motion::standing_at(hung(edge, Vec3::X, &r)) };
                    let mut moves = Moves { doing: Doing::Hangs { edge, into: Vec3::X, long: 0.0 }, ..default() };
                    let mut ticks = 0;
                    for i in 0..300 {
                        let ask = Ask { way, sprint: false, jump: i == press, crouch: false, air: true, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
                        if !moves.advance(&mut m, &both, ask, &r, TICK) {
                            motion::advance(&mut m, &both.tall, way * 4.6, false, TICK);
                        }
                        ticks += moves.hanging() as usize;
                    }
                    assert!(m.ground.is_some() && m.feet().y < 0.1, "{m:?}");
                    ticks
                })
                .unwrap();
            assert!(hung <= ticks, "{way} {press}: hung for {hung} ticks");
        }
    }

    /// For some seconds without a key, or hammering Space; how often one was freed, and where one is then.
    fn waits(solids: Vec<(Collider, Transform)>, feet: Vec3, jumps: bool) -> (usize, Motion) {
        world(solids)
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let (mut m, mut moves, mut freed) = (Motion { ground: None, ..Motion::standing_at(feet) }, Moves::default(), 0);
                for _ in 0..400 {
                    let jump = jumps && m.ground.is_some();
                    motion::advance(&mut m, &solids, Vec3::ZERO, jump, TICK);
                    freed += moves.frees(&mut m, &solids, TICK) as usize;
                }
                (freed, m)
            })
            .unwrap()
    }

    #[test]
    fn whoever_is_wedged_in_the_air_is_put_beside_it() {
        let (sin, cos) = 65.0f32.to_radians().sin_cos();
        let funnel = || [1.0, -1.0].map(|s: f32| (Collider::cuboid(1.0, 0.1, 0.5), Transform::from_xyz(s * 0.5 * cos, 1.5 + 0.5 * sin, 0.0).with_rotation(Quat::from_rotation_z(s * 65.0f32.to_radians())))).to_vec();
        let (freed, m) = waits(funnel(), Vec3::Y * 2.3, false);
        assert!(freed == 1 && m.ground.is_some() && m.feet().y < 0.1, "{freed} times, {m:?}");
        // And nobody who only jumps, stands, falls or is shut in by walls is put anywhere.
        assert_eq!(waits(vec![], Vec3::Y * 9.0, false).0, 0);
        let (freed, m) = waits(vec![], Vec3::ZERO, true);
        assert!(freed == 0 && m.pos.xz().length() < 0.01);
        let walls = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|way| block(Vec3::new(if way.x == 0.0 { 2.2 } else { 0.1 }, 6.0, if way.z == 0.0 { 2.2 } else { 0.1 }), way * 1.05 + Vec3::Y * 3.0));
        let (_, m) = waits(funnel().into_iter().chain(walls).collect(), Vec3::Y * 2.3, false);
        assert!(m.pos.xz().abs().max_element() < 1.0, "through a wall: {m:?}");
        // A fence of boards close by, with a gap of 5 cm just at the middle of the body: behind it there is room, and no way there.
        // Where the funnel holds one: 0.83 m over its lowest point, and the middle is 0.6 above that.
        let middle = 1.5 + 0.83 + HALF_HEIGHT - BODY_RADIUS;
        let fence = [Vec3::Z, Vec3::NEG_Z].into_iter().flat_map(|way| [(0.0, middle - 0.025), (middle + 0.025, 6.0)].map(|(low, high)| block(Vec3::new(9.0, high - low, 0.06), way * 0.62 + Vec3::Y * (low + high) * 0.5)));
        let (_, m) = waits(funnel().into_iter().chain(fence).collect(), Vec3::Y * 2.3, false);
        assert!(m.pos.z.abs() < 0.62, "through a gap: {m:?}");
    }

    /// The middle of the body in something thin, a whole wall behind it: what one is in lets one out, the wall does not let one through.
    #[test]
    fn nobody_is_put_through_what_stands_behind_the_thing_they_are_in() {
        let room = [Vec3::X, Vec3::Z, Vec3::NEG_Z].map(|way| block(Vec3::new(if way.x == 0.0 { 3.0 } else { 0.1 }, 6.0, if way.z == 0.0 { 3.0 } else { 0.1 }), way * 0.45 + Vec3::Y * 3.0));
        let thin = block(Vec3::new(0.08, 0.4, 0.4), Vec3::Y * 2.0);
        world(room.into_iter().chain([thin]))
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let to = solids.way_out(Vec3::Y * 2.0, HALF_HEIGHT).expect("one side is open");
                assert!(to.x < 0.0 && to.z.abs() < 0.45, "through a wall: {to}");
            })
            .unwrap();
    }

    #[test]
    fn whoever_is_put_elsewhere_while_hanging_stays_there() {
        let away = Vec3::new(-9.0, 0.05, 2.0);
        let (hung, m, s) = world([wall(4.0, 6.0)])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let (mut m, mut moves, r) = (Motion::standing_at(Vec3::new(-0.45, 3.4, 0.0)), Moves::default(), MovesRecipe::default());
                let mut hung = false;
                for i in 0..160 {
                    if i == 70 {
                        (hung, m) = (moves.hanging(), Motion::standing_at(away));
                    }
                    let ask = Ask { way: if i < 40 { Vec3::X } else { Vec3::ZERO }, sprint: false, jump: false, crouch: false, air: false, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
                    if !moves.advance(&mut m, &both, ask, &r, TICK) {
                        motion::advance(&mut m, &both.tall, ask.way * 4.6, false, TICK);
                    }
                }
                (hung, m, moves)
            })
            .unwrap();
        assert!(hung, "never hung");
        assert!(!s.hanging() && m.feet().distance(away) < 0.2, "{m:?}");
    }

    /// A ladder up the near side of a deck 3 m high whose edge is at x 0, and a rope out in the open.
    const LADDER: Climb = Climb { foot: Vec3::new(-0.06, 0.0, 0.0), top: Vec3::new(-0.06, 3.0, 0.0), into: Vec3::X, rung: 0.28 };
    const ROPE: Climb = Climb { foot: Vec3::new(-4.0, 0.6, 0.0), top: Vec3::new(-4.0, 6.0, 0.0), into: Vec3::ZERO, rung: 0.18 };

    /// The same with one of them, walking: `keys` says ahead and to the right, jump and crouch; one looks along +X, and `turned` the other way.
    fn climbed(from: Vec3, seconds: f32, on: Climb, turned: bool, keys: impl Fn(&Motion, &Moves, usize) -> (Vec2, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        climbed_at(from, seconds, on, turned, false, keys)
    }

    fn climbed_at(from: Vec3, seconds: f32, on: Climb, turned: bool, sprint: bool, keys: impl Fn(&Motion, &Moves, usize) -> (Vec2, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        world([wall(3.0, 6.0)])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let (mut m, mut moves, r) = (Motion::standing_at(from), Moves::default(), MovesRecipe::default());
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                let ahead = if turned { Vec3::NEG_X } else { Vec3::X };
                (0..(seconds / TICK.as_secs_f32()) as usize)
                    .map(|i| {
                        let (keys, jump, crouch) = keys(&m, &moves, i);
                        let way = (ahead * keys.y + ahead.cross(Vec3::Y) * keys.x).clamp_length_max(1.0);
                        let ask = Ask { way, sprint, jump, crouch, air: true, hangs: true, climb: Some(on), cable: None, keys, flow: FLOWS };
                        if !moves.advance(&mut m, &both, ask, &r, TICK) {
                            let (solids, speed) = if m.low { (&both.low, 2.0) } else { (&both.tall, 4.6) };
                            motion::advance(&mut m, solids, way * if sprint { 8.4 } else { speed }, jump, TICK);
                        }
                        (m, moves)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    fn smoothly(path: &[(Motion, Moves)]) {
        for (i, p) in path.windows(2).enumerate() {
            assert!(p[0].0.feet().distance(p[1].0.feet()) < 0.2, "it jumped in tick {i}: {:?} {:?}", p[0], p[1]);
        }
    }

    #[test]
    fn up_a_ladder_on_to_the_deck_and_down_again() {
        let path = climbed(Vec3::new(-1.6, 0.0, 0.0), 5.0, LADDER, false, |m, _, _| (Vec2::Y * f32::from(m.pos.x < 1.0), false, false));
        smoothly(&path);
        let on = path.iter().filter(|(_, s)| s.climbing().is_some()).count() as f32 * TICK.as_secs_f32();
        let end = path.last().unwrap().0;
        assert!((0.8..1.8).contains(&on) && end.ground.is_some() && !end.low && (end.feet().y - 3.0).abs() < 0.05, "{on} s, {end:?}");
        // Off the edge, looking away from the deck: down it goes by itself while the key is held, and on over the ground.
        let path = climbed(Vec3::new(0.6, 3.0, 0.0), 4.0, LADDER, true, |_, _, _| (Vec2::Y, false, false));
        smoothly(&path);
        let on = path.iter().filter(|(_, s)| s.climbing().is_some()).count() as f32 * TICK.as_secs_f32();
        assert!((0.8..2.0).contains(&on) && path.last().unwrap().0.pos.x < -3.0, "{on} s, {:?}", path.last());
        // Without the key one stays there, and back goes down.
        let path = climbed(Vec3::new(0.6, 3.0, 0.0), 5.0, LADDER, true, |_, s, i| (Vec2::Y * if i < 30 { 1.0 } else if i > 130 { -1.0 } else { 0.0 }, false, false));
        smoothly(&path);
        assert!(path[120].1.climbing().is_some() && (1.5..2.3).contains(&path[120].0.feet().y) && path[120].0.pos == path[100].0.pos, "{:?}", path[120]);
        let lands = path.iter().position(|(m, _)| m.ground.is_some() && m.feet().y < 0.1).expect("never down");
        assert!(path[130..lands - 2].iter().all(|(_, s)| s.climbing().is_some()), "fell");
    }

    #[test]
    fn nobody_who_walks_by_gets_on_a_ladder_and_ctrl_and_space_go_off_it() {
        let path = climbed(Vec3::new(-0.5, 0.0, -2.0), 1.5, LADDER, false, |_, _, _| (Vec2::new(1.0, 0.3), false, false));
        assert!(path.iter().all(|(_, s)| s.climbing().is_none()));
        // Sideways or backwards against it is no climbing either.
        for (turned, keys) in [(true, Vec2::NEG_Y), (false, Vec2::new(1.0, 0.0))] {
            let on = if turned { LADDER } else { Climb { foot: Vec3::new(-1.5, 0.0, 0.0), top: Vec3::new(-1.5, 3.0, 0.0), into: Vec3::Z, ..LADDER } };
            let path = climbed(if turned { Vec3::new(-0.9, 0.0, 0.0) } else { Vec3::new(-1.5, 0.0, -0.9) }, 0.6, on, turned, move |_, _, _| (keys, false, false));
            assert!(path.iter().all(|(_, s)| s.climbing().is_none()), "{keys}");
        }
        // Nor does it catch who runs or jumps off the deck.
        for (sprint, jumps) in [(true, false), (true, true), (false, true)] {
            let path = climbed_at(Vec3::new(0.6, 3.0, 0.0), 2.0, LADDER, true, sprint, move |_, _, i| (Vec2::Y, jumps && i == 2, false));
            assert!(path.iter().all(|(_, s)| s.climbing().is_none()) && path.last().unwrap().0.feet().y < 0.05, "{sprint} {jumps}");
        }
        // From the ground up, or looking away from it, off the deck.
        let after = |turned, jump: bool| climbed(if turned { Vec3::new(0.6, 3.0, 0.0) } else { Vec3::new(-0.6, 0.0, 0.0) }, 4.0, LADDER, turned, move |_, _, i| {
            if i < if turned { 30 } else { 60 } { (Vec2::Y, false, false) } else if i < 60 { (Vec2::ZERO, false, false) } else { (Vec2::ZERO, jump && i == 60, !jump && i == 60) }
        });
        for turned in [false, true] {
            let fell = after(turned, false);
            assert!(fell[59].0.feet().y > 1.0 && fell[61].1.climbing().is_none() && fell.last().unwrap().0.feet().y < 0.05, "{:?}", fell.last());
            let off = after(turned, true).last().unwrap().0;
            assert!(off.ground.is_some() && off.pos.x < -1.4, "{off:?}");
        }
        // On the way up Space does nothing.
        let path = climbed(Vec3::new(-0.6, 0.0, 0.0), 0.9, LADDER, false, |_, _, i| (Vec2::Y, i == 40, false));
        let end = path.last().unwrap();
        assert!(end.1.climbing().is_some() && end.0.feet().y > 1.1, "{end:?}");
    }

    #[test]
    fn up_a_rope_to_its_end_round_it_and_down() {
        // Walking against it is nothing; with a jump one gets hold of it.
        let by = climbed(Vec3::new(-5.5, 0.0, 0.0), 0.8, ROPE, false, |_, _, _| (Vec2::Y, false, false));
        assert!(by.iter().all(|(_, s)| s.climbing().is_none()));
        // Who runs and jumps past it goes on, who runs at it has it in their hands.
        let runs = |z| climbed_at(Vec3::new(-11.0, 0.0, z), 1.5, ROPE, false, true, |m, _, _| (Vec2::Y, m.ground.is_some() && (-7.0..-5.0).contains(&m.pos.x), false));
        assert!(runs(0.6).iter().all(|(_, s)| s.climbing().is_none()));
        assert!(runs(0.6).last().unwrap().0.pos.x > -1.5, "{:?}", runs(0.6).last());
        assert!(runs(0.0).iter().any(|(_, s)| s.climbing().is_some()), "{:?}", runs(0.0).last());
        // Past it at a slant with the key held: up one goes all the same.
        let slant = climbed(Vec3::new(-4.9, 0.0, -0.9), 2.5, ROPE, false, |_, s, i| (if s.climbing().is_some() { Vec2::Y } else { Vec2::ONE }, i == 0, false));
        assert!(slant.last().unwrap().1.climbing().is_some() && slant.last().unwrap().0.feet().y > 1.8, "{:?}", slant.last());
        let path = climbed(Vec3::new(-4.8, 0.0, 0.0), 11.0, ROPE, false, |_, _, i| {
            (if i < 330 { Vec2::Y } else if i < 390 { Vec2::X } else { Vec2::NEG_Y }, i == 0, false)
        });
        smoothly(&path);
        assert!(path[329].1.climbing().is_some() && (path[329].0.feet().y - 4.0).abs() < 0.03, "{:?}", path[329]);
        let (a, b) = (path[329].1.climbing().unwrap().1, path[389].1.climbing().unwrap().1);
        assert!(a.angle_between(b) > 1.2 && path[389].0.pos.with_y(0.0).distance(ROPE.foot.with_y(0.0)) < 0.34);
        let end = path.last().unwrap();
        assert!(end.1.climbing().is_none() && end.0.ground.is_some() && end.0.feet().y < 0.05, "{end:?}");
    }

    #[test]
    fn a_rope_that_is_gone_holds_nobody_and_off_it_one_reaches_an_edge() {
        let near = Climb { foot: Vec3::new(-1.6, 0.6, 0.0), top: Vec3::new(-1.6, 6.0, 0.0), ..ROPE };
        // From the rope to the deck, 3 m high and more than a metre off.
        let path = climbed(Vec3::new(-2.4, 0.0, 0.0), 6.0, near, false, |m, s, i| {
            let over = s.climbing().is_some() && m.feet().y > 1.9;
            (Vec2::Y * f32::from(m.pos.x < 0.8), i == 0 || over, false)
        });
        let end = path.last().unwrap().0;
        assert!(end.ground.is_some() && (end.feet().y - 3.0).abs() < 0.05, "{end:?}");
        let mut gone = Moves { doing: Doing::Climbs { on: ROPE, out: Vec3::X, waits: false }, ..default() };
        let m = world([]).world_mut().run_system_once(move |query: MoveAndSlide| {
            let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
            let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
            let mut m = Motion::standing_at(Vec3::new(-3.7, 3.0, 0.0));
            let ask = Ask { way: Vec3::ZERO, sprint: false, jump: false, crouch: false, air: false, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
            (gone.advance(&mut m, &both, ask, &MovesRecipe::default(), TICK), gone.climbing())
        });
        assert!(matches!(m, Ok((false, None))));
    }

    #[test]
    fn over_one_trunk_and_under_the_next() {
        let low = block(Vec3::new(0.36, 0.36, 6.0), Vec3::new(4.0, 1.43, 0.0));
        let path = run(&mut world([wall(0.92, 0.44), low]), Vec3::X * -4.0, 1.6, true, |m, _| (m.pos.x > -1.4 && m.pos.x < 0.0 && m.ground.is_some(), m.ground.is_none() && m.pos.x > 1.2 && m.pos.x < 1.4));
        assert!(path.iter().filter(|(m, _)| m.pos.x > 2.2).all(|(m, _)| m.feet().y < 0.3), "it went over");
        let end = path.last().unwrap().0;
        assert!(end.pos.x > 5.0, "{end:?}");
    }

    #[test]
    fn on_top_one_runs_on() {
        let path = run(&mut world([wall(2.6, 8.0)]), Vec3::X * -3.0, 2.0, true, |m, _| (m.pos.x > -1.2 && m.ground.is_some() && m.feet().y < 0.1, false));
        let up = path.iter().find(|(m, s)| m.feet().y > 2.55 && s.doing == Doing::Nothing).unwrap().0;
        assert!(up.vel.with_y(0.0).length() > 3.0, "{up:?}");
    }

    #[test]
    fn a_ctrl_in_a_long_fall_is_a_slide_on_landing() {
        let deck = block(Vec3::new(10.0, 6.0, 6.0), Vec3::new(-10.0, 3.0, 0.0));
        let path = run(&mut world([deck]), Vec3::new(-8.0, 6.0, 0.0), 2.2, true, |m, _| (false, m.ground.is_none() && m.feet().y > 5.8));
        let lands = path.iter().position(|(m, _)| m.ground.is_some() && m.feet().y < 0.1).unwrap();
        assert!(path[lands + 2].1.sliding(), "{:?}", path[lands + 2]);
    }

    /// Shift is let go in tick `off`, Ctrl pressed in tick `ctrl`.
    fn let_go(off: usize, ctrl: usize) -> Vec<(Motion, Moves)> {
        world([])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let (mut m, mut moves, r) = (Motion::standing_at(Vec3::X * -15.0), Moves::default(), MovesRecipe::default());
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                m.vel = Vec3::X * RUN;
                let step = |i: usize| {
                    let ask = Ask { way: Vec3::X, sprint: i < off, jump: false, crouch: i == ctrl, air: true, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
                    if !moves.advance(&mut m, &both, ask, &r, TICK) {
                        let shape = if m.low { &both.low } else { &both.tall };
                        motion::advance(&mut m, shape, Vec3::X * if ask.sprint { RUN } else { 4.6 }, false, TICK);
                    }
                    (m, moves)
                };
                (0..ctrl + 5).map(step).collect::<Vec<_>>()
            })
            .unwrap()
    }

    #[test]
    fn whoever_runs_slides_in_the_very_tick_of_ctrl() {
        let mut app = world([block(Vec3::new(200.0, 1.0, 20.0), Vec3::new(0.0, -0.5, 0.0))]);
        let went = run(&mut app, Vec3::new(-50.0, 0.0, 0.0), 1.0, true, |_, i| (false, i == 40));
        assert!(!went[39].1.sliding() && went[40].1.sliding() && went[40].1.busy());
    }

    #[test]
    fn ctrl_slides_a_moment_after_shift_and_not_from_a_walk() {
        let ticks = |seconds: f32| (seconds / TICK.as_secs_f32()) as usize;
        let last = |path: Vec<(Motion, Moves)>| path.last().copied().unwrap();
        let (m, moves) = last(let_go(20, 20 + ticks(0.12)));
        assert!(moves.sliding() && m.low && m.vel.length() > 7.5, "{m:?}");
        assert!(last(let_go(20, 20 + ticks(0.2))).1.sliding());
        assert!(!last(let_go(20, 20 + ticks(0.6))).1.sliding(), "that is a walk");
        assert!(!last(let_go(0, 60)).1.sliding());
    }

    /// One finger on both keys: on Shift but from `off.0` to `off.1`, on Ctrl in tick `ctrl`; ahead until `stops`.
    fn fingers(off: (usize, usize), ctrl: usize, stops: usize, ticks: usize, through: bool) -> Vec<(Motion, Moves)> {
        world([block(Vec3::new(200.0, 1.0, 20.0), Vec3::new(0.0, -0.5, 0.0))])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let (mut m, mut moves, r) = (Motion::standing_at(Vec3::X * -60.0), Moves::default(), MovesRecipe::default());
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                m.vel = Vec3::X * RUN;
                let step = |i: usize| {
                    let (shift, way) = (!(off.0..off.1).contains(&i), if i < stops { Vec3::X } else { Vec3::ZERO });
                    let sprint = if through { moves.runs_on(&m, shift, way, &r, TICK) } else { shift };
                    let ask = Ask { way, sprint, jump: false, crouch: i == ctrl, air: true, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: Flow { through, ..FLOWS } };
                    if !moves.advance(&mut m, &both, ask, &r, TICK) {
                        let wish = way * if m.low { 2.0 } else if sprint { RUN } else { 4.6 };
                        let wish = carried(&mut m, &moves, ask, wish, &r, TICK);
                        let solids = if m.low { &both.low } else { &both.tall };
                        motion::advance(&mut m, solids, wish, false, TICK);
                    }
                    (m, moves)
                };
                (0..ticks).map(step).collect::<Vec<_>>()
            })
            .unwrap()
    }

    /// Note 181: from Shift to Ctrl and back with one finger.
    #[test]
    fn from_run_to_slide_to_run_with_one_finger() {
        let ticks = |seconds: f32| (seconds / TICK.as_secs_f32()).round() as usize;
        let speed = |(m, _): &(Motion, Moves)| m.vel.with_y(0.0).length();
        let slowest = |path: &[(Motion, Moves)]| path.iter().map(speed).fold(f32::MAX, f32::min);
        for gap in [0.05, 0.1, 0.2, 0.3].map(ticks) {
            // Ctrl so long after Shift, and Shift again so long after Ctrl has come up.
            let (ctrl, back) = (20 + gap, 20 + gap + ticks(0.2) + gap);
            let path = fingers((20, back), ctrl, 999, back + 60, true);
            assert!(path[ctrl].1.sliding() && path[back - 1].1.sliding(), "{gap}: no slide");
            assert!(!path[back].1.sliding() && !path[back].0.low, "{gap}: not up with Shift");
            assert!(slowest(&path) > RUN - 0.15, "{gap}: down to {}", slowest(&path));
            assert!(path.iter().all(|p| speed(p) < 10.45), "{gap}: too fast");
            // The slide has run out by itself, and Shift comes so long after that.
            let long = fingers((20, 999), ctrl, 999, 400, true);
            let ends = (ctrl + 1..400).find(|i| !long[*i].1.sliding()).unwrap();
            let path = fingers((20, ends + gap), ctrl, 999, ends + 60, true);
            assert!(slowest(&path[ends + 12..]) > RUN - 0.15, "{gap}: after the slide down to {}", slowest(&path[ends + 12..]));
        }
        // Later than that it is a walk.
        let (ctrl, late) = (20 + ticks(0.6), ticks(0.6));
        let path = fingers((20, 999), ctrl, 999, ctrl + 2, true);
        assert!(speed(&path[ctrl - 1]) < 5.0 && !path[ctrl].1.sliding(), "{}", speed(&path[ctrl - 1]));
        let path = fingers((20, 999), 25, 999, 400, true);
        let ends = (26..400).find(|i| !path[*i].1.sliding()).unwrap();
        assert!(speed(&path[ends + late]) < 5.0, "{}", speed(&path[ends + late]));
    }

    #[test]
    fn both_keys_at_once_are_a_slide_and_letting_go_of_all_stops_as_ever() {
        // Ctrl goes down 0.1 s before Shift comes up, and Shift is back again a while later.
        let path = fingers((26, 45), 20, 999, 90, true);
        assert!(path[20..45].iter().all(|(_, s)| s.sliding()) && !path[45].1.sliding(), "{:?}", path[45]);
        assert!(path.iter().all(|(m, _)| m.vel.with_y(0.0).length() > RUN - 0.15));
        let [with, without] = [true, false].map(|through| fingers((20, 999), 999, 20, 60, through));
        assert!(with.iter().zip(&without).all(|(a, b)| a.0.vel.distance(b.0.vel) < 1e-3), "it stops otherwise");
    }

    /// A jump at a wall so high and straight on, and what one does then.
    fn goes_up(high: f32, seconds: f32, keys: impl Fn(&Motion, &Moves, usize) -> (Vec3, bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        let face = block(Vec3::new(3.0, high, 6.0), Vec3::new(1.5, high * 0.5, 0.0));
        flows(&mut world([face]), Vec3::X * -2.5, seconds, (true, true, true), Flow { scales: true, ..FLOWS }, keys)
    }

    /// Note 172: run at a wall, jump and go on ahead.
    #[test]
    fn up_a_wall_and_over_its_edge_and_no_higher_than_ones_strength() {
        let top = |path: &[(Motion, Moves)]| path.iter().map(|(m, _)| m.feet().y).fold(0.0, f32::max);
        let jumps = |m: &Motion, _: &Moves, i: usize| (Vec3::X, i > 5 && m.pos.x > -1.3 && m.ground.is_some() && m.feet().y < 0.5, false);
        // The tall step of the lap, where the owner wished for it, is 4.0 m high.
        for high in [2.6, 3.2, 3.7, 4.05] {
            let path = goes_up(high, 2.0, jumps);
            let (m, _) = path.last().unwrap();
            assert!(path.iter().any(|(_, s)| s.scaling().is_some()) || high < 3.0, "{high}: it was no climb");
            assert!(path.iter().any(|(m, _)| m.ground.is_some() && m.feet().y > high - 0.05), "{high}: {m:?}");
        }
        let path = goes_up(5.0, 2.0, jumps);
        assert!(path.iter().all(|(m, _)| m.ground.is_none() || m.feet().y < 0.5), "a wall a metre higher is too much");
        // A wall with no end: up as far as one's strength goes, quick and then slower, down a little, and off.
        let path = goes_up(20.0, 1.9, |m, _, i| (Vec3::X, i < 40 && m.pos.x > -1.3 && m.ground.is_some(), false));
        let high = top(&path);
        assert!((2.0..2.35).contains(&high), "{high}");
        let on: Vec<_> = path.iter().filter(|(_, s)| s.scaling().is_some()).map(|(m, _)| m.vel.y).collect();
        assert!(on[2] > 3.0 && on.iter().any(|v| *v < 0.0) && on.len() < 90, "{on:?}");
        assert!(path.last().unwrap().0.ground.is_some() || !path.last().unwrap().1.busy());
        // Hammering Space does not bring one up hop by hop.
        let path = goes_up(20.0, 6.0, |m, _, i| (Vec3::X, m.ground.is_none() && i % 7 == 0 || m.ground.is_some(), false));
        assert!(top(&path) < 3.8, "{}", top(&path));
    }

    #[test]
    fn off_a_wall_where_one_looks_and_down_with_ctrl() {
        // Turned round on the wall, and off it that way.
        let path = goes_up(20.0, 1.6, |m, s, i| {
            let up = s.scaling().is_some() && m.feet().y > 1.3;
            (if m.feet().y > 1.3 { Vec3::NEG_X } else { Vec3::X }, i > 5 && m.pos.x > -1.3 && m.ground.is_some() && m.feet().y < 0.1 && i < 40 || up, false)
        });
        let off = path.iter().find(|(m, _)| m.vel.x < -3.0).unwrap_or_else(|| panic!("{:?}", path.last()));
        assert!(off.0.vel.y > 3.0, "{off:?}");
        let path = goes_up(20.0, 1.2, |m, s, i| (Vec3::X, i < 40 && m.pos.x > -1.3 && m.ground.is_some(), s.scaling().is_some() && m.feet().y > 1.0));
        let at = path.iter().position(|(_, s)| s.scaling().is_some()).unwrap();
        let ends = path[at..].iter().position(|(_, s)| s.scaling().is_none()).unwrap();
        assert!(path[at + ends..].iter().all(|(_, s)| s.scaling().is_none()) && path[at + ends..].iter().all(|(m, _)| m.feet().y < 1.6));
    }

    #[test]
    fn nobody_goes_up_a_post_a_slope_or_a_wall_they_pass_at_a_slant() {
        let jumps = |way: Vec3| move |m: &Motion, _: &Moves, i: usize| (way, i > 5 && m.pos.x > -1.3 && m.ground.is_some(), false);
        let scales = |path: Vec<(Motion, Moves)>| path.iter().any(|(_, s)| s.scaling().is_some());
        let flow = Flow { scales: true, ..FLOWS };
        let post = block(Vec3::new(0.3, 9.0, 0.3), Vec3::new(0.15, 4.5, 0.0));
        assert!(!scales(flows(&mut world([post]), Vec3::X * -2.5, 2.0, (true, true, true), flow, jumps(Vec3::X))));
        assert!(!scales(goes_up(20.0, 1.5, jumps(Vec3::new(1.0, 0.0, 0.8).normalize()))));
        let (shape, at) = block(Vec3::new(3.0, 14.0, 9.0), Vec3::new(3.6, 4.0, 0.0));
        let leans = (shape, at.with_rotation(Quat::from_rotation_z(-0.42)));
        assert!(!scales(flows(&mut world([leans]), Vec3::X * -2.5, 2.0, (true, true, true), flow, jumps(Vec3::X))));
        // And nobody without the switch.
        let face = block(Vec3::new(3.0, 20.0, 6.0), Vec3::new(1.5, 10.0, 0.0));
        assert!(!scales(flows(&mut world([face]), Vec3::X * -2.5, 2.0, (true, true, true), FLOWS, jumps(Vec3::X))));
    }

    #[test]
    fn there_must_be_room_on_top() {
        // A second wall stands on the first, its face 0.1 further in: so far one may come, and no further.
        let path = run(&mut world([wall(1.1, 6.0), block(Vec3::new(6.0, 3.0, 6.0), Vec3::new(3.1, 2.6, 0.0))]), Vec3::X * -3.0, 1.5, true, |m, _| (m.pos.x > -1.2, false));
        // A plain jump may still set the round of the feet on that ledge; that is `motion.rs` and no climbing.
        let bad = path.iter().position(|(m, s)| m.pos.x > 0.1 - BODY_RADIUS + 0.02 || s.doing != Doing::Nothing);
        assert!(bad.is_none(), "{:?}", bad.map(|i| (i, &path[i.saturating_sub(3)..=i])));
    }

    #[test]
    fn hills_and_stairs_are_no_walls() {
        let stairs = (0..10).map(|i| {
            let top = 0.2 * (i + 1) as f32;
            block(Vec3::new(0.35, top, 4.0), Vec3::new(1.175 + 0.35 * i as f32, top / 2.0, 0.0))
        });
        for (what, mut app) in [("hill", world([ramp(35.0)])), ("stairs", world(stairs))] {
            let path = run(&mut app, Vec3::X * -1.5, 0.7, true, |m, _| (m.ground.is_some(), false));
            assert!(path.iter().all(|(m, s)| !m.low && s.doing == Doing::Nothing), "{what}");
        }
    }

    /// Whoever does not sprint: tick for tick what `motion.rs` alone does.
    #[test]
    fn without_sprint_nothing_is_different() {
        let mut app = world([wall(0.8, 0.3)]);
        let keys = |m: &Motion, _: usize| (m.pos.x > -0.8 && m.ground.is_some(), false);
        let with = run(&mut app, Vec3::X * -3.0, 2.0, false, keys);
        let alone = app
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion::standing_at(Vec3::X * -3.0);
                (0..10).for_each(|_| motion::advance(&mut m, &solids, Vec3::ZERO, false, TICK));
                m.vel = Vec3::X * 4.6;
                (0..with_ticks())
                    .map(|i| {
                        let jump = keys(&m, i).0;
                        motion::advance(&mut m, &solids, Vec3::X * 4.6, jump, TICK);
                        m.pos
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap();
        assert!(with.iter().zip(&alone).all(|((m, _), pos)| m.pos == *pos));
    }

    /// A wall along the way, its face at z = 0.45, twelve metres long.
    fn beside_the_way(high: f32) -> (Collider, Transform) {
        block(Vec3::new(12.0, high, 0.5), Vec3::new(4.0, high / 2.0, 0.7))
    }

    #[test]
    fn whoever_jumps_along_a_wall_runs_on_it() {
        let path = leap(&mut world([beside_the_way(5.0)]), Vec3::X * -4.0, 1.7, true, true, |_, i| (i == 12, false));
        let on = path.iter().filter(|(_, s)| s.wall().is_some()).count() as f32 * TICK.as_secs_f32();
        assert!((0.7..1.6).contains(&on), "{on} s on the wall");
        let first = path.iter().position(|(_, s)| s.wall().is_some()).unwrap();
        assert!(path[first].1.wall().unwrap().z < -0.9 && path[first + 40].0.feet().y > 0.6, "{:?}", path[first + 40]);
        assert!(path.iter().all(|(m, _)| m.pos.z < 0.45 - BODY_RADIUS + 0.02), "into the wall");
        assert!(path.windows(2).all(|p| p[0].0.pos.distance(p[1].0.pos) < 0.3), "a leap");
        // Far further than a jump alone.
        let alone = leap(&mut world([]), Vec3::X * -4.0, 1.7, true, true, |_, i| (i == 12, false));
        let lands = |path: &[(Motion, Moves)]| path.iter().skip(16).find(|(m, _)| m.ground.is_some()).map_or(99.0, |(m, _)| m.pos.x);
        assert!(lands(&path) > lands(&alone) + 3.0, "{} {}", lands(&path), lands(&alone));
    }

    #[test]
    fn a_jump_off_the_wall_goes_away_from_it_and_not_back_on_to_it() {
        let path = leap(&mut world([beside_the_way(9.0)]), Vec3::X * -4.0, 1.6, true, true, |_, i| (i == 12 || i == 50, false));
        assert!(path[49].1.wall().is_some());
        let after = path[52].0;
        assert!(after.vel.z < -3.0 && after.vel.y > 4.0 && after.vel.x > RUN - 0.5, "{after:?}");
        assert!(path[51..].iter().all(|(_, s)| s.wall().is_none()));
    }

    #[test]
    fn nobody_climbs_without_end_between_two_walls() {
        for gap in [1.6f32, 2.4, 3.2, 4.5] {
            let wall = |z: f32| block(Vec3::new(200.0, 60.0, 0.5), Vec3::new(95.0, 30.0, z));
            let mut app = world([wall(gap / 2.0 + 0.25), wall(-gap / 2.0 - 0.25)]);
            // Always on to the other wall, and off each one soon after it is caught; in the air every press counts.
            let path = steered(&mut app, Vec3::X * -4.0, 12.0, true, true, |m, s, i| {
                let on = if let Doing::Along { left, .. } = s.doing { MovesRecipe::default().wall_time - left } else { 0.0 };
                let side = if m.vel.z < 0.0 || s.last_wall.is_some_and(|w| w.z < 0.0) { -0.45 } else { 0.45 };
                (Vec3::new(1.0, 0.0, side).normalize(), i == 12 || on > 0.12 || i % 40 == 39, false)
            });
            let highest = path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
            assert!(highest < 6.0, "{highest} m up between walls {gap} m apart");
            let walls = path.windows(2).filter(|p| p[0].1.wall().is_none() && p[1].1.wall().is_some()).count();
            assert!(gap > 4.0 || walls > 1, "{walls} walls at {gap} m: this tests nothing");
        }
    }

    /// A wall of six metres whose face is at z = 0.45, met so fast, at that slant, with so much room between it and the body where it
    /// begins; Space is pressed there. Whether it catches one, and if not how near one came in the air and what else was against it.
    fn meets_a_wall(app: &mut App, fast: f32, slant: f32, room: f32) -> Result<f32, String> {
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let way = Vec3::new(slant.to_radians().cos(), 0.0, slant.to_radians().sin());
                let (mut m, mut moves, r) = (Motion::standing_at(Vec3::new(0.2, 0.0, 0.45 - BODY_RADIUS - room)), Moves::default(), MovesRecipe::default());
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                m.vel = way * fast;
                let (mut near, mut slow, mut low, mut steep) = (f32::MAX, f32::MAX, 0, 0);
                for i in 0..64 {
                    let ask = Ask { way, sprint: true, jump: i == 0, crouch: false, air: true, hangs: true, climb: None, cable: None, keys: Vec2::ZERO, flow: FLOWS };
                    if !moves.advance(&mut m, &both, ask, &r, TICK) {
                        let wish = carried(&mut m, &moves, ask, way * RUN, &r, TICK);
                        motion::advance(&mut m, &both.tall, wish, i == 0, TICK);
                    }
                    if moves.wall().is_some() {
                        return Ok(m.vel.with_y(0.0).length());
                    }
                    if m.ground.is_none() && m.pos.x < 6.0 {
                        let gap = 0.45 - BODY_RADIUS - m.pos.z;
                        (near, slow) = (near.min(gap), slow.min(m.vel.with_y(0.0).length()));
                        if gap < CATCHES {
                            low += (m.feet().y < 0.35) as u32;
                            steep += (m.vel.with_y(0.0).normalize_or_zero().z.abs() >= 0.75) as u32;
                        }
                    }
                }
                Err(format!("{near:.2} m off, {slow:.1} m/s, low {low}, steep {steep}"))
            })
            .unwrap()
    }

    #[test]
    fn a_wall_is_caught_at_thirteen_metres_a_second_as_surely_as_at_seven() {
        let mut app = world([block(Vec3::new(6.0, 4.0, 0.5), Vec3::new(3.0, 2.0, 0.7))]);
        let (mut said, mut caught) = (String::new(), Vec::new());
        for fast in [7.0f32, 9.0, 11.0, 13.0] {
            let mut all = 0;
            for slant in [0.0f32, 5.0, 10.0, 15.0, 25.0, 35.0, 45.0] {
                said += &format!("\nWALL {fast} m/s, {slant} degrees:");
                for room in [0.05f32, 0.2, 0.35, 0.5, 0.7, 1.0, 1.4] {
                    match meets_a_wall(&mut app, fast, slant, room) {
                        Ok(on) => (all, said) = (all + 1, said + &format!(" [{room}: yes {on:.1}]")),
                        Err(why) => said += &format!(" [{room}: NO {why}]"),
                    }
                }
            }
            caught.push(all);
        }
        assert!(caught[0] > 38 && caught.iter().all(|n| *n >= caught[0]), "{caught:?} of 49 at 7, 9, 11, 13 m/s{said}");
    }

    /// The two walls of the course (course.rs), laid along x: 6 m and 6.5 m long, 3 m between them.
    #[test]
    fn at_the_course_one_gets_from_the_first_wall_to_the_second() {
        let mut said = String::new();
        let mut reached = 0;
        for on_it in [0.15f32, 0.3, 0.45] {
            for slant in [0.5f32, 0.8, 1.2] {
                let mut app = world([block(Vec3::new(6.0, 3.75, 0.5), Vec3::new(3.0, 1.52, 0.0)), block(Vec3::new(6.5, 3.75, 0.5), Vec3::new(7.75, 1.52, 3.5))]);
                let path = steered(&mut app, Vec3::new(-4.0, 0.0, 0.62), 2.5, true, true, move |m, s, _| {
                    let on = if let Doing::Along { left, .. } = s.doing { MovesRecipe::default().wall_time - left } else { 0.0 };
                    let off = s.last_wall.is_some() && s.wall().is_none();
                    let way = if off || on > on_it { Vec3::new(1.0, 0.0, slant).normalize() } else { Vec3::X };
                    (way, (m.pos.x > -1.0 && m.ground.is_some() && m.pos.x < 1.0) || on > on_it, false)
                });
                let caught: Vec<_> = path.windows(2).filter(|p| p[0].1.wall().is_none() && p[1].1.wall().is_some()).map(|p| format!("{:.1} {:.2} {:.1}", p[1].0.pos.x, p[1].0.feet().y, p[1].0.pos.z)).collect();
                reached += usize::from(caught.len() > 1);
                said += &format!("\non it {on_it} slant {slant}: {caught:?}, most {:.2}", path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y)));
            }
        }
        assert!(reached >= 6, "{reached} of 9{said}");
    }

    #[test]
    fn one_jumps_once_more_in_the_air_and_only_once() {
        let most = |presses: &'static [usize]| leap(&mut world([]), Vec3::X * -12.0, 1.5, true, true, move |_, i| (presses.contains(&i), false)).iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
        let (one, two, three) = (most(&[5]), most(&[5, 27]), most(&[5, 27, 48]));
        assert!(two > one + 0.7 && (two - three).abs() < 0.01, "{one} {two} {three}");
    }

    /// Note 90: "double jump needs to work while not running as well".
    #[test]
    fn standing_and_walking_one_jumps_once_more_as_well() {
        for way in [Vec3::ZERO, Vec3::X] {
            let go = |presses: &'static [usize], air: bool| steered(&mut world([]), Vec3::X * -12.0, 1.5, false, air, move |_, _, i| (way, presses.contains(&i), false));
            let most = |path: Vec<(Motion, Moves)>| path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
            let (one, two, three, off) = (most(go(&[5], true)), most(go(&[5, 27], true)), most(go(&[5, 27, 48], true)), most(go(&[5, 27], false)));
            assert!(two > one + 0.7 && (two - three).abs() < 0.01 && (one - off).abs() < 0.01, "{way}: {one} {two} {three} {off}");
            // No faster for it.
            assert!(go(&[5, 27], true).iter().all(|(m, _)| m.vel.with_y(0.0).length() < 4.7), "{way}");
        }
    }

    #[test]
    fn the_second_jump_is_there_again_after_landing() {
        let path = steered(&mut world([]), Vec3::X * -12.0, 4.0, false, true, |_, _, i| (Vec3::ZERO, [5, 27, 150, 172].contains(&i), false));
        let most = |path: &[(Motion, Moves)]| path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
        assert!(path[149].0.ground.is_some() && (most(&path[..149]) - most(&path[150..])).abs() < 0.05);
    }

    fn high(top: f32, from: f32, to: f32) -> (Collider, Transform) {
        block(Vec3::new(to - from, top, 6.0), Vec3::new((from + to) / 2.0, top / 2.0, 0.0))
    }

    #[test]
    fn a_moment_after_the_edge_it_is_still_a_jump_from_the_ground() {
        let most = |kind: bool, wait: usize| {
            let path = timed(&mut world([high(3.0, -8.0, 0.0)]), Vec3::new(-2.0, 3.0, 0.0), 1.5, (false, false, kind), move |_, s, _| {
                (Vec3::X, (s.off / TICK.as_secs_f32()).round() as usize == wait, false)
            });
            assert!(path.iter().any(|(m, _)| m.pos.x > 0.5), "it never got to the edge");
            path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y))
        };
        // 0.09 s after it, and 0.19 s, which is too late.
        assert!(most(true, 6) > 3.7, "{}", most(true, 6));
        assert!(most(true, 12) < 3.1 && most(false, 6) < 3.1);
    }

    #[test]
    fn a_moment_before_landing_it_waits_for_the_ground() {
        let go = |kind: bool, second: usize| timed(&mut world([]), Vec3::X * -12.0, 2.0, (false, true, kind), move |_, _, i| (Vec3::X, i == 5 || i == second, false));
        let lands = go(true, 999).iter().skip(8).position(|(m, _)| m.ground.is_some()).unwrap() + 8;
        let path = go(true, lands - 7);
        assert!(path[lands - 7..lands].iter().all(|(m, _)| m.vel.y < 0.0), "it jumped in the air");
        let most = |path: &[(Motion, Moves)]| path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
        assert!((most(&path[..lands]) - most(&path[lands..])).abs() < 0.05, "{} {}", most(&path[..lands]), most(&path[lands..]));
        // And the one in the air is still to be had after it.
        assert!(!path[lands + 10].1.leapt);
    }

    /// Whenever it is pressed, in the leap, over an edge, just before a lower ground: up one goes, and soon.
    #[test]
    fn no_press_is_lost() {
        for sprint in [false, true] {
            for second in 8..90 {
                let path = timed(&mut world([high(2.0, -30.0, 0.0), high(0.6, 0.0, 4.0)]), Vec3::new(-4.0, 2.0, 0.0), 2.0, (sprint, true, true), move |_, _, i| (Vec3::X, i == 5 || i == second, false));
                assert!(path[second..second + 14].iter().any(|(m, _)| m.vel.y > 4.0), "sprint {sprint}, tick {second}: {:?}", path[second]);
            }
        }
    }

    #[test]
    fn no_run_on_a_post_nor_on_a_low_wall_nor_with_the_switch_off() {
        let post = block(Vec3::new(0.4, 5.0, 0.5), Vec3::new(1.0, 2.5, 0.7));
        for (what, solid, air) in [("post", post, true), ("low", beside_the_way(1.0), true), ("off", beside_the_way(5.0), false)] {
            let path = leap(&mut world([solid]), Vec3::X * -4.0, 1.5, true, air, |_, i| (i == 12, false));
            assert!(path.iter().all(|(_, s)| s.wall().is_none()), "{what}");
        }
    }

    fn with_ticks() -> usize {
        (2.0 / TICK.as_secs_f32()) as usize
    }

    /// The slab of the earth spell: jumped at in a run, one gets on to it or over it, as with any wall so high, and nobody is stuck in it.
    #[test]
    fn up_on_to_the_slab_of_the_earth_spell() {
        use crate::world::quake;
        for much in [quake::SLAB, 1.6, 2.0] {
            let size = quake::large(much);
            let stands = Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            let path = run(&mut world([(quake::slab(size), stands)]), Vec3::X * -3.0, 2.0, true, |m, _| (m.pos.x > -1.2 && m.ground.is_some() && m.feet().y < 0.1 && m.pos.x < 0.0, false));
            let most = path.iter().fold(0.0f32, |most, (m, _)| most.max(m.feet().y));
            assert!(most > size.y * 0.8, "{much}: {most} of {}, {:?}", size.y, path.last());
            assert!(path.last().unwrap().0.pos.x > 0.0, "{much}: {:?}", path.last());
        }
    }

    #[test]
    fn a_crate_that_gives_way_is_not_climbed() {
        let mut app = world([]);
        app.world_mut().spawn((RigidBody::Static, wall(1.0, 0.8), CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        (0..5).for_each(|_| app.update());
        let path = run(&mut app, Vec3::X * -3.0, 0.5, true, |m, _| (m.pos.x > -1.0, false));
        assert!(path.iter().all(|(_, s)| s.doing == Doing::Nothing));
    }

    /// The laboratory's bench: a thin top on legs, and a stool with a foot plate before it. Nobody gets on to it without jumping.
    #[test]
    fn nobody_ends_on_the_bench_by_walking_into_it() {
        let mut told = vec![];
        for stool in [false, true] {
            for sprint in [false, true] {
                for i in 0..13 {
                    let aside = (i as f32 - 6.0) * 0.06;
                    let mut things = vec![block(Vec3::new(0.78, 0.05, 3.3), Vec3::new(1.39, 0.885, aside)), block(Vec3::new(0.03, 0.35, 2.84), Vec3::new(1.725, 0.625, aside))];
                    if stool {
                        things.push((Collider::cylinder(0.215, 0.02), Transform::from_xyz(0.55, 0.01, aside)));
                        things.push((Collider::cylinder(0.026, 0.54), Transform::from_xyz(0.55, 0.28, aside)));
                        things.push((Collider::cylinder(0.183, 0.06), Transform::from_xyz(0.55, 0.57, aside)));
                    }
                    let mut app = world(things);
                    let path = run(&mut app, Vec3::X * -0.8, 9.0, sprint, |_, _| (false, false));
                    let most = path.iter().map(|(m, _)| m.feet().y).fold(0.0, f32::max);
                    if most > 0.3 {
                        let n = path.iter().position(|(m, _)| m.feet().y > 0.3).unwrap();
                        let (m, s) = &path[n.saturating_sub(4)];
                        told.push(format!("stool {stool}, sprint {sprint}, aside {aside:.2}: {most:.2} up after {n} ticks; before: feet {:.2?}, speed {:.2?}, ground {:?}, {:?}", m.feet(), m.vel, m.ground, s.doing));
                    }
                }
            }
        }
        assert!(told.is_empty(), "{}", told.join("\n"));
    }

    /// Seconds into ticks.
    fn at(seconds: f32) -> usize {
        (seconds / TICK.as_secs_f32()) as usize
    }

    fn level(m: &Motion) -> f32 {
        m.vel.with_y(0.0).length()
    }

    /// Note 118 and the owner's words of 31 December: what one move has won, the next one still has.
    #[test]
    fn what_a_slide_has_won_is_not_gone_on_landing() {
        let go = |flow: Flow, lets_go: f32| {
            flows(&mut world([]), Vec3::X * -14.0, 2.4, (true, true, true), flow, move |_, _, i| (if i < at(lets_go) { Vec3::X } else { Vec3::ZERO }, i == at(0.3), i == 0))
        };
        let lands = |path: &[(Motion, Moves)]| (at(0.4)..path.len()).find(|i| path[*i].0.ground.is_some()).unwrap();
        let (kept, lost) = (go(FLOWS, 9.0), go(Flow::default(), 9.0));
        let i = lands(&kept);
        let (before, soon, later) = (level(&kept[i].0), level(&kept[i + at(0.1)].0), level(&kept[i + at(0.9)].0));
        assert!(before > 9.2 && soon > before - 0.5, "{before} and then {soon}");
        assert!((RUN - 0.05..RUN + 0.1).contains(&later), "it fades to a run: {later}");
        assert!(level(&lost[lands(&lost) + at(0.1)].0) < RUN + 0.1, "with the switch off it is as it was");
        // Whoever lets go of the key stops as soon as ever.
        let stopped = go(FLOWS, 1.2);
        assert!(stopped[at(1.2)].0.ground.is_some() && level(&stopped[at(1.2) + at(0.25)].0) < 0.1);
    }

    #[test]
    fn hopping_neither_slows_one_down_nor_makes_one_faster() {
        let path = timed(&mut world([]), Vec3::X * -14.0, 3.0, (true, true, true), |m, _, i| (Vec3::X, i >= at(0.3) && m.ground.is_some(), i == 0));
        let (first, last) = (level(&path[at(0.4)].0), level(&path.last().unwrap().0));
        assert!(path.last().unwrap().0.pos.x < 15.0, "off the ground of the test");
        assert!((first - 0.7..first + 0.01).contains(&last), "{first} and then {last}");
    }

    #[test]
    fn a_turn_in_the_air_keeps_the_speed() {
        let go = |flow: Flow, to: Vec3, shift: bool| {
            let path = flows(&mut world([]), Vec3::X * -8.0, 1.2, (shift, true, true), flow, move |_, _, i| (if i < at(0.1) { Vec3::X } else { to }, i == at(0.1), false));
            let end = (at(0.2)..path.len()).find(|i| path[*i].0.ground.is_some()).unwrap() - 1;
            (level(&path[end].0), path[end].0.vel.xz().angle_to(Vec2::X).abs().to_degrees())
        };
        let (speed, round) = go(FLOWS, Vec3::Z, true);
        assert!(speed > RUN - 0.1 && round > 70.0, "{speed} m/s, {round} degrees round");
        assert!(go(Flow::default(), Vec3::Z, true).0 < 7.0, "with the switch off it is as it was");
        // Back the way one came is no turn: that brakes, as it always did.
        let back = go(FLOWS, Vec3::NEG_X, true).0;
        assert!((back - go(Flow::default(), Vec3::NEG_X, true).0).abs() < 0.05 && back < 3.0, "{back}");
        // Whoever walks jumps as ever.
        assert_eq!(go(FLOWS, Vec3::Z, false), go(Flow::default(), Vec3::Z, false));
    }

    /// Two long walls, 3 m apart, and always Space once one has run along one for a moment.
    #[test]
    fn from_wall_to_wall_one_gets_across_and_not_faster_without_end() {
        let walls = || [block(Vec3::new(70.0, 6.0, 1.0), Vec3::new(10.0, 3.0, 2.0)), block(Vec3::new(70.0, 6.0, 1.0), Vec3::new(10.0, 3.0, -2.0))];
        let go = |flow: Flow| {
            flows(&mut world(walls()), Vec3::new(-14.0, 0.05, 1.0), 3.2, (true, true, true), flow, |m, moves, i| {
                let left = if let Doing::Along { left, .. } = moves.doing { left } else { 9.0 };
                // Along while on a wall, and from it towards the other.
                let way = match (moves.wall(), moves.last_wall) {
                    (None, Some(out)) => Vec3::X + out * 0.4,
                    (None, None) => Vec3::new(1.0, 0.0, 0.25),
                    _ => Vec3::X,
                };
                (way.normalize(), i == at(0.1) || left < 1.2 && m.ground.is_none(), false)
            })
        };
        let caught = |path: &[(Motion, Moves)]| path.windows(2).filter(|w| w[0].1.wall().is_none() && w[1].1.wall().is_some()).count();
        let (now, before) = (go(FLOWS), go(Flow::default()));
        assert!(caught(&now) >= 2 && caught(&now) >= caught(&before), "{} walls, before {}", caught(&now), caught(&before));
        let most = now.iter().map(|(m, _)| level(m)).fold(0.0, f32::max);
        assert!(most > RUN + 1.5 && most <= 13.05, "{most}");
    }

    #[test]
    fn whoever_slides_off_an_edge_can_still_jump() {
        let go = |flow: Flow| {
            let deck = block(Vec3::new(12.0, 3.0, 6.0), Vec3::new(-10.0, 1.5, 0.0));
            // Well after the moment in which it would still be a jump from the ground.
            flows(&mut world([deck]), Vec3::new(-9.0, 3.05, 0.0), 1.4, (true, true, true), flow, |m, _, i| (Vec3::X, m.ground.is_none() && m.vel.y < -3.5 && m.vel.y > -3.75, i == 0))
        };
        let up = |path: &[(Motion, Moves)]| path.iter().map(|(m, _)| m.vel.y).fold(f32::MIN, f32::max);
        let (now, before) = (go(FLOWS), go(Flow::default()));
        assert!(up(&now) > 4.5, "it does not go up: {}", up(&now));
        assert!(up(&before) < 1.0, "with the switch off it is as it was");
        let leapt = now.iter().find(|(m, _)| m.vel.y > 4.5).unwrap().0;
        assert!(!leapt.low && level(&leapt) > RUN, "{leapt:?}");
    }

    /// At a run at a thing so high, with a jump on the way: what one does there.
    fn runs_at(high: f32, flow: Flow, keys: impl Fn(&Moves, usize) -> (Vec3, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        flows(&mut world([wall(high, 14.0)]), Vec3::X * -6.0, 2.6, (true, true, true), flow, move |_, moves, i| {
            let (way, jump) = keys(moves, i);
            (way, i == at(0.3) || jump, false)
        })
    }

    #[test]
    fn at_a_run_nobody_waits_at_an_edge() {
        for (high, takes, leaves) in [(2.4, 0.35, 7.2), (3.0, 0.45, 5.8)] {
            let (now, before) = (runs_at(high, FLOWS, |_, _| (Vec3::X, false)), runs_at(high, Flow { hands: false, ..FLOWS }, |_, _| (Vec3::X, false)));
            let up = |path: &[(Motion, Moves)]| path.iter().position(|(m, _)| m.ground.is_some() && m.feet().y > high - 0.1).unwrap_or(usize::MAX);
            let (i, old) = (up(&now), up(&before));
            assert!(i < old, "{high} m: up after {i} ticks, before {old}");
            let over = now.iter().filter(|(_, s)| s.over().is_some()).count() as f32 * TICK.as_secs_f32();
            assert!((over - takes).abs() < 0.06 && now.iter().all(|(_, s)| !s.hanging()), "{high} m took {over} s");
            assert!(level(&now[i].0) > leaves && !now[i + at(0.1)].0.low, "{high} m: {:?}", now[i].0);
            assert!(now.windows(2).all(|p| p[0].0.feet().distance(p[1].0.feet()) < 0.3), "{high} m: it jumped");
        }
        // Whoever walks hangs as ever.
        let walks = steered(&mut world([wall(2.6, 6.0)]), Vec3::X * -1.6, 2.0, false, false, |m, _, _| (Vec3::X, m.pos.x > -0.8 && m.ground.is_some() && m.feet().y < 0.5, false));
        assert!(walks.iter().any(|(_, s)| s.hanging()) && walks.iter().all(|(_, s)| !s.quick()));
    }

    #[test]
    fn a_space_while_one_gets_up_is_a_jump_off_the_top() {
        let keys = |moves: &Moves, _: usize| (Vec3::X, moves.over().is_some_and(|(done, _)| (0.3..0.45).contains(&done)));
        let leaves = |path: &[(Motion, Moves)]| path.iter().map(|(m, _)| m.feet().y).fold(0.0, f32::max);
        for high in [2.4, 3.0] {
            let (now, before) = (runs_at(high, FLOWS, keys), runs_at(high, Flow { hands: false, ..FLOWS }, keys));
            assert!((high + 0.8..high + 1.2).contains(&leaves(&now)), "{high} m: {} high", leaves(&now));
            assert!(leaves(&before) < high + 0.1);
        }
    }

    #[test]
    fn a_slope_pays() {
        // Falls towards +X, from 8 m up in the middle.
        let gains = |degrees: f32, flow: Flow| {
            let turn = Quat::from_rotation_z(-degrees.to_radians());
            let slope = (Collider::cuboid(34.0, 1.0, 6.0), Transform::from_translation(turn * Vec3::new(0.0, -0.5, 0.0) + Vec3::Y * 8.0).with_rotation(turn));
            let path = flows(&mut world([slope]), turn * Vec3::X * -14.0 + Vec3::Y * 8.05, 1.2, (true, true, true), flow, |_, _, i| (Vec3::X, false, i == 0));
            level(&path[at(1.1)].0) - level(&path[at(0.1)].0)
        };
        let (gentle, steep) = (gains(15.0, FLOWS), gains(25.0, FLOWS));
        assert!((1.5..2.6).contains(&gentle) && steep > gentle + 1.0, "{gentle} and {steep} in a second");
        assert!(gains(15.0, Flow { slopes: false, ..FLOWS }) < 0.8);
    }

    #[test]
    fn on_a_wall_shift_may_be_let_go() {
        let go = |flow: Flow| {
            let wall = block(Vec3::new(30.0, 6.0, 1.0), Vec3::new(4.0, 3.0, 1.0));
            let path = held(&mut world([wall]), Vec3::new(-12.0, 0.05, 0.0), 2.4, (true, true, true), at(0.5), flow, |_, _, i| (Vec3::X, i == at(0.1), false));
            (path.iter().filter(|(_, s)| s.wall().is_some()).count(), path.last().unwrap().0)
        };
        let (now, before) = (go(FLOWS), go(Flow { walls: false, ..FLOWS }));
        assert!(now.0 > before.0 + at(0.2) && before.0 > 0, "{} ticks, before {}", now.0, before.0);
        // And down from it one walks, for nobody asked for more.
        assert!(level(&now.1) < 4.7, "{:?}", now.1);
    }

    /// The body is round below and rolls over the rim. That is no slope, and nobody is thrown down by it.
    #[test]
    fn over_an_edge_one_falls_and_is_not_thrown_down() {
        let leaves = |flow: Flow, slides: bool| {
            let deck = block(Vec3::new(12.0, 3.0, 6.0), Vec3::new(-10.0, 1.5, 0.0));
            let path = flows(&mut world([deck]), Vec3::new(-9.0, 3.05, 0.0), 1.4, (true, true, true), flow, move |_, _, i| (Vec3::X, false, slides && i == 0));
            let i = path.iter().position(|(m, _)| m.ground.is_none()).unwrap();
            (path[i + 2].0.vel.y, path.iter().skip(i).find(|(m, _)| m.ground.is_some()).unwrap().0.pos.x)
        };
        for slides in [false, true] {
            let (now, before) = (leaves(FLOWS, slides), leaves(Flow { rims: false, ..FLOWS }, slides));
            assert!(now.0 > -1.0 && now.1 >= before.1, "{now:?}, before {before:?}, slides: {slides}");
        }
        assert!(leaves(Flow { rims: false, ..FLOWS }, true).0 < -4.0, "with the switch off it is as it was");
        // Off the end of a ramp one goes on the way it went.
        let turn = Quat::from_rotation_z(-20f32.to_radians());
        let slope = (Collider::cuboid(12.0, 1.0, 6.0), Transform::from_translation(turn * Vec3::new(0.0, -0.5, 0.0) + Vec3::Y * 6.0).with_rotation(turn));
        let path = flows(&mut world([slope]), turn * Vec3::X * -3.0 + Vec3::Y * 6.05, 1.5, (true, true, true), FLOWS, |_, _, i| (Vec3::X, false, i == 0));
        let i = path.iter().position(|(m, _)| m.ground.is_none() && m.pos.x > 5.0).unwrap();
        assert!((-6.0..-2.5).contains(&path[i + 1].0.vel.y), "{:?}", path[i + 1].0);
    }

    /// At a run and with a jump at a cable 2.9 m up, that falls by so much on 24 m.
    fn zips(falls: f32, seconds: f32, slant: f32, keys: impl Fn(&Motion, usize) -> (bool, bool) + Send + Sync + 'static) -> Vec<(Motion, Moves)> {
        world([])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                let on = Cable([Vec3::new(-10.0, 2.9, 0.0), Vec3::new(14.0, 2.9 - falls, 0.0)]);
                let (mut m, mut moves, r) = (Motion::standing_at(Vec3::new(-12.0, 0.05, -slant * 4.0)), Moves::default(), MovesRecipe::default());
                let way = Vec3::new(1.0, 0.0, slant).normalize();
                (0..10).for_each(|_| motion::advance(&mut m, &both.tall, Vec3::ZERO, false, TICK));
                m.vel = way * RUN;
                (0..at(seconds))
                    .map(|i| {
                        let (jump, crouch) = keys(&m, i);
                        let ask = Ask { way, sprint: true, jump, crouch, air: true, hangs: true, climb: None, cable: Some(on), keys: Vec2::Y, flow: FLOWS };
                        if !moves.advance(&mut m, &both, ask, &r, TICK) {
                            let wish = carried(&mut m, &moves, ask, way * RUN, &r, TICK);
                            motion::advance(&mut m, &both.tall, wish, jump, TICK);
                        }
                        (m, moves)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    #[test]
    fn along_a_cable_one_keeps_the_speed_and_goes_off_it_with_all_of_it() {
        let held = |path: &[(Motion, Moves)]| path.iter().filter(|(_, s)| s.gliding().is_some()).count();
        // Level: as fast as one came and no slower, to just before the end, and then on over the ground.
        let level_one = zips(0.0, 3.4, 0.0, |_, i| (i == at(0.25), false));
        assert!(held(&level_one) > at(1.8), "{} ticks on it", held(&level_one));
        let on_it: Vec<_> = level_one.iter().filter(|(_, s)| s.gliding().is_some()).map(|(m, _)| *m).collect();
        assert!(on_it.iter().all(|m| (RUN - 0.3..9.3).contains(&level(m))), "{:?}", on_it.last());
        assert!(on_it.iter().skip(at(0.5)).all(|m| (m.feet().y - 0.9).abs() < 0.03 && m.pos.z.abs() < 0.05), "{:?}", on_it.last());
        assert!((12.0..13.4).contains(&on_it.last().unwrap().pos.x), "{:?}", on_it.last());
        assert!(level_one.windows(2).all(|p| p[0].0.feet().distance(p[1].0.feet()) < 0.3), "it jumped");
        // Uphill it gets slower, downhill faster. The jump comes early enough to reach a cable that climbs.
        let speeds = |path: &[(Motion, Moves)]| path.iter().filter(|(_, s)| s.gliding().is_some()).map(|(m, _)| m.vel.length()).collect::<Vec<_>>();
        let (up, down) = (speeds(&zips(-6.0, 1.6, 0.0, |_, i| (i == at(0.05), false))), speeds(&zips(3.0, 1.0, 0.0, |_, i| (i == at(0.05), false))));
        assert!(up.len() > at(0.5) && up.windows(2).all(|v| v[1] < v[0]), "{up:?}");
        assert!(down.len() > at(0.3) && down.windows(2).skip(1).all(|v| v[1] > v[0]), "{down:?}");
        // Space: off it, up, with all the speed; and not back on to it at once.
        let off = zips(0.0, 2.2, 0.0, |_, i| (i == at(0.25) || i == at(1.2), false));
        let (leaves, _) = off[at(1.2) + 1];
        assert!(leaves.vel.y > 4.5 && level(&leaves) > RUN, "{leaves:?}");
        assert!(off[at(1.2)..at(1.6)].iter().all(|(_, s)| s.gliding().is_none()));
        // And the cable, 2.9 m up, does not go through the body on the way.
        assert!(off[at(1.2) + 1..].iter().all(|(m, _)| m.feet().y + 1.75 < 2.9 || m.pos.z.abs() > 0.2), "{:?}", off.iter().skip(at(1.2)).find(|(m, _)| m.feet().y + 1.75 >= 2.9).map(|(m, _)| m.pos));
        // A second Space right after the grab is part of the jump at it.
        let twice = zips(0.0, 1.6, 0.0, |_, i| (i == at(0.25) || i == at(0.45), false));
        assert!(twice[at(0.5)..].iter().all(|(_, s)| s.gliding().is_some()));
        // Space shortly before the end: on between the posts of the gate there, or clear of them, and never into one.
        for from in [7.0, 8.5, 9.5, 10.0, 10.5, 11.0, 11.5, 12.0, 12.5] {
            // Pressed once: held down it is the second jump as well, in the next tick, and that one goes straight ahead.
            let then = zips(0.0, 3.6, 0.0, |_, i| (i == at(0.25), false)).iter().position(|(m, _)| m.pos.x > from).unwrap();
            let path = zips(0.0, 3.6, 0.0, move |_, i| (i == at(0.25) || i == then, false));
            let (there, _) = path.iter().find(|(m, _)| m.pos.x > 14.0 + GATE).unwrap();
            assert!(level(there) > RUN - 0.3 && !(0.9..1.8).contains(&there.pos.z.abs()), "off it at {from}: {there:?}");
            assert!(from > 8.0 || there.pos.z.abs() > 1.8, "no jump to the side at {from}");
        }
        // Ctrl lets go.
        let drops = zips(0.0, 1.6, 0.0, |_, i| (i == at(0.25), i == at(1.0)));
        assert!(drops[at(1.0)..].iter().all(|(_, s)| s.gliding().is_none()) && drops.last().unwrap().0.vel.y <= 0.0);
        // Who crosses under it with a jump is not held, and who runs under it neither.
        assert_eq!(held(&zips(0.0, 1.5, 1.3, |_, i| (i == at(0.25), false))), 0);
        assert_eq!(held(&zips(0.0, 1.5, 0.0, |_, _| (false, false))), 0);
    }

    /// On foot into a portal and out of a ceiling: what one falls with there is not the old ground's business.
    #[test]
    fn whoever_is_put_elsewhere_falling_goes_on_falling() {
        let fell = |stops: bool| {
            world([])
                .world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (tall, short, filter) = (motion::body_collider(), motion::low_collider(), SpatialQueryFilter::default());
                    let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &short, filter: &filter } };
                    let (mut m, mut moves, r) = (Motion::standing_at(Vec3::Y * 0.05), Moves::default(), MovesRecipe::default());
                    let ask = Ask { way: Vec3::X, sprint: true, jump: false, crouch: false, air: true, hangs: true, climb: None, cable: None, keys: Vec2::Y, flow: FLOWS };
                    for _ in 0..20 {
                        if !moves.advance(&mut m, &both, ask, &r, TICK) {
                            motion::advance(&mut m, &both.tall, Vec3::X * RUN, false, TICK);
                        }
                    }
                    assert!(m.ground.is_some());
                    m = Motion { vel: Vec3::NEG_Y * 8.0, ground: None, ..Motion::standing_at(Vec3::new(0.0, 9.0, 0.0)) };
                    if stops {
                        moves.stop();
                    }
                    moves.advance(&mut m, &both, ask, &r, TICK);
                    m.vel.y
                })
                .unwrap()
        };
        assert!(fell(true) < -7.9, "{}", fell(true));
        assert!(fell(false) > -0.1, "the test shows nothing");
    }

    /// Low in the air a sprinter keeps the speed, whatever the switches say: so it always was.
    #[test]
    fn low_in_the_air_nothing_is_lost() {
        let mut m = Motion { vel: Vec3::new(9.5, -1.0, 0.0), ground: None, ..Motion::standing_at(Vec3::Y * 4.0) };
        m.crouch();
        for flow in [FLOWS, Flow::default()] {
            let ask = Ask { way: Vec3::X, sprint: true, jump: false, crouch: false, air: true, hangs: true, climb: None, cable: None, keys: Vec2::Y, flow };
            assert!((carried(&mut m, &Moves::default(), ask, Vec3::X * 2.0, &MovesRecipe::default(), TICK).x - 9.5).abs() < 1e-3);
        }
    }
}
