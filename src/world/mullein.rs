//! Mullein, as in the owner's photograph `reference/mine/wild-plants/02`: one
//! stem or several from one foot, as tall as a person; broad felted leaves,
//! long below and small above, that stand up along the stem; at the top a club
//! of buds with a few yellow flowers open. No two alike. This file is only the
//! shape; `grass.rs` says where they stand.
//!
//! Colour: red is how open to the sky, green this part's own shade, blue what
//! it is (below), alpha how far wind moves it. Uv: out from the rib, along the leaf.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::pseudo_rand;

pub const LEAF: f32 = 0.0;
pub const STEM: f32 = 0.25;
pub const BUD: f32 = 0.5;
pub const FLOWER: f32 = 0.75;
pub const DEAD: f32 = 1.0;

#[derive(Default)]
pub struct Mullein {
    /// 0 to be looked at closely, 1 for some way off, 2 for across the cove.
    simple: usize,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// One stem: where it starts, which way it leans, how high it goes.
struct Stem {
    foot: Vec3,
    lean: Vec2,
    bow: Vec2,
    high: f32,
}

impl Stem {
    fn at(&self, t: f32) -> Vec3 {
        // Out at first, then straight up: they all want the light.
        let out = self.lean * (t * (1.6 - 0.6 * t)) + self.bow * (t * 3.1).sin();
        self.foot + Vec3::new(out.x, self.high * t, out.y)
    }

    fn sway(&self, t: f32) -> f32 {
        0.05 * self.high * t * t
    }
}

impl Mullein {
    pub fn grown(seed: u32, simple: usize) -> Self {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(151).wrapping_add(i));
        let mut plant = Self { simple, ..Default::default() };
        let many = match r(0) {
            x if x < 0.52 => 1,
            x if x < 0.72 => 2,
            x if x < 0.90 => 3,
            _ => 5,
        };
        let tall = 1.05 + 1.05 * r(1).powf(0.8);
        let first = r(2) * TAU;
        for n in 0..many {
            let k = 10 + n * 8;
            let way = Vec2::from_angle(first + n as f32 * 2.4 + r(k) * 0.7);
            let out = if n == 0 { 0.25 } else { 1.0 };
            plant.stem(
                Stem {
                    foot: Vec3::new(way.x, 0.0, way.y) * 0.05 * out - Vec3::Y * 0.05,
                    lean: way * out * (0.09 + 0.10 * r(k + 1)) + Vec2::new(r(k + 2) - 0.5, r(k + 3) - 0.5) * 0.16,
                    bow: Vec2::new(r(k + 4) - 0.5, r(k + 5) - 0.5) * 0.05,
                    high: tall * if n == 0 { 1.0 } else { 0.62 + 0.36 * r(k + 6) },
                },
                seed.wrapping_mul(977).wrapping_add(n * 131),
            );
        }
        plant
    }

    fn stem(&mut self, stem: Stem, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(101).wrapping_add(i));
        // Where leaves end and flowers begin; young ones are leaf almost to the top.
        let club = 0.60 + 0.24 * r(0) * r(1);
        self.pole(&stem, club, 0.010 + 0.007 * stem.high * 0.6);
        let leaves = (stem.high * (19.0 + 8.0 * r(2))) as u32;
        let turn = r(3) * TAU;
        for i in 0..leaves {
            let k = 20 + i * 7;
            let up = i as f32 / leaves as f32;
            let t = (0.05 + (club + 0.03) * up.powf(1.15)).min(0.97);
            let long = stem.high.min(1.7) * (0.235 * (1.0 - up).powf(0.8) + 0.040) * (0.8 + 0.4 * r(k));
            let kind = if up < 0.16 && r(k + 1) < 0.30 { DEAD } else { LEAF };
            // Low ones spread and hang, high ones stand close.
            let rise = if kind == DEAD { -0.7 - 0.5 * r(k + 2) } else { 0.62 + 0.62 * up + 0.55 * (r(k + 2) - 0.5) };
            let droop = (0.85 - 0.62 * up) * (0.25 + 1.2 * r(k + 3) * r(k + 3));
            let angle = turn + i as f32 * 2.4 + (r(k + 4) - 0.5) * 0.6;
            self.leaf(stem.at(t), angle, rise, droop, long, [0.35 + 0.65 * up, r(k + 5), kind, stem.sway(t)], r(k + 6));
        }
        self.club(&stem, club, seed);
    }

    fn pole(&mut self, stem: &Stem, to: f32, thick: f32) {
        let sides = [6, 4, 3][self.simple];
        let steps = [6, 4, 2][self.simple];
        let first = self.positions.len() as u32;
        for i in 0..=steps {
            let t = to * i as f32 / steps as f32;
            for k in 0..sides {
                let a = Vec2::from_angle(k as f32 * TAU / sides as f32);
                let out = Vec3::new(a.x, 0.0, a.y);
                self.point(stem.at(t) + out * thick * (1.0 - 0.45 * t), out, [0.3 + 0.7 * t, 0.5, STEM, stem.sway(t)], [1.0, t]);
            }
        }
        for i in 0..steps as u32 {
            for k in 0..sides as u32 {
                let (a, b) = (first + i * sides as u32, first + (i + 1) * sides as u32);
                let n = (k + 1) % sides as u32;
                self.indices.extend([a + k, b + k, a + n, a + n, b + k, b + n]);
            }
        }
    }

    /// Broad past the middle, pointed, folded along the rib and wavy at the rim.
    #[allow(clippy::too_many_arguments)]
    fn leaf(&mut self, from: Vec3, angle: f32, rise: f32, droop: f32, long: f32, tone: [f32; 4], own: f32) {
        let flat = Vec3::new(angle.cos(), 0.0, angle.sin());
        let across = Vec3::new(-flat.z, 0.0, flat.x);
        let stations = [7, 5, 3][self.simple];
        let first = self.positions.len() as u32;
        let withered = tone[2] == DEAD;
        let twist = (own - 0.5) * if withered { 1.8 } else { 0.7 };
        let mut at = from;
        for i in 0..stations {
            let t = i as f32 / (stations - 1) as f32;
            let slope = rise - droop * t * t * 1.5;
            let way = flat * slope.cos() + Vec3::Y * slope.sin();
            if i > 0 {
                at += way * long / (stations - 1) as f32;
            }
            let up = across.cross(way) * -1.0;
            let up = if up.y < 0.0 { -up } else { up };
            let wide = long * 0.205 * (0.34 + 1.35 * t).min(1.0) * (1.0 - ((t - 0.55).max(0.0) / 0.45).powf(2.2)) * if withered { 0.38 } else { 1.0 };
            let side_way = (across + up * twist * t).normalize_or(across);
            let mut tone = tone;
            tone[3] += 0.02 * t * t;
            self.point(at, up, tone, [0.0, t]);
            for side in [-1.0f32, 1.0] {
                let wave = (t * 11.0 + own * 40.0 + side * 1.3).sin() * wide * 0.36 * t;
                let edge = at + side_way * wide * side + up * (wide * if withered { 0.8 } else { 0.38 } + wave);
                self.point(edge, (up - side_way * side * 0.35).normalize_or(up), tone, [1.0, t]);
            }
            if i > 0 {
                let (a, b) = (first + (i as u32 - 1) * 3, first + i as u32 * 3);
                self.indices.extend([a, a + 1, b, a + 1, b + 1, b, a, b, a + 2, a + 2, b, b + 2]);
            }
        }
    }

    /// Buds packed all round, and flowers here and there, more of them high up.
    fn club(&mut self, stem: &Stem, from: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(59).wrapping_add(i));
        let fat = 0.017 + 0.009 * r(0);
        let round = |t: f32| fat * (0.72 + 0.55 * (t * 2.6 + 0.25).sin().max(0.0)) * (1.0 - t.powi(5) * 0.72);
        let long = (1.0 - from) * stem.high;
        let spent = r(1) < 0.12;
        let sides = [7, 6, 4][self.simple];
        let steps = [8, 6, 3][self.simple];
        // The core shows between the buds, or is all there is to see from far.
        let first = self.positions.len() as u32;
        let core = [0.80, 1.12, 1.2][self.simple];
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let high = from + (1.0 - from) * t;
            for k in 0..sides {
                let a = Vec2::from_angle((k as f32 + 0.5 * (i % 2) as f32) * TAU / sides as f32);
                let out = Vec3::new(a.x, 0.0, a.y);
                let lump = if self.simple == 0 { 1.0 } else { 0.85 + 0.3 * r(900 + (i * sides + k) as u32) };
                self.point(stem.at(high) + out * round(t) * core * lump, out, [if self.simple == 0 { 0.60 } else { 0.8 }, r(900 + (i * sides + k) as u32), if spent { DEAD } else { BUD }, stem.sway(high)], [1.0, t]);
            }
        }
        for i in 0..steps as u32 {
            for k in 0..sides as u32 {
                let (a, b, n) = (first + i * sides as u32, first + (i + 1) * sides as u32, (k + 1) % sides as u32);
                self.indices.extend([a + k, b + k, a + n, a + n, b + k, b + n]);
            }
        }
        let place = |t: f32, angle: f32| {
            let high = from + (1.0 - from) * t;
            let a = Vec2::from_angle(angle);
            (stem.at(high) + Vec3::new(a.x, 0.0, a.y) * round(t), Vec3::new(a.x, 0.0, a.y), stem.sway(high))
        };
        if self.simple == 0 {
            let buds = (long * 330.0) as u32;
            for i in 0..buds {
                let k = 2000 + i * 3;
                let t = (i as f32 + 0.5) / buds as f32;
                let (at, out, sway) = place(t, i as f32 * 2.4 + 0.3 * r(k));
                let size = (0.0085 + 0.004 * r(k + 1)) * (1.0 - 0.45 * t * t);
                let side = Vec3::new(-out.z, 0.0, out.x);
                let tip = at + (out * 0.75 + Vec3::Y * 0.8) * size * 1.35;
                let first = self.positions.len() as u32;
                let kind = if spent || r(k + 2) < 0.10 * (1.0 - t) { DEAD } else { BUD };
                for (p, n) in [(at - Vec3::Y * size, out - Vec3::Y), (at + side * size, out + side), (at + Vec3::Y * size * 0.7, out + Vec3::Y), (at - side * size, out - side)] {
                    self.point(p - out * size * 0.4, n.normalize_or(out), [0.62, r(k + 1), kind, sway], [1.0, 0.0]);
                }
                self.point(tip, (out + Vec3::Y * 0.5).normalize_or(out), [1.0, r(k + 1), kind, sway], [0.0, 1.0]);
                for c in 0..4 {
                    self.indices.extend([first + c, first + (c + 1) % 4, first + 4]);
                }
            }
        }
        if spent {
            return;
        }
        // They open from below, a few at a time, and some come late.
        let band = 0.35 + 0.45 * r(2);
        let flowers = (long * (16.0 + 34.0 * r(3))) as u32;
        for i in 0..flowers {
            let k = 6000 + i * 6;
            let t = (band + (r(k) + r(k + 1) - 1.0) * 0.55).clamp(0.02, 0.95);
            let (at, out, sway) = place(t, r(k + 2) * TAU);
            let face = (out + Vec3::Y * (0.25 + 0.5 * r(k + 3))).normalize_or(out);
            let side = face.cross(Vec3::Y).normalize_or(Vec3::X);
            let over = side.cross(face);
            let wide = 0.0095 + 0.0065 * r(k + 4);
            let heart = at + out * 0.008;
            let first = self.positions.len() as u32;
            let petals = [10, 4, 3][self.simple];
            let grow = [1.0, 1.15, 1.6][self.simple];
            self.point(heart, face, [1.0, r(k + 5), FLOWER, sway], [0.0, 0.0]);
            for p in 0..petals {
                let a = Vec2::from_angle(p as f32 * TAU / petals as f32 + r(k + 5) * 6.0);
                let far = wide * grow * if self.simple == 0 && p % 2 == 1 { 0.62 } else { 1.0 };
                self.point(heart + (side * a.x + over * a.y) * far + face * wide * 0.35, face, [1.0, r(k + 5), FLOWER, sway], [1.0, 1.0]);
            }
            for p in 0..petals as u32 {
                self.indices.extend([first, first + 1 + p, first + 1 + (p + 1) % petals as u32]);
            }
        }
    }

    /// What colour each point is. `painted.wesl` takes that as it is for
    /// leaves, and sways them by the last number.
    pub fn painted(&self) -> Vec<[f32; 4]> {
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| Vec3::from(a).lerp(Vec3::from(b), t.clamp(0.0, 1.0));
        self.colors
            .iter()
            .zip(&self.uvs)
            .map(|(&[open, own, kind, sways], &[across, along])| {
                let c = if kind == FLOWER {
                    mix([0.62, 0.27, 0.012], [0.82, 0.58, 0.035], across * (0.8 + 0.4 * own))
                } else if kind == DEAD {
                    mix([0.105, 0.076, 0.042], [0.195, 0.148, 0.084], own)
                } else if kind == BUD {
                    // Pale woolly tips, and dark gaps between them.
                    mix([0.135, 0.158, 0.040], [0.520, 0.530, 0.250], ((open - 0.45) * 1.6).max(0.0) * (0.55 + 0.6 * own))
                } else if kind == STEM {
                    mix([0.130, 0.155, 0.040], [0.190, 0.225, 0.055], open)
                } else {
                    // Measured in the photograph: a tenth as much blue as green. The rib is paler, old ones low down yellower.
                    let leaf = mix([0.040, 0.078, 0.008], [0.085, 0.135, 0.014], own * 0.7 + along * 0.3);
                    let leaf = leaf.lerp(Vec3::new(0.150, 0.130, 0.024), ((0.5 - open) * 2.0).clamp(0.0, 1.0) * own * 0.5);
                    leaf.lerp(Vec3::new(0.105, 0.150, 0.024), (1.0 - across) * 0.30)
                };
                // From far the shade between the leaves is lost, and has to be in the colour.
                let c = c * [1.0, 0.86, 0.68][self.simple];
                let shade = if kind == FLOWER { 1.0 } else { 0.42 + 0.58 * open.clamp(0.0, 1.0) };
                (c * shade).extend(sways).to_array()
            })
            .collect()
    }

    fn point(&mut self, at: Vec3, normal: Vec3, color: [f32; 4], uv: [f32; 2]) {
        self.positions.push(at.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color);
        self.uvs.push(uv);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_whole_and_no_two_are_alike() {
        let mut heights = Vec::new();
        for seed in 0..60 {
            for simple in 0..3 {
                let plant = Mullein::grown(seed * 7919, simple);
                let points = plant.positions.len();
                assert!(points < 65_536 && plant.indices.iter().all(|i| (*i as usize) < points));
                assert!(plant.positions.iter().chain(&plant.normals).flatten().all(|v| v.is_finite()));
                assert!(plant.painted().iter().flatten().all(|v| (0.0..=1.0).contains(v)));
                let high = plant.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!((0.8..2.4).contains(&high), "{high} m");
                let wide = plant.positions.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
                assert!(wide < 1.0, "{wide} m to one side");
                if simple == 0 {
                    heights.push((high * 1e5) as i64);
                }
            }
        }
        heights.sort();
        heights.dedup();
        assert!(heights.len() > 55, "only {} of 60 differ", heights.len());
    }
}
