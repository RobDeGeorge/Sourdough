//! Room to fly in: how far every place in the air is from the nearest thing,
//! worked out once from all that is drawn, solid or not. The gulls steer by it.

use bevy::prelude::*;

/// Metres to a cell.
const CELL: f32 = 1.0;
/// Further off than this is all the same.
const FAR: f32 = 24.0;

#[derive(Default)]
pub struct Airspace {
    low: Vec3,
    size: UVec3,
    gaps: Vec<f32>,
}

impl Airspace {
    pub fn new(low: Vec3, high: Vec3) -> Self {
        let size = ((high - low) / CELL).ceil().as_uvec3().max(UVec3::splat(2));
        Self { low, size, gaps: vec![FAR; (size.x * size.y * size.z) as usize] }
    }

    fn index(&self, c: UVec3) -> usize {
        ((c.y * self.size.z + c.z) * self.size.x + c.x) as usize
    }

    pub fn mark(&mut self, p: Vec3) {
        let c = ((p - self.low) / CELL).floor();
        if c.cmpge(Vec3::ZERO).all() && c.cmplt(self.size.as_vec3()).all() {
            let i = self.index(c.as_uvec3());
            self.gaps[i] = 0.0;
        }
    }

    /// Every cell a triangle passes through, near enough.
    pub fn mark_triangle(&mut self, [a, b, c]: [Vec3; 3]) {
        let high = self.low + self.size.as_vec3() * CELL;
        if a.max(b).max(c).cmplt(self.low).any() || a.min(b).min(c).cmpgt(high).any() {
            return;
        }
        let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let steps = ((long / (CELL * 0.7)).ceil() as u32).clamp(1, 400);
        for i in 0..=steps {
            for j in 0..=steps - i {
                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                self.mark(a + (b - a) * u + (c - a) * v);
            }
        }
    }

    /// Once everything is marked: spread the distances, there and back.
    pub fn finish(&mut self) {
        let s = self.size.as_ivec3();
        let before: Vec<(IVec3, f32)> = (-1..=1)
            .flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| IVec3::new(x, y, z))))
            .filter(|o| (o.y, o.z, o.x) < (0, 0, 0))
            .map(|o| (o, o.as_vec3().length() * CELL))
            .collect();
        for back in [false, true] {
            for n in 0..self.gaps.len() as i32 {
                let n = if back { self.gaps.len() as i32 - 1 - n } else { n };
                let c = IVec3::new(n % s.x, n / (s.x * s.z), n / s.x % s.z);
                let mut gap = self.gaps[n as usize];
                for (o, far) in &before {
                    let near = if back { c - *o } else { c + *o };
                    if near.cmpge(IVec3::ZERO).all() && near.cmplt(s).all() {
                        gap = gap.min(self.gaps[self.index(near.as_uvec3())] + far);
                    }
                }
                self.gaps[n as usize] = gap;
            }
        }
    }

    /// Metres to the nearest thing, give or take a cell.
    pub fn gap(&self, p: Vec3) -> f32 {
        if self.gaps.is_empty() {
            return FAR;
        }
        let most = self.size.as_vec3() - 1.001;
        let q = ((p - self.low) / CELL - 0.5).clamp(Vec3::ZERO, most);
        let (c, f) = (q.floor().as_uvec3(), q.fract());
        let at = |x, y, z| self.gaps[self.index(c + UVec3::new(x, y, z))];
        let row = |y, z| at(0, y, z) + (at(1, y, z) - at(0, y, z)) * f.x;
        let sheet = |y| row(y, 0) + (row(y, 1) - row(y, 0)) * f.z;
        sheet(0) + (sheet(1) - sheet(0)) * f.y
    }

    /// The way that leads to more room.
    pub fn outward(&self, p: Vec3) -> Vec3 {
        let d = |o: Vec3| self.gap(p + o) - self.gap(p - o);
        Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)).normalize_or(Vec3::Y)
    }

    /// How far one can go that way and keep `room` on all sides.
    pub fn free(&self, from: Vec3, way: Vec3, room: f32, most: f32) -> f32 {
        let mut gone = 0.0;
        while gone < most {
            let gap = self.gap(from + way * gone);
            if gap < room {
                return gone;
            }
            gone += (gap - room).max(CELL * 0.5);
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_is_as_far_as_it_is() {
        let mut air = Airspace::new(Vec3::splat(-20.0), Vec3::splat(20.0));
        let (a, b, c, d) = (Vec3::new(5.5, -20.0, -20.0), Vec3::new(5.5, 20.0, -20.0), Vec3::new(5.5, 20.0, 20.0), Vec3::new(5.5, -20.0, 20.0));
        air.mark_triangle([a, b, c]);
        air.mark_triangle([a, c, d]);
        air.finish();
        for (x, far) in [(0.0, 5.5), (-6.5, 12.0), (12.5, 7.0)] {
            assert!((air.gap(Vec3::new(x, 1.3, -2.2)) - far).abs() < 1.0, "{x}");
        }
        assert!(air.outward(Vec3::ZERO).x < -0.95);
        let free = air.free(Vec3::ZERO, Vec3::X, 2.0, 30.0);
        assert!((2.4..4.6).contains(&free), "{free}");
        assert_eq!(air.free(Vec3::ZERO, Vec3::NEG_X, 2.0, 15.0), 15.0);
    }
}
