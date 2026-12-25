//! The light and mist an area sits in, shared by every surface in it.

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use crate::area::CurrentArea;

pub const MAX_LAMPS: usize = 16;
/// Lumens from a point, to brightness one way.
const LUMENS_ALL_ROUND: f32 = 4.0 * std::f32::consts::PI;
pub const MAX_WINDOWS: usize = 6;

/// Matches `Air` in assets/shaders/air.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Air {
    pub sky: [Vec4; 5],
    pub moon: Vec4,
    pub moon_color: Vec4,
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
}

/// How bright an unsteady flame is at a moment, around 1. `unsteady` in
/// air.wesl is the same sum, so the air and the ground flicker together.
pub fn unsteady(lamp: usize, amount: f32, t: f32) -> f32 {
    let own = lamp as f32 * 1.73;
    let wave = (t * 3.1 + own).sin() * 0.055 + (t * 7.3 + own * 1.9).sin() * 0.05 + (t * 13.7 + own * 2.7).sin() * 0.03;
    1.0 + wave * amount
}

fn rgb([r, g, b]: [f32; 3]) -> Vec4 {
    Vec4::new(r, g, b, 1.0)
}

impl Air {
    pub fn of(area: &CurrentArea) -> Self {
        let look = &area.def.look;
        let mut lamps = [Vec4::ZERO; MAX_LAMPS];
        let mut lamp_colors = [Vec4::ZERO; MAX_LAMPS];
        let beacons = area.layout.beacons.iter().map(|b| (b.pos, [1.0, 0.78, 0.45], 520.0, 0.0));
        let lights = area.layout.lights.iter().map(|l| (l.pos, l.color, l.watts, l.flicker));
        for (i, (pos, color, watts, flicker)) in beacons.chain(lights).take(MAX_LAMPS).enumerate() {
            lamps[i] = Vec3::from(pos).extend(watts / 100.0);
            lamp_colors[i] = Vec3::from(color).extend(1.0 + flicker);
        }
        let mut lamp_lights = [Vec4::ZERO; MAX_LAMPS];
        let first = area.layout.beacons.len();
        for light in lamp_lights.iter_mut().take(first) {
            *light = (Vec3::new(1.0, 0.64, 0.20) * 165_000.0 / LUMENS_ALL_ROUND).extend(36.0);
        }
        for (i, l) in area.layout.lights.iter().enumerate().take(MAX_LAMPS - first) {
            if !l.fixed {
                continue;
            }
            let how = if area.layout.first_fire() == Some(i) { 200.0 } else if l.swings { 100.0 } else { 0.0 };
            lamp_lights[first + i] = (l.tint() * l.lumens() / LUMENS_ALL_ROUND).extend(l.range() + how);
        }
        let mut windows = [Vec4::ZERO; MAX_WINDOWS];
        let mut window_faces = [Vec4::ZERO; MAX_WINDOWS];
        for (i, w) in area.layout.windows.iter().take(MAX_WINDOWS).enumerate() {
            windows[i] = Vec3::from(w.pos).extend(w.size[0] * 0.5);
            window_faces[i] = Vec4::new(w.out[0], w.size[1] * 0.5, w.out[2], look.window_light);
        }
        let mut screens = [Vec4::ZERO; 4];
        let mut screens_tall = Vec4::ZERO;
        for (i, [x, y, z, wide, tall]) in area.def.window_screens.iter().take(4).enumerate() {
            screens[i] = Vec4::new(*x, *y, *z, *wide);
            screens_tall[i] = *tall;
        }
        Self {
            sky: [look.horizon, look.low_sky, look.mid_sky, look.zenith, look.sunset].map(rgb),
            moon: Vec3::from(area.def.moons.luma_dir).normalize_or(Vec3::Y).extend(0.0),
            moon_color: rgb(look.moonlight),
            ground: rgb(look.bounce).truncate().extend(look.sky_light),
            haze: Vec4::new(look.haze, look.sea_mist, look.sea_mist_height, look.lamp_glow),
            lamps,
            lamp_colors,
            lamp_lights,
            windows,
            window_faces,
            screens,
            screens_tall,
        }
    }
}
