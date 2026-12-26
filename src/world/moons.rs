//! Where the two moons are, and how the sun lights them.
//!
//! They are small and close, and go round in about half a day: faster than the
//! world turns, as Phobos does at Mars. So they rise out of the sea, where the
//! sun sets, and go down over the hills. A thin crescent at dusk is nearly full
//! by midnight and thin again when it sets.
//!
//! Distances are in world radii from the middle of the world. We stand on its
//! equator, at (0, 1, 0): x is the axis it turns about, +z is east over the
//! hills, -z west over the sea.

use bevy::prelude::*;

/// Where the player stands.
const HERE: Vec3 = Vec3::Y;
/// The hour the count of hours begins at.
pub const FIRST_DUSK: f32 = 19.0;
/// Degrees a day that the orbits swing round, so eclipses come and go: the
/// 7th night to the 17th, then 30 nights later. A real world would take years over it.
const SWING: f32 = -12.0;

struct Orbit {
    far: f32,
    /// How big the moon is drawn. The sun is drawn 4.8 times as wide as ours,
    /// and so are these.
    body: f32,
    /// Degrees a day it falls behind a moon that keeps time with the world.
    lag: f32,
    /// Degrees up from the east, at the first dusk.
    start: f32,
    tilt: f32,
    /// Where it climbs through the equator, at the first dusk.
    node: f32,
}

/// Once round in 12 hours: back at the same place every dusk.
const LUMA: Orbit = Orbit { far: 4.177, body: 0.108, lag: 0.0, start: 144.0, tilt: 20.0, node: 50.0 };
/// Further out, so slower: 12.5 hours. Luma laps it every 12 days, and on the
/// first night goes right in front of it.
const VESPER: Orbit = Orbit { far: 4.297, body: 0.066, lag: 30.0, start: 138.4, tilt: 21.5, node: 47.0 };

#[derive(Clone, Copy, Debug)]
pub struct Moon {
    /// From the middle of the world.
    pub at: Vec3,
    pub body: f32,
    /// Towards it, from the player.
    pub way: Vec3,
    /// How much of the face we see is lit, 0 to 1.
    pub lit: f32,
    /// How deep it is in the shadow of the world, 0 to 1.
    pub shade: f32,
    /// Square to its orbit.
    pub square: Vec3,
}

impl Moon {
    /// How wide it looks, in radians from the middle to the edge.
    pub fn wide(&self) -> f32 {
        (self.body / self.at.distance(HERE)).asin()
    }

    /// The light it gives, 1 when full and high.
    pub fn gives(&self) -> f32 {
        let up = (self.way.y / 0.12).clamp(0.0, 1.0);
        up * (0.05 + 0.95 * self.lit.powf(1.2)) * (1.0 - 0.95 * self.shade)
    }
}

/// Hours since the first dusk.
pub fn since(day: i32, hour: f32) -> f32 {
    day as f32 * 24.0 + hour - FIRST_DUSK
}

/// Towards the sun, fifteen degrees an hour.
pub fn sun(hour: f32) -> Vec3 {
    let up = ((hour - 6.7) * 15.0).to_radians();
    Vec3::new(-0.42, up.sin(), up.cos()).normalize()
}

/// How far the stars have turned since the first dusk: the way the sun goes.
pub fn stars(t: f32) -> Quat {
    Quat::from_rotation_x(-(t * 15.0).rem_euclid(360.0).to_radians())
}

fn moon(t: f32, o: &Orbit) -> Moon {
    // Many days on, a single float would begin to stutter.
    let t = t as f64;
    let turn = |degrees: f64| (degrees.rem_euclid(360.0) as f32).to_radians();
    let node = o.node as f64 + SWING as f64 * t / 24.0 + 15.0 * t;
    let from_ground = o.start as f64 - (15.0 - o.lag as f64 / 24.0) * t;
    let (round, node, tilt) = (turn(from_ground - node), turn(node), o.tilt.to_radians());
    let climbs = Vec3::new(0.0, node.sin(), node.cos());
    let across = Vec3::new(tilt.sin(), tilt.cos() * node.cos(), -tilt.cos() * node.sin());
    let at = (climbs * round.cos() + across * round.sin()) * o.far;
    let way = (at - HERE).normalize();
    let sun = sun(((t + FIRST_DUSK as f64).rem_euclid(24.0)) as f32);
    let behind = -at.dot(sun);
    let off = (at + sun * behind).length();
    let shade = if behind > 0.0 { ((1.0 + o.body - off) / (2.0 * o.body)).clamp(0.0, 1.0) } else { 0.0 };
    Moon { at, body: o.body, way, lit: 0.5 - 0.5 * way.dot(sun), shade, square: climbs.cross(across) }
}

/// Luma and Vesper, so many hours after the first dusk.
pub fn at(t: f32) -> (Moon, Moon) {
    (moon(t, &LUMA), moon(t, &VESPER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_rises_from_the_sea_thin_and_fattens() {
        for day in 0..60 {
            let when = |hour: f32| at(since(day, hour)).0;
            let (dusk, late) = (when(19.0), when(23.0));
            assert!(dusk.way.z < -0.5 && dusk.way.y > 0.2 && dusk.lit < 0.35, "night {day}: {dusk:?}");
            assert!(late.lit > 0.75 && late.way.y > 0.6, "night {day}: {late:?}");
            assert!(late.wide() > dusk.wide());
        }
    }

    #[test]
    fn luma_covers_vesper_on_the_first_night() {
        let (luma, vesper) = at(since(0, 23.3));
        assert!(luma.way.angle_between(vesper.way) < luma.wide());
        assert!(luma.at.distance(HERE) < vesper.at.distance(HERE));
    }

    #[test]
    fn eclipses_come_and_go() {
        let dark = |day: i32| (0..40).any(|i| at(since(day, 22.0 + i as f32 * 0.1)).0.shade > 0.9);
        assert!(!dark(0) && dark(9) && !dark(24) && dark(39));
    }

    #[test]
    fn stars_go_the_way_the_sun_does() {
        let turned = stars(3.0) * Vec3::new(0.0, sun(20.0).y, sun(20.0).z);
        let went = sun(23.0);
        assert!(turned.distance(Vec3::new(0.0, went.y, went.z)) < 1e-3);
    }
}
