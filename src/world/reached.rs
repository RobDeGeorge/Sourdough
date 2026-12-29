//! Which lamps and lit windows can throw light on which piece of ground, so that all others cost nothing there. Squares
//! of `WIDE` metres, seen from above, `SQUARES` each way and then over again: two places that share one ask for each
//! other's lamps too, and find them too far off. Where a lamp's light gets is known already, for its shadows
//! (`Layout::reach`), so one behind a wall is not asked for. The shader's side of it is `reaching` in air.wesl.

use bevy::prelude::*;

use super::air::{Air, MAX_LAMPS, MAX_WINDOWS};
use super::hand_lamp::direction;
use crate::area::{LAMP_SIDE, Layout};

/// The same two in air.wesl.
pub const SQUARES: usize = 32;
const WIDE: f32 = 3.0;
/// How far behind the glass the lamp of a lit room hangs: the same in air.wesl.
const ROOM_DEEP: f32 = 1.0;
/// Light out of a window weaker than this is not seen.
const FAINT: f32 = 0.0008;
/// The great lamp reaches so far.
const GREAT: f32 = 36.0;

/// For each square one bit a lamp, then from bit `MAX_LAMPS` on one a window; as if all of them were lit.
#[derive(Clone, Debug)]
pub struct Reached(pub Box<[u32; SQUARES * SQUARES]>);

impl Default for Reached {
    fn default() -> Self {
        Self(Box::new([0; SQUARES * SQUARES]))
    }
}

fn square(p: Vec2) -> usize {
    let at = (p / WIDE).floor().as_ivec2().rem_euclid(IVec2::splat(SQUARES as i32));
    at.y as usize * SQUARES + at.x as usize
}

/// So far off a surface may still be lit by a lamp whose light gets `free` metres in its direction: `slack` and `soft` in
/// `reaches`, painted.wesl, for ground as slanted as it goes.
fn lit_to(free: f32) -> f32 {
    (free + 0.05) / (1.0 - 0.026 / 0.12 - 0.02)
}

impl Reached {
    /// `reach`: `Layout::reach`, unpacked. `window_light`: how bright windows are at their brightest.
    pub fn new(layout: &Layout, reach: &[u8], window_light: f32) -> Self {
        let mut out = Self::default();
        let beacons = layout.beacons.iter().map(|b| (Vec3::from(b.pos), GREAT));
        let lights = layout.lights.iter().map(|l| (Vec3::from(l.pos), if l.fixed { l.range() } else { 0.0 }));
        for (lamp, (at, range)) in beacons.chain(lights).enumerate().take(MAX_LAMPS).filter(|(_, l)| l.1 > 0.0) {
            for k in 0..LAMP_SIDE * LAMP_SIDE {
                // What is not known is open.
                let free = reach.get((lamp * LAMP_SIDE * LAMP_SIDE + k) * 2..).and_then(|b| b.first_chunk::<2>()).map_or(40.0, |b| u16::from_be_bytes(*b) as f32 * 40.0 / 65535.0);
                let way = direction(k).xz();
                let to = lit_to(free).min(range + 0.2);
                let mut far = 0.0;
                loop {
                    // Between this direction and the next; and a flame dances a little.
                    let round = 0.15 + far * 0.05;
                    for corner in [Vec2::new(-round, -round), Vec2::new(round, -round), Vec2::new(-round, round), Vec2::splat(round)] {
                        out.0[square(at.xz() + way * far + corner)] |= 1 << lamp;
                    }
                    if far >= to {
                        break;
                    }
                    far = (far + 0.5).min(to);
                }
            }
        }
        for (i, w) in layout.windows.iter().enumerate().take(MAX_WINDOWS) {
            let way = Vec2::new(w.out[0], w.out[2]);
            let from = Vec2::new(w.pos[0], w.pos[2]) - way * ROOM_DEEP;
            let widens = w.size[0] * 0.5 / ROOM_DEEP * 1.1 + 0.05;
            let to = (window_light / FAINT).sqrt();
            let mut ahead = ROOM_DEEP - 0.2;
            while ahead <= to + 0.2 {
                let half = ahead * widens + 0.2;
                let steps = (half * 2.0).ceil() as i32;
                for s in 0..=steps {
                    out.0[square(from + way * ahead + way.perp() * (s as f32 / steps as f32 * 2.0 - 1.0) * half)] |= 1 << (MAX_LAMPS + i);
                }
                ahead += 0.4;
            }
        }
        out
    }

    /// Of these the ones that are lit now.
    pub fn of(&self, air: &Air) -> [UVec4; SQUARES * SQUARES / 4] {
        let lamps = air.lamp_lights.iter().enumerate().filter(|(_, l)| l.w != 0.0 && l.truncate().max_element() > 0.0).map(|(i, _)| i);
        let windows = air.window_faces.iter().enumerate().filter(|(_, f)| f.w > 0.0).map(|(i, _)| MAX_LAMPS + i);
        let lit = lamps.chain(windows).fold(0u32, |m, i| m | 1 << i);
        std::array::from_fn(|n| UVec4::from_array(std::array::from_fn(|k| self.0[n * 4 + k] & lit)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever a lamp or a window can light must be in the squares, or its light would end along a straight line.
    #[test]
    fn no_lamp_is_missing_where_its_light_gets() {
        for name in ["twinmoon_cove", "island_cove"] {
            let path = format!("{}/assets/areas/{name}/layout.json", env!("CARGO_MANIFEST_DIR"));
            let layout: Layout = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let reach = crate::area::unpack_base64(&layout.reach);
            let (light, first) = (3.0, layout.beacons.len());
            let map = Reached::new(&layout, &reach, light);
            let free = |lamp: usize, x: i32, y: i32| {
                let side = LAMP_SIDE as i32;
                let k = (y.clamp(0, side - 1) * side + x.clamp(0, side - 1)) as usize;
                reach.get((lamp * LAMP_SIDE * LAMP_SIDE + k) * 2..).and_then(|b| b.first_chunk::<2>()).map_or(40.0, |b| u16::from_be_bytes(*b) as f32 * 40.0 / 65535.0)
            };
            let (mut lit, mut dark) = (0, 0);
            // The camp's fire on the island is one too many for the shader's list: camp.rs lights it.
            for (i, l) in layout.lights.iter().enumerate().take(MAX_LAMPS - first).filter(|(_, l)| l.fixed) {
                let (lamp, at) = (first + i, Vec3::from(l.pos));
                // Places all round it, near and far, asked as `reaches` in painted.wesl asks.
                for n in 0..60_000 {
                    let part = |by: f32| (n as f32 * by).fract();
                    let up = part(0.754_877_7) * 2.0 - 1.0;
                    let round = part(0.569_840_3) * std::f32::consts::TAU;
                    let way = Vec3::new(round.cos() * (1.0 - up * up).sqrt(), up, round.sin() * (1.0 - up * up).sqrt());
                    let far = part(0.381_966) * l.range();
                    let w = way / way.abs().element_sum();
                    let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
                    let q = if w.y > 0.0 { Vec2::new((1.0 - w.z.abs()) * sign(w.x), (1.0 - w.x.abs()) * sign(w.z)) } else { w.xz() };
                    let base = ((q * 0.5 + 0.5) * LAMP_SIDE as f32 - 0.5).floor().as_ivec2();
                    let gets = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(x, y)| free(lamp, base.x + x, base.y + y) - (far - 0.025 - far * 0.026 / 0.12) > -(0.02 + far * 0.02));
                    let here = map.0[square((at + way * far).xz())] & 1 << lamp != 0;
                    assert!(here || !gets, "{name}: {} at {}", l.name, at + way * far);
                    (lit, dark) = (lit + here as u32, dark + !here as u32);
                }
            }
            // The house keeps its lamps in and those of the path out: eleven are near enough to its front.
            let front = map.0[square(Vec2::new(16.0, 27.0))] & ((1 << MAX_LAMPS) - 1);
            assert!(front.count_ones() <= 6 && dark > 0, "{name}: {front:b} in front of the house, {dark} of {} spared", lit + dark);
            for (i, w) in layout.windows.iter().enumerate() {
                let way = Vec2::new(w.out[0], w.out[2]);
                for n in 0..20_000 {
                    let ahead = 1.0 + (n % 200) as f32 * 0.3;
                    let aside = ((n / 200) as f32 / 50.0 - 1.0) * ahead * w.size[0] * 0.5;
                    if light / (ahead * ahead + aside * aside) > FAINT {
                        let p = Vec2::new(w.pos[0], w.pos[2]) - way + way * ahead + way.perp() * aside;
                        assert!(map.0[square(p)] & 1 << (MAX_LAMPS + i) != 0, "{name}: window {i} at {p}");
                    }
                }
            }
        }
    }
}
