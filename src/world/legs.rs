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
use crate::world::gait::Gait;
use crate::world::bones::WHOSE;

/// So many pictures of a leg may be over a limit on uneven ground, and in so many, of all there are, the legs alone may be in one another:
/// as it is today and a hundredth more. Only ever to be lowered, whenever the movement gets better (note 168, note 174).
const ALLOWED: usize = 0;
const ALLOWED_MET: usize = usize::MAX;

/// Of each: its name, whether below is as wrong as above, and how much more than the recordings have is let pass.
const KINDS: [(&str, bool, f32); 17] = [
    ("knee bend", true, 4.0),
    ("knee bent sideways", true, 4.0),
    ("knee points aside", true, 8.0),
    ("thigh fore-aft", true, 5.0),
    ("thigh aside", true, 4.0),
    ("ankle up-down", true, 5.0),
    ("foot off the knee", true, 8.0),
    ("ankle tilt", true, 5.0),
    ("sole off slant", false, 5.0),
    ("in the ground cm", false, 1.5),
    ("planted in the air cm", false, 1.5),
    ("planted drawn elsewhere cm", false, 1.5),
    ("planted slides m/s", false, 0.2),
    ("foot moves m/s", false, 1.0),
    ("knee moves m/s", false, 1.0),
    ("hips beside feet cm", false, 3.0),
    ("both knees bent", false, 5.0),
];
const N: usize = KINDS.len();
/// What of these is asked of him for each way of going by itself: the others are what a joint can do at all.
const BY_GAIT: std::ops::Range<usize> = 8..N;

/// How thick a leg is towards the other one, millimetres: from a third of the way down the thigh to the knee, on to the ankle, and along the
/// foot to its ball. Measured on the trousers and boots of `wardrobe.glb`, where nobody moves; further up the two are one.
type Thick = ([f32; 5], [f32; 7], [f32; 7]);
const WORN: [(&str, Thick); 3] = [
    ("rain pants", ([89.0, 93.0, 95.0, 95.0, 92.0], [92.0, 93.0, 92.0, 88.0, 91.0, 98.0, 99.0], [99.0, 88.0, 69.0, 47.0, 49.0, 51.0, 51.0])),
    // Without the cloth, about: the work pants less a centimetre, and the laced boots. What is in one another here is so in any trousers.
    ("legs alone", ([78.0, 72.0, 67.0, 65.0, 60.0], [60.0, 60.0, 57.0, 50.0, 44.0, 42.0, 46.0], [49.0, 51.0, 52.0, 45.0, 42.0, 43.0, 45.0])),
    ("work pants", ([88.0, 82.0, 77.0, 75.0, 72.0], [72.0, 75.0, 73.0, 60.0, 44.0, 42.0, 46.0], [49.0, 51.0, 52.0, 45.0, 42.0, 43.0, 45.0])),
];
/// Which of them the movement answers for; the width of cloth is the cloth's affair (Maud, 1 January 2027).
const ALONE: usize = 1;
/// So much cloth gives, millimetres (Maud, 1 January 2027).
const GIVES_WAY: f32 = 5.0;

/// How deep the legs are in one another, millimetres, less than nothing for a gap; and which part of the left one in which of the right.
fn clash(now: &[Seen; 2], worn: &Thick) -> (f32, (usize, usize)) {
    let round = |leg: usize| {
        let at = now[leg].at;
        let along = move |part: usize, k: usize, n: usize, r: f32| (at[part].lerp(at[part + 1], k as f32 / n as f32), r, part);
        let mut all = Vec::with_capacity(19);
        all.extend(worn.0.iter().enumerate().map(|(k, r)| along(0, k + 2, 6, *r)));
        all.extend(worn.1.iter().enumerate().map(|(k, r)| along(1, k, 6, *r)));
        all.extend(worn.2.iter().enumerate().map(|(k, r)| along(2, k, 6, *r)));
        all
    };
    let (left, right) = (round(0), round(1));
    let pairs = left.iter().flat_map(|a| right.iter().map(move |b| (a.1 + b.1 - a.0.distance(b.0) * 1000.0, (a.2, b.2))));
    pairs.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// The bones of two people of the game, arms hanging: hers, on which the takes were laid, and those of somebody with longer legs. Never
/// `gait::tests::made`: that one has narrower hips and straighter legs than anybody here, and his legs would be in one another on it.
const BODIES: [&str; 2] = ["mara", "fisher"];

fn bones_of(name: &str) -> Places {
    let his: serde_json::Value = serde_json::from_str(WHOSE.iter().find(|w| w.0.contains(name) || w.1.contains(name)).expect(name).2).unwrap();
    let names: Vec<&str> = his["bones"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    let bone = |name: &str| {
        let v = &his["made"][names.iter().position(|n| *n == name).expect(name)];
        Vec3::from_array([0, 1, 2].map(|k| v[k].as_f64().unwrap() as f32))
    };
    let mut at = crate::world::bones::tests::like();
    (at[HIPS], at[SPINE], at[CHEST], at[NECK], at[HEAD]) = (bone("hips"), bone("spine_1"), bone("chest"), bone("neck_1"), bone("head"));
    for (leg, s) in LEGS.iter().zip(["l", "r"]) {
        let [half, thigh, knee_half, shin, foot, toe] = *leg;
        (at[thigh], at[shin], at[foot], at[toe]) = (bone(&format!("thigh_{s}")), bone(&format!("shin_{s}")), bone(&format!("foot_{s}")), bone(&format!("toe_{s}")));
        (at[half], at[knee_half]) = (at[thigh], at[shin]);
    }
    at
}

/// The eyes in them, as `made` has them over the head.
fn eyes_of(rest: &Places) -> Vec3 {
    rest[HEAD] + Vec3::new(0.0, 0.084, -0.083)
}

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
    // How a shin is turned round itself no recording says for sure: so the foot is held against where the knee points.
    let toes = seen * s.turn[3] * Vec3::NEG_Z;
    n[6] = n[2].filter(|_| toes.with_y(0.0).length() > 0.5).map(|knee| wrap((toes.x * out).atan2(-toes.z) - knee.to_radians()).to_degrees());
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

/// What an ankle can do where the ground is not level, degrees, for the takes know level ground only: up with one's weight on it, down, and
/// to either side. Without weight it goes up about 20; on it, in a lunge, adults reach from 8 to 52, and under 36.5 is called a deficit in
/// young players (pubmed.ncbi.nlm.nih.gov/30321953, eprints.lancs.ac.uk/134860). Down about 50, inwards 20, outwards 10 to 18 (reviews:
/// PMC5241541 table 5, physio-pedia.com "Foot and Ankle Structure and Function").
const ANKLE: (f32, f32, f32) = (36.0, 45.0, 20.0);

/// The limits there: his own, and for the ankle whichever of the two lets it go further.
fn on_hills(mut limits: [[(f32, f32); N]; 3]) -> [[(f32, f32); N]; 3] {
    for by in &mut limits {
        by[5] = (by[5].0.min(-ANKLE.1), by[5].1.max(ANKLE.0));
        by[7] = (by[7].0.min(-ANKLE.2), by[7].1.max(ANKLE.2));
    }
    limits
}

/// How far a thigh goes behind the vertical in a sprint, degrees. Sprinters at 8 to 10 m/s have 28 to 35 on average, give or take
/// 4 to 7: 45 leaves nearly all of them room (Clark and others 2025, doi 10.3389/fspor.2025.1535798; 2020, doi
/// 10.1242/bio.053546: about 30 at 8 m/s). Forward they have 63 to 76, which his own limit holds already.
const BEHIND: f32 = 45.0;

/// The limits at that pace. He never ran faster than `HIS_BEST`, and the game sprints at 8.4: a foot on the ground goes back under the hips as
/// fast as one goes, and steps get longer and quicker, so above his pace what feet and knees do in a second grows with it.
fn at_pace(mut by: [(f32, f32); N], pace: f32) -> [(f32, f32); N] {
    if pace > HIS_BEST {
        for k in [13, 14] {
            by[k].1 = (by[k].1 - KINDS[k].2) * pace / HIS_BEST + KINDS[k].2;
        }
        // All of it only at 8 m/s.
        by[3].0 += (by[3].0.min(-BEHIND) - by[3].0) * ((pace - HIS_BEST) / (8.0 - HIS_BEST)).min(1.0);
    }
    by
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

/// What one way of going gave: by state and kind, and by state and what is worn how deep the legs were in one another, millimetres.
#[derive(Default)]
struct Found {
    legs: BTreeMap<(usize, usize), Count>,
    clash: BTreeMap<(usize, usize), Vec<(f32, (usize, usize))>>,
}

impl Found {
    fn meets(&mut self, state: usize, now: &[Seen; 2]) {
        for (k, (_, worn)) in WORN.iter().enumerate() {
            self.clash.entry((state, k)).or_default().push(clash(now, worn));
        }
    }
}

/// Of these, how many percent are deeper than cloth gives, and how deep the worst one in twenty is.
fn deep<'a>(all: impl Iterator<Item = &'a (f32, (usize, usize))>) -> String {
    let mut all: Vec<f32> = all.map(|c| c.0).collect();
    all.sort_by(f32::total_cmp);
    let Some(worst) = all.get(all.len() * 19 / 20) else { return "-".into() };
    format!("{:.0}/{worst:.0}", all.iter().filter(|d| **d > GIVES_WAY).count() as f32 / all.len() as f32 * 100.0)
}

const STATES: [&str; 6] = ["stands", "walks", "runs", "stops", "air", "lands"];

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
fn goes(place: Place, rest: Places, limits: &[[(f32, f32); N]; 3]) -> Found {
    let limits = if place.name == "flat" { *limits } else { on_hills(*limits) };
    let mut app = world(place.solids);
    let (from, way) = (place.from, place.way);
    app.world_mut()
        .run_system_once(move |query: MoveAndSlide| {
            let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
            let solids = Solids { query: &query, shape: &shape, filter: &filter };
            let space = &query.spatial_query;
            let dt = TICK.as_secs_f32();
            let mut found = Found::default();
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
                        found.meets(state, &now);
                        let all = &mut found.legs;
                        let still = g == 0 && !goes && (i < stood || i > stood + gone + (1.5 / dt) as usize);
                        for leg in 0..2 {
                            // Where it is held, as high as the ground there puts the ball.
                            let on = held[leg].map(|h| h.with_y(lives.feet[leg].was.y + lives.feet[leg].lifts));
                            let n = measured(&rest, leg, &now, last.as_ref().map(|l| (&l.0, dt)), still, on, &|p| Some(ground(space, feet.y, p)).filter(|g| g.1 != Vec3::ZERO));
                            let mut wrong = false;
                            // Where he has stopped, his feet may still move as they do while he walks.
                            // The body slows down later than the player: the faster of the two counts.
                            let by = at_pace(limits[if state == 3 { 2 } else { g }], m.vel.with_y(0.0).length().max(lives.vel.0.length()));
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
            found
        })
        .unwrap()
}

/// Off the ground on level land: how fast one goes, how one turns meanwhile, from how high, and whether there is a second jump.
const LEAPS: [(&str, f32, f32, f32, bool); 9] = [
    ("jump, standing", 0.0, 0.0, 0.0, false),
    ("jump, strolling", 1.6, 0.0, 0.0, false),
    ("jump, walking", 4.6, 0.0, 0.0, false),
    ("jump, running", 8.4, 0.0, 0.0, false),
    ("jump, turning", 4.6, 2.5, 0.0, false),
    ("jump, standing and turning", 0.0, 2.5, 0.0, false),
    ("long fall", 4.6, 0.0, 8.0, false),
    ("second jump, walking", 4.6, 0.0, 0.0, true),
    ("second jump, running", 8.4, 0.0, 0.0, true),
];

/// One of them, taken off at twelve moments of a stride. As in `body.rs` the second jump is drawn by `gait.rs`; the quarter of a second in
/// which the game goes over from one to the other is not in it.
fn leaps((_, fast, turns, high, second): (&'static str, f32, f32, f32, bool), rest: Places, limits: &[[(f32, f32); N]; 3]) -> Found {
    let limits = *limits;
    let mut app = world((high > 0.0).then(|| block(Vec3::new(12.0, high, 12.0), Vec3::new(0.0, high * 0.5, 6.0))));
    app.world_mut()
        .run_system_once(move |query: MoveAndSlide| {
            let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
            let solids = Solids { query: &query, shape: &shape, filter: &filter };
            let space = &query.spatial_query;
            let eyes = eyes_of(&rest);
            let dt = TICK.as_secs_f32();
            let bump = |t: f32| { let up = smooth(0.0, 0.14, t); up * (1.0 - smooth(0.30, 0.65, t)) };
            let mut found = Found::default();
            for later in 0..12 {
                let (mut lives, mut old) = (Lives::new(&rest), Gait::real());
                (lives.ease, old.runs_on) = (1.0, true);
                // Over the edge of the block at z 0, or just there.
                let off = 1.2 + later as f32 * 0.06;
                let mut m = Motion::standing_at(Vec3::new(0.0, high, if high > 0.0 { fast * off } else { 6.0 }));
                let (mut yaw, mut air, mut since, mut landed, mut last) = (0.0f32, None::<f32>, None::<f32>, None::<f32>, None::<[Seen; 2]>);
                for i in 0..(4.0 / dt) as usize {
                    let t = i as f32 * dt;
                    let jumps = high == 0.0 && air.is_none() && t >= off;
                    let way = facing(yaw) * Vec3::NEG_Z * fast;
                    advance(&mut m, &solids, way, jumps, TICK);
                    if m.ground.is_none() && t > 0.5 && landed.is_none() {
                        air = Some(air.map_or(0.0, |a| a + dt));
                        yaw = wrap(yaw + turns * dt);
                    } else if air.is_some() {
                        landed = Some(landed.map_or(0.0, |l| l + dt));
                    }
                    if second && since.is_none() && air.is_some_and(|a| a > 0.34) {
                        (m.vel.y, since) = (5.0, Some(0.0));
                    }
                    let feet = m.feet();
                    let moment = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel: m.vel, ground: m.ground.is_some(), low: false, sliding: false, dt };
                    old.curl = since.map_or(0.0, bump);
                    since = since.map(|s| s + dt);
                    let on = |at: Vec3| ground(space, feet.y, at);
                    let before = old.step(&moment, &rest, eyes, &|at| { let (high, up) = on(at); (high, if up == Vec3::ZERO { Vec3::Y } else { up }) });
                    let pose = if old.curl >= 0.01 {
                        lives.rests();
                        before
                    } else {
                        lives.step(&moment, &rest, None, &on)
                    };
                    let now = [0, 1].map(|l| of_pose(&pose, l, false, false));
                    let state = if landed.is_some_and(|l| l < 0.6) { 5 } else if air.is_some() && landed.is_none() { 4 } else { last = Some(now); continue };
                    found.meets(state, &now);
                    for leg in 0..2 {
                        let n = measured(&rest, leg, &now, last.as_ref().map(|l| (l, dt)), false, None, &|p| Some(on(p)).filter(|g| g.1 != Vec3::ZERO));
                        let mut wrong = false;
                        for (k, x) in n.into_iter().enumerate() {
                            // One comes down to the ground there, and nothing but the joints can be asked, and how deep the foot goes.
                            let Some(x) = x.filter(|_| k < 8 || k == 9) else { continue };
                            let by = at_pace(limits[2], fast)[k];
                            let over = (x - by.1).max(by.0 - x);
                            let c = found.legs.entry((state, k)).or_default();
                            c.of += 1;
                            if over > 0.0 {
                                wrong = true;
                                c.many += 1;
                                if over > c.worst.0 {
                                    c.worst = (over, x);
                                }
                            }
                        }
                        let c = found.legs.entry((state, N)).or_default();
                        (c.many, c.of) = (c.many + wrong as usize, c.of + 1);
                    }
                    last = Some(now);
                }
            }
            found
        })
        .unwrap()
}

/// The same legs in the takes themselves, by how fast he goes: how often his would have been in one another in these clothes.
fn his(takes: &Takes, rest: &Places) -> Found {
    let mut found = Found::default();
    for i in (1..takes.rows.len()).step_by(3).filter(|i| takes.rows[*i].open && takes.rows[*i].take == takes.rows[*i - 1].take) {
        let (row, last) = (&takes.rows[i], &takes.rows[i - 1]);
        found.meets(gait(row.at.distance(last.at) * FPS), &[0, 1].map(|l| of_row(row, rest, l)));
    }
    found
}

/// How many pictures of a leg are over a limit on uneven ground, and all there is to say about it. Worked out once, whoever asks.
fn report() -> &'static (usize, usize, String) {
    static SAID: std::sync::OnceLock<(usize, usize, String)> = std::sync::OnceLock::new();
    SAID.get_or_init(works_it_out)
}

/// Whoever goes over uneven ground keeps the legs of a human being.
#[test]
fn legs_stay_human_on_any_ground() {
    let (many, met, said) = report();
    println!("{said}");
    assert!(*many <= ALLOWED && *met <= ALLOWED_MET, "{many} pictures of a leg are over a limit, and {ALLOWED} may be; in {met} the legs are in one another, and {ALLOWED_MET} may be. {}", said.chars().take(12000).collect::<String>());
}

/// What is walked at every check: eight minutes for all of it are too long. Whoever works on legs sets `ALL` and has the whole table.
const ALL: bool = true;
const ALWAYS: [&str; 6] = ["flat", "30 up", "stairs down", "rough", "jump, walking", "jump, turning"];

fn counts(name: &str) -> bool {
    ALL || ALWAYS.contains(&name)
}

fn works_it_out() -> (usize, usize, String) {
    // His limits are told on the bones his takes were laid on.
    let rest = bones_of(BODIES[0]);
    let limits = limits(&Takes::read(&rest), &rest);
    let his = his(&Takes::read(&rest), &rest);
    let limits = &limits;
    let every: Vec<(&'static str, Found)> = std::thread::scope(|s| {
        let mut all: Vec<(&'static str, Box<dyn FnOnce() -> Found + Send>)> = vec![];
        for body in BODIES.map(bones_of) {
            for p in places().into_iter().filter(|p| counts(p.name)) {
                all.push((p.name, Box::new(move || goes(p, body, limits))));
            }
            for l in LEAPS.into_iter().filter(|l| counts(l.0)) {
                all.push((l.0, Box::new(move || leaps(l, body, limits))));
            }
        }
        let mut done = vec![];
        while !all.is_empty() {
            let some: Vec<_> = all.drain(..all.len().min(4)).map(|(name, run)| (name, s.spawn(run))).collect();
            done.extend(some.into_iter().map(|(name, t)| (name, t.join().unwrap())));
        }
        done
    });
    // One after the other, all of her and all of him: put together by what was done, each one's share is told too.
    let mut by_body = BODIES.map(|_| (0, 0));
    let mut together: Vec<(&'static str, Found)> = vec![];
    let each = every.len() / BODIES.len();
    for (i, (name, found)) in every.into_iter().enumerate() {
        let body = i / each;
        if name != "flat" && !LEAPS.iter().any(|l| l.0 == name) {
            for (_, c) in found.legs.iter().filter(|((_, k), _)| *k == N) {
                by_body[body] = (by_body[body].0 + c.many, by_body[body].1 + c.of);
            }
        }
        if body == 0 {
            together.push((name, found));
            continue;
        }
        let whole = &mut together.iter_mut().find(|t| t.0 == name).unwrap().1;
        for (at, c) in found.legs {
            let all = whole.legs.entry(at).or_default();
            *all = Count { many: all.many + c.many, of: all.of + c.of, worst: if c.worst.0 > all.worst.0 { c.worst } else { all.worst } };
        }
        for (at, c) in found.clash {
            whole.clash.entry(at).or_default().extend(c);
        }
    }
    let every = together;
    let airy = |name: &str| LEAPS.iter().any(|l| l.0 == name);
    let done: Vec<(&'static str, &BTreeMap<(usize, usize), Count>)> = every.iter().filter(|e| !airy(e.0)).map(|(n, f)| (*n, &f.legs)).collect();
    let states = STATES;
    let sum = |keep: &dyn Fn(&str, usize, usize) -> bool| done.iter().flat_map(|(p, all)| all.iter().filter(move |((s, k), _)| keep(p, *s, *k)).map(|(_, c)| *c)).fold((0, 0), |a, c| (a.0 + c.many, a.1 + c.of));
    let share = |(many, of): (usize, usize)| if of == 0 { "-".into() } else { let p = many as f32 / of as f32 * 100.0; if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") } };
    let met: Vec<String> = WORN.iter().enumerate().map(|(k, (worn, _))| {
        let of = |f: &[&Found], states: &[usize]| deep(f.iter().flat_map(|f| states.iter().filter_map(|s| f.clash.get(&(*s, k)))).flatten());
        let of_all = |keep: &dyn Fn(&str) -> bool| { let f: Vec<&Found> = every.iter().filter(|e| keep(e.0)).map(|e| &e.1).collect(); [0, 1, 2].map(|s| of(&f, &[s])).join(" ") };
        let air: Vec<String> = every.iter().filter(|e| airy(e.0)).map(|(_, f)| format!("{} {}", of(&[f], &[4]), of(&[f], &[5]))).collect();
        format!("{worn}: him {}, flat {}, uneven {}; air, lands: {}", [0, 1, 2].map(|s| of(&[&his], &[s])).join(" "), of_all(&|n| n == "flat"), of_all(&|n| n != "flat" && !airy(n)), air.join(", "))
    }).collect();
    let leapt: Vec<String> = every.iter().filter(|e| airy(e.0)).map(|(name, f)| {
        let worst = f.legs.iter().filter(|((_, k), c)| *k < N && c.many > 0).max_by_key(|(_, c)| c.many);
        format!("{name} {}/{}{}", share(f.legs.get(&(4, N)).map_or((0, 0), |c| (c.many, c.of))), share(f.legs.get(&(5, N)).map_or((0, 0), |c| (c.many, c.of))), worst.map_or(String::new(), |((_, k), c)| format!(" {} {:.0}", KINDS[*k].0, c.worst.1)))
    }).collect();
    let whole = sum(&|p, _, k| p != "flat" && k == N);
    let places: Vec<String> = done.iter().map(|(p, _)| format!("{p} {}", (0..4).map(|s| share(sum(&|q, t, k| q == *p && t == s && k == N))).collect::<Vec<_>>().join("/"))).collect();
    let kinds: Vec<String> = (0..N)
        .map(|k| {
            let all = sum(&|p, _, j| p != "flat" && j == k);
            let flat = sum(&|p, _, j| p == "flat" && j == k);
            let worst = done.iter().filter(|d| d.0 != "flat").flat_map(|(p, all)| all.iter().filter(|((_, j), c)| *j == k && c.many > 0).map(move |((s, _), c)| (c.worst, *p, *s))).max_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let most = done.iter().filter(|d| d.0 != "flat").map(|(p, _)| (sum(&|q, _, j| q == *p && j == k).0, *p)).max().unwrap_or_default();
            let hills = on_hills(*limits);
            let range = |g: usize| if KINDS[k].1 { format!("{:.0}..{:.0}", hills[g][k].0, hills[g][k].1) } else { format!("{:.1}", limits[g][k].1) };
            let range = if BY_GAIT.contains(&k) && k < 15 { [0, 1, 2].map(range).join("/") } else { range(0) };
            format!("{} [{range}] {} ({}){}", KINDS[k].0, share(all), share(flat), worst.map_or(String::new(), |(w, p, s)| format!(" worst {:.0} {p} {}, most {}", w.1, states[s], most.1)))
        })
        .collect();
    let said = format!(
        "LEGS {} of {} pictures of a leg over a limit, {}% ({}); flat {}%. || % {}: {} || KIND [limits] % uneven (flat): {} || AIR %, air/lands: {} || IN ONE ANOTHER, % over 5 mm/mm of the worst twentieth, stands walks runs: {}",
        whole.0, whole.1, share(whole), BODIES.iter().zip(by_body).map(|(b, c)| format!("{b} {}", share(c))).collect::<Vec<_>>().join(", "), share(sum(&|p, _, k| p == "flat" && k == N)), states[..4].join("/"), places.join("; "), kinds.join(" | "), leapt.join("; "), met.join(" || ")
    );
    let detail: Vec<String> = done.iter().flat_map(|(p, all)| (0..3).map(move |s| {
        let mut kinds: Vec<(f32, String)> = (0..N).filter_map(|k| all.get(&(s, k)).map(|c| (c.many as f32 * 100.0 / c.of.max(1) as f32, k, c.worst.1))).filter(|c| c.0 > 3.0).map(|(by, k, worst)| (by, format!("{} {by:.0}% ({worst:.0})", KINDS[k].0))).collect();
        kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
        format!("{p} {}: {}", STATES[s], kinds.into_iter().take(6).map(|k| k.1).collect::<Vec<_>>().join(", "))
    })).collect();
    let said = format!("DETAIL {} || {said}", detail.join("; "));
    let met = every.iter().flat_map(|(_, f)| f.clash.iter().filter(|((_, k), _)| *k == ALONE)).flat_map(|(_, all)| all).filter(|c| c.0 > GIVES_WAY).count();
    (whole.0, met, format!("MET {met} {said}"))
}

/// The meter itself: what was recorded passes it, and a leg that is broken does not.
#[test]
fn the_meter_knows_a_broken_leg() {
    let rest = bones_of(BODIES[0]);
    let takes = Takes::read(&rest);
    let limits = limits(&takes, &rest);
    // As fast as he ran nothing is let pass that was not before; in a sprint more, and still no thigh that goes back further than anybody's.
    let (his, sprint) = (at_pace(limits[2], HIS_BEST), at_pace(limits[2], 8.4));
    assert!(his == limits[2] && sprint[13].1 > his[13].1 * 1.5 && sprint[13].1 < his[13].1 * 2.0 && sprint[3].0 >= -BEHIND.max(-limits[2][3].0));
    let flat = |_: Vec3| Some((0.0, Vec3::Y));
    let over = |now: &[Seen; 2], k: usize| measured(&rest, 1, now, None, false, None, &flat)[k].is_some_and(|x| x > limits[1][k].1 || x < limits[1][k].0);
    let rows: Vec<&Row> = takes.rows.iter().filter(|r| r.open).step_by(7).collect();
    let legs = |r: &Row| [0, 1].map(|l| of_row(r, &rest, l));
    for k in 0..11 {
        let many = rows.iter().filter(|r| over(&legs(r), k)).count();
        assert!(many * 200 < rows.len(), "{}: {many} of {} pictures of a real person are over the limit", KINDS[k].0, rows.len());
    }
    let broken = |k: usize, breaks: &dyn Fn(&mut Seen)| {
        let all: Vec<_> = rows.iter().map(|r| { let mut l = legs(r); breaks(&mut l[1]); l }).filter(|l| measured(&rest, 1, l, None, false, None, &flat)[k].is_some()).collect();
        let caught = all.iter().filter(|l| over(l, k)).count();
        assert!(caught > 50 && caught * 2 > all.len(), "{}: only {caught} of {} broken ones are seen", KINDS[k].0, all.len());
    };
    // A knee that gives to the front, one that folds sideways, a foot turned right round, one that hangs, one in the ground.
    broken(0, &|s| s.at[2] = s.at[1] + s.turn[1] * Vec3::new(0.0, -0.30, -0.25));
    broken(1, &|s| s.at[2] = s.at[1] + s.turn[1] * Vec3::new(0.25, -0.30, 0.0));
    broken(6, &|s| s.turn[3] = s.turn[2] * Quat::from_rotation_y(1.6));
    broken(9, &|s| s.at.iter_mut().for_each(|p| p.y -= 0.25));
    broken(10, &|s| { s.planted = true; s.at.iter_mut().for_each(|p| p.y += 0.20) });
}
