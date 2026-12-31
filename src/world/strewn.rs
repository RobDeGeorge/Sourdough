//! Where trees, bushes and rocks stand over land in tiles. Only where: what
//! they look like is somebody else's business, so a model can change and every
//! tree stays where it was.
//!
//! The world is laid out in cells, and each may hold one thing of a kind. All
//! about it follows from the number of its cell, so it is there whenever and
//! from wherever anybody comes, and no list of trees is ever stored or sent.

use bevy::prelude::*;
use serde::Deserialize;

use super::wood::Wood;

/// What may stand where: `strewn` in an area's `area.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    /// What it is; whoever draws it knows a model by this name.
    pub kind: String,
    /// Metres from one to the next where they stand thickest.
    pub apart: f32,
    /// Of the places it could stand, how many it does.
    pub share: f32,
    /// How much it wants each ground: sand, turf, rock.
    pub on: [f32; 3],
    /// Metres above the sea, from and to.
    pub high: [f32; 2],
    /// Steepest ground it stands on: metres up for each along.
    #[serde(default = "gentle")]
    pub steep: f32,
    /// And the gentlest, for what has rolled down from somewhere.
    #[serde(default)]
    pub least_steep: f32,
    /// How large, from and to, against the model.
    pub size: [f32; 2],
    /// How deep it sits in the ground, for one of size 1.
    #[serde(default)]
    pub sunk: f32,
    /// Groves with open land between, so many metres across; 0 is evenly.
    #[serde(default)]
    pub groves: f32,
    /// Only in this wood, and in none of those.
    #[serde(default)]
    pub within: Option<Wood>,
    #[serde(default)]
    pub without: Vec<Wood>,
}

fn gentle() -> f32 {
    0.6
}

/// Single bushes and stones on the open slopes, a few dozen to a hillside (note 54): from afar such a slope was one smear of paint, with
/// nothing on it to tell how large it is. Large ones, for a thing is drawn as far off as it is large. Not in the woods that have a floor of
/// their own, and not low down, where people live and walk.
pub fn on_the_slopes(rules: &[Rule]) -> Vec<Rule> {
    // Where the common bushes are kept out, these are too.
    let Some(bush) = rules.iter().find(|r| r.kind == "bush") else { return vec![] };
    let rule = |kind: &str| Rule { kind: kind.into(), on: [0.0, 1.0, 0.0], high: [12.0, 90.0], least_steep: 0.10, within: None, ..bush.clone() };
    vec![
        Rule { apart: 6.0, share: 0.24, steep: 0.8, size: [0.9, 1.9], groves: 45.0, ..rule("bush") },
        Rule { apart: 10.0, share: 0.28, steep: 0.9, size: [0.6, 1.9], sunk: 0.28, groves: 60.0, ..rule("boulder") },
    ]
}

/// The ground at one spot.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub high: f32,
    pub up: Vec3,
    /// Sand, turf, rock.
    pub cover: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    /// Which rule it came from.
    pub rule: usize,
    /// Metres from the least corner of the square that was asked for, and its height.
    pub at: Vec3,
    pub up: Vec3,
    pub turn: f32,
    pub size: f32,
    /// Its own number, for choosing among models and making it unlike the rest.
    pub own: u32,
}

/// Well mixed, from whole numbers of any size.
pub(super) fn number(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77).rotate_left(13) ^ salt.wrapping_mul(0xC2B2_AE3D);
    for _ in 0..2 {
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    }
    h ^ (h >> 15)
}

pub(super) fn share(n: u32) -> f32 {
    (n >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise from 0 to 1 at a place in the world, exact however far out.
fn grove(at: IVec2, rest: Vec2, wide: i32, salt: u32) -> f32 {
    let cell = at.div_euclid(IVec2::splat(wide));
    let t = ((at.rem_euclid(IVec2::splat(wide)).as_vec2() + rest) / wide as f32).clamp(Vec2::ZERO, Vec2::ONE);
    let t = t * t * (3.0 - 2.0 * t);
    let corner = |i, j| share(number(cell.x + i, cell.y + j, salt));
    corner(0, 0).lerp(corner(1, 0), t.x).lerp(corner(0, 1).lerp(corner(1, 1), t.x), t.y)
}

fn rise(from: f32, to: f32, x: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Everything that stands on one square of the world. `least` is its corner with
/// the least x and z; `ground` answers for metres from there.
pub fn strewn(rules: &[Rule], least: IVec2, wide: i32, ground: impl Fn(Vec2) -> Spot) -> Vec<Stands> {
    strewn_of(rules, |_| true, least, wide, ground)
}

/// Only what `wanted` says, where it would stand among all the rest.
fn strewn_of(rules: &[Rule], wanted: impl Fn(&Rule) -> bool, least: IVec2, wide: i32, ground: impl Fn(Vec2) -> Spot) -> Vec<Stands> {
    let mut all = vec![];
    for (which, rule) in rules.iter().enumerate().filter(|(_, rule)| wanted(rule)) {
        // Cells are whole half metres, so that they are counted exactly.
        let cell = ((rule.apart * 2.0).round() as i32).max(1);
        let (from, to) = ((least * 2).div_euclid(IVec2::splat(cell)), ((least + wide) * 2 - 1).div_euclid(IVec2::splat(cell)));
        let salt = rule.kind.bytes().fold(which as u32 + 1, |h, b| h.wrapping_mul(16_777_619) ^ b as u32);
        for x in from.x..=to.x {
            for z in from.y..=to.y {
                let own = number(x, z, salt);
                let luck = |k: u32| share(number(own as i32, k as i32, salt));
                // Somewhere in its cell, but not close to the edge.
                let within = (Vec2::new(luck(1), luck(2)) * 0.8 + 0.1) * cell as f32 * 0.5;
                // In steps that add up exactly, or one on an edge could be in two squares, or in none.
                let within = (within * 256.0).floor() / 256.0;
                let at = (IVec2::new(x, z) * cell - least * 2).as_vec2() * 0.5 + within;
                // It belongs to the one square that it stands on.
                if at.min_element() < 0.0 || at.max_element() >= wide as f32 {
                    continue;
                }
                let place = least.as_vec2() + at;
                if rule.within.is_some_and(|w| !w.holds(place)) || rule.without.iter().any(|w| w.holds(place)) {
                    continue;
                }
                let spot = ground(at);
                let steep = spot.up.xz().length() / spot.up.y.max(0.01);
                let likes: f32 = spot.cover.iter().zip(rule.on).map(|(there, wants)| there * wants).sum();
                if spot.high < rule.high[0] || spot.high > rule.high[1] || steep > rule.steep || steep < rule.least_steep {
                    continue;
                }
                let mut chance = rule.share * likes;
                if rule.groves > 0.0 {
                    let whole = at.floor();
                    let thick = grove(least + whole.as_ivec2(), at - whole, (rule.groves as i32).max(1), salt ^ 77);
                    chance *= rise(0.42, 0.62, thick);
                }
                if luck(3) >= chance {
                    continue;
                }
                // Many small ones, few large.
                let size = rule.size[0].lerp(rule.size[1], luck(4) * luck(4).sqrt());
                all.push(Stands { rule: which, at: Vec3::new(at.x, spot.high, at.y), up: spot.up, turn: luck(5) * std::f32::consts::TAU, size, own });
            }
        }
    }
    all
}

/// How far the shade of one of these reaches at size 1, in metres, and how much of the sky it takes in the middle.
fn shades(kind: &str) -> Option<(f32, f32)> {
    match kind {
        "pine" => Some((3.4, 0.55)),
        "birch" => Some((2.5, 0.38)),
        "bush" => Some((1.5, 0.45)),
        "redwood" => Some((5.0, 0.60)),
        _ => None,
    }
}

/// How much of the sky the trees leave to each point of a square of ground, 0 to 1. The points go by x, then
/// against z, as in `tiles.rs`. None where they lie too far apart to show the shade of one tree.
/// The neighbours' trees count too, or a line would show where two squares meet.
pub fn sky_left(rules: &[Rule], least: IVec2, wide: i32, steps: usize, ground: impl Fn(Vec2) -> Spot) -> Option<Vec<f32>> {
    const BESIDE: i32 = 8;
    let step = wide as f32 / steps as f32;
    if step > 4.0 {
        return None;
    }
    let side = steps + 1;
    let mut left = vec![1.0f32; side * side];
    for tree in strewn_of(rules, |r| shades(&r.kind).is_some(), least - BESIDE, wide + 2 * BESIDE, |p| ground(p - BESIDE as f32)) {
        let Some((reach, most)) = shades(&rules[tree.rule].kind) else { continue };
        let reach = (reach * tree.size).max(step);
        // In points, from the corner with the least x and the most z.
        let at = Vec2::new(tree.at.x - BESIDE as f32, wide as f32 - (tree.at.z - BESIDE as f32)) / step;
        let from = (at - reach / step).ceil().max(Vec2::ZERO).as_uvec2();
        let to = (at + reach / step).floor().min(Vec2::splat(steps as f32));
        if to.min_element() < 0.0 {
            continue;
        }
        for j in from.y..=to.y as u32 {
            for i in from.x..=to.x as u32 {
                let off = (Vec2::new(i as f32, j as f32) - at).length() * step / reach;
                let much = (1.0 - off * off).max(0.0);
                let one = &mut left[j as usize * side + i as usize];
                *one = (*one * (1.0 - most * much)).max(0.25);
            }
        }
    }
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pines() -> Rule {
        Rule { kind: "pine".into(), apart: 4.5, share: 1.0, on: [0.0, 1.0, 0.0], high: [2.0, 60.0], steep: 0.6, least_steep: 0.0, size: [0.75, 1.3], sunk: 0.0, groves: 0.0, within: None, without: vec![] }
    }

    #[test]
    fn a_hillside_gets_a_few_dozen_bushes_and_stones_and_the_rest_stays_where_it_was() {
        let area: crate::area::AreaDef = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/areas/island/area.json")).unwrap()).unwrap();
        let slope = |_: Vec2| Spot { high: 40.0, up: Vec3::new(0.35, 1.0, 0.0).normalize(), cover: [0.0, 1.0, 0.0] };
        let before = strewn(&area.strewn, IVec2::new(0, 512), 256, slope);
        let rules: Vec<Rule> = area.strewn.iter().cloned().chain(on_the_slopes(&area.strewn)).collect();
        let after = strewn(&rules, IVec2::new(0, 512), 256, slope);
        assert_eq!(after[..before.len()], before[..]);
        let new = &after[before.len()..];
        let count = |kind: &str| new.iter().filter(|s| rules[s.rule].kind == kind).count();
        // On six and a half hectares.
        assert!((60..350).contains(&count("bush")) && (20..160).contains(&count("boulder")), "{} bushes, {} stones", count("bush"), count("boulder"));
    }

    #[test]
    fn under_a_tree_it_is_darker_and_no_line_shows_between_two_squares() {
        let rules = [pines()];
        let least = IVec2::new(64, -96);
        let left = sky_left(&rules, least, 32, 32, meadow).unwrap();
        let trees = strewn(&rules, least, 32, meadow);
        assert!(!trees.is_empty());
        for t in &trees {
            let (i, j) = (t.at.x.round() as usize, (32.0 - t.at.z).round() as usize);
            assert!(left[j * 33 + i] < 0.62, "{} at {}", left[j * 33 + i], t.at);
        }
        assert!(left.iter().all(|l| (0.25..=1.0).contains(l)));
        let next = sky_left(&rules, least + IVec2::X * 32, 32, 32, meadow).unwrap();
        let beyond = sky_left(&rules, least + IVec2::Y * 32, 32, 32, meadow).unwrap();
        for k in 0..33 {
            assert!((left[k * 33 + 32] - next[k * 33]).abs() < 1e-4, "along z, {k}");
            assert!((left[k] - beyond[32 * 33 + k]).abs() < 1e-4, "along x, {k}");
        }
        assert!(sky_left(&rules, least, 512, 32, meadow).is_none());
    }

    fn meadow(_: Vec2) -> Spot {
        Spot { high: 5.0, up: Vec3::Y, cover: [0.0, 1.0, 0.0] }
    }

    #[test]
    fn four_squares_hold_what_one_large_one_does() {
        // Far out and below zero, where rounding would show.
        let least = IVec2::new(-1_000_032, 777_728);
        let mut whole: Vec<_> = strewn(&[pines()], least, 64, meadow).iter().map(|s| (s.own, s.at)).collect();
        let mut parts = vec![];
        for (i, j) in [(0, 0), (32, 0), (0, 32), (32, 32)] {
            let part = strewn(&[pines()], least + IVec2::new(i, j), 32, meadow);
            parts.extend(part.iter().map(|s| (s.own, s.at + Vec3::new(i as f32, 0.0, j as f32))));
        }
        whole.sort_by_key(|s| s.0);
        parts.sort_by_key(|s| s.0);
        assert!(whole.len() > 100);
        assert!(whole == parts, "not the same {} and {}", whole.len(), parts.len());
    }

    #[test]
    fn they_keep_to_their_ground() {
        let square = |spot: Spot| strewn(&[pines()], IVec2::ZERO, 64, |_| spot).len();
        let good = meadow(Vec2::ZERO);
        assert!(square(good) > 100);
        assert_eq!(square(Spot { high: 1.0, ..good }), 0, "on the beach");
        assert_eq!(square(Spot { cover: [0.0, 0.0, 1.0], ..good }), 0, "on bare rock");
        assert_eq!(square(Spot { up: Vec3::new(0.8, 0.6, 0.0), ..good }), 0, "on a cliff");
    }

    #[test]
    fn groves_leave_open_land() {
        let rule = Rule { groves: 40.0, ..pines() };
        let many: Vec<usize> = (0..100).map(|i| strewn(std::slice::from_ref(&rule), IVec2::new(i % 10, i / 10) * 32, 32, meadow).len()).collect();
        let bare = many.iter().filter(|n| **n == 0).count();
        let thick = many.iter().filter(|n| **n > 25).count();
        assert!(bare > 8 && thick > 8, "{bare} bare, {thick} thick of 100");
    }

    #[test]
    fn kinds_do_not_line_up() {
        let rules = [pines(), Rule { kind: "boulder".into(), ..pines() }];
        let all = strewn(&rules, IVec2::ZERO, 64, meadow);
        let of = |r| all.iter().filter(move |s| s.rule == r);
        let same = of(0).filter(|a| of(1).any(|b| a.at.distance(b.at) < 0.05)).count();
        assert!(same < 3, "{same} on one spot");
    }
}
