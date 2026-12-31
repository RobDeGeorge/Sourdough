//! The weather: sea fog, wind, clouds, rain. It comes and goes by itself, worked out from the
//! hour, so it is the same for whoever asks; or it is called up from the console. `Now::at` in
//! day.rs turns it into light and air; the wind is `wind.rs`. Switch `weather`: off, it is always fine.

use bevy::prelude::*;
use serde::Deserialize;

use super::day::Hour;
use super::pseudo_rand;

/// Every so many hours of the world something else blows in.
const SPELL: f32 = 7.0;
/// How many hours it takes to change over: some three minutes, on the usual day.
const TURN: f32 = 1.6;
/// Real seconds in which it comes when somebody asks for it.
const ASKED: f32 = 20.0;
/// How it is painted lasts from the start until about midnight.
const FIRST: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Clear,
    Fog,
    Wind,
    #[serde(alias = "grey")]
    Clouds,
    Rain,
    /// A thunderstorm: `lightning.rs`.
    Storm,
    /// It has rained just now, and the sun is out: with a low sun there is a rainbow (switch `rich_sky`).
    After,
}

/// How much there is of each, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    pub fog: f32,
    pub wind: f32,
    pub grey: f32,
    pub rain: f32,
    /// How wet everything is. It dries more slowly than it gets wet.
    pub wet: f32,
    /// How far the usual clouds have gone: 1 is a blue sky.
    pub blue: f32,
    /// How much of a thunderstorm it is.
    pub storm: f32,
}

impl From<Kind> for Weather {
    fn from(kind: Kind) -> Self {
        let none = Self::default();
        match kind {
            Kind::Clear => Self { blue: 1.0, ..none },
            Kind::Fog => Self { fog: 1.0, ..none },
            // Wind brings cloud with it.
            Kind::Wind => Self { wind: 1.0, grey: 0.35, ..none },
            Kind::Clouds => Self { grey: 1.0, wind: 0.2, ..none },
            Kind::Rain => Self { fog: 0.22, wind: 0.45, grey: 1.0, rain: 1.0, wet: 1.0, ..none },
            Kind::Storm => Self { fog: 0.12, wind: 0.8, grey: 1.0, rain: 1.0, wet: 1.0, storm: 1.0, ..none },
            Kind::After => Self { wind: 0.2, grey: 0.25, wet: 0.9, ..none },
        }
    }
}

impl Weather {
    /// One step of `dt` seconds towards what it should be. `quick` when the clock itself is being turned.
    pub fn step(self, want: Self, dt: f32, quick: bool) -> Self {
        self.towards(want, if cfg!(feature = "autotest") || super::rounds::asked() { 1.0 } else { dt / if quick { 2.0 } else { ASKED } })
    }

    /// `t` is hours since the first dusk, `hour` the time of day.
    pub fn at(t: f32, hour: f32) -> Self {
        // Pictures and walks have the weather they ask for.
        if cfg!(feature = "autotest") || t < FIRST {
            return Self::default();
        }
        let spells = (t - FIRST) / SPELL;
        let n = spells.floor();
        let into = ((spells - n) * SPELL / TURN).clamp(0.0, 1.0);
        let before = if n < 1.0 { Self::default() } else { Self::spell(n as u32 - 1).into() };
        let mut now = before.mix(Self::spell(n as u32).into(), into * into * (3.0 - 2.0 * into));
        // The sun burns fog off the land.
        let noon = 1.0 - ((hour - 13.0).abs() / 4.0).min(1.0);
        now.fog *= 1.0 - 0.75 * noon;
        // By itself it is hardly ever quite blue: now more, now fewer of the usual clouds.
        let few = |n: f32| if n < 0.0 { 0.0 } else { pseudo_rand((n as u32).wrapping_mul(613).wrapping_add(9)).powi(2) };
        now.blue *= few(n - 1.0) + (few(n) - few(n - 1.0)) * into * into * (3.0 - 2.0 * into);
        now.under_cloud()
    }

    fn spell(n: u32) -> Kind {
        match pseudo_rand(n.wrapping_mul(7919).wrapping_add(4)) {
            x if x < 0.46 => Kind::Clear,
            x if x < 0.64 => Kind::Fog,
            x if x < 0.78 => Kind::Wind,
            x if x < 0.86 => Kind::Clouds,
            x if x < 0.955 => Kind::Rain,
            _ => Kind::Storm,
        }
    }

    /// With the switch `rain` off it only clouds over.
    pub fn without_rain(self) -> Self {
        Self { rain: 0.0, wet: 0.0, storm: 0.0, ..self }
    }

    /// The most that any one thing differs.
    pub fn gap(&self, to: &Self) -> f32 {
        let far = |a: f32, b: f32| (a - b).abs();
        far(self.fog, to.fog).max(far(self.wind, to.wind)).max(far(self.grey, to.grey)).max(far(self.rain, to.rain)).max(far(self.wet, to.wet)).max(far(self.blue, to.blue)).max(far(self.storm, to.storm))
    }

    pub fn mix(self, to: Self, k: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * k;
        Self { fog: f(self.fog, to.fog), wind: f(self.wind, to.wind), grey: f(self.grey, to.grey), rain: f(self.rain, to.rain), wet: f(self.wet, to.wet), blue: f(self.blue, to.blue), storm: f(self.storm, to.storm) }
    }

    /// The nearest it can come to `to` when it may change by no more than `most`.
    pub fn towards(self, to: Self, most: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a).clamp(-most, most);
        let dries = if most >= 1.0 { most } else { most * 0.2 };
        Self {
            fog: f(self.fog, to.fog),
            wind: f(self.wind, to.wind),
            grey: f(self.grey, to.grey),
            // It has to wait for the clouds, and is there when they are.
            rain: self.rain + (to.rain - self.rain).clamp(-most * 2.3, most * 2.3),
            wet: self.wet + (to.wet - self.wet).clamp(-dries, most),
            blue: f(self.blue, to.blue),
            storm: f(self.storm, to.storm),
        }
        .under_cloud()
    }

    /// The sky closes before the first drop falls, and opens after the last.
    fn under_cloud(self) -> Self {
        Self { rain: self.rain.min(((self.grey - 0.55) / 0.45).clamp(0.0, 1.0)), ..self }
    }

    /// How many times as hard as usual the wind blows. Fog lies in still air.
    pub fn blows(&self) -> f32 {
        (1.0 + 1.7 * self.wind) * (1.0 - 0.75 * self.fog)
    }

    /// How much cloud there is, when usually there is `usual`.
    pub fn clouds(&self, usual: f32) -> f32 {
        // It does not rain out of a hole in the clouds.
        let usual = usual * (1.0 - self.blue);
        usual + (1.62 - usual).max(0.0) * self.grey + 0.20 * self.rain
    }

    /// How much of the sun's own disc is seen.
    pub fn sun_seen(&self) -> f32 {
        (1.0 - 0.94 * self.fog) * (1.0 - ((self.grey - 0.35) / 0.5).clamp(0.0, 1.0) * 0.98)
    }

    pub fn moon_seen(&self) -> f32 {
        (1.0 - 0.9 * self.fog) * (1.0 - 0.7 * self.rain)
    }

    /// How well the stars are seen. A little cloud hides few; a grey sky all.
    pub fn starry(&self) -> f32 {
        (1.0 - self.fog) * (1.0 - ((self.grey - 0.25) / 0.5).clamp(0.0, 1.0))
    }

    /// How much of the sun, the moons and the stars comes through.
    pub fn lets_through(&self) -> f32 {
        (1.0 - 0.80 * self.fog) * (1.0 - 0.62 * self.grey) * (1.0 - 0.72 * self.rain)
    }

    /// Fog comes in banks: thinner and thicker as they pass, a minute or so each.
    pub fn drifting(self, t: f32) -> Self {
        let banks = 0.80 + 0.13 * (t * 10.0).sin() + 0.07 * (t * 23.0 + 1.0).sin();
        Self { fog: self.fog * banks, ..self }
    }

    pub fn touch(&self, sky: &mut Hour) {
        let dull = |c: Vec3| Vec3::splat(c.dot(Vec3::new(0.30, 0.55, 0.15))) * Vec3::new(0.96, 1.0, 1.07);
        // In fog there is one colour all round, and it is that of the light in it:
        // white by day, blue when the sun has gone (reference/fog/04.jpg).
        let light = dull(sky.horizon * 0.35 + sky.low * 0.35 + sky.mid * 0.30);
        let dim = 1.0 - (light.y / 0.30).clamp(0.0, 1.0);
        let inside = light * Vec3::ONE.lerp(Vec3::new(0.60, 0.88, 1.38), dim);
        for c in [&mut sky.horizon, &mut sky.low, &mut sky.mid, &mut sky.zenith] {
            *c = c.lerp(dull(*c) * 0.84, self.grey * 0.84).lerp(inside, self.fog);
        }
        sky.sunset *= (1.0 - 0.85 * self.fog) * (1.0 - 0.75 * self.grey) * (1.0 - 0.35 * self.rain);
        sky.lopsided *= 1.0 - self.fog;
        sky.lux *= self.lets_through();
        sky.haze += 0.042 * self.fog * self.fog + 0.0016 * self.grey;
        sky.mist += 0.022 * self.fog;
        // Every lamp lights the drops round it.
        sky.glow *= 1.0 + 0.9 * self.fog;
        sky.sea *= 1.0 - 0.30 * self.fog - 0.25 * self.grey;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_evening_is_clear() {
        assert_eq!(Weather::at(0.0, 19.0), Weather::default());
        assert_eq!(Weather::at(-8.0, 11.0), Weather::default());
    }

    #[test]
    fn no_stars_through_rain_clouds() {
        assert_eq!(Weather::from(Kind::Clear).starry(), 1.0);
        assert_eq!(Weather::from(Kind::Rain).starry(), 0.0);
        assert_eq!(Weather::from(Kind::Clouds).starry(), 0.0);
        assert!(Weather::from(Kind::Wind).starry() > 0.5);
    }

    #[test]
    fn no_wind_in_fog_and_never_backwards() {
        for kind in [Kind::Clear, Kind::Fog, Kind::Wind, Kind::Clouds, Kind::Rain, Kind::Storm, Kind::After] {
            let w = Weather::from(kind);
            assert!(w.blows() > 0.0 && w.lets_through() > 0.0);
        }
        assert!(Weather::from(Kind::Fog).blows() < 1.0 && Weather::from(Kind::Wind).blows() > 2.0);
        // All kinds come round. `After` is no spell of its own: it is passed through whenever rain or a storm clears up.
        for kind in [Kind::Clear, Kind::Fog, Kind::Wind, Kind::Clouds, Kind::Rain, Kind::Storm] {
            assert!((0..120).any(|n| Weather::spell(n) == kind), "{kind:?} never comes");
        }
    }

    #[test]
    fn it_never_jumps_and_never_rains_from_a_clear_sky() {
        // By itself, over sixty days: a second of the usual day is half a minute of the world.
        let (step, mut was) = (24.0 / (48.0 * 60.0), Weather::at(0.0, 19.0));
        for n in 1..24 * 60 * 120 {
            let t = n as f32 * step;
            let now = Weather::at(t, (19.0 + t).rem_euclid(24.0));
            assert!(now.gap(&was) < 0.03, "a jump at {t}: {was:?} {now:?}");
            assert!(now.rain == 0.0 || now.grey > 0.55, "{now:?}");
            was = now;
        }
        // Asked for: there after twenty seconds or so, clouds first.
        let (mut now, mut seconds) = (Weather::default(), 0);
        while now != Weather::from(Kind::Rain) {
            now = now.towards(Kind::Rain.into(), 1.0 / ASKED);
            assert!(now.rain == 0.0 || now.grey > 0.55);
            seconds += 1;
            assert!(seconds <= 22, "{now:?}");
        }
        assert!(seconds >= 19);
    }
}
