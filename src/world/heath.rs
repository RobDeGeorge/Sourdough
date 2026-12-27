//! Thorn trees with heather round them on land in tiles. Only where: the cove's own stand
//! where their recipes say, and what they look like is for `hawthorn.rs` and `heather.rs`.
//!
//! As in `strewn.rs` the world is laid out in cells, and each may hold one heath: the place of
//! a tree and a few drifts about it. All of it follows from the number of the cell and the
//! ground there, never from a tile, so it may lie across the edge of one and no seam shows.

use bevy::prelude::*;
use serde::Deserialize;

use super::strewn::{Rule, Spot, number, share, strewn};

/// `heaths` in an area's `area.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct HeathRule {
    /// Whole metres from one to the next where they stand thickest.
    pub apart: i32,
    /// Of the places that would do, how many have one.
    pub share: f32,
    /// Metres above the sea, from and to: dry, and out of the high wind.
    pub high: [f32; 2],
    /// Steepest ground: metres up for each along.
    pub steep: f32,
    /// How near bare rock has to be, in metres.
    pub rock: f32,
}

impl Default for HeathRule {
    fn default() -> Self {
        Self { apart: 48, share: 0.6, high: [3.0, 45.0], steep: 0.38, rock: 9.0 }
    }
}

/// Nothing of a heath is further than this from its tree, whole metres.
pub(super) const REACH: i32 = 9;
/// So far round it other things that grow are looked at.
const ROUND: i32 = 12;
/// How uneven the ground under a drift may be, in metres: its bushes stand on one plane.
const EVEN: f32 = 0.10;
/// The most drifts to a tree.
const MOST: u32 = 3;

/// One shape set down somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stand {
    /// Which of the shapes there are.
    pub(super) kind: usize,
    /// Metres from the least corner of its cell, and its height.
    pub(super) at: Vec3,
    pub(super) turn: Quat,
    pub(super) size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Heath {
    pub(super) tree: Stand,
    pub(super) drifts: Vec<Stand>,
}

/// How much bigger the numbers of `luck` are than anything they are added to.
fn fine(v: f32) -> f32 {
    (v * 256.0).floor() / 256.0
}

/// The cells whose heath may reach into a square of the world.
pub(super) fn cells(rule: &HeathRule, least: IVec2, wide: i32) -> impl Iterator<Item = IVec2> + use<> {
    let apart = IVec2::splat(rule.apart.max(1));
    let (from, to) = ((least - REACH).div_euclid(apart), (least + wide + REACH - 1).div_euclid(apart));
    (from.x..=to.x).flat_map(move |x| (from.y..=to.y).map(move |z| IVec2::new(x, z)))
}

/// The plane that lies best through the ground round a spot: its height there, how it slopes, and how far off it the ground is.
fn plane(at: Vec2, reach: f32, ground: &impl Fn(Vec2) -> Spot) -> (f32, Vec2, f32) {
    const SIDES: usize = 8;
    let rim: [(Vec2, f32); SIDES] = std::array::from_fn(|k| {
        let out = Vec2::from_angle(k as f32 * std::f32::consts::TAU / SIDES as f32) * reach;
        (out, ground(at + out).high)
    });
    let middle = ground(at).high;
    let high = (middle + rim.iter().map(|r| r.1).sum::<f32>()) / (SIDES + 1) as f32;
    let slope = rim.iter().map(|(out, h)| *out * *h).sum::<Vec2>() * 2.0 / (SIDES as f32 * reach * reach);
    let off = rim.iter().map(|(out, h)| (h - high - slope.dot(*out)).abs()).fold((middle - high).abs(), f32::max);
    (high, slope, off)
}

/// What stands in one cell; `None` if nothing does. `ground` answers for metres from the cell's least
/// corner, and has to know it for `ROUND` metres past the cell. `trees` are how many shapes there are
/// of those, `reaches` how far each shape of a drift goes, `others` what else is strewn there.
pub(super) fn heath(rule: &HeathRule, cell: IVec2, trees: usize, reaches: &[f32], others: &[Rule], ground: impl Fn(Vec2) -> Spot) -> Option<Heath> {
    const SALT: u32 = 0x4EA7_4E12;
    let own = number(cell.x, cell.y, SALT);
    let luck = |k: u32| share(number(own as i32, k as i32, SALT));
    let apart = rule.apart.max(1);
    if luck(0) >= rule.share || trees == 0 {
        return None;
    }
    let turf = |s: &Spot| s.cover[1] >= 0.85 && s.high >= rule.high[0] && s.high <= rule.high[1];
    // Of a few places in the cell the first that will do: they are where the rock is, and that is seldom in the middle.
    let (n, at) = (0..6u32).find_map(|n| {
        let at = (Vec2::new(luck(10 + n * 2), luck(11 + n * 2)) * 0.8 + 0.1) * apart as f32;
        let at = Vec2::new(fine(at.x), fine(at.y));
        let spot = ground(at);
        // North is +x: a slope that way lies in shade.
        if !turf(&spot) || spot.up.xz().length() / spot.up.y.max(0.01) > rule.steep || spot.up.x > 0.12 {
            return None;
        }
        let rock = |r: f32| (0..8).any(|k| ground(at + Vec2::from_angle(k as f32 * 0.785 + r) * r).cover[2] >= 0.35);
        (rock(rule.rock * 0.5) || rock(rule.rock)).then_some((n, at))
    })?;
    // What else grows there, and how much room it wants.
    let least = at.floor().as_ivec2() - ROUND;
    let base = cell * apart + least;
    let beside: Vec<(Vec2, bool)> = strewn(others, base, ROUND * 2, |p| ground(p + least.as_vec2()))
        .into_iter()
        .map(|s| (s.at.xz() + least.as_vec2(), matches!(others[s.rule].kind.as_str(), "pine" | "birch")))
        .collect();
    let clear = |p: Vec2, tall: f32, low: f32| beside.iter().all(|(q, t)| q.distance(p) > if *t { tall } else { low });
    if !clear(at, 5.5, 2.2) {
        return None;
    }
    let luck = |k: u32| luck(100 + n * 50 + k);
    let tree = Stand {
        kind: (luck(0) * trees as f32) as usize % trees,
        at: Vec3::new(at.x, ground(at).high, at.y),
        // They all lean from the same wind.
        turn: Quat::from_rotation_y((luck(1) - 0.5) * 0.8 - std::f32::consts::FRAC_PI_2),
        size: 0.85 + 0.35 * luck(2),
    };
    let mut drifts: Vec<Stand> = vec![];
    let mut taken: Vec<(Vec2, f32)> = vec![];
    let many = if reaches.is_empty() { 0 } else { 1 + (luck(3) * MOST as f32) as u32 };
    for d in 0..many.min(MOST) {
        // Two tries for each; where neither will do, there is one less.
        for t in 0..2 {
            let luck = |k: u32| luck(10 + (d * 2 + t) * 6 + k);
            let kind = (luck(0) * reaches.len() as f32) as usize % reaches.len();
            let size = 0.88 + 0.24 * luck(1);
            let reach = reaches[kind] * size;
            // The first at the foot of the tree, the others round about.
            let away = if d == 0 { 1.2 + luck(2) } else { 3.0 + luck(2) * 3.0 }.min(REACH as f32 - reach - 0.5);
            let p = at + Vec2::from_angle(luck(3) * std::f32::consts::TAU) * away;
            let (high, slope, off) = plane(p, reach * 0.75, &ground);
            let on_turf = (0..6).all(|k| turf(&ground(p + Vec2::from_angle(k as f32 * 1.047) * reach * 0.8))) && turf(&ground(p));
            if off > EVEN || slope.length() > rule.steep || !on_turf || !clear(p, reach + 1.8, reach + 0.6) || taken.iter().any(|(q, r)| q.distance(p) < (r + reach) * 0.75) {
                continue;
            }
            let up = Vec3::new(-slope.x, 1.0, -slope.y).normalize();
            let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(luck(4) * std::f32::consts::TAU);
            drifts.push(Stand { kind, at: Vec3::new(p.x, high, p.y), turn, size });
            taken.push((p, reach));
            break;
        }
    }
    Some(Heath { tree, drifts })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREES: usize = 6;
    const REACHES: [f32; 4] = [2.4, 1.4, 2.0, 1.6];

    /// Rolling turf with bands of rock, told by the place in the world.
    fn land(p: Vec2) -> Spot {
        let high = |p: Vec2| 14.0 + (p.x / 31.0).sin() * 3.0 + (p.y / 43.0).cos() * 2.5;
        let up = Vec3::new(high(p - Vec2::X) - high(p + Vec2::X), 2.0, high(p - Vec2::Y) - high(p + Vec2::Y)).normalize();
        let rock = ((p.x * 0.6 + p.y).rem_euclid(26.0) < 6.0) as u8 as f32;
        Spot { high: high(p), up, cover: [0.0, 1.0 - rock, rock] }
    }

    fn here(rule: &HeathRule, cell: IVec2, others: &[Rule]) -> Option<Heath> {
        let least = (cell * rule.apart).as_vec2();
        heath(rule, cell, TREES, &REACHES, others, |p| land(least + p))
    }

    fn pines() -> Rule {
        Rule { kind: "pine".into(), apart: 5.0, share: 0.5, on: [0.0, 1.0, 0.0], high: [2.0, 60.0], steep: 0.6, least_steep: 0.0, size: [0.75, 1.3], sunk: 0.0, groves: 60.0 }
    }

    /// Every heath of a stretch of land, with where its tree is in the world.
    fn all(rule: &HeathRule, others: &[Rule]) -> Vec<(Vec2, Heath)> {
        (-12..12).flat_map(|x| (-12..12).map(move |z| IVec2::new(x, z))).filter_map(|c| here(rule, c, others).map(|h| ((c * rule.apart).as_vec2(), h))).collect()
    }

    #[test]
    fn it_is_the_same_whichever_square_asks() {
        let rule = HeathRule::default();
        // Two squares beside each other, and one over both: every heath that reaches into one of them is found from it.
        for (x, z) in [(0, 0), (-64, 96), (-32, -32), (1000 * 32, -777 * 32)] {
            let at = IVec2::new(x, z);
            let [a, b, both]: [Vec<IVec2>; 3] = [(at, 32), (at + IVec2::new(32, 0), 32), (at, 64)].map(|(least, wide)| cells(&rule, least, wide).collect());
            assert!(a.iter().chain(&b).all(|c| both.contains(c)));
            for c in &both {
                let Some(h) = here(&rule, *c, &[]) else { continue };
                assert_eq!(Some(&h), here(&rule, *c, &[]).as_ref());
                for s in h.drifts.iter().chain([&h.tree]) {
                    let p = (*c * rule.apart).as_vec2() + s.at.xz();
                    // Widest it can be: a drift, or the crown and what lies under it.
                    let r = 2.4 * 1.12;
                    let touches = |least: IVec2| (p + r).cmpgt(least.as_vec2()).all() && (p - r).cmplt(least.as_vec2() + 32.0).all();
                    assert!(!touches(at) || a.contains(c), "{c} reaches into the first square unseen");
                    assert!(!touches(at + IVec2::new(32, 0)) || b.contains(c), "{c} reaches into the second square unseen");
                }
            }
        }
    }

    #[test]
    fn nothing_reaches_further_than_it_says() {
        for (_, h) in all(&HeathRule::default(), &[]) {
            for d in &h.drifts {
                let far = d.at.xz().distance(h.tree.at.xz()) + REACHES[d.kind] * d.size;
                assert!(far <= REACH as f32, "{far}");
            }
        }
    }

    #[test]
    fn about_as_many_as_on_the_headland() {
        let found = all(&HeathRule::default(), &[pines()]);
        let drifts: usize = found.iter().map(|h| h.1.drifts.len()).sum();
        // The cove has 6 trees and 9 drifts on 120 m by 120 m.
        let coves = (24.0f32 * 48.0 / 120.0).powi(2);
        println!("{} trees and {drifts} drifts on land for {coves} coves", found.len());
        assert!((1.0..6.5).contains(&(found.len() as f32 / coves)), "{} trees", found.len());
        assert!((1.5..9.5).contains(&(drifts as f32 / coves)), "{drifts} drifts");
        assert!((0..TREES).all(|k| found.iter().any(|h| h.1.tree.kind == k)));
    }

    #[test]
    fn they_stand_dry_and_sunny_by_the_rock_and_on_the_ground() {
        let rule = HeathRule::default();
        for (corner, h) in all(&rule, &[]) {
            let p = corner + h.tree.at.xz();
            let spot = land(p);
            assert!((spot.high - h.tree.at.y).abs() < 0.01 && spot.cover[1] == 1.0 && spot.up.x <= 0.121);
            assert!((0..720).any(|k| land(p + Vec2::from_angle(k as f32 * 0.0175) * (k % 10) as f32).cover[2] > 0.5), "no rock near {p}");
            for d in &h.drifts {
                for k in 0..8 {
                    let out = d.turn * Vec3::from((Vec2::from_angle(k as f32 * 0.785) * REACHES[d.kind] * d.size * 0.75, 0.0)).xzy();
                    let foot = d.at + out;
                    assert!((land(corner + foot.xz()).high - foot.y).abs() < 0.2, "a drift hangs over the ground");
                }
            }
        }
        let bare = |high: f32, up: Vec3, cover: [f32; 3]| (0..400).filter_map(|k| heath(&rule, IVec2::new(k, 3), TREES, &REACHES, &[], |_| Spot { high, up, cover })).count();
        assert_eq!(bare(1.0, Vec3::Y, [0.0, 0.9, 0.4]), 0, "by the water");
        assert_eq!(bare(20.0, Vec3::Y, [0.0, 1.0, 0.0]), 0, "far from any rock");
        assert_eq!(bare(20.0, Vec3::new(0.3, 0.95, 0.0), [0.0, 0.9, 0.4]), 0, "in the shade");
        assert!(bare(20.0, Vec3::Y, [0.0, 0.9, 0.4]) > 150);
    }

    #[test]
    fn they_leave_room_for_the_pines() {
        let (rule, others) = (HeathRule::default(), [pines()]);
        let mut seen = 0;
        for (corner, h) in all(&rule, &others) {
            let least = corner.as_ivec2() - 16;
            let trees = strewn(&others, least, rule.apart + 32, |p| land(least.as_vec2() + p));
            for t in &trees {
                let t = t.at.xz() - 16.0;
                assert!(t.distance(h.tree.at.xz()) > 5.4);
                assert!(h.drifts.iter().all(|d| t.distance(d.at.xz()) > REACHES[d.kind] * d.size + 1.7));
            }
            seen += trees.len();
        }
        assert!(seen > 100);
    }
}
