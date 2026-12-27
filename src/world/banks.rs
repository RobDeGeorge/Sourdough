//! What lies in and along fresh water: the stepping stones where a path goes through a stream.
//! Where they lie follows from the stream and the paths in the land's `tiles.json`.

// The shapes are still being made; until they are here nobody asks but the tests.
#![allow(dead_code)]

use bevy::prelude::*;

use super::strewn::{number, share};

/// A stone set down by hand: in the axes of the world, at the height of the water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stone {
    /// Which of the shapes. No two beside each other are the same.
    pub kind: usize,
    pub at: Vec3,
    pub turn: f32,
    pub size: f32,
}

/// From the middle of one to the middle of the next: a step, with nobody having to jump.
const STEP: f32 = 0.72;
/// A path further from the water than this does not go through it.
const MEETS: f32 = 1.5;

/// A number from 0 to 1 that is always the same for the same stone.
fn luck(stone: usize, what: u32) -> f32 {
    share(number(stone as i32, 0, 0xF0_2D + what))
}

/// The stones of the ford, from one bank to the other. `line` is the water's surface, `deep`
/// how deep it is at each point from `-reach` to `reach` across it, `ways` the points of the paths.
pub(super) fn stepping<const N: usize>(line: &[Vec3], deep: &[[f32; N]], reach: f32, ways: &[Vec2], kinds: usize) -> Vec<Stone> {
    let near = |p: &Vec3| ways.iter().map(|w| w.distance_squared(p.xz())).fold(f32::MAX, f32::min);
    let Some((i, off)) = line.iter().enumerate().map(|(i, p)| (i, near(p))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return vec![] };
    if off > MEETS * MEETS || kinds == 0 {
        return vec![];
    }
    let Some(depth) = deep.get(i) else { return vec![] };
    let across = |n: usize| (n as f32 / (N - 1) as f32 * 2.0 - 1.0) * reach;
    let (Some(first), Some(last)) = (depth.iter().position(|d| *d > 0.0), depth.iter().rposition(|d| *d > 0.0)) else { return vec![] };
    let (from, to) = (across(first), across(last));
    // The same way round as the sheet of water in `brook.rs`.
    let along = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).with_y(0.0).normalize_or(Vec3::X);
    let side = along.cross(Vec3::Y);
    let many = ((to - from) / STEP).ceil() as usize + 1;
    (0..many)
        .map(|n| {
            let k = if many > 1 { n as f32 / (many - 1) as f32 } else { 0.5 };
            // Whoever laid them had no string to lay them by.
            let (over, down) = ((luck(n, 1) - 0.5) * 0.14, (luck(n, 2) - 0.5) * 0.34);
            Stone {
                kind: n % kinds,
                at: line[i] + side * (from + (to - from) * k + over) + along * down,
                turn: luck(n, 3) * std::f32::consts::TAU,
                size: 0.9 + 0.22 * luck(n, 4),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ford() -> (Vec<Vec3>, Vec<[f32; 14]>, Vec<Vec2>) {
        let line = (0..80).map(|i| Vec3::new(i as f32 * 0.25, 2.0 - i as f32 * 0.006, 0.0)).collect();
        // As it is on the island where the path goes through.
        let deep = vec![[-0.49, -0.37, -0.19, 0.06, 0.17, 0.23, 0.28, 0.27, 0.23, 0.17, 0.02, -0.2, -0.34, -0.48]; 80];
        (line, deep, (-6..=6).map(|k| Vec2::new(10.0, k as f32 * 1.5)).collect())
    }

    #[test]
    fn they_lead_from_bank_to_bank_a_step_apart() {
        let (line, deep, ways) = ford();
        let stones = stepping(&line, &deep, 2.6, &ways, 5);
        assert!((4..=6).contains(&stones.len()), "{stones:?}");
        for two in stones.windows(2) {
            let far = two[0].at.xz().distance(two[1].at.xz());
            assert!((0.45..0.95).contains(&far), "{far} m from one to the next");
            assert_ne!(two[0].kind, two[1].kind);
        }
        let (one, other) = (stones[0].at, stones[stones.len() - 1].at);
        assert!(one.z * other.z < 0.0 && one.z.abs().min(other.z.abs()) > 1.1, "{one} {other}");
        assert!(stones.iter().all(|s| (s.at.x - 10.0).abs() < 0.5 && (s.at.y - 1.76).abs() < 0.01), "{stones:?}");
    }

    #[test]
    fn none_where_no_path_goes_through() {
        let (line, deep, _) = ford();
        assert!(stepping(&line, &deep, 2.6, &[Vec2::new(10.0, 8.0)], 5).is_empty());
        assert!(stepping(&line, &deep, 2.6, &[], 5).is_empty());
        assert!(stepping(&[], &deep, 2.6, &[Vec2::ZERO], 5).is_empty());
    }
}
