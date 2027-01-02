//! Nobody stands still on rock as steep as a roof: after a moment the soles look for a hold, and then one slips down, slowly at first
//! (note 168, switch `slips_steep`). Only on what nobody built, and not where one has just climbed up. Any key ends it: up to 48 degrees
//! one walks as ever. Beyond some 36 degrees an ankle does not bend far enough to stand with a whole sole.

use bevy::prelude::*;

/// Who stands that long and wants nothing begins to slip: nobody does between two steps.
const WAITS: f32 = 0.3;
/// For so long the soles look for a hold, and nothing moves yet.
pub const SEEKS: f32 = 0.5;
/// Then it gets faster by so much each second, up to this speed.
const GAINS: f32 = 1.5;
const FASTEST: f32 = 2.5;
/// Where the rock is less steep again one comes to rest this quickly.
const HOLDS: f32 = 8.0;
/// But only after so long: rock is uneven, and over each small hump one would stop and begin anew.
const COASTS: f32 = 0.25;
/// Nobody who only stands there slips over an edge. The ground ahead is felt for at so many spots, so far apart ...
pub const SPOTS: usize = 6;
pub const APART: f32 = 0.25;
/// ... and where it falls too steeply to stand on for more than this in one go, that is an edge: rock rarely breaks off sharply.
const DROP: f32 = 1.0;
const FALLS: f32 = 47.0;
/// So far below the feet ground is still looked for.
pub const DEEP: f32 = 3.0;
/// So near to where an edge was found nobody begins to slip again.
const SHY: f32 = 0.5;
/// Nobody slips off so near to where they have climbed up.
const SPARED: f32 = 1.5;

/// How somebody slips, for who draws the body.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slipping {
    /// Down along the ground, of length 1.
    pub way: Vec3,
    /// Metres a second that way.
    pub speed: f32,
    /// Seconds since it began; up to `SEEKS` the soles only look for a hold.
    pub since: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Slips {
    still: f32,
    now: Option<Slipping>,
    climbed: Option<Vec3>,
    /// Seconds since it was last steep enough.
    eased: f32,
    /// Where the feet were a tick ago, and where there was an edge ahead.
    last: Option<Vec3>,
    edge: Option<Vec3>,
}

/// Whether there is an edge ahead: how far the ground at each of the spots lies below the ground under the body, if there is any. Not below
/// the feet: on a slope those hang a little over the rock, and the first step down would look steeper than it is.
pub fn breaks_off(below: impl IntoIterator<Item = Option<f32>>) -> bool {
    let (mut last, mut falls) = (0.0, 0.0);
    for here in below {
        let Some(here) = here else { return true };
        let down = here - last;
        falls = if down > APART * FALLS.to_radians().tan() { falls + down } else { 0.0 };
        if falls > DROP {
            return true;
        }
        last = here;
    }
    false
}

/// Whether what has this name was there before anybody built anything.
pub fn nobody_built(name: &str) -> bool {
    name == "Ground" || ["Giant_", "Scree_", "boulder"].iter().any(|n| name.starts_with(n))
}

fn steep(up: Vec3) -> f32 {
    up.y.clamp(-1.0, 1.0).acos().to_degrees()
}

impl Slips {
    pub fn now(&self) -> Option<Slipping> {
        self.now
    }

    /// A slide, a wall or a ladder has the body.
    pub fn stop(&mut self) {
        (self.now, self.still, self.eased) = (None, 0.0, 0.0);
    }

    /// One is climbing up over an edge, and the feet are here.
    pub fn climbs(&mut self, feet: Vec3) {
        (self.climbed, self.now, self.still) = (Some(feet), None, 0.0);
    }

    /// One tick on the ground with the feet here. `up` is how the ground lies that carries the body; `under` asks how it lies under the
    /// middle of the body and whether nobody built it, and is asked only where the other is steep: on a step or a ledge the body leans on an
    /// edge, and the ground itself is level. `goes_on`: whether there is ground that way. It slips from the first of the two angles and holds again below the second. What speed over
    /// the ground that gives.
    pub fn step(&mut self, feet: Vec3, up: Option<Vec3>, wants: bool, (from, holds): (f32, f32), under: impl FnOnce() -> Option<(Vec3, bool)>, goes_on: impl Fn(Vec3) -> bool, secs: f32) -> Vec3 {
        let moved = self.last.replace(feet).map_or(Vec3::ZERO, |last| (feet - last).with_y(0.0));
        if self.edge.is_some_and(|at| at.distance(feet) > SHY) {
            self.edge = None;
        }
        if self.climbed.is_some_and(|at| at.distance(feet) > SPARED) {
            self.climbed = None;
        }
        let limit = if self.now.is_some() { holds.min(from) } else { from };
        // At 90 never.
        if wants || up.is_none() && self.now.is_none() || from > 89.9 || self.climbed.is_some() {
            self.stop();
            return Vec3::ZERO;
        }
        let lies = up.filter(|up| steep(*up) > limit).and_then(|_| under());
        let down = |up: Vec3| (Vec3::NEG_Y + up * up.y).normalize_or_zero();
        let lies = lies.filter(|(up, natural)| *natural && steep(*up) > limit).map(|l| l.0);
        let way = lies.map(down).or(self.now.map(|n| n.way));
        // Where the rock makes a crease one goes along that, and not the way the rock under the foot falls: so both ways are asked.
        let goes = Some(moved).filter(|m| self.now.is_some() && (0.05..5.0).contains(&(m.length() / secs))).map(Vec3::normalize);
        if self.edge.is_none() && [way, goes].into_iter().flatten().any(|way| !goes_on(way)) {
            self.edge = Some(feet);
        }
        let edge = self.edge.is_some();
        let Some(up) = lies.filter(|_| !edge) else {
            self.still = 0.0;
            self.eased += secs;
            let slows = if edge || self.eased > COASTS { HOLDS * secs } else { 0.0 };
            self.now = self.now.map(|n| Slipping { speed: n.speed - slows, since: n.since + secs, ..n }).filter(|n| n.speed > 0.0);
            return self.now.map_or(Vec3::ZERO, |n| n.way.with_y(0.0) * n.speed);
        };
        self.eased = 0.0;
        self.still += secs;
        if self.now.is_none() && self.still < WAITS {
            return Vec3::ZERO;
        }
        let since = self.now.map_or(0.0, |n| n.since + secs);
        let speed = (self.now.map_or(0.0, |n| n.speed) + if since > SEEKS { GAINS * secs } else { 0.0 }).min(FASTEST);
        let way = down(up);
        self.now = Some(Slipping { way, speed, since });
        way.with_y(0.0) * speed
    }
}

#[cfg(test)]
mod tests {
    use super::super::motion::tests::{TICK, block, ramp, world};
    use super::super::motion::{self, Motion, Solids};
    use super::*;
    use avian3d::prelude::*;
    use bevy::ecs::system::RunSystemOnce;

    const ANGLES: (f32, f32) = (38.0, 34.0);

    /// So many seconds on a ramp so steep that rises towards +X, set down 3 m along it. In each tick `keys` says how one wants to go.
    fn on(degrees: f32, natural: bool, climbed: bool, seconds: f32, keys: impl Fn(f32) -> Vec3 + Send + Sync + 'static) -> Vec<(Motion, Slips)> {
        world([ramp(degrees), block(Vec3::new(0.1, 0.1, 0.1), Vec3::new(-15.0, 0.1, 0.0))])
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let feet = Vec3::new(3.0, 3.0 * degrees.to_radians().tan() + 0.3, 0.0);
                let (mut m, mut slips) = (Motion::standing_at(feet), Slips::default());
                if climbed {
                    slips.climbs(feet);
                }
                let secs = TICK.as_secs_f32();
                (0..(seconds / secs) as usize)
                    .map(|i| {
                        let wish = keys(i as f32 * secs);
                        let down = slips.step(m.feet(), m.ground, wish != Vec3::ZERO, ANGLES, || m.ground.map(|up| (up, natural)), |_| true, secs);
                        motion::advance(&mut m, &solids, wish + down, false, TICK);
                        (m, slips)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    fn slid(path: &[(Motion, Slips)]) -> f32 {
        // The drop on to the ramp is over by then.
        path.last().unwrap().0.pos.distance(path[20].0.pos)
    }

    #[test]
    fn on_steep_rock_one_slips_slowly_and_on_a_roof_not() {
        let still = |_| Vec3::ZERO;
        let path = on(42.0, true, false, 3.0, still);
        let at = |s: f32| path[(s / TICK.as_secs_f32()) as usize];
        assert!(at(0.95).0.pos.distance(at(0.5).0.pos) < 0.02, "it waits and looks for a hold first");
        assert!((0.8..4.0).contains(&slid(&path)), "{}", slid(&path));
        let last = path.last().unwrap();
        assert!(last.0.pos.x < 3.0 && last.0.ground.is_some(), "down, and on the ground all the way");
        let now = last.1.now().unwrap();
        assert!(now.way.y < -0.5 && now.way.x < -0.5 && (now.way.length() - 1.0).abs() < 1e-3, "{now:?}");
        assert!(path.windows(2).all(|w| w[1].1.now().map_or(0.0, |n| n.speed) - w[0].1.now().map_or(0.0, |n| n.speed) < 0.05), "no jerk");
        for (degrees, natural, climbed) in [(42.0, false, false), (42.0, true, true), (36.0, true, false), (20.0, true, false)] {
            let path = on(degrees, natural, climbed, 3.0, still);
            assert!(slid(&path) < 0.03, "{degrees} {natural} {climbed}: {}", slid(&path));
        }
    }

    #[test]
    fn any_key_ends_it_and_one_goes_up_as_ever() {
        let path = on(42.0, true, false, 4.0, |t| if t > 2.0 { Vec3::X * 4.0 } else { Vec3::ZERO });
        let (turned, last) = (path[(2.0 / TICK.as_secs_f32()) as usize].0, path.last().unwrap());
        assert!(last.1.now().is_none() && last.0.pos.x > turned.pos.x + 2.0, "{} then {}", turned.pos, last.0.pos);
    }

    #[test]
    fn it_holds_again_only_where_it_is_less_steep() {
        let up = |degrees: f32| Vec3::new(-degrees.to_radians().sin(), degrees.to_radians().cos(), 0.0);
        let mut slips = Slips::default();
        let mut goes = |degrees: f32, lies: f32, angles: (f32, f32), ticks: usize, edge: bool| {
            slips.edge = None;
            for _ in 0..ticks {
                slips.step(Vec3::ZERO, Some(up(degrees)), false, angles, || Some((up(lies), true)), |_| !edge, 1.0 / 64.0);
            }
            slips.now().is_some()
        };
        assert!(!goes(45.0, 45.0, ANGLES, 200, true), "not over an edge");
        let mut go = |degrees, lies, angles, ticks| goes(degrees, lies, angles, ticks, false);
        assert!(!go(36.0, 36.0, ANGLES, 200), "not yet steep enough");
        assert!(go(39.0, 39.0, ANGLES, 60) && go(36.0, 36.0, ANGLES, 60), "on its way it goes on");
        assert!(go(33.0, 33.0, ANGLES, 1) && go(39.0, 39.0, ANGLES, 1), "over a small hump it goes on");
        assert!(!go(33.0, 33.0, ANGLES, 40) && !go(36.0, 36.0, ANGLES, 200), "held, it stays");
        assert!(!go(45.0, 2.0, ANGLES, 200), "on the edge of a step the ground is level");
        assert!(!go(45.0, 45.0, (90.0, 34.0), 200), "90 is never");
    }

    #[test]
    fn an_edge_is_felt_for_however_the_rock_breaks_off() {
        let ahead = |lies: fn(f32) -> f32| breaks_off((1..=SPOTS).map(|i| Some(lies(i as f32 * APART))));
        assert!(!ahead(|x| x * 0.87), "41 degrees all the way");
        assert!(!ahead(|x| x * 0.87 + if x > 0.4 { 0.6 } else { 0.0 }), "a step of 60 cm");
        assert!(ahead(|x| x * 0.87 + if x > 0.4 { 1.5 } else { 0.0 }), "a sharp edge");
        assert!(ahead(|x| x * 0.87 + (x - 0.4).max(0.0) * 1.3), "rock that only turns to 65 degrees");
        assert!(breaks_off([Some(0.2), None]), "nothing there at all");
        assert!(!ahead(|x| x * 1.0), "45 degrees all the way: one slips, and can stand");
        // The rock at -21.45, 4.08 as it was measured: 49 to 58 degrees in uneven pieces, and nearly 4 m down (2 January).
        assert!(breaks_off([0.22, 0.51, 0.83, 1.23, 1.55, 1.95].map(Some)), "rock that gets steeper bit by bit");
    }

    /// The crease at -21.5, 4.08 (2 January): the rock under the foot falls towards -Z, the other side of the crease is in the way, and so
    /// one slips towards +X, where it breaks off.
    #[test]
    fn in_a_crease_the_edge_is_looked_for_where_one_goes() {
        let (up, mut slips, mut feet) = (Vec3::new(0.0, 0.7, -0.7).normalize(), Slips::default(), Vec3::ZERO);
        let secs = 1.0 / 64.0;
        for _ in 0..64 * 20 {
            let goes = slips.step(feet, Some(up), false, ANGLES, || Some((up, true)), |way| way.x < 0.5 || feet.x < 1.0, secs);
            feet.x += goes.length() * secs;
        }
        assert!((0.9..1.3).contains(&feet.x), "{feet}");
        assert!(slips.now().is_none());
        // Whoever walks on is free of it.
        feet.x += 2.0;
        (0..64 * 2).for_each(|_| _ = slips.step(feet, Some(up), false, ANGLES, || Some((up, true)), |_| true, secs));
        assert!(slips.now().is_some());
    }

    #[test]
    fn what_somebody_built_holds() {
        assert!(["Ground", "Giant_Pile", "Scree_B", "boulder_3_082"].iter().all(|n| nobody_built(n)));
        assert!(["", "Shed_Roof", "Lap_Step_Boulder", "Course_Deck_1", "Well_Foot"].iter().all(|n| !nobody_built(n)));
    }
}
