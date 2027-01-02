//! The light and mist an area sits in, shared by every surface in it.

use bevy::math::UVec4;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use super::day::Now;
use super::indoors::{MAX_ROOMS, room_light};
use crate::area::{CurrentArea, LightDef};

pub const MAX_LAMPS: usize = 24;
/// Lumens from a point, to brightness one way.
const LUMENS_ALL_ROUND: f32 = 4.0 * std::f32::consts::PI;
pub const MAX_WINDOWS: usize = 6;
/// `reached_by` is so many squares each way.
const SQUARES: usize = 16;
/// How far behind the glass the lamp of a lit room hangs: the same in air.wesl.
const ROOM_DEEP: f32 = 1.0;
/// Light out of a window weaker than this is not seen.
const FAINT: f32 = 0.0008;

/// Matches `Air` in assets/shaders/air.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Air {
    /// Colours; then how high the tide stands, and how high the sand is wet.
    pub sky: [Vec4; 5],
    /// Towards the sun, or by night the brighter moon: whichever lights the world.
    /// Then 1 if the big fire is lit by its ready-made shadows even close by.
    pub moon: Vec4,
    /// Its colour, then how much frost lies about.
    pub moon_color: Vec4,
    /// Towards the sun, then how lopsided it makes the sky.
    pub sun: Vec4,
    /// The sun's side of the sky (1 sea, -1 land); the sea's brightness; how
    /// far the lamps are lit; the sun's own disc.
    pub hour: Vec4,
    pub ground: Vec4,
    pub haze: Vec4,
    pub lamps: [Vec4; MAX_LAMPS],
    pub lamp_colors: [Vec4; MAX_LAMPS],
    /// What each lamp that stays put gives the ground, then how far it reaches,
    /// plus 100 if it swings, or 200 if `lights.rs` lights it for anybody near.
    pub lamp_lights: [Vec4; MAX_LAMPS],
    /// Lit windows: the middle, then half the width.
    pub windows: [Vec4; MAX_WINDOWS],
    /// x and z point out of the room, y is half the height, w brightness.
    pub window_faces: [Vec4; MAX_WINDOWS],
    /// What stands in their light: the middle, then its reach sideways.
    pub screens: [Vec4; 4],
    /// The reach upwards of each; 0 if unused.
    pub screens_tall: Vec4,
    /// The house, as `HouseDef::for_shader` gives it.
    pub house: Vec4,
    pub house_up: Vec4,
    pub rooms: [Vec4; MAX_ROOMS],
    /// The light on the walls of each room.
    pub room_light: [Vec4; MAX_ROOMS],
    /// Which room each lamp is in, four to a row; -1 outdoors.
    pub lamp_rooms: [Vec4; MAX_LAMPS / 4],
    /// The ground in squares, for `reached_by`: the corner x and z, then squares to a metre each way.
    pub reached: Vec4,
    /// Which lamps, and from bit `MAX_LAMPS` on which windows, throw light on each square. All others cost nothing there.
    pub reached_by: [UVec4; SQUARES * SQUARES / 4],
    /// x: lamps somebody carries about and has put down, asked for everywhere. They are not in the squares. y: `note_burning`.
    /// z: `spared_shadows`. w: which of `screens` stand before which window, four bits for each.
    pub reached_all: UVec4,
    /// How far each lamp is lit, four to a row: for its glass.
    pub lamp_lit: [Vec4; MAX_LAMPS / 4],
    /// The tower, as `TowerDef::for_shader` gives it.
    pub tower: [Vec4; 3],
    /// x and z: metres to add to a drawn position for the place that patterns go
    /// by. Zero, but over land so large that what is drawn moves back under the player.
    pub origin: Vec4,
    /// How wet the rain has made everything, how hard it rains, how many times as hard as usual it blows, how much fog.
    pub weather: Vec4,
    /// What lies dry under a roof that is no room: `rain::Shelter`, two for each.
    pub dry: [Vec4; super::rain::SHELTERS * 2],
    /// The richer sky: x 1 if it is on, y what sort of evening it is, 0 clear and golden to 1 rose and violet.
    pub heaven: Vec4,
    /// The hall of the laboratory, whose light falls on what stands in it: `lab::hall`.
    pub hall: [Vec4; 2],
    /// The tent's hall, in places of the land: its least corner, w 1 if there is one; its largest.
    pub tent: [Vec4; 2],
}

/// How bright an unsteady flame is at a moment, around 1. `unsteady` in
/// air.wesl is the same sum, so the air and the ground flicker together.
pub fn unsteady(lamp: usize, amount: f32, t: f32) -> f32 {
    let own = lamp as f32 * 1.73;
    let wave = (t * 3.1 + own).sin() * 0.055 + (t * 7.3 + own * 1.9).sin() * 0.05 + (t * 13.7 + own * 2.7).sin() * 0.03;
    1.0 + wave * amount
}

/// How much light a lamp has to throw on a place before anybody asks whether something stands between: 5 in 10 000 of white, which is
/// one or two steps of 255 in the dark, and 5 in 100 of what the lamps asked before it gave there. Both in one number, as `lamp_light`
/// in painted.wesl takes them apart; 0, and every lamp is asked. Nothing gets darker by it: a lamp not asked about shines.
pub fn spared_shadows(on: bool) -> u32 {
    const FLOOR: u32 = 50;
    const SHARE: u32 = 500;
    if on { FLOOR | SHARE << 16 } else { 0 }
}

/// Further from the glass than this nobody is asked about, in metres: the window's light is thin there, and so is a shadow in it.
/// A table and whoever sat at it, 18 m before the house, cost a millisecond of every night picture by the fire.
const SCREENS_TO: f32 = 6.0;

/// So much wider than the thing itself its soft shadow can be: 1 + `soft` in `screened`, air.wesl.
const SOFT: f32 = 1.41;

/// Which screens stand close before which window, in its light: four bits to a window.
fn screened(windows: &[Vec4], faces: &[Vec4], screens: &[Vec4; 4], tall: Vec4) -> u32 {
    let mut all = 0;
    for (i, (w, face)) in windows.iter().zip(faces).enumerate() {
        for (k, s) in screens.iter().enumerate().filter(|(k, _)| tall[*k] > 0.0) {
            let (out, to) = (face.xz(), s.xz() - w.xz());
            let ahead = to.dot(out);
            let beside = to.perp_dot(out).abs();
            // The beam is as wide as the window there, and as much wider as it has come from `ROOM_DEEP` behind it.
            let wide = w.w * (1.0 + ahead.max(0.0) / ROOM_DEEP) + s.w * SOFT;
            if face.w > 0.0 && ahead > -s.w && ahead < SCREENS_TO && beside < wide {
                all |= 1 << (i * 4 + k);
            }
        }
    }
    all
}

/// Watts are set for the dark outside, to eyes used to the sky. In a room there
/// is only the lamp, and it has to do.
const INDOORS: f32 = 2.6;

impl Air {
    /// The hour changes and everything in it, except lamps somebody carries.
    pub fn turn_to(&mut self, now: &Air) {
        let own = (self.lamps, self.lamp_lights, self.moon.w, self.reached_all);
        *self = *now;
        for i in 0..MAX_LAMPS {
            if now.lamp_lights[i].w == 0.0 {
                self.lamps[i] = own.0[i];
                self.lamp_lights[i] = own.1[i];
            }
        }
        self.moon.w = own.2;
        // Which lamps are somebody's own stays; the rest is said anew.
        self.reached_all.x = own.3.x;
        self.note_burning();
    }

    /// Which lamps burn, a bit for each. By day hardly one does, and whoever sums up their light for each dot asks no other.
    fn note_burning(&mut self) {
        self.reached_all.y = (0..MAX_LAMPS).filter(|i| self.lamps[*i].w > 0.0).fold(0, |bits, i| bits | 1 << i);
    }

    /// A lamp somebody carries now stands at a place and gives so much; nothing while the hand has it or it is out.
    pub fn set_down(&mut self, lamp: usize, place: Vec4, gives: Vec4) {
        if let (Some(l), Some(g)) = (self.lamps.get_mut(lamp), self.lamp_lights.get_mut(lamp)) {
            (*l, *g) = (place, gives);
            self.reached_all.x = self.reached_all.x & !(1 << lamp) | ((gives.w != 0.0) as u32) << lamp;
            self.note_burning();
        }
    }

    /// Writes down which lamps and windows light which square of the ground.
    fn map_reach(&mut self) {
        // Middle, how far, and for a window which way out and how it widens.
        let mut shines: Vec<(usize, Vec2, f32, Option<(Vec2, f32)>)> = Vec::new();
        for (i, (at, gives)) in self.lamps.iter().zip(&self.lamp_lights).enumerate() {
            if gives.w != 0.0 && gives.truncate().max_element() > 0.0 {
                // A little more, for those that swing.
                shines.push((i, at.xz(), gives.w % 100.0 + 0.2, None));
            }
        }
        for (i, (at, face)) in self.windows.iter().zip(&self.window_faces).enumerate() {
            if face.w > 0.0 {
                let out = face.xz();
                shines.push((MAX_LAMPS + i, at.xz() - out * ROOM_DEEP, (face.w / FAINT).sqrt(), Some((out, at.w / ROOM_DEEP * 1.1 + 0.05))));
            }
        }
        if shines.is_empty() {
            return;
        }
        let low = shines.iter().fold(Vec2::MAX, |m, s| m.min(s.1 - s.2));
        let high = shines.iter().fold(Vec2::MIN, |m, s| m.max(s.1 + s.2));
        let square = (high - low) / SQUARES as f32;
        // From the middle of a square to its corners.
        let round = square.length() * 0.5 + 0.01;
        for n in 0..SQUARES * SQUARES {
            let middle = low + square * (Vec2::new((n % SQUARES) as f32, (n / SQUARES) as f32) + 0.5);
            for (bit, at, far, window) in &shines {
                let to = middle - at;
                let lit = to.length() <= far + round
                    && window.is_none_or(|(out, widens)| {
                        let ahead = to.dot(out) + round;
                        ahead > ROOM_DEEP && to.perp_dot(out).abs() <= ahead * widens + round
                    });
                if lit {
                    self.reached_by[n / 4][n % 4] |= 1 << bit;
                }
            }
        }
        self.reached = Vec4::new(low.x, low.y, 1.0 / square.x, 1.0 / square.y);
    }

    /// What painted.wesl needs to light things by a lamp: `lamp_lights`.
    pub fn gives(l: &LightDef) -> Vec4 {
        (l.tint() * l.lumens() / LUMENS_ALL_ROUND).extend(l.range())
    }

    /// As it is at dusk. `day.rs` turns it to the right hour before it is seen.
    pub fn of(area: &CurrentArea) -> Self {
        Self::at(area, &Now::at(0, 19.0, default(), area))
    }

    pub fn at(area: &CurrentArea, now: &Now) -> Self {
        let look = &area.def.look;
        let sky = &now.sky;
        let mut lamps = [Vec4::ZERO; MAX_LAMPS];
        let mut lamp_colors = [Vec4::ZERO; MAX_LAMPS];
        let beacons = area.layout.beacons.iter().map(|b| (b.pos, [1.0, 0.78, 0.45], 520.0, 0.0));
        let lights = area.layout.lights.iter().map(|l| (l.pos, l.color, l.watts, l.flicker));
        for (i, (pos, color, watts, flicker)) in beacons.chain(lights).take(MAX_LAMPS).enumerate() {
            lamps[i] = Vec3::from(pos).extend(watts / 100.0 * now.lamps[i]);
            lamp_colors[i] = Vec3::from(color).extend(1.0 + flicker);
        }
        let mut lamp_lights = [Vec4::ZERO; MAX_LAMPS];
        let first = area.layout.beacons.len();
        for (light, lit) in lamp_lights.iter_mut().zip(now.lamps).take(first) {
            *light = (Vec3::new(1.0, 0.64, 0.20) * lit * 165_000.0 / LUMENS_ALL_ROUND).extend(36.0);
        }
        for (i, l) in area.layout.lights.iter().enumerate().take(MAX_LAMPS - first) {
            if !l.fixed {
                continue;
            }
            let how = if area.layout.first_fire() == Some(i) { 200.0 } else if l.swings { 100.0 } else { 0.0 };
            let gives = Self::gives(l);
            let indoors = if area.room_at(l.pos.into()).is_some() { INDOORS } else { 1.0 };
            lamp_lights[first + i] = (gives.truncate() * indoors * now.lamps[first + i]).extend(gives.w + how);
        }
        // Indoors they light up a little before the lamps outside.
        let lit = now.by_hour[first.min(MAX_LAMPS - 1)];
        let mut windows = [Vec4::ZERO; MAX_WINDOWS];
        let mut window_faces = [Vec4::ZERO; MAX_WINDOWS];
        for (i, w) in area.layout.windows.iter().take(MAX_WINDOWS).enumerate() {
            windows[i] = Vec3::from(w.pos).extend(w.size[0] * 0.5);
            // A window is as bright as the lamps in the room behind it.
            let behind = area.room_at(Vec3::from(w.pos) - Vec3::from(w.out) * 0.6);
            let its = area.layout.lights.iter().enumerate().take(MAX_LAMPS - first).filter(|(_, l)| l.fixed && !l.is_fire() && behind.is_some() && area.room_at(l.pos.into()) == behind);
            let lit = its.map(|(n, _)| now.lamps[first + n]).reduce(f32::max).unwrap_or(lit);
            window_faces[i] = Vec4::new(w.out[0], w.size[1] * 0.5, w.out[2], look.window_light * lit);
        }
        let mut screens = [Vec4::ZERO; 4];
        let mut screens_tall = Vec4::ZERO;
        for (i, [x, y, z, wide, tall]) in area.def.window_screens.iter().take(4).enumerate() {
            screens[i] = Vec4::new(*x, *y, *z, *wide);
            screens_tall[i] = *tall;
        }
        let mut colors = [sky.horizon, sky.low, sky.mid, sky.zenith, sky.sunset].map(|c| c.extend(1.0));
        colors[0].w = super::tide::at(now.t);
        colors[1].w = super::tide::wet_to(now.t);
        colors[3].w = 0.0; // not 0 on land in tiles, `tell_the_grass` in tiles.rs
        // colors[2].w: how much further details are seen, `air_now` in day.rs.
        let (house, house_up, rooms) = area.def.house.as_ref().map(|h| h.for_shader()).unwrap_or_default();
        let mut lamp_rooms = [Vec4::NEG_ONE; MAX_LAMPS / 4];
        for (i, l) in area.layout.lights.iter().enumerate().take(MAX_LAMPS - first).filter(|(_, l)| l.fixed) {
            lamp_rooms[(first + i) / 4][(first + i) % 4] = area.room_at(l.pos.into()).map_or(-1.0, |r| r as f32);
        }
        let mut air = Self {
            sky: colors,
            moon: now.light.extend(0.0),
            moon_color: (sky.light * now.lux / look.moon_lux).extend(now.frost()),
            sun: now.sun.extend(sky.lopsided),
            hour: Vec4::new(if now.hour < 12.0 { -1.0 } else { 1.0 }, sky.sea, lit, now.sun_disc()),
            ground: sky.bounce.extend(sky.sky_light),
            haze: Vec4::new(sky.haze, sky.mist, look.sea_mist_height, sky.glow),
            lamps,
            lamp_colors,
            lamp_lights,
            windows,
            window_faces,
            screens,
            screens_tall,
            house,
            house_up,
            rooms,
            room_light: room_light(area, now),
            lamp_rooms,
            reached: Vec4::ZERO,
            reached_all: UVec4::new(0, 0, 0, screened(&windows, &window_faces, &screens, screens_tall)),
            reached_by: [UVec4::ZERO; SQUARES * SQUARES / 4],
            lamp_lit: std::array::from_fn(|r| Vec4::from_array(std::array::from_fn(|k| now.lamps[r * 4 + k]))),
            tower: area.def.house.as_ref().map(|h| h.tower_for_shader()).unwrap_or_default(),
            origin: Vec4::new(0.0, now.weather.grey, 0.0, area.def.tiles as u8 as f32),
            weather: Vec4::new(now.weather.wet, now.weather.rain, now.weather.blows(), now.weather.fog),
            dry: super::rain::dry(),
            // `air_now` in day.rs.
            heaven: Vec4::ZERO,
            hall: super::lab::hall(area.def.tiles),
            tent: default(),
        };
        air.map_reach();
        air.note_burning();
        air
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cove() -> CurrentArea {
        fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
            let path = format!("{}/assets/areas/twinmoon_cove/{name}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        }
        let (def, layout): (_, crate::area::Layout) = (read("area.json"), read("layout.json"));
        let spawn = *layout.spawns.values().next().unwrap();
        CurrentArea { id: "twinmoon_cove".into(), def, layout, spawn, tune: default(), recipes: default(), lamp_map: default() }
    }

    #[test]
    fn no_burning_lamp_is_left_out() {
        let area = cove();
        let at = |hour| Air::at(&area, &Now::at(0, hour, default(), &area));
        let (noon, night) = (at(12.0), at(23.5));
        assert!(night.reached_all.y.count_ones() > noon.reached_all.y.count_ones(), "{:b} by day, {:b} by night", noon.reached_all.y, night.reached_all.y);
        let right = |air: &Air| (0..MAX_LAMPS).all(|i| (air.reached_all.y & 1 << i != 0) == (air.lamps[i].w > 0.0));
        assert!(right(&noon) && right(&night));
        // One that somebody carries, put down by day; then the evening comes, and then it is taken up again.
        let free = (0..MAX_LAMPS).rev().find(|i| night.lamp_lights[*i].w == 0.0).unwrap();
        let mut air = noon;
        air.set_down(free, Vec4::new(1.0, 2.0, 3.0, 0.8), Vec4::new(1.0, 1.0, 1.0, 9.0));
        assert!(right(&air) && air.lamps[free].w == 0.8);
        air.turn_to(&night);
        assert!(right(&air) && air.lamps[free].w == 0.8, "it burns on");
        air.set_down(free, Vec4::ZERO, Vec4::ZERO);
        assert!(right(&air) && air.lamps[free].w == 0.0);
    }

    /// What stands close before a window is asked about, and only for the windows in whose light it stands.
    #[test]
    fn only_what_stands_in_a_windows_light_is_asked_about() {
        let windows = [Vec4::new(0.0, 2.0, 0.0, 0.4), Vec4::new(30.0, 2.0, 0.0, 0.4)];
        let faces = [Vec4::new(0.0, 0.6, 1.0, 1.0); 2];
        let asked = |x: f32, z: f32| screened(&windows, &faces, &[Vec4::ZERO, Vec4::new(x, 1.5, z, 0.25), Vec4::ZERO, Vec4::ZERO], Vec4::new(0.0, 0.8, 0.0, 0.0));
        assert_eq!(asked(0.2, 1.5), 0b0010);
        assert_eq!(asked(30.0, 1.5), 0b0010_0000);
        assert_eq!((asked(0.0, -2.0), asked(4.0, 1.0), asked(0.0, 18.0)), (0, 0, 0), "behind it, beside the beam, far off");
        let beam = 0.4 * (1.0 + 1.5 / ROOM_DEEP);
        assert_eq!((asked(beam + 0.25 * 1.3, 1.5), asked(beam + 0.25 * 1.5, 1.5)), (0b0010, 0), "the soft edge of its shadow still counts");
        let dark = [Vec4::new(0.0, 0.6, 1.0, 0.0); 2];
        assert_eq!(screened(&windows, &dark, &[Vec4::new(0.0, 1.5, 1.0, 0.25); 4], Vec4::ONE), 0, "nobody is at home");
        assert_eq!((spared_shadows(false), spared_shadows(true) & 0xFFFF, spared_shadows(true) >> 16), (0, 50, 500));
    }

    /// Whatever a lamp or a window can light must be in the squares, or its light would end along a straight line.
    #[test]
    fn no_lamp_is_missing_where_it_reaches() {
        let area = cove();
        let air = Air::at(&area, &Now::at(0, 23.5, default(), &area));
        let asked = |p: Vec2| {
            let at = (p - air.reached.xy()) * air.reached.zw();
            if at.min_element() < 0.0 || at.max_element() >= SQUARES as f32 {
                return 0;
            }
            let n = at.y as usize * SQUARES + at.x as usize;
            air.reached_by[n / 4][n % 4]
        };
        let (mut lit, mut spared) = (0, 0);
        for k in 0..40_000 {
            let p = Vec2::new((k % 200) as f32 * 0.7 - 60.0, (k / 200) as f32 * 0.7 - 60.0);
            let bits = asked(p);
            for i in 0..MAX_LAMPS {
                let gives = air.lamp_lights[i];
                if gives.w != 0.0 && gives.x > 0.0 && p.distance(air.lamps[i].xz()) < gives.w % 100.0 {
                    lit += 1;
                    assert!(bits & 1 << i != 0, "lamp {i} at {p}");
                }
            }
            for (i, (w, face)) in air.windows.iter().zip(&air.window_faces).enumerate().filter(|(_, (_, f))| f.w > 0.0) {
                let to = p - (w.xz() - face.xz() * ROOM_DEEP);
                let ahead = to.dot(face.xz());
                if ahead > ROOM_DEEP && to.perp_dot(face.xz()).abs() < ahead * w.w / ROOM_DEEP && face.w / to.length_squared() > FAINT {
                    lit += 1;
                    assert!(bits & 1 << (MAX_LAMPS + i) != 0, "window {i} at {p}");
                }
            }
            spared += (bits == 0) as usize;
        }
        assert!(lit > 1000 && spared > 10_000, "{lit} {spared}");
    }
}
