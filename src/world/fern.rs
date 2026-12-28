//! Lady fern, the fern of wet banks, as in `reference/lady-fern`. Unlike bracken it has a
//! middle: a ring of fronds rises steeply from one stock and arches outwards, each frond
//! a lance, narrow at its foot, widest at two fifths and drawn out to a fine tip.
//!
//! A few shapes, made once, each drawn three ways; `banks.rs` says where they stand.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::grass::packed;
use super::strewn::{number, share};

pub(super) const KINDS: usize = 4;
/// Close by every leaflet, then every side branch, then only the outline of a frond:
/// how far off each of them ends.
pub(super) const SEEN: [f32; 3] = [5.0, 15.0, 65.0];

/// Side branches on one side of a frond, and leaflets on one side of a branch.
const BRANCHES: [usize; 3] = [22, 17, 7];
const LEAFLETS: usize = 8;

const DARK: Vec3 = Vec3::new(0.040, 0.082, 0.016);
const LIGHT: Vec3 = Vec3::new(0.098, 0.152, 0.030);
const YELLOW: Vec3 = Vec3::new(0.185, 0.165, 0.036);
const STALK: Vec3 = Vec3::new(0.085, 0.070, 0.026);

struct Fern {
    kind: usize,
    simple: usize,
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// One fern about 0.7 m high, its stock at the origin.
pub(super) fn mesh(kind: usize, simple: usize) -> Mesh {
    let fern = Fern::grown(kind, simple);
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, fern.at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, fern.up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, fern.color)
        .with_inserted_indices(Indices::U32(fern.faces));
    packed(mesh, AttributeQuantization::Unorm8)
}

/// Half the width of a frond, for one a metre long, from its foot (0) to its tip (1).
fn lance(t: f32) -> f32 {
    const WIDEST: f32 = 0.40;
    let k = if t < WIDEST { 0.22 + 0.78 * (t / WIDEST).powf(0.8) } else { (1.0 - ((t - WIDEST) / (1.0 - WIDEST)).powf(1.35)).max(0.0) };
    0.165 * k
}

impl Fern {
    fn grown(kind: usize, simple: usize) -> Self {
        let mut fern = Self { kind, simple, at: vec![], up: vec![], color: vec![], faces: vec![] };
        let many = 9 + (fern.luck(0, 0) * 5.0) as usize;
        let first = fern.luck(0, 1) * TAU;
        for n in 0..many {
            // The youngest stand in the middle, steeper and shorter.
            let young = n % 4 == 3;
            let turn = first + (n as f32 + 0.7 * (fern.luck(n, 2) - 0.5)) * TAU / many as f32;
            let long = (0.70 + 0.32 * fern.luck(n, 3)) * if young { 0.74 } else { 1.0 };
            let rise = 1.12 + 0.22 * fern.luck(n, 4) + if young { 0.16 } else { 0.0 };
            fern.frond(n, turn, long, rise);
        }
        fern
    }

    /// The same number for the same frond, however simply it is drawn.
    fn luck(&self, frond: usize, what: u32) -> f32 {
        share(number(frond as i32, self.kind as i32, 0xFE_2B00 + what))
    }

    fn frond(&mut self, n: usize, turn: f32, long: f32, rise: f32) {
        const STEPS: usize = 12;
        // How far it has bent over by its tip, and how it swings aside.
        let (bow, aside) = (1.25 + 0.55 * self.luck(n, 5), (self.luck(n, 6) - 0.5) * 0.7);
        let own = self.luck(n, 7);
        let tint = DARK.lerp(LIGHT, own).lerp(YELLOW, if self.luck(n, 8) < 0.10 { 0.55 } else { 0.0 });
        // The rib, a bow that bends the more the further out.
        let mut rib = vec![(Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.035 - Vec3::Y * 0.03, Vec3::Y, Vec3::X)];
        for i in 0..STEPS {
            let t = (i as f32 + 0.5) / STEPS as f32;
            let (slope, heading) = (rise - bow * t.powf(1.4), turn + aside * t * t);
            let flat = Vec3::new(heading.cos(), 0.0, heading.sin());
            let ahead = flat * slope.cos() + Vec3::Y * slope.sin();
            let across = Vec3::new(-flat.z, 0.0, flat.x);
            let (last, _, _) = rib[i];
            rib.push((last + ahead * long / STEPS as f32, ahead, across));
        }
        rib[0].1 = rib[1].1;
        rib[0].2 = rib[1].2;
        let on = |t: f32| {
            let k = (t.clamp(0.0, 1.0) * STEPS as f32).min(STEPS as f32 - 0.001);
            let (i, rest) = (k as usize, k.fract());
            let (a, b) = (rib[i], rib[i + 1]);
            (a.0.lerp(b.0, rest), a.1.lerp(b.1, rest).normalize(), a.2.lerp(b.2, rest).normalize())
        };

        // The bare foot and the rib between the leaves.
        let bits = [6, 3, 2][self.simple];
        for i in 0..bits {
            let (a, b) = (i as f32 / bits as f32, (i + 1) as f32 / bits as f32);
            let ((p, _, across), (q, _, _)) = (on(a), on(b));
            let thick = |t: f32| 0.0042 * (1.15 - t) * [1.0, 1.3, 1.8][self.simple];
            let first = self.at.len() as u32;
            for (at, half, t) in [(p, -thick(a), a), (p, thick(a), a), (q, -thick(b), b), (q, thick(b), b)] {
                self.point(at + across * half, Vec3::Y, STALK.lerp(tint, t), t);
            }
            self.faces.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
        }

        let pairs = BRANCHES[self.simple];
        // The leaves begin a little above the ground, and stand closer towards the tip.
        let place = |k: f32| 0.13 + 0.87 * (1.0 - (1.0 - k).powf(1.22));
        for i in 0..pairs {
            let (t, next) = (place((i as f32 + 0.35) / pairs as f32), place((i as f32 + 1.35) / pairs as f32).min(1.0));
            let (at, ahead, across) = on(t);
            let up = across.cross(ahead);
            let up = if up.y < 0.0 { -up } else { up };
            let room = (next - t) * long;
            for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let salt = 20 + (i * 2 + s) as u32 * 3;
                let reach = lance(t) * long * (0.88 + 0.24 * self.luck(n, salt));
                // They lean towards the tip, and hang a little.
                let way = (across * side + ahead * (0.22 + 0.45 * t) - up * (0.10 + 0.22 * self.luck(n, salt + 1))).normalize();
                let shade = tint * (0.86 + 0.28 * self.luck(n, salt + 2));
                self.branch(at, way, ahead, up, reach, room, shade, t);
            }
        }
        // What is left at the tip.
        let ((a, _, across), (tip, _, _)) = (on(place(1.0 - 0.6 / pairs as f32)), on(1.0));
        self.leaf([a - across * 0.008, a + across * 0.008, tip], Vec3::Y, tint, 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn branch(&mut self, from: Vec3, way: Vec3, ahead: Vec3, up: Vec3, reach: f32, room: f32, tint: Vec3, t: f32) {
        let off = (ahead - way * ahead.dot(way)).normalize_or(ahead);
        let hang = |u: f32| from + way * reach * u - Vec3::Y * reach * 0.16 * u * u;
        // Side by side they nearly close the frond; the light comes through between them.
        let half = (room * [0.40, 0.38, 0.38][self.simple]).min(reach * 0.24);
        // The green along its middle, whole; close by, the teeth of the leaflets stand out from it.
        let core = if self.simple == 0 { 0.62 } else { 1.0 };
        for side in [-1.0, 1.0] {
            self.leaf([hang(0.0), hang(0.30) + off * side * half * core - up * half * 0.2, hang(1.0)], (up + off * side * 0.35).normalize(), tint * (1.0 + 0.05 * side), t);
        }
        if self.simple > 0 {
            return;
        }
        for i in 0..LEAFLETS {
            let (u, each) = (i as f32 / LEAFLETS as f32, 1.0 / LEAFLETS as f32);
            // A finger drawn out to a point: broadest near the rib of the frond.
            let wide = half * 1.15 * (1.0 - u).powf(0.62) * if i == 0 { 0.85 } else { 1.0 };
            for side in [-1.0, 1.0] {
                let tip = hang(u + each * 1.05) + off * side * wide - up * wide * 0.18;
                self.leaf([hang(u), hang(u + each), tip], (up + off * side * 0.32).normalize(), tint * (1.0 + 0.06 * side), t);
            }
        }
    }

    fn leaf(&mut self, corners: [Vec3; 3], normal: Vec3, tint: Vec3, t: f32) {
        let first = self.at.len() as u32;
        for (i, p) in corners.into_iter().enumerate() {
            self.point(p, normal, tint * if i == 2 { 1.12 } else { 0.88 }, t);
        }
        self.faces.extend([first, first + 1, first + 2]);
    }

    /// `t` is how far along the frond: it sways more there.
    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, t: f32) {
        // Down in the middle of the ring it is dark.
        let open = ((at.xz().length() * 1.5 + at.y) / 0.62).clamp(0.0, 1.0);
        let c = color * (0.30 + 0.70 * open);
        self.at.push(at.to_array());
        self.up.push(normal.to_array());
        self.color.push([c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 0.05 * t * t]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_of_arching_fronds() {
        for kind in 0..KINDS {
            let fern = Fern::grown(kind, 0);
            let high = fern.at.iter().map(|p| p[1]).fold(0.0, f32::max);
            assert!((0.45..0.95).contains(&high), "kind {kind} is {high} m high");
            // Fronds to every side.
            for q in 0..4 {
                let way = Vec2::from_angle(q as f32 * TAU / 4.0);
                let far = fern.at.iter().map(|p| Vec2::new(p[0], p[2]).dot(way)).fold(0.0, f32::max);
                assert!((0.25..0.95).contains(&far), "kind {kind} reaches {far} m to side {q}");
            }
            assert!(fern.at.iter().chain(&fern.up).flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn it_costs_less_further_off_and_keeps_its_size() {
        for kind in 0..KINDS {
            let [a, b, c] = [0, 1, 2].map(|simple| Fern::grown(kind, simple));
            let many = |f: &Fern| f.faces.len() / 3;
            assert!(many(&a) < 12000 && many(&b) < 1200 && many(&c) < 480, "{} {} {}", many(&a), many(&b), many(&c));
            let wide = |f: &Fern| f.at.iter().map(|p| Vec2::new(p[0], p[2]).length()).fold(0.0, f32::max);
            assert!((wide(&a) - wide(&c)).abs() < 0.1, "{} {}", wide(&a), wide(&c));
        }
    }
}
