//! The white water something fast leaves behind on the sea: lines of foam that lie on the waves, grow wider, tear and
//! are gone after three seconds. The water worked out round the player (`ripples.rs`) is too small for them and forgets
//! too soon. `smoke.rs` draws them, together with the fine spray that is thrown up, a [`Veil`].

use std::collections::VecDeque;

use bevy::prelude::*;

use super::water::Sea;

/// Lines at most: two for the Skimmer.
pub(super) const LINES: usize = 2;
const LASTS: f32 = 2.8;
/// Seconds until a line is as white as it gets.
const COMES: f32 = 0.4;
/// Metres from one place of a line to the next.
const EVERY: f32 = 0.7;

/// Sent every tick by whoever leaves a line: where it starts now, which way it drifts apart, and how white, 0 to 1.
#[derive(Message, Clone, Copy, Debug)]
pub struct Foam {
    pub line: usize,
    pub at: Vec3,
    pub out: Vec3,
    pub white: f32,
}

/// Droplets too fine to be told apart, torn along the way they fly.
#[derive(Message, Clone, Copy, Debug)]
pub struct Veil {
    pub at: Vec3,
    /// They start anywhere from `at` to as far as this.
    pub along: Vec3,
    pub push: Vec3,
    pub count: u32,
}

#[derive(Clone, Copy)]
struct Mark {
    at: Vec3,
    out: Vec3,
    white: f32,
    age: f32,
}

/// Both edges of a line at one place, and how white it is there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rib {
    pub edges: [Vec3; 2],
    pub white: f32,
}

#[derive(Resource, Default)]
pub(super) struct Wash([VecDeque<Mark>; LINES]);

impl Mark {
    fn rib(&self, across: Vec3) -> Rib {
        // Pushed aside at first, then it only lies there.
        let middle = self.at + self.out * (0.9 * (1.0 - (-1.1 * self.age).exp()));
        let half = across * (0.13 + 0.27 * self.age);
        let left = (1.0 - self.age / LASTS).max(0.0);
        // It comes up behind her, and does not begin at an edge.
        let come = (self.age / COMES).min(1.0);
        Rib { edges: [middle - half, middle + half], white: self.white * left * come * come * (3.0 - 2.0 * come) }
    }
}

impl Wash {
    pub fn clear(&mut self) {
        self.0.iter_mut().for_each(VecDeque::clear);
    }

    fn leave(&mut self, foam: &Foam) {
        let Some(line) = self.0.get_mut(foam.line) else { return };
        let new = Mark { at: foam.at, out: foam.out.with_y(0.0).normalize_or_zero(), white: foam.white.clamp(0.0, 1.0), age: 0.0 };
        // The last one goes along until the one before it is far enough behind.
        let near = line.len() > 1 && line[line.len() - 2].at.distance(new.at) < EVERY;
        if near && let Some(last) = line.back_mut() {
            *last = new;
        } else if new.white > 0.0 || line.back().is_some_and(|m| m.white > 0.0) {
            line.push_back(new);
        }
    }

    fn pass(&mut self, dt: f32, off: Vec3, height: impl Fn(Vec3) -> Option<f32>) {
        for line in &mut self.0 {
            line.retain_mut(|m| {
                m.age += dt;
                m.at -= off;
                m.age < LASTS
            });
            for m in line.iter_mut() {
                m.at.y = height(m.at).map_or(m.at.y, |h| h + 0.03);
            }
        }
    }

    pub fn ribs(&self) -> impl Iterator<Item = Vec<Rib>> + '_ {
        self.0.iter().filter(|line| line.len() > 1).map(|line| {
            (0..line.len())
                .map(|i| {
                    let along = line[(i + 1).min(line.len() - 1)].at - line[i.saturating_sub(1)].at;
                    line[i].rib(Vec3::new(-along.z, 0.0, along.x).normalize_or(line[i].out))
                })
                .collect()
        })
    }
}

pub(super) fn pass(time: Res<Time>, sea: Sea, mut wash: ResMut<Wash>, mut foams: MessageReader<Foam>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if wash.0.iter().any(|line| !line.is_empty()) {
        wash.pass(time.delta_secs(), off, |p| sea.surface(p));
    }
    for foam in foams.read() {
        wash.leave(foam);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ride(pace: f32, seconds: f32) -> Wash {
        let mut wash = Wash::default();
        for tick in 0..(seconds * 60.0) as usize {
            wash.pass(1.0 / 60.0, Vec3::ZERO, |_| Some(0.5));
            wash.leave(&Foam { line: 1, at: Vec3::new(1.3, 0.5, -pace * tick as f32 / 60.0), out: Vec3::X, white: 1.0 });
        }
        wash
    }

    #[test]
    fn a_line_grows_wider_and_fades_behind_her() {
        let wash = ride(20.0, 6.0);
        let lines: Vec<_> = wash.ribs().collect();
        assert_eq!(lines.len(), 1);
        let (old, new) = (lines[0][0], *lines[0].last().unwrap());
        let wide = |r: Rib| r.edges[0].distance(r.edges[1]);
        assert!(wide(old) > 1.2 && wide(new) < 0.35, "{} {}", wide(old), wide(new));
        let most = lines[0].iter().map(|r| r.white).fold(0.0, f32::max);
        assert!(old.white < 0.05 && new.white < 0.01 && (0.75..0.95).contains(&most), "it comes and goes: {most}");
        assert!(old.edges[0].x.min(old.edges[1].x) > 1.0, "it drifts away from her: {old:?}");
        let long = old.edges[0].distance(new.edges[0]);
        assert!((50.0..60.0).contains(&long), "{long}");
    }

    #[test]
    fn it_never_costs_much_and_ends() {
        let mut wash = ride(38.0, 6.0);
        assert!(wash.0[1].len() < 180, "{}", wash.0[1].len());
        wash.pass(LASTS, Vec3::ZERO, |_| None);
        assert_eq!(wash.ribs().count(), 0);
        // Standing still it stays a point.
        assert!(ride(0.0, 5.0).0[1].len() < 5);
    }
}
