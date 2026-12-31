//! The way a flash of lightning takes through the air, the same for whoever draws it and whoever makes its thunder: both are told
//! a seed and its two ends. Down to the sea or a hill, or from one place in the clouds to another (note 133).

use bevy::math::Vec3;

/// Metres a second: how far off it was is heard by this.
pub const SOUND: f32 = 343.0;

/// A straight piece of it. `strong` is 1 for the way itself, less for what branches off.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub from: Vec3,
    pub to: Vec3,
    pub strong: f32,
}

struct Dice(u32);

impl Dice {
    /// 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    fn way(&mut self) -> Vec3 {
        Vec3::new(self.roll() - 0.5, self.roll() - 0.5, self.roll() - 0.5) * 2.0
    }
}

/// From `top` to `foot`, bent again and again at the middle of each piece.
fn jagged(dice: &mut Dice, top: Vec3, foot: Vec3, halved: u32) -> Vec<Vec3> {
    let mut points = vec![top, foot];
    for _ in 0..halved {
        let mut finer = Vec::with_capacity(points.len() * 2);
        for two in points.windows(2) {
            let along = two[1] - two[0];
            // Aside only, so it never turns back on itself.
            let aside = dice.way().reject_from(along.normalize_or(Vec3::Y));
            finer.extend([two[0], (two[0] + two[1]) * 0.5 + aside * along.length() * 0.17]);
        }
        finer.push(foot);
        points = finer;
    }
    points
}

/// All of it, the way itself first and from its top.
pub fn bolt(seed: u32, top: Vec3, foot: Vec3) -> Vec<Piece> {
    let mut dice = Dice(seed.wrapping_mul(2_654_435_761) | 1);
    (0..4).for_each(|_| _ = dice.roll());
    let way = jagged(&mut dice, top, foot, 7);
    let mut all: Vec<Piece> = way.windows(2).map(|p| Piece { from: p[0], to: p[1], strong: 1.0 }).collect();
    let (long, down) = (top.distance(foot), (foot - top).normalize_or(Vec3::NEG_Y));
    for n in 0..9 + (dice.roll() * 5.0) as usize {
        // Most of them hang from its upper half, a few small ones lower down, and none reaches the ground.
        let part = 0.08 + 0.78 * ((n as f32 + dice.roll()) / 14.0).powf(1.2);
        let from = way[(part * (way.len() - 1) as f32) as usize];
        let out = (down + dice.way().reject_from(down) * 1.1).normalize_or(down);
        let reach = long * (0.10 + 0.20 * dice.roll()) * (1.0 - part);
        let branch = jagged(&mut dice, from, from + out * reach, 4);
        let count = (branch.len() - 1) as f32;
        all.extend(branch.windows(2).enumerate().map(|(i, p)| Piece { from: p[0], to: p[1], strong: 0.35 * (1.0 - 0.7 * i as f32 / count) }));
    }
    all
}

/// What one does not see of it: from where it leaves the cloud it goes on inside that for kilometres, and this is what makes thunder roll
/// (Arthur Few, "Power spectrum of thunder", 1969, and his later work on how the channel's shape makes the sound). `top` as seen from
/// whoever hears it: it goes away from them or past them, so that the first of the thunder is still from what they saw.
pub fn in_cloud(seed: u32, top: Vec3) -> Vec<Piece> {
    let mut dice = Dice(seed.wrapping_mul(2_246_822_519) | 1);
    (0..4).for_each(|_| _ = dice.roll());
    let out = top.with_y(0.0).normalize_or(Vec3::X);
    let turn = (dice.roll() - 0.5) * 2.4;
    let way = Vec3::new(out.x * turn.cos() - out.z * turn.sin(), 0.15 * (dice.roll() - 0.5), out.x * turn.sin() + out.z * turn.cos());
    let end = top + way * (2000.0 + 2500.0 * dice.roll());
    jagged(&mut dice, top, end, 7).windows(2).map(|p| Piece { from: p[0], to: p[1], strong: 0.6 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_from_the_cloud_to_its_foot_and_is_the_same_for_all() {
        let (top, foot) = (Vec3::new(100.0, 900.0, -300.0), Vec3::new(40.0, 0.0, -500.0));
        for seed in 0..40 {
            let (a, b) = (bolt(seed, top, foot), bolt(seed, top, foot));
            assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.from == b.from && a.to == b.to));
            let way: Vec<_> = a.iter().filter(|p| p.strong == 1.0).collect();
            assert_eq!((way[0].from, way[127].to), (top, foot));
            assert!(way.windows(2).all(|p| p[0].to == p[1].from), "no gap");
            let long: f32 = way.iter().map(|p| p.from.distance(p.to)).sum();
            assert!((1.1..2.6).contains(&(long / top.distance(foot))), "{seed}: {}", long / top.distance(foot));
            assert!(a.iter().all(|p| p.to.is_finite() && p.to.y > -1.0), "{seed}: into the sea");
        }
    }
}
