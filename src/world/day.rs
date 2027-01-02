//! Day and night. One clock; the light, the sky, the lamps, the sea and the
//! creatures all look at it.
//!
//! The sun comes up over the hills (+z) and goes down in the sea (-z). The
//! moons run the other way: `moons.rs` says why, and where they are.
//! What each hour looks like is in `Now::at`; the dusk among them is the `look`
//! of the area itself.

use bevy::asset::AssetEventSystems;
use bevy::prelude::*;

use super::cellar::Bounce;
use super::air::{Air, MAX_LAMPS};
use super::moons::{self, Moon};
use super::origin::Origin;
use super::painted::Painted;
use super::sky::SkyMaterial;
use super::painted::{RichSky, Tussocks, Unspared};
use super::soft::Further;
use super::brook::BrookMaterial;
use super::water::OceanMaterial;
use super::weather::Weather;
use crate::switches::Switches;
use crate::area::{CurrentArea, Look};
use crate::messages::{ToGame, ToUi};
use crate::state::AppState;

/// The hour the world was painted at, and starts at.
const DUSK: f32 = moons::FIRST_DUSK;
/// Real minutes from one dusk to the next, unless the player says otherwise.
const MINUTES: f32 = 48.0;
/// Light from Vesper when it is full, beside Luma's.
const VESPER: f32 = 0.4;
/// Everything hears the hour in small steps: telling every surface costs a little. What goes round in the sky itself
/// does not wait for them (`wheel_sky` in sky.rs): moon and stars were seen to hop five times a second.
const STEP: f32 = 0.2;

#[derive(Resource)]
pub struct Clock {
    /// 0 to 24.
    pub hour: f32,
    /// Midnights since the first dusk. The moons are elsewhere every night.
    pub day: i32,
    /// Real minutes in a day; 0 holds it still.
    minutes: f32,
    /// Where a hand on the slider wants it to be.
    towards: Option<f32>,
    /// What the weather was asked to be; nothing leaves it to the hour.
    asked: Option<Weather>,
    /// What it is. It takes a while to change.
    weather: Weather,
}

impl Default for Clock {
    fn default() -> Self {
        // A walk can be tried at another state of the tide.
        #[cfg(feature = "autotest")]
        let hour = std::env::var("MINDTIDE_HOUR").ok().and_then(|h| h.parse().ok()).unwrap_or(DUSK);
        #[cfg(not(feature = "autotest"))]
        let hour = DUSK;
        Self { hour, day: 0, minutes: if cfg!(feature = "autotest") { 0.0 } else { MINUTES }, towards: None, asked: None, weather: Weather::default() }
    }
}

impl Clock {
    fn pass(&mut self, hours: f32) {
        let hour = self.hour + hours;
        self.day += (hour / 24.0).floor() as i32;
        self.hour = hour.rem_euclid(24.0);
    }
}

/// What the hour means, worked out once for everybody.
#[derive(Resource, Clone)]
pub struct Now {
    pub hour: f32,
    pub day: i32,
    /// Hours since the first dusk.
    pub t: f32,
    pub sky: Hour,
    pub sun: Vec3,
    pub luma: Moon,
    pub vesper: Moon,
    /// Towards the moon that is not lighting the world, and how bright it is.
    pub other: Vec4,
    /// Towards whichever of them lights the world, and how strongly, in lux.
    pub light: Vec3,
    pub lux: f32,
    /// 0 in the day, 1 when the stars are out.
    pub stars: f32,
    pub weather: Weather,
    /// 0 out, 1 lit. Mara goes round with a taper, so not all at once.
    pub lamps: [f32; MAX_LAMPS],
    /// The same, if nobody had put one out or lit one: `lamps.rs`.
    pub by_hour: [f32; MAX_LAMPS],
    /// How far the stars have turned since the first dusk.
    pub turned: Quat,
    /// Somebody moved the clock: everything has to follow at once.
    rush: bool,
}

/// The colours of one hour. Colours are linear.
#[derive(Clone, Copy, Debug)]
pub struct Hour {
    pub horizon: Vec3,
    pub low: Vec3,
    pub mid: Vec3,
    pub zenith: Vec3,
    /// Added low in the sky on the side the sun is.
    pub sunset: Vec3,
    /// How much darker and bluer the sky is on the side away from the sun.
    pub lopsided: f32,
    pub light: Vec3,
    pub lux: f32,
    pub sky_light: f32,
    pub bounce: Vec3,
    pub haze: f32,
    pub mist: f32,
    pub glow: f32,
    /// How bright the body of the sea is, 1 at dusk.
    pub sea: f32,
}

impl Hour {
    fn dusk(look: &Look) -> Self {
        Self {
            horizon: look.horizon.into(),
            low: look.low_sky.into(),
            mid: look.mid_sky.into(),
            zenith: look.zenith.into(),
            sunset: look.sunset.into(),
            lopsided: 1.0,
            light: look.moonlight.into(),
            lux: look.moon_lux,
            sky_light: look.sky_light,
            bounce: look.bounce.into(),
            haze: look.haze,
            mist: look.sea_mist,
            glow: look.lamp_glow,
            sea: 1.0,
        }
    }

    fn mix(self, to: Self, k: f32) -> Self {
        let v = |a: Vec3, b: Vec3| a.lerp(b, k);
        let f = |a: f32, b: f32| a + (b - a) * k;
        Self {
            horizon: v(self.horizon, to.horizon),
            low: v(self.low, to.low),
            mid: v(self.mid, to.mid),
            zenith: v(self.zenith, to.zenith),
            sunset: v(self.sunset, to.sunset),
            lopsided: f(self.lopsided, to.lopsided),
            light: v(self.light, to.light),
            lux: f(self.lux, to.lux),
            sky_light: f(self.sky_light, to.sky_light),
            bounce: v(self.bounce, to.bounce),
            haze: f(self.haze, to.haze),
            mist: f(self.mist, to.mist),
            glow: f(self.glow, to.glow),
            sea: f(self.sea, to.sea),
        }
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const NIGHT: Hour = Hour {
    horizon: v(0.040, 0.070, 0.150),
    low: v(0.020, 0.040, 0.105),
    mid: v(0.008, 0.018, 0.062),
    zenith: v(0.003, 0.007, 0.030),
    sunset: v(0.0, 0.0, 0.0),
    lopsided: 0.0,
    light: v(0.50, 0.70, 1.0),
    lux: 1700.0,
    sky_light: 1.05,
    bounce: v(0.008, 0.013, 0.028),
    haze: 0.0026,
    mist: 0.0045,
    glow: 0.0055,
    sea: 0.45,
};
/// Before the sun: rose and grey over the hills.
const DAWN: Hour = Hour {
    horizon: v(0.46, 0.30, 0.30),
    low: v(0.24, 0.20, 0.32),
    mid: v(0.085, 0.115, 0.24),
    zenith: v(0.028, 0.050, 0.130),
    sunset: v(0.34, 0.13, 0.07),
    lopsided: 0.75,
    light: v(1.0, 0.66, 0.44),
    lux: 900.0,
    sky_light: 1.0,
    bounce: v(0.060, 0.055, 0.075),
    haze: 0.0032,
    mist: 0.0090,
    glow: 0.010,
    sea: 1.0,
};
const MORNING: Hour = Hour {
    horizon: v(0.86, 0.66, 0.48),
    low: v(0.48, 0.52, 0.62),
    mid: v(0.17, 0.30, 0.54),
    zenith: v(0.055, 0.135, 0.34),
    sunset: v(0.42, 0.22, 0.09),
    lopsided: 0.35,
    light: v(1.0, 0.80, 0.58),
    lux: 6500.0,
    sky_light: 0.95,
    bounce: v(0.17, 0.14, 0.11),
    haze: 0.0026,
    mist: 0.0060,
    glow: 0.006,
    sea: 2.2,
};
const NOON: Hour = Hour {
    horizon: v(0.60, 0.74, 0.86),
    low: v(0.38, 0.56, 0.78),
    mid: v(0.15, 0.32, 0.62),
    zenith: v(0.055, 0.155, 0.42),
    sunset: v(0.0, 0.0, 0.0),
    lopsided: 0.0,
    light: v(1.0, 0.95, 0.86),
    lux: 8000.0,
    sky_light: 0.80,
    bounce: v(0.52, 0.43, 0.31),
    haze: 0.0016,
    mist: 0.0012,
    glow: 0.004,
    sea: 3.2,
};
const GOLDEN: Hour = Hour {
    horizon: v(0.98, 0.60, 0.31),
    low: v(0.52, 0.40, 0.42),
    mid: v(0.16, 0.22, 0.40),
    zenith: v(0.045, 0.085, 0.22),
    sunset: v(0.62, 0.27, 0.07),
    lopsided: 0.6,
    light: v(1.0, 0.62, 0.32),
    lux: 6500.0,
    sky_light: 0.92,
    bounce: v(0.15, 0.105, 0.085),
    haze: 0.0022,
    mist: 0.0030,
    glow: 0.008,
    sea: 1.8,
};
const BLUE: Hour = Hour {
    horizon: v(0.20, 0.115, 0.135),
    low: v(0.088, 0.070, 0.135),
    mid: v(0.028, 0.038, 0.098),
    zenith: v(0.009, 0.015, 0.048),
    sunset: v(0.10, 0.035, 0.015),
    lopsided: 0.8,
    light: v(0.86, 0.87, 0.94),
    lux: 2000.0,
    sky_light: 1.0,
    bounce: v(0.032, 0.030, 0.044),
    haze: 0.0025,
    mist: 0.0040,
    glow: 0.008,
    sea: 0.7,
};

/// 1 between `from` and `to`, sliding there and back over `slide` hours.
fn between(h: f32, from: f32, to: f32, slide: f32) -> f32 {
    let step = |x: f32| {
        let k = (x / slide).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    if from < to { step(h - from) * step(to - h) } else { step((h - from).max(0.0)).max(step((to - h).max(0.0))) }
}

/// By day the sun drowns a fire, but not wholly.
fn fire_at(hour: f32) -> f32 {
    0.08 + 0.92 * between(hour, 17.4, 7.4, 1.2)
}

impl Now {
    pub fn at(day: i32, hour: f32, weather: Weather, area: &CurrentArea) -> Self {
        let dusk = Hour::dusk(&area.def.look);
        let keys = [
            (0.0, NIGHT),
            (4.8, NIGHT),
            (6.3, DAWN),
            (7.9, MORNING),
            (11.0, NOON),
            (15.2, NOON),
            (17.6, GOLDEN),
            (DUSK, dusk),
            (20.1, BLUE),
            (21.6, NIGHT),
            (24.0, NIGHT),
        ];
        let next = keys.iter().position(|(h, _)| *h > hour).unwrap_or(keys.len() - 1).max(1);
        let ((a, from), (b, to)) = (keys[next - 1], keys[next]);
        let k = ((hour - a) / (b - a)).clamp(0.0, 1.0);
        let mut sky = from.mix(to, k * k * (3.0 - 2.0 * k));
        let (t, exactly) = (moons::since(day, hour), moons::exactly(day, hour));
        weather.drifting(t).touch(&mut sky);
        area.tune.touch(&mut sky);

        let sun = moons::sun(hour);
        let (luma, vesper) = moons::at(exactly);
        // At night the brighter moon lights the world. The page can draw one
        // light only, so it dims as they change over, unless they are together.
        let (a, b) = (luma.gives(), vesper.gives() * VESPER);
        let (moon, brightest, other) = if a >= b { (luma, a, vesper) } else { (vesper, b, luma) };
        let apart = 1.0 - ((luma.way.dot(vesper.way) - 0.94) / 0.05).clamp(0.0, 1.0);
        let ahead = ((a - b).abs() / (0.3 * brightest).max(1e-4)).clamp(0.0, 1.0);
        let gives = brightest * (1.0 + (ahead - 1.0) * apart);

        // One of them lights the world at a time, and they change over when
        // neither throws a shadow worth the name.
        let by_day = BY_DAY.contains(&hour);
        let light = light_from(day, hour);
        let shown = if by_day {
            between(hour, 6.75, 18.68, 0.5)
        } else {
            // At dusk most of the light is the afterglow, from the same side.
            let night = between(hour, 19.4, 5.0, 1.8);
            let dusk = (light.y / 0.12).clamp(0.0, 1.0) * if hour > 12.0 { ((hour - 18.8) / 0.2).clamp(0.0, 1.0) } else { 1.0 };
            sky.light = sky.light.lerp(v(1.0, 0.36, 0.15), moon.shade * night);
            dusk + (gives - dusk) * night
        };
        // The sun reddens as it sinks, whatever the hour says.
        if by_day {
            sky.light = sky.light.lerp(v(1.0, 0.42, 0.16), (1.0 - light.y / 0.22).clamp(0.0, 1.0) * 0.7);
        }
        let mut lamps = [0.0; MAX_LAMPS];
        let first = area.layout.beacons.len();
        for (i, lamp) in lamps.iter_mut().enumerate() {
            let fire = i >= first && area.layout.lights.get(i - first).is_some_and(|l| l.is_fire());
            let round = if i < first { 0.0 } else { (i - first) as f32 * 0.03 };
            let indoors = i >= first && area.layout.lights.get(i - first).is_some_and(|l| area.room_at(l.pos.into()).is_some());
            // By day the sun drowns the light of a fire, and the shadows it throws.
            // Not in a room, where the sun does not come.
            *lamp = if fire && indoors { 1.0 } else if fire { fire_at(hour) } else { between(hour, 18.1 + round, 7.0 + round, 0.05) };
        }
        let stars = between(hour, 17.9, 6.6, 2.4) * weather.starry();
        let other = if by_day { luma } else { other };
        let other = other.way.extend(other.gives() * (0.25 + 0.75 * stars) * weather.lets_through());
        Self { hour, day, t, sky, sun, luma, vesper, other, light, lux: sky.lux * shown, stars, weather, lamps, by_hour: lamps, turned: moons::stars(exactly), rush: false }
    }

    /// How bright a fire out of doors is, for one that is not among `lamps`.
    pub(super) fn camp_fire(&self) -> f32 {
        fire_at(self.hour)
    }

    /// Somebody turned a lamp up or down: everything has to follow in the same frame.
    pub(super) fn set_lamps(&mut self, lamps: [f32; MAX_LAMPS]) {
        self.lamps = lamps;
        self.rush = true;
    }

    /// The sun itself, dimming as it goes under.
    pub fn sun_disc(&self) -> f32 {
        ((self.sun.y + 0.05) / 0.08).clamp(0.0, 1.0) * self.weather.sun_seen()
    }

    /// Whether creatures that keep to the dark are about, 0 to 1.
    /// Frost settles in the small hours, and is gone soon after the sun is up.
    pub fn frost(&self) -> f32 {
        between(self.hour, 3.6, 8.1, 1.5)
    }

    /// The same on low things alone, as in the photographs: it begins to melt at a quarter past seven, and by eight there is none.
    fn low_frost(&self) -> f32 {
        between(self.hour, 3.6, 8.0, 0.75)
    }

    /// How much of the rose of dawn the land takes; under a closed sky none.
    fn rose(&self) -> f32 {
        0.42 * between(self.hour, 4.9, 7.8, 1.1) * (1.0 - self.weather.grey).clamp(0.0, 1.0)
    }

    pub fn dark(&self) -> f32 {
        between(self.hour, 18.6, 6.0, 0.7)
    }
}

/// When `Now` is made.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hours;

pub struct DayPlugin;

impl Plugin for DayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Clock>()
            // The page says the hour before there is any world to say it to.
            .add_systems(PreUpdate, (set_clock, run_clock.run_if(resource_exists::<CurrentArea>)).chain().in_set(Hours))
            // Between two areas there is an hour but no area.
            .add_systems(
                Update,
                paint_the_air.run_if(resource_exists::<Now>.and_then(resource_exists::<CurrentArea>)),
            )
            // Before it is drawn for the first time.
            .add_systems(
                PostUpdate,
                paint_what_is_new.after(AssetEventSystems).run_if(resource_exists::<Now>.and_then(resource_exists::<CurrentArea>)),
            );
    }
}

fn set_clock(mut asked: MessageReader<ToGame>, mut clock: ResMut<Clock>) {
    for ask in asked.read() {
        if let ToGame::Weather { kind } = ask {
            clock.asked = kind.map(Weather::from);
        }
        if let ToGame::Clock { hour, minutes, day } = ask {
            if let Some(day) = day {
                clock.day = (*day).clamp(0, 100_000);
                // Told both, there is no sweeping round: that could pass midnight.
                if let Some(hour) = hour {
                    clock.hour = hour.rem_euclid(24.0);
                    clock.towards = None;
                }
            }
            if let (Some(hour), None) = (hour, day) {
                clock.towards = Some(hour.rem_euclid(24.0));
            }
            if let Some(minutes) = minutes {
                clock.minutes = minutes.max(0.0);
            }
        }
    }
}

fn run_clock(
    mut commands: Commands,
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    area: Res<CurrentArea>,
    now: Option<Res<Now>>,
    switches: Res<Switches>,
    hidden: Option<Res<super::layers::Hidden>>,
    mut ui: MessageWriter<ToUi>,
    (mut told, mut clear): (Local<f32>, Local<bool>),
) {
    if clock.minutes > 0.0 {
        let hours = time.delta_secs() * 24.0 / (clock.minutes * 60.0);
        clock.pass(hours);
    }
    if let Some(towards) = clock.towards {
        // The sky sweeps round to where it was asked to be, the short way.
        let gap = (towards - clock.hour + 36.0).rem_euclid(24.0) - 12.0;
        let most = time.delta_secs() * if cfg!(feature = "autotest") { 1e6 } else { gap.abs() * 5.0 + 0.6 };
        clock.pass(gap.clamp(-most, most));
        if gap.abs() <= most {
            clock.hour = towards;
            clock.towards = None;
        }
    }
    let t = time.elapsed_secs();
    let want = if switches.on("weather") { clock.asked.unwrap_or_else(|| Weather::at(moons::since(clock.day, clock.hour), clock.hour)) } else { Weather::default() };
    let want = if switches.on("rain") { want } else { want.without_rain() };
    clock.weather = clock.weather.step(want, time.delta_secs(), clock.towards.is_some());
    // Rain and fog left out on the Dev page: the weather goes on, and only nobody sees it.
    let no_haze = hidden.is_some_and(|h| h.has(super::layers::Layer::Weather));
    let turned = std::mem::replace(&mut *clear, no_haze) != no_haze;
    let seen = |w: Weather| if no_haze { Weather { fog: 0.0, ..w.without_rain() } } else { w };
    let (weather, want) = (seen(clock.weather), seen(want));
    // Small steps, for they are dear; but the last one is taken.
    let drifts = now.as_ref().is_some_and(|n| {
        let gap = n.weather.gap(&weather);
        gap > 0.008 || gap > 0.0 && weather == want
    });
    let stale = now.as_ref().is_none_or(|n| {
        let gap = ((n.hour - clock.hour + 36.0).rem_euclid(24.0) - 12.0).abs();
        n.day != clock.day || gap > 0.0 && (clock.towards.is_some() || gap > 24.0 * STEP / (clock.minutes.max(0.01) * 60.0) || clock.minutes == 0.0)
    }) || area.is_changed() || drifts;
    if stale || turned {
        super::wind::blow(clock.weather.blows());
        let jump = now.is_none_or(|n| (n.day - clock.day).abs() > 1 || (n.day != clock.day && (4.0..20.0).contains(&clock.hour)) || ((n.hour - clock.hour + 36.0).rem_euclid(24.0) - 12.0).abs() > 0.05);
        let mut next = Now::at(clock.day, clock.hour, weather, &area);
        if no_haze {
            (next.sky.haze, next.sky.mist) = (next.sky.haze * 0.02, next.sky.mist * 0.02);
        }
        commands.insert_resource(Now { rush: jump || turned || clock.towards.is_some() || drifts && cfg!(feature = "autotest") || area.is_changed(), ..next });
    }
    if (t - *told).abs() > 0.5 {
        *told = t;
        ui.write(ToUi::Clock { hour: clock.hour, day: clock.day });
    }
}

/// When the sun, not a moon, lights the world.
const BY_DAY: std::ops::Range<f32> = 6.0..18.8;

/// Where the light comes from: the sun, or the brighter moon.
pub fn light_from(day: i32, hour: f32) -> Vec3 {
    if BY_DAY.contains(&hour) {
        return moons::sun(hour);
    }
    let (luma, vesper) = moons::at(moons::exactly(day, hour));
    if luma.gives() >= vesper.gives() * VESPER { luma.way } else { vesper.way }
}

/// Real seconds in which every surface hears the new hour once, on the usual day.
const ROUND: f32 = 1.5;

/// What sort of evening or morning it is: 0 clear and golden, 1 rose and violet. Each has its own, and so all who look at the
/// same one see the same; cloud and damp in the air make it redder, a washed sky more golden. It changes in the dark and at noon, unseen.
fn mood(day: i32, hour: f32, weather: &Weather) -> f32 {
    let which = day * 2 + i32::from(hour >= 12.0) - i32::from(hour < 1.0);
    let own = super::pseudo_rand(which.rem_euclid(1 << 16) as u32 * 37 + 11);
    (own * 0.9 + 0.05 + 0.25 * weather.grey.min(0.8) - 0.20 * weather.blue).clamp(0.0, 1.0)
}

pub(super) fn air_now(area: &CurrentArea, now: &Now, origin: &Origin, further: &Further, unspared: &Unspared, (tussocks, rich): (&Tussocks, &RichSky), cellar: &Bounce) -> Air {
    let mut air = Air::at(area, now);
    (air.origin.x, air.origin.z) = origin.patterns().into();
    air.sky[2].w = further.0;
    air.sky[4].w = f32::from(tussocks.0);
    air.heaven = Vec4::new(f32::from(rich.0), mood(now.day, now.hour, &now.weather), 0.0, 0.0);
    if rich.1 {
        (air.heaven.z, air.heaven.w) = (now.rose(), now.low_frost());
        // Never both.
        air.moon_color.w = 0.0;
    }
    // Both in one number: `cellar_says` in air.wesl.
    air.house_up.w = cellar.0 + 16.0 * f32::from(unspared.0);
    air.tent = cellar.1;
    air.reached_all.z = super::air::spared_shadows(rich.2);
    air
}

/// A surface is made in the light of the area's own evening. One that comes once the
/// world is built, as the ship does, would stand in it until its turn: red at noon.
fn paint_what_is_new(mut news: MessageReader<AssetEvent<Painted>>, now: Res<Now>, area: Res<CurrentArea>, (origin, further, unspared, (tussocks, rich), cellar): (Res<Origin>, Res<Further>, Res<Unspared>, (Res<Tussocks>, Res<RichSky>), Res<Bounce>), mut painted: ResMut<Assets<Painted>>) {
    let mut fresh = None;
    for new in news.read() {
        let AssetEvent::Added { id } = new else { continue };
        let Some(mut m) = painted.get_mut(*id) else { continue };
        m.extension.air.turn_to(fresh.get_or_insert_with(|| air_now(&area, &now, &origin, &further, &unspared, (&tussocks, &rich), &cellar)));
    }
}

/// Tell the sky, the sea and every surface the hour. Telling a surface is dear
/// and there are dozens, so they take turns; one step of the clock is too
/// small to see. When somebody turns the clock, all of them hear it at once.
fn paint_the_air(
    now: Res<Now>,
    time: Res<Time>,
    clock: Res<Clock>,
    area: Res<CurrentArea>,
    state: Res<State<AppState>>,
    (origin, further, unspared, (tussocks, rich), cellar): (Res<Origin>, Res<Further>, Res<Unspared>, (Res<Tussocks>, Res<RichSky>), Res<Bounce>),
    mut painted: ResMut<Assets<Painted>>,
    mut seas: ResMut<Assets<OceanMaterial>>,
    mut brooks: ResMut<Assets<BrookMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut waiting: Local<Vec<AssetId<Painted>>>,
    mut owed: Local<f32>,
) {
    // When everything moves over, patterns must stay on it in the same frame.
    let all = (now.is_changed() && now.rush) || state.is_changed() || origin.is_changed() || further.is_changed() || unspared.is_changed() || tussocks.is_changed() || rich.is_changed() || cellar.is_changed();
    if !now.is_changed() && !all && waiting.is_empty() {
        return;
    }
    let fresh = air_now(&area, &now, &origin, &further, &unspared, (&tussocks, &rich), &cellar);
    if now.is_changed() || all {
        for (_, sea) in seas.iter_mut() {
            sea.air.turn_to(&fresh);
            sea.set_other(now.other);
        }
        for (_, brook) in brooks.iter_mut() {
            brook.air.turn_to(&fresh);
        }
        for (_, sky) in skies.iter_mut() {
            sky.air.turn_to(&fresh);
            sky.turn_to(&now);
        }
    }
    if all {
        waiting.clear();
        painted.iter_mut().for_each(|(_, m)| m.extension.air.turn_to(&fresh));
        return;
    }
    if waiting.is_empty() {
        *waiting = painted.ids().collect();
        *owed = 0.0;
    }
    let round = ROUND * (clock.minutes / MINUTES).clamp(0.1, 4.0);
    *owed += painted.len() as f32 * time.delta_secs() / round;
    while *owed >= 1.0 {
        *owed -= 1.0;
        let Some(next) = waiting.pop() else { break };
        if let Some(mut m) = painted.get_mut(next) {
            m.extension.air.turn_to(&fresh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::painted::{Kind, PaintedLight};

    fn cove() -> CurrentArea {
        fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
            let path = format!("{}/assets/areas/twinmoon_cove/{name}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        }
        let (def, layout): (_, crate::area::Layout) = (read("area.json"), read("layout.json"));
        let spawn = *layout.spawns.values().next().unwrap();
        CurrentArea { id: "twinmoon_cove".into(), def, layout, spawn, tune: default(), recipes: default(), lamp_map: default() }
    }

    /// The cellar's lamp and the switch that draws nothing first go to the shaders in one number. Once each took it for its
    /// own: with a lit cellar nothing would have been drawn first any more, and nobody would have noticed but the clock.
    #[test]
    fn the_cellar_and_what_is_drawn_first_do_not_talk_over_each_other() {
        let area = cove();
        let now = Now::at(0, 12.0, Weather::default(), &area);
        for unspared in [false, true] {
            // No cellar; then the hatch by thirds and the lamp by quarters, as `glow` in cellar.rs has them.
            for cellar in std::iter::once(0.0).chain((0..=3).flat_map(|open| (0..=4).map(move |lit| 1.0 + open as f32 + lit as f32 / 4.0 * 0.99))) {
                let told = air_now(&area, &now, &default(), &default(), &Unspared(unspared), (&default(), &default()), &Bounce(cellar, default())).house_up.w;
                assert_eq!(told >= 16.0, unspared, "cellar {cellar}: painted_depth.wesl would get this wrong");
                let says = told - if told >= 16.0 { 16.0 } else { 0.0 };
                assert!((says - cellar).abs() < 1e-4, "cellar {cellar}, unspared {unspared}: `cellar_says` has {says}");
            }
        }
    }

    /// Whoever wants to tell the shaders something more must not take this number just as it is.
    #[test]
    fn only_these_two_read_that_number() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders");
        let mut read = Vec::new();
        for file in std::fs::read_dir(folder).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "wesl" || e == "wgsl")) {
            let (name, text) = (file.file_name().into_string().unwrap(), std::fs::read_to_string(file.path()).unwrap());
            for line in text.lines().map(|l| l.split("//").next().unwrap()).filter(|l| l.contains("house_up.w")) {
                read.push((name.clone(), line.trim().to_owned()));
            }
        }
        read.sort();
        assert_eq!(read.len(), 2, "{read:#?}");
        assert!(read[0].0 == "air.wesl" && read[0].1.starts_with("fn cellar_says() -> f32 { return air.house_up.w - select(0.0, 16.0, air.house_up.w >= 16.0);"), "{read:#?}");
        assert!(read[1].0 == "painted_depth.wesl" && read[1].1.contains("air.house_up.w >= 16.0"), "{read:#?}");
    }

    #[test]
    fn what_comes_at_noon_is_lit_by_noon_from_its_first_picture() {
        #[derive(Resource)]
        struct Came(Handle<Painted>);
        fn come(mut commands: Commands, area: Res<CurrentArea>, mut painted: ResMut<Assets<Painted>>) {
            let light = PaintedLight::new(&area, Kind::Plain);
            commands.insert_resource(Came(painted.add(Painted { base: default(), extension: light })));
        }
        let area = cove();
        let now = Now::at(0, 12.0, Weather::default(), &area);
        let (evening, noon) = (Air::of(&area), Air::at(&area, &now));
        assert!(evening.sun.distance(noon.sun) > 0.1, "or this shows nothing");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Painted>().init_resource::<Origin>().init_resource::<Further>().init_resource::<Unspared>().init_resource::<Tussocks>().init_resource::<RichSky>().init_resource::<Bounce>();
        app.insert_resource(area).insert_resource(now);
        app.add_systems(Update, come).add_systems(PostUpdate, paint_what_is_new.after(AssetEventSystems));
        app.update();
        let came = app.world().resource::<Came>().0.id();
        assert_eq!(app.world().resource::<Assets<Painted>>().get(came).unwrap().extension.air.sun, noon.sun);
    }

    #[test]
    fn frost_is_gone_by_eight_and_rose_belongs_to_dawn() {
        let frost = |h| between(h, 3.6, 8.0, 0.75);
        assert!(frost(6.0) == 1.0 && frost(7.0) == 1.0 && (0.2..0.8).contains(&frost(7.6)) && frost(8.0) == 0.0 && frost(19.0) == 0.0);
        let rose = |h| between(h, 4.9, 7.8, 1.1);
        assert!(rose(6.2) > 0.9 && rose(8.0) == 0.0 && rose(4.0) == 0.0);
    }

    #[test]
    fn between_runs_past_midnight() {
        assert_eq!(between(12.0, 19.0, 6.0, 1.0), 0.0);
        assert_eq!(between(23.0, 19.0, 6.0, 1.0), 1.0);
        assert_eq!(between(2.0, 19.0, 6.0, 1.0), 1.0);
        assert_eq!(between(12.0, 7.0, 18.0, 1.0), 1.0);
        assert_eq!(between(3.0, 7.0, 18.0, 1.0), 0.0);
    }
}
