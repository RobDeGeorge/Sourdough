//! How much of a figure's movement is faster than a body moves: what is over about six times a second in hips, trunk, head, knees and hands,
//! beside the same of the man whose takes they are (notes 184 and 185). The game's clock goes 64 times a second and the pictures come as
//! they come, so it is asked at 60, 144 and 240 pictures a second, fed as `body.rs` does it.

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;

use super::*;
use crate::player::motion::tests::{TICK, block, world};
use crate::player::motion::{Motion, Solids, advance, body_collider};

/// Says all its numbers by failing: only for a look.
const SAYS: bool = false;

const PARTS: [(&str, usize); 8] = [("hips", HIPS), ("chest", CHEST), ("head", HEAD), ("knee l", LEGS[0][3]), ("knee r", LEGS[1][3]), ("hand l", ARMS[0][4]), ("hand r", ARMS[1][4]), ("foot l", LEGS[0][4])];

/// What is left of a way when everything slower than about `over` times a second is taken out of it.
fn quick(way: &[Vec3], fps: f32, over: f32) -> Vec<Vec3> {
    let half = (fps / (2.0 * over)).round().max(1.0) as isize;
    let weights: Vec<f32> = (-half..=half).map(|k| 1.0 + (std::f32::consts::PI * k as f32 / (half + 1) as f32).cos()).collect();
    let all: f32 = weights.iter().sum();
    (half as usize..way.len().saturating_sub(half as usize))
        .map(|i| way[i] - weights.iter().enumerate().map(|(k, w)| way[i + k - half as usize] * *w).sum::<Vec3>() / all)
        .collect()
}

/// Millimetres, the middle and the worst hundredth.
fn size(all: &[Vec3]) -> (f32, f32) {
    let mut far: Vec<f32> = all.iter().map(|v| v.length() * 1000.0).collect();
    far.sort_by(f32::total_cmp);
    if far.is_empty() {
        return (0.0, 0.0);
    }
    ((far.iter().map(|f| f * f).sum::<f32>() / far.len() as f32).sqrt(), far[(far.len() - 1) * 99 / 100])
}

/// How often something turns round by more than `least`.
fn turns_round(all: impl Iterator<Item = f32>, least: f32) -> usize {
    let (mut top, mut up, mut many) = (None::<f32>, None::<bool>, 0);
    for x in all {
        let far = *top.get_or_insert(x);
        match up {
            Some(true) if x < far - least => (up, top, many) = (Some(false), Some(x), many + 1),
            Some(false) if x > far + least => (up, top, many) = (Some(true), Some(x), many + 1),
            None if (x - far).abs() > least => (up, top) = (Some(x > far), Some(x)),
            Some(true) => top = Some(far.max(x)),
            Some(false) => top = Some(far.min(x)),
            None => {}
        }
    }
    many
}

/// From one turning to the next: how far on the whole and at most, counting whatever is more than `least`.
fn swings(all: &[f32], least: f32) -> (f32, f32) {
    let (mut ends, mut up) = (vec![all[0]], None::<bool>);
    for &x in all {
        let last = *ends.last().unwrap();
        match up {
            Some(true) if x >= last => *ends.last_mut().unwrap() = x,
            Some(false) if x <= last => *ends.last_mut().unwrap() = x,
            _ if (x - last).abs() > least => {
                up = Some(x > last);
                ends.push(x);
            }
            _ => {}
        }
    }
    let far: Vec<f32> = ends.windows(2).map(|e| (e[1] - e[0]).abs()).collect();
    (far.iter().sum::<f32>() / far.len().max(1) as f32, far.iter().copied().fold(0.0, f32::max))
}

/// How high that land is there.
fn lies(x: f32, z: f32) -> f32 {
    0.35 + 0.07 * (x * 3.1 + z * 1.3).sin() + 0.06 * (z * 4.3 - x * 1.9).sin() + 0.04 * (x * 7.7 + 1.0).sin() * (z * 6.1).cos()
}

/// Humps and hollows of a hand's height, half a metre to two metres across, as claude-5's meter for legs has them.
fn rough() -> (Collider, Transform) {
    let heights = (0..501).map(|i| (0..501).map(|k| lies((i as f32 - 250.0) * 0.2, (k as f32 - 250.0) * 0.2)).collect()).collect::<Vec<Vec<f32>>>();
    (Collider::heightfield(heights, Vec3::new(100.0, 1.0, 100.0)), Transform::default())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Goes(f32),
    Turns,
    StartsAndStops,
    Slides(f32),
}

/// What happened last, a sixth of a second ago at most.
const AFTER: [&str; 4] = ["nothing", "another take", "a foot set down or let go", "both"];

/// One way of going at so many pictures a second: where everything was, and what had happened.
static STOP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
fn goes(on_rough: bool, way: Way, fps: f32) -> Vec<(Pose, usize, f32, Vec3)> {
    let mut app = world(Some(if on_rough { rough() } else { block(Vec3::new(400.0, 1.0, 400.0), Vec3::NEG_Y * 0.5) }));
    app.world_mut()
        .run_system_once(move |query: MoveAndSlide| {
            let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
            let solids = Solids { query: &query, shape: &shape, filter: &filter };
            let space = &query.spatial_query;
            let rest = crate::world::bones::tests::like();
            let (dt, tick) = (1.0 / fps, TICK.as_secs_f32());
            let mut lives = Lives::new(&rest);
            lives.ease = 1.0;
            let mut m = Motion::standing_at(Vec3::Y * if on_rough { 0.6 } else { 0.0 });
            (0..60).for_each(|_| advance(&mut m, &solids, Vec3::ZERO, false, TICK));
            let (mut was, mut left, mut yaw, mut t) = (m.feet(), 0.0f32, 0.0f32, 0.0f32);
            let (mut out, mut take, mut held, mut since) = (vec![], 0, [false; 2], [1.0f32; 2]);
            let secs = if matches!(way, Way::Slides(_)) { 3.0 } else { 5.5 };
            for _ in 0..(secs * fps) as usize {
                t += dt;
                left += dt;
                let (fast, sliding) = match way {
                    Way::Goes(fast) => (fast, false),
                    Way::Turns => (4.6, false),
                    Way::StartsAndStops => (if t % 2.4 < 1.2 { if fps == 61.0 { 8.4 } else { 4.6 } } else { 0.0 }, false),
                    Way::Slides(_) => (if t < 1.2 { 8.4 } else { 10.4 - 3.4 * (t - 1.2) }, t >= 1.2),
                };
                yaw += dt * match way {
                    Way::Turns => 2.2 * (t * 1.3).sin(),
                    Way::Slides(turns) if sliding => turns,
                    _ => 0.0,
                };
                while left >= tick {
                    left -= tick;
                    was = m.feet();
                    advance(&mut m, &solids, facing(yaw) * Vec3::NEG_Z * fast, false, TICK);
                }
                let feet = was.lerp(m.feet(), left / tick);
                let ground = |at: Vec3| {
                    let from = at.with_y(feet.y + 0.55);
                    match space.cast_ray(from, Dir3::NEG_Y, 1.30, true, &filter) {
                        Some(hit) if hit.normal.y > 0.5 && hit.distance > 0.0 => (from.y - hit.distance, hit.normal),
                        _ => (feet.y, Vec3::ZERO),
                    }
                };
                let high = if sliding { 0.85 } else { 1.62 };
                let moment = Moment { eye: feet + Vec3::Y * high, feet, yaw, pitch: 0.0, holds: [None; 2], vel: m.vel, ground: m.ground.is_some(), low: sliding, sliding, dt };
                let pose = lives.step(&moment, &rest, None, &ground);
                if fps == 61.0 && (1.15..2.35).contains(&t) && out.len() % 3 == 0 {
                    let z = |p: Vec3| (feet.z - p.z) * 100.0;
                    let row = &lives.takes.rows[lives.now as usize];
                    let knee = |l: usize| { let g = LEGS[l]; let (a, b) = (pose.at[g[1]] - pose.at[g[3]], pose.at[g[4]] - pose.at[g[3]]); 180.0 - a.angle_between(b).to_degrees() };
                    *STOP.lock().unwrap() += &format!("t{:.0} v{:.1} body {:.0} hips {:.0} y{:.0} his {:.0} sinks {:.0} take {} {:.0} ball {:.0}{} {:.0}{} knee {:.0} {:.0} || ", (t - 1.2) * 100.0, m.vel.length(), z(lives.at), z(pose.at[HIPS]), (pose.at[HIPS].y - feet.y) * 100.0, row.hips.y * 100.0, lives.sinks * 100.0, row.take.0, lives.now, z(pose.at[LEGS[0][5]]), if lives.feet[0].held.is_some() { "h" } else { "-" }, z(pose.at[LEGS[1][5]]), if lives.feet[1].held.is_some() { "h" } else { "-" }, knee(0), knee(1));
                }
                let (now, holds) = (lives.takes.rows[lives.now as usize].take.0, lives.feet.map(|f| f.held.is_some()));
                // `since` starts anew with every jump to another place in the takes, `take` only with another recording.
                since = [if now != take || lives.since <= dt { 0.0 } else { since[0] + dt }, if holds != held { 0.0 } else { since[1] + dt }];
                (take, held) = (now, holds);
                out.push((pose, (since[0] < 0.16) as usize + 2 * (since[1] < 0.16) as usize, t, feet));
            }
            out
        })
        .unwrap()
}

/// The same of the man himself, by how fast he goes: less than 0.3, 2.6, 6, and more.
fn his(over: f32) -> Vec<(&'static str, Vec<(f32, f32)>)> {
    let rest = crate::world::bones::tests::like();
    let takes = Takes::read(&rest);
    let pose = |row: &Row| {
        let whole = facing(row.yaw);
        let own = row.turns.map(|q| whole * q);
        let hips = Vec3::new(row.at.x, 0.0, row.at.y) + whole * row.hips;
        let chest = hips + own[0] * (rest[SPINE] - rest[HIPS]) + own[1] * (rest[CHEST] - rest[SPINE]);
        let head = chest + own[2] * (rest[NECK] - rest[CHEST]) + own[3] * (rest[HEAD] - rest[NECK]);
        let knee = |l: usize| hips + own[0] * (rest[LEGS[l][1]] - rest[HIPS]) + own[THIGHS[l]] * (rest[LEGS[l][3]] - rest[LEGS[l][1]]);
        let hand = |a: usize| chest + own[2] * (rest[ARMS[a][1]] - rest[CHEST]) + own[5 + 3 * a] * (rest[ARMS[a][3]] - rest[ARMS[a][1]]) + own[6 + 3 * a] * (rest[ARMS[a][4]] - rest[ARMS[a][3]]);
        let foot = knee(0) + own[THIGHS[0] + 1] * (rest[LEGS[0][4]] - rest[LEGS[0][3]]);
        [hips, chest, head, knee(0), knee(1), hand(0), hand(1), foot]
    };
    let mut all: [[Vec<Vec3>; 8]; 4] = Default::default();
    let mut from = 0;
    while from < takes.rows.len() {
        let end = (from..takes.rows.len()).find(|i| takes.rows[*i].take != takes.rows[from].take).unwrap_or(takes.rows.len());
        if end - from > 12 {
            let places: Vec<[Vec3; 8]> = takes.rows[from..end].iter().map(pose).collect();
            // Two pictures for each of his, as the game draws them.
            let half = (FPS / over).round().max(1.0) as usize;
            for part in 0..8 {
                let way: Vec<Vec3> = places.windows(2).flat_map(|p| [p[0][part], p[0][part].lerp(p[1][part], 0.5)]).collect();
                for (i, q) in quick(&way, FPS * 2.0, over).into_iter().enumerate() {
                    let fast = takes.fast(from + (half + i) / 2);
                    all[if fast < 0.3 { 0 } else if fast < 2.6 { 1 } else if fast < 6.0 { 2 } else { 3 }][part].push(q);
                }
            }
        }
        from = end;
    }
    ["he stands", "he walks", "he runs", "he sprints"].into_iter().zip(all.map(|a| a.iter().map(|p| size(p)).collect())).collect()
}

/// Only a look: it has no limit yet and always fails, saying all its numbers.
#[test]
#[ignore = "a look, not a check"]
fn nothing_in_a_figure_shakes() {
    let mut said: Vec<String> = [6.0, 14.0].into_iter().flat_map(|over| his(over).into_iter().map(move |h| (over, h))).map(|(over, (who, all))| format!("{who}, over {over}: {}", all.iter().zip(PARTS).map(|(s, p)| format!("{} {:.1}/{:.0}", p.0, s.0, s.1)).collect::<Vec<_>>().join(", "))).collect();
    for on_rough in [false, true] {
        for way in [Way::Goes(0.0), Way::Goes(1.6), Way::Goes(4.6), Way::Goes(8.4), Way::Turns, Way::StartsAndStops] {
            for fps in [60.0, 240.0] {
                let all = goes(on_rough, way, fps);
                let half = (fps / 12.0).round() as usize;
                let (mut parts, mut by) = (vec![], [(0, 0.0f32); 4]);
                for (k, (name, bone)) in PARTS.into_iter().enumerate() {
                    let places: Vec<Vec3> = all.iter().map(|p| p.0.at[bone]).collect();
                    let q: Vec<(usize, Vec3)> = quick(&places, fps, 6.0).into_iter().enumerate().map(|(i, q)| (i + half, q)).filter(|(i, _)| all[*i].2 > 1.0).collect();
                    let s = size(&q.iter().map(|q| q.1).collect::<Vec<_>>());
                    parts.push(format!("{name} {:.1}/{:.0}", s.0, s.1));
                    // Hips and head, by what had just happened.
                    if k == 0 || k == 2 {
                        for (i, q) in q {
                            by[all[i].1].0 += 1;
                            by[all[i].1].1 += (q * 1000.0).length_squared();
                        }
                    }
                }
                // Finer still, over 14 a second, where no body moves by itself: what makes things rattle. The chest's turning in thousandths of
                // a radian, and the way of the player itself, which the figure can only follow.
                let fine = |f: &dyn Fn(&(Pose, usize, f32, Vec3)) -> Vec3| {
                    let way: Vec<Vec3> = all.iter().filter(|p| p.2 > 0.8).map(f).collect();
                    let s = size(&quick(&way, fps, 14.0));
                    format!("{:.1}/{:.0}", s.0, s.1)
                };
                let turned = |b: usize| move |p: &(Pose, usize, f32, Vec3)| p.0.turn[b] * Vec3::Y + p.0.turn[b] * Vec3::X;
                let fine = format!("OVER 14: player {}, hips {}, chest {}, head {}, hand {}, knee {}, hips turn {}, chest turns {}", fine(&|p| p.3), fine(&|p| p.0.at[HIPS]), fine(&|p| p.0.at[CHEST]), fine(&|p| p.0.at[HEAD]), fine(&|p| p.0.at[ARMS[1][4]]), fine(&|p| p.0.at[LEGS[1][3]]), fine(&turned(HIPS)), fine(&turned(CHEST)));
                let after: Vec<String> = by.iter().zip(AFTER).map(|((n, s), a)| format!("{a} {:.1} ({n})", (s / (*n).max(1) as f32).sqrt())).collect();
                said.push(format!("{} {way:?} {fps}: {}; {fine}; hips and head after {}", if on_rough { "rough" } else { "flat" }, parts.join(", "), after.join(", ")));
            }
        }
    }
    panic!("SHAKES mm over 6 a second, mean/worst hundredth || {}", said.join(" || "));
}

/// In a slide the knees are calm (note 184): seen from the hips no knee turns round more than twice a second. On flat ground every change
/// counts that is more than 3 mm. Over humps and hollows of a hand's height a knee may go along with the land a little: there only what is
/// more than a centimetre counts, for that is what one would see as a twitch. The game before that had 28 to 66 such a second.
/// And the boot lies on the land: in a tight curve over rough ground its ankle is four centimetres up at least, on level ground five; it was six
/// centimetres deep in the humps, for the leg ahead was asked to be longer than it is.
#[test]
fn no_knee_shakes_in_a_slide() {
    let (mut wrong, mut said) = (vec![], vec![]);
    for (on_rough, turns) in [(false, 0.0), (false, 1.2), (true, 0.0), (true, 1.2)] {
        for fps in [60.0, 144.0, 240.0] {
            let all = goes(on_rough, Way::Slides(turns), fps);
            // Once one is down in it.
            let slid: Vec<&Pose> = all.iter().filter(|p| p.2 > 1.7).map(|p| &p.0).collect();
            let secs = slid.len() as f32 / fps;
            for (leg, [_, thigh, _, shin, foot, _]) in LEGS.into_iter().enumerate() {
                let way = |k: usize| slid.iter().map(|p| (p.turn[HIPS].inverse() * (p.at[shin] - p.at[thigh]))[k]).collect::<Vec<f32>>();
                let many = |least: f32| (0..3).map(|k| turns_round(way(k).into_iter(), least)).max().unwrap() as f32 / secs;
                let far = (0..3).map(|k| swings(&way(k), 0.003)).fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.0), a.1.max(b.1)));
                let bends: Vec<f32> = slid.iter().map(|p| (p.at[shin] - p.at[thigh]).angle_between(p.at[foot] - p.at[shin]).to_degrees()).collect();
                let bend = swings(&bends, 0.3);
                let (small, large) = (many(0.003), many(0.010));
                // How low the ankle comes over the land: on a heel that lies on it some 7 cm.
                let low = slid.iter().map(|p| p.at[foot].y - if on_rough { lies(p.at[foot].x, p.at[foot].z) } else { 0.0 }).fold(f32::MAX, f32::min);
                // And the knee, which is some 6 cm thick: seen from one's own eyes it would be gone into the sand.
                let knee = slid.iter().map(|p| p.at[shin].y - if on_rough { lies(p.at[shin].x, p.at[shin].z) } else { 0.0 }).fold(f32::MAX, f32::min);
                let line = format!("{} {turns} {fps} leg {leg}: {small:.1}/s over 3 mm, {large:.1}/s over 1 cm; goes {:.1} cm, most {:.1}; bends {:.1} deg, most {:.1}; ankle {:.1} cm up at least, knee {:.1}", if on_rough { "rough" } else { "flat" }, far.0 * 100.0, far.1 * 100.0, bend.0, bend.1, low * 100.0, knee * 100.0);
                if if on_rough { large } else { small } > 2.0 || low < if on_rough { 0.03 } else { 0.045 } || knee < 0.12 {
                    wrong.push(line.clone());
                }
                said.push(line);
            }
        }
    }
    assert!(wrong.is_empty() && !SAYS, "{} wrong: {wrong:?}; SLIDES {}", wrong.len(), said.join(" || "));
}

/// A slide with nothing but its numbers: where the feet are, whether there is ground under them, and what is where.
fn slid(feet: impl Fn(f32) -> (Vec3, Vec3, bool), land: &dyn Fn(Vec3) -> (f32, Vec3), fps: f32, mut each: impl FnMut(f32, f32)) {
    let rest = crate::world::bones::tests::like();
    let mut lives = Lives::new(&rest);
    for i in 0..(2.6 * fps) as usize {
        let t = i as f32 / fps;
        let (at, vel, ground) = feet(t);
        let sliding = t > 0.6;
        let m = Moment { eye: at + Vec3::Y, feet: at, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground, low: sliding, sliding, dt: 1.0 / fps };
        let pose = lives.step(&m, &rest, None, land);
        assert!(pose.at[HIPS].is_finite());
        each(t, lives.base - at.y);
    }
}

/// Through a portal in a slide, ten metres up or one: one is there, and not thrown over one's own feet (claude-5's review).
#[test]
fn through_a_portal_in_a_slide_one_is_where_one_is() {
    for (up, fps) in [(10.0f32, 60.0f32), (10.0, 240.0), (1.0, 60.0), (1.0, 240.0), (-10.0, 144.0)] {
        let high = move |t: f32| if t > 1.4 { up } else { 0.0 };
        let feet = move |t: f32| (Vec3::new(0.0, high(t), -9.0 * t + if t > 1.4 { 30.0 } else { 0.0 }), Vec3::NEG_Z * 9.0, true);
        slid(feet, &move |at| (if at.y > up * 0.5 && up > 0.0 || at.y < up * 0.5 && up < 0.0 { up } else { 0.0 }, Vec3::Y), fps, |t, off| {
            assert!(off.abs() < 0.03, "{up} m up at {fps}: {off} m off one's feet at {t}");
        });
    }
}

/// Off a ledge of a metre in a slide: the body goes with the feet, and from no picture to the next by more than it falls anyway.
#[test]
fn off_a_ledge_in_a_slide_nothing_jumps() {
    for fps in [60.0f32, 144.0, 240.0] {
        let fell = |t: f32| (-7.0 * (t - 1.3).max(0.0).powi(2)).max(-1.0);
        let feet = move |t: f32| {
            let falls = t > 1.3 && fell(t) > -1.0;
            (Vec3::new(0.0, fell(t), -9.0 * t), Vec3::new(0.0, if falls { -14.0 * (t - 1.3) } else { 0.0 }, -9.0), !falls)
        };
        let (mut was, mut most, mut far) = (0.0f32, 0.0f32, 0.0f32);
        slid(feet, &|at| (if at.z > -9.0 * 1.3 { 0.0 } else { -1.0 }, Vec3::Y), fps, |_, off| {
            (most, far, was) = (most.max((off - was).abs()), far.max(off.abs()), off);
        });
        // At sixty pictures a second a picture of the fall itself is up to 9 cm.
        assert!(most < 2.4 / fps && far < 0.20, "at {fps}: {most} m from one picture to the next, {far} m off the feet");
    }
}

/// The calm speed of a slide must not hold the body back: not as it begins, faster at once, nor in a curve, nor as one jumps out of it.
#[test]
fn a_slide_holds_nobody_back() {
    let rest = crate::world::bones::tests::like();
    let mut said = vec![];
    for fps in [60.0f32, 240.0] {
        for turns in [0.0f32, 1.5, -1.5] {
            let (dt, mut lives) = (1.0 / fps, Lives::new(&rest));
            lives.ease = 1.0;
            let (mut feet, mut yaw, mut up) = (Vec3::ZERO, 0.0f32, 0.0f32);
            let (mut off, mut askew, mut leap, mut last) = ([0.0f32; 3], [0.0f32; 3], 0.0f32, None::<(Vec3, f32)>);
            for i in 0..(3.0 * fps) as usize {
                let t = i as f32 * dt;
                // Running, a slide from 1 s, and a jump out of it at 2 s.
                let part = if t < 1.0 { 0 } else if t < 2.0 { 1 } else { 2 };
                yaw += if part > 0 { turns * dt } else { 0.0 };
                up = if t - dt < 2.0 && t >= 2.0 { 5.0 } else if part == 2 && feet.y > 0.0 { up - 14.5 * dt } else if part == 2 && up > 0.0 { up } else { 0.0 };
                let vel = facing(yaw) * Vec3::NEG_Z * if part == 1 { 10.4 - 3.4 * (t - 1.0) } else { 8.4 } + Vec3::Y * up;
                feet = (feet + vel * dt).max(Vec3::new(f32::MIN, 0.0, f32::MIN));
                let sliding = part == 1;
                let high = if sliding { 0.85 } else { 1.62 };
                let m = Moment { eye: feet + Vec3::Y * high, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: feet.y <= 0.0, low: sliding, sliding, dt };
                let pose = lives.step(&m, &rest, None, &|_| (0.0, Vec3::Y));
                // Jumping out of it counts as far as the ground: then it is the landing's own, as ever.
                if part < 2 || feet.y > 0.0 {
                    off[part] = off[part].max((lives.at - feet).with_y(0.0).length());
                }
                askew[part] = askew[part].max(wrap(lives.yaw - yaw).abs());
                // The hips, from the feet, from one picture to the next.
                let hips = pose.at[HIPS] - feet;
                if let Some((was, at)) = last
                    && at > 0.9
                {
                    leap = leap.max((hips - was).length() * fps);
                }
                last = Some((hips, t));
            }
            said.push((off[1] < 0.25 && off[2] < 0.25 && askew[1] < 0.45, format!("{fps} turning {turns}: off {off:.2?} m, askew {askew:.2?}, hips at most {leap:.1} m/s")));
        }
    }
    let line = said.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join(" || ");
    assert!(said.iter().all(|s| s.0) && !SAYS, "HELD {line}");
}

#[test]
fn stop_says() {
    goes(false, Way::StartsAndStops, 61.0);
    panic!("STOPS {}", STOP.lock().unwrap());
}
