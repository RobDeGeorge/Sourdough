//! A meter for legs (note 168): real collision, the real walk of the player, and every picture of every leg held against what the
//! one real person of `takes.bin` ever did. It changes nothing in the game.
//!
//! What a joint may do is the range it has in all takes, squatting and lifting boxes included, and a little more. What a planted foot
//! may do is what his did. Flat ground is measured along with the rest: what the meter finds there is its own error, or a fault
//! that has nothing to do with the ground.

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use std::collections::BTreeMap;

use super::*;
use crate::player::motion::{Motion, Solids, advance, body_collider};
use crate::player::motion::tests::{TICK, block, world};
use crate::world::gait::tests::made;

/// So many pictures of a leg may be over a limit. Only ever to be lowered.
const ALLOWED: usize = 0;

/// Of each: its name, whether below is as wrong as above, and how much more than the recordings have is let pass.
const KINDS: [(&str, bool, f32); 17] = [
    ("knee bend, deg", true, 4.0),
    ("knee bent sideways, deg", true, 4.0),
    ("knee points aside, deg", true, 8.0),
    ("thigh fore and aft, deg", true, 5.0),
    ("thigh aside, deg", true, 4.0),
    ("ankle up and down, deg", true, 5.0),
    ("ankle turned, deg", true, 5.0),
    ("ankle tilted, deg", true, 5.0),
    ("sole off the ground's slant, deg", false, 5.0),
    ("foot in the ground, cm", false, 1.5),
    ("planted foot in the air, cm", false, 1.5),
    ("planted foot drawn elsewhere, cm", false, 1.5),
    ("planted foot slides, m/s", false, 0.2),
    ("foot moves about, m/s", false, 1.0),
    ("knee moves about, m/s", false, 1.0),
    ("hips beside the feet, cm", false, 3.0),
    ("stands with both knees bent, deg", false, 5.0),
];
const N: usize = KINDS.len();
/// What of these is asked of him for each way of going by itself: the others are what a joint can do at all.
const BY_GAIT: std::ops::Range<usize> = 8..N;

/// A leg and the hips it hangs from, in the world.
#[derive(Clone, Copy)]
struct Seen {
    hips: Vec3,
    /// Hip, knee, ankle, ball.
    at: [Vec3; 4],
    /// Hips, thigh, shin, foot.
    turn: [Quat; 4],
    planted: bool,
    /// With the heel too.
    flat: bool,
}

fn of_pose(p: &Pose, leg: usize, planted: bool, flat: bool) -> Seen {
    let [_, thigh, _, shin, foot, toe] = LEGS[leg];
    Seen { hips: p.at[HIPS], at: [p.at[thigh], p.at[shin], p.at[foot], p.at[toe]], turn: [p.turn[HIPS], p.turn[thigh], p.turn[shin], p.turn[foot]], planted, flat }
}

fn of_row(row: &Row, rest: &Places, leg: usize) -> Seen {
    let [_, thigh, _, shin, foot, toe] = LEGS[leg];
    let (whole, t) = (facing(row.yaw), THIGHS[leg]);
    let hips = Vec3::new(row.at.x, 0.0, row.at.y) + whole * row.hips;
    let turn = [0, t, t + 1, t + 2].map(|b| whole * row.turns[b]);
    let hip = hips + turn[0] * (rest[thigh] - rest[HIPS]);
    let knee = hip + turn[1] * (rest[shin] - rest[thigh]);
    let ankle = knee + turn[2] * (rest[foot] - rest[shin]);
    Seen { hips, at: [hip, knee, ankle, ankle + turn[3] * (rest[toe] - rest[foot])], turn, planted: row.down[leg], flat: row.down[leg] && row.heel[leg] }
}

/// All numbers of one leg in one picture; none where a thing cannot be asked. `held`: where the game says the ball of it is.
fn measured(rest: &Places, leg: usize, now: &[Seen; 2], was: Option<(&[Seen; 2], f32)>, stands: bool, held: Option<Vec3>, ground: &dyn Fn(Vec3) -> Option<(f32, Vec3)>) -> [Option<f32>; N] {
    let s = &now[leg];
    let out = side(leg);
    let mut n = [None; N];
    let (upper, lower) = ((s.at[1] - s.at[0]).normalize_or(Vec3::NEG_Y), (s.at[2] - s.at[1]).normalize_or(Vec3::NEG_Y));
    let across = s.turn[1] * Vec3::X;
    let bend = (-upper.cross(lower).dot(across)).atan2(upper.dot(lower));
    n[0] = Some(bend.to_degrees());
    n[1] = Some((lower.dot(across) * out).clamp(-1.0, 1.0).asin().to_degrees());
    let seen = s.turn[0].inverse();
    let whole = (s.at[2] - s.at[0]).normalize_or(Vec3::NEG_Y);
    let off = s.at[1] - s.at[0];
    let points = seen * (off - whole * off.dot(whole));
    // A straight leg has a knee that points nowhere.
    n[2] = (points.length() > 0.06).then(|| (points.x * out).atan2(-points.z).to_degrees());
    let thigh = seen * upper;
    n[3] = Some((-thigh.z).atan2(-thigh.y).to_degrees());
    n[4] = Some((thigh.x * out).clamp(-1.0, 1.0).asin().to_degrees());
    let ankle = s.turn[2].inverse() * s.turn[3];
    let (ahead, aside) = (ankle * Vec3::NEG_Z, ankle * Vec3::X);
    n[5] = Some(ahead.y.clamp(-1.0, 1.0).asin().to_degrees());
    n[6] = Some((ahead.x * out).atan2(-ahead.z).to_degrees());
    n[7] = Some((aside.y * out).clamp(-1.0, 1.0).asin().to_degrees());
    // Under the heel, a little behind the ankle, and under the ball.
    let [.., foot, toe] = LEGS[leg];
    let soles = [s.at[2] + s.turn[3] * Vec3::new(0.0, -rest[foot].y, 0.04), s.at[3] + s.turn[3] * Vec3::new(0.0, -rest[toe].y, 0.0)];
    let under = soles.map(|p| ground(p).map(|(high, up)| (high - p.y, up)));
    if s.flat && let Some((_, up)) = under[1].or(under[0]) {
        n[8] = Some((s.turn[3] * Vec3::Y).angle_between(up).to_degrees());
    }
    let deep: Vec<f32> = under.iter().flatten().map(|(by, _)| by * 100.0).collect();
    n[9] = deep.iter().copied().reduce(f32::max);
    if s.planted && deep.len() == 2 {
        n[10] = deep.iter().copied().reduce(f32::max).map(|by| -by);
    }
    if let Some(held) = held {
        n[11] = Some((s.at[3] - held).length() * 100.0);
    }
    if let Some((was, dt)) = was {
        let w = &was[leg];
        if s.flat && w.flat {
            n[12] = Some((s.at[3] - w.at[3]).with_y(0.0).length() / dt);
        }
        // As the hips see it: where one goes oneself has nothing to do with it.
        n[13] = Some(((s.at[3] - s.hips) - (w.at[3] - w.hips)).length() / dt);
        n[14] = Some(((s.at[1] - s.hips) - (w.at[1] - w.hips)).length() / dt);
    }
    if stands && leg == 0 {
        let [a, b] = [0, 1].map(|l| (now[l].at[2] + now[l].at[3]) * 0.5).map(|p| p.with_y(0.0));
        let carried = match (now[0].planted, now[1].planted) {
            (true, true) => Some(a + (b - a) * ((s.hips.with_y(0.0) - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0)),
            (true, false) => Some(a),
            (false, true) => Some(b),
            _ => None,
        };
        n[15] = carried.map(|c| c.distance(s.hips.with_y(0.0)) * 100.0);
        let bends = [0, 1].map(|l| (now[l].at[1] - now[l].at[0]).angle_between(now[l].at[2] - now[l].at[1]).to_degrees());
        n[16] = Some(bends[0].min(bends[1]));
    }
    n
}

const GAITS: [&str; 3] = ["stands", "walks", "runs"];

fn gait(fast: f32) -> usize {
    if fast < 0.3 { 0 } else if fast < 2.6 { 1 } else { 2 }
}

/// From where to where he goes in each, by gait: all but one in a thousand at either end, and that little more.
fn limits(takes: &Takes, rest: &Places) -> [[(f32, f32); N]; 3] {
    let mut all: [[Vec<f32>; N]; 3] = Default::default();
    let flat = |_: Vec3| Some((0.0, Vec3::Y));
    for i in 1..takes.rows.len() {
        let (row, last) = (&takes.rows[i], &takes.rows[i - 1]);
        // Not the slides, which were set by hand, and not across a cut.
        if takes.slides.iter().any(|s| (*s..s + 3).contains(&i)) || row.take != last.take {
            continue;
        }
        let (now, was) = ([0, 1].map(|l| of_row(row, rest, l)), [0, 1].map(|l| of_row(last, rest, l)));
        let fast = gait(row.at.distance(last.at) * FPS);
        let still = takes.stands.iter().any(|s| (s.0..s.1).contains(&i));
        for leg in 0..2 {
            let n = measured(rest, leg, &now, Some((&was, 1.0 / FPS)), still, None, &flat);
            for (k, x) in n.into_iter().enumerate() {
                all[fast][k].extend(x);
            }
        }
    }
    let range = |mut v: Vec<f32>, k: usize| {
        v.sort_by(f32::total_cmp);
        let at = |share: f32| v.get(((v.len().max(1) - 1) as f32 * share) as usize).copied();
        let more = KINDS[k].2;
        // What no recording can tell, as how far a foot is drawn from where it is held, may be nothing but the little.
        (if KINDS[k].1 { at(0.001).map_or(f32::MIN, |x| x - more) } else { f32::MIN }, at(0.999).unwrap_or(0.0) + more)
    };
    [0, 1, 2].map(|g| std::array::from_fn(|k| range(if BY_GAIT.contains(&k) && k < 15 { all[g][k].clone() } else { all.iter().flat_map(|a| a[k].iter().copied()).collect() }, k)))
}

/// What lies there, and where one stands and which way one goes.
struct Place {
    name: &'static str,
    solids: Vec<(Collider, Transform)>,
    from: Vec3,
    way: Vec3,
}

fn places() -> Vec<Place> {
    let mut all = vec![Place { name: "flat", solids: vec![], from: Vec3::ZERO, way: Vec3::X }];
    for (degrees, names) in [(10.0f32, ["10 up", "10 down", "10 along"]), (20.0, ["20 up", "20 down", "20 along"]), (30.0, ["30 up", "30 down", "30 along"]), (40.0, ["40 up", "40 down", "40 along"])] {
        let turn = Quat::from_rotation_z(degrees.to_radians());
        let hill = || vec![(Collider::cuboid(60.0, 1.0, 40.0), Transform::from_translation(Vec3::Y * 20.0 + turn * Vec3::NEG_Y * 0.5).with_rotation(turn))];
        for (name, way) in names.into_iter().zip([Vec3::X, Vec3::NEG_X, Vec3::Z]) {
            all.push(Place { name, solids: hill(), from: Vec3::Y * 20.0, way });
        }
    }
    let stairs = || (0..12).map(|i| { let top = 0.18 * (i + 1) as f32; block(Vec3::new(0.30, top, 6.0), Vec3::new(1.15 + 0.30 * i as f32, top * 0.5, 0.0)) }).chain([block(Vec3::new(12.0, 2.16, 6.0), Vec3::new(10.6, 1.08, 0.0))]).collect::<Vec<_>>();
    all.push(Place { name: "stairs up", solids: stairs(), from: Vec3::ZERO, way: Vec3::X });
    all.push(Place { name: "stairs down", solids: stairs(), from: Vec3::new(5.6, 2.2, 0.0), way: Vec3::NEG_X });
    all.push(Place { name: "on the stairs", solids: stairs(), from: Vec3::new(2.63, 1.2, 0.0), way: Vec3::Z });
    let log = || vec![(Collider::capsule(0.16, 8.0), Transform::from_xyz(1.6, 0.10, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)))];
    all.push(Place { name: "log", solids: log(), from: Vec3::ZERO, way: Vec3::X });
    all.push(Place { name: "on the log", solids: log(), from: Vec3::new(1.6, 0.4, 0.0), way: Vec3::new(0.3, 0.0, 1.0).normalize() });
    let boulder = || vec![(Collider::sphere(0.9), Transform::from_xyz(1.9, -0.50, 0.0))];
    all.push(Place { name: "low boulder", solids: boulder(), from: Vec3::ZERO, way: Vec3::X });
    all.push(Place { name: "low boulder's side", solids: boulder(), from: Vec3::new(1.9, 0.5, 0.35), way: Vec3::X });
    all.push(Place { name: "boulder, run into", solids: vec![(Collider::sphere(1.1), Transform::from_xyz(3.6, 0.15, 0.25))], from: Vec3::ZERO, way: Vec3::X });
    let wall = |turn: f32| vec![(Collider::cuboid(0.5, 4.0, 14.0), Transform::from_xyz(3.6, 2.0, 0.0).with_rotation(Quat::from_rotation_y(turn)))];
    all.push(Place { name: "wall", solids: wall(0.0), from: Vec3::ZERO, way: Vec3::X });
    all.push(Place { name: "wall aslant", solids: wall(0.7), from: Vec3::ZERO, way: Vec3::X });
    // Humps and hollows of a hand's height, half a metre to two metres across.
    let high = |x: f32, z: f32| 0.35 + 0.07 * (x * 3.1 + z * 1.3).sin() + 0.06 * (z * 4.3 - x * 1.9).sin() + 0.04 * (x * 7.7 + 1.0).sin() * (z * 6.1).cos();
    let heights = (0..161).map(|i| (0..161).map(|k| high((i as f32 - 80.0) * 0.2, (k as f32 - 80.0) * 0.2)).collect()).collect::<Vec<Vec<f32>>>();
    all.push(Place { name: "rough", solids: vec![(Collider::heightfield(heights, Vec3::new(32.0, 1.0, 32.0)), Transform::default())], from: Vec3::Y * 0.6, way: Vec3::new(0.8, 0.0, 0.6) });
    all
}

/// Too much of something: which, by how much over the limit, how much it was.
#[derive(Clone, Copy, Default)]
struct Count {
    many: usize,
    of: usize,
    worst: (f32, f32),
}

/// As `body.rs` asks for the ground: a ray from over the soles, and nothing where it is too far or too steep.
fn ground(space: &SpatialQuery, soles: f32, at: Vec3) -> (f32, Vec3) {
    let from = at.with_y(soles + 0.55);
    match space.cast_ray(from, Dir3::NEG_Y, 1.30, true, &default()) {
        Some(hit) if hit.normal.y > 0.5 && hit.distance > 0.0 => (from.y - hit.distance, hit.normal),
        _ => (soles, Vec3::ZERO),
    }
}

/// And for a wall.
fn wall(space: &SpatialQuery, feet: Vec3, way: Vec3) -> Option<(Vec3, Vec3)> {
    let way = Dir3::new(way).ok()?;
    let at = |high: f32, far: f32| space.cast_ray(feet + Vec3::Y * high, way, far, true, &default()).filter(|hit| hit.distance > 0.0 && hit.normal.y.abs() < 0.35);
    let low = at(0.45, 0.9)?;
    at(0.75, low.distance + 0.15).filter(|high| low.distance - high.distance < 0.15)?;
    let out = low.normal.with_y(0.0).normalize_or_zero();
    (out.dot(*way) < -0.2).then_some((feet + *way * low.distance, out))
}

/// One goes there: stands, goes, and stands again, at each speed and looking this way and that. Every number that is over its limit.
fn goes(place: Place, limits: &[[(f32, f32); N]; 3]) -> BTreeMap<(usize, usize), Count> {
    let limits = *limits;
    let mut app = world(place.solids);
    let (from, way) = (place.from, place.way);
    app.world_mut()
        .run_system_once(move |query: MoveAndSlide| {
            let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
            let solids = Solids { query: &query, shape: &shape, filter: &filter };
            let space = &query.spatial_query;
            let (rest, _) = made();
            let dt = TICK.as_secs_f32();
            let mut all = BTreeMap::<(usize, usize), Count>::new();
            let ahead = (-way.x).atan2(-way.z);
            for (fast, looks) in [(1.6f32, 0.0f32), (4.6, 0.0), (8.4, 0.0), (4.6, 0.8), (4.6, -1.57), (1.6, 3.14)] {
                let mut lives = Lives::new(&rest);
                lives.ease = 1.0;
                let yaw = wrap(ahead + looks);
                let mut m = Motion::standing_at(from);
                (0..40).for_each(|_| advance(&mut m, &solids, Vec3::ZERO, false, TICK));
                let (stood, gone) = ((2.5 / dt) as usize, (1.5 / dt) as usize);
                let mut last: Option<([Seen; 2], [bool; 2])> = None;
                for i in 0..2 * stood + gone {
                    let goes = (stood..stood + gone).contains(&i);
                    advance(&mut m, &solids, if goes { way * fast } else { Vec3::ZERO }, false, TICK);
                    let feet = m.feet();
                    lives.walls = [1.0, -1.0].map(|by| wall(space, feet, facing(yaw) * Vec3::NEG_Z * by));
                    let moment = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel: m.vel, ground: m.ground.is_some(), low: false, sliding: false, dt };
                    let pose = lives.step(&moment, &rest, None, &|at| ground(space, feet.y, at));
                    let heel = lives.takes.rows[lives.now as usize].heel;
                    let held = lives.feet.map(|f| f.held);
                    let now = [0, 1].map(|l| of_pose(&pose, l, held[l].is_some(), held[l].is_some() && (heel[l] || lives.plays)));
                    // A second to come to rest, and nothing of a fall.
                    if i as f32 * dt > 1.0 && moment.ground {
                        let g = gait(m.vel.with_y(0.0).length());
                        let state = if !goes && i > stood && i < stood + gone + (0.6 / dt) as usize { 3 } else { g };
                        let still = g == 0 && !goes && (i < stood || i > stood + gone + (1.5 / dt) as usize);
                        for leg in 0..2 {
                            // Where it is held, as high as the ground there puts the ball.
                            let on = held[leg].map(|h| h.with_y(lives.feet[leg].was.y + lives.feet[leg].lifts));
                            let n = measured(&rest, leg, &now, last.as_ref().map(|l| (&l.0, dt)), still, on, &|p| Some(ground(space, feet.y, p)).filter(|g| g.1 != Vec3::ZERO));
                            let mut wrong = false;
                            // Where he has stopped, his feet may still move as they do while he walks.
                            let by = &limits[if state == 3 { 2 } else { g }];
                            for (k, x) in n.into_iter().enumerate() {
                                let Some(x) = x else { continue };
                                let over = (x - by[k].1).max(by[k].0 - x);
                                let c = all.entry((state, k)).or_default();
                                c.of += 1;
                                if over > 0.0 {
                                    wrong = true;
                                    c.many += 1;
                                    if over > c.worst.0 {
                                        c.worst = (over, x);
                                    }
                                }
                            }
                            let c = all.entry((state, N)).or_default();
                            (c.many, c.of) = (c.many + wrong as usize, c.of + 1);
                        }
                    }
                    last = Some((now, held.map(|h| h.is_some())));
                }
            }
            all
        })
        .unwrap()
}

/// Whoever goes over uneven ground keeps the legs of a human being. Prints the whole of it; over `ALLOWED` it fails with the same in short.
#[test]
fn legs_stay_human_on_any_ground() {
    let (rest, _) = made();
    let limits = limits(&Takes::read(&rest), &rest);
    let (states, limits) = (["stands", "walks", "runs", "stops"], &limits);
    let done: Vec<(&'static str, BTreeMap<(usize, usize), Count>)> = std::thread::scope(|s| {
        let mut all = places();
        let mut done = vec![];
        while !all.is_empty() {
            let some: Vec<_> = all.drain(..all.len().min(4)).map(|p| (p.name, s.spawn(move || goes(p, limits)))).collect();
            done.extend(some.into_iter().map(|(name, t)| (name, t.join().unwrap())));
        }
        done
    });
    let sum = |keep: &dyn Fn(&str, usize, usize) -> bool| done.iter().flat_map(|(p, all)| all.iter().filter(move |((s, k), _)| keep(p, *s, *k)).map(|(_, c)| *c)).fold((0, 0), |a, c| (a.0 + c.many, a.1 + c.of));
    let share = |(many, of): (usize, usize)| if of == 0 { "-".into() } else { format!("{:.1}", many as f32 / of as f32 * 100.0) };
    let whole = sum(&|p, _, k| p != "flat" && k == N);
    let places: Vec<String> = done.iter().map(|(p, _)| format!("{p} {}", (0..4).map(|s| share(sum(&|q, t, k| q == *p && t == s && k == N))).collect::<Vec<_>>().join("/"))).collect();
    let kinds: Vec<String> = (0..N)
        .map(|k| {
            let all = sum(&|p, _, j| p != "flat" && j == k);
            let flat = sum(&|p, _, j| p == "flat" && j == k);
            let worst = done.iter().filter(|d| d.0 != "flat").flat_map(|(p, all)| all.iter().filter(|((_, j), c)| *j == k && c.many > 0).map(move |((s, _), c)| (c.worst, *p, *s))).max_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let most = done.iter().filter(|d| d.0 != "flat").map(|(p, _)| (sum(&|q, _, j| q == *p && j == k).0, *p)).max().unwrap_or_default();
            let range = |g: usize| if KINDS[k].1 { format!("{:.0}..{:.0}", limits[g][k].0, limits[g][k].1) } else { format!("{:.1}", limits[g][k].1) };
            let range = if BY_GAIT.contains(&k) && k < 15 { [0, 1, 2].map(range).join("/") } else { range(0) };
            format!("{} [{range}]: {}% flat {}%{}", KINDS[k].0, share(all), share(flat), worst.map_or(String::new(), |(w, p, s)| format!(", worst {:.1} {p} {}, most {}", w.1, states[s], most.1)))
        })
        .collect();
    let said = format!("LEGS {} of {} pictures of a leg over a limit, {}%; flat {}%. In % {}: {}. || {}", whole.0, whole.1, share(whole), share(sum(&|p, _, k| p == "flat" && k == N)), states.join("/"), places.join("; "), kinds.join(" | "));
    println!("{said}");
    assert!(whole.0 <= ALLOWED, "{said}");
}

/// The meter itself: what was recorded passes it, and a leg that is broken does not.
#[test]
fn the_meter_knows_a_broken_leg() {
    let (rest, _) = made();
    let takes = Takes::read(&rest);
    let limits = limits(&takes, &rest);
    let flat = |_: Vec3| Some((0.0, Vec3::Y));
    let over = |now: &[Seen; 2], k: usize| measured(&rest, 1, now, None, false, None, &flat)[k].is_some_and(|x| x > limits[1][k].1 || x < limits[1][k].0);
    let rows: Vec<&Row> = takes.rows.iter().filter(|r| r.open).step_by(7).collect();
    let legs = |r: &Row| [0, 1].map(|l| of_row(r, &rest, l));
    for k in 0..11 {
        let many = rows.iter().filter(|r| over(&legs(r), k)).count();
        assert!(many * 200 < rows.len(), "{}: {many} of {} pictures of a real person are over the limit", KINDS[k].0, rows.len());
    }
    let broken = |k: usize, breaks: &dyn Fn(&mut Seen)| {
        let caught = rows.iter().filter(|r| { let mut l = legs(r); breaks(&mut l[1]); over(&l, k) }).count();
        assert!(caught * 2 > rows.len(), "{}: only {caught} of {} broken ones are seen", KINDS[k].0, rows.len());
    };
    // A knee that gives to the front, one that folds sideways, a foot turned right round, one that hangs, one in the ground.
    broken(0, &|s| s.at[2] = s.at[1] + s.turn[1] * Vec3::new(0.0, -0.30, -0.25));
    broken(1, &|s| s.at[2] = s.at[1] + s.turn[1] * Vec3::new(0.25, -0.30, 0.0));
    broken(6, &|s| s.turn[3] = s.turn[2] * Quat::from_rotation_y(1.6));
    broken(9, &|s| s.at.iter_mut().for_each(|p| p.y -= 0.25));
    broken(10, &|s| { s.planted = true; s.at.iter_mut().for_each(|p| p.y += 0.20) });
}
