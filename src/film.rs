//! Films. `MINDTIDE_REEL=films/x/reel.json` names a list of shots, `MINDTIDE_SHOTS` the folder the
//! pictures go to. Nobody plays: the camera goes where the shot says, and every picture is one tick of the
//! world's time however long it took to draw, so a slow machine makes the same film as a fast one.
//! `MINDTIDE_ONLY=a,b` takes only these shots, `MINDTIDE_EVERY=12` only every twelfth picture, to look
//! quickly. Goes with `MINDTIDE_OFFSCREEN=1280x720`: `scripts/film`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use bevy::platform::collections::HashMap;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use bevy::text::{FontSize, FontSource, FontWeight, LetterSpacing};
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use serde::Deserialize;

use crate::messages::{ToGame, ToUi};
use crate::player::motion::Motion;
use crate::player::{CameraSystems, EYE_HEIGHT, MoveMode, PlayerCamera};
use crate::state::AppState;
use crate::world::flight::{Craft, Footing, between};
use crate::world::dolphins::PodAt;
use crate::world::mermaid::MermaidAt;
use crate::world::offscreen::Picture;
use crate::world::portal::Portal;
use crate::world::see_through::Portals;
use crate::world::stage::{Actor, Stage};
use crate::world::tiles::Behind;
use crate::world::werewolf::{Call, Called};
use crate::world::{Burst, Dust, Splash};

pub fn asked() -> bool {
    std::env::var_os("MINDTIDE_REEL").is_some()
}

#[derive(Deserialize)]
struct Reel {
    /// Pictures a second.
    #[serde(default = "usual_rate")]
    rate: f32,
    shots: Vec<Shot>,
}

fn usual_rate() -> f32 {
    24.0
}

/// Seconds the world moves before a shot begins: smoke rises, grass has grown, the lamps are lit.
fn usual_settle() -> f32 {
    3.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    name: String,
    seconds: f32,
    #[serde(default = "usual_settle")]
    settle: f32,
    /// Where the eye is and what it looks at: `[second, x, y, z]`, with a smooth way through all of them.
    eye: Vec<[f32; 4]>,
    at: Vec<[f32; 4]>,
    /// `[second, degrees]`: how wide one sees, and how far the horizon tips.
    #[serde(default)]
    fov: Vec<[f32; 2]>,
    #[serde(default)]
    roll: Vec<[f32; 2]>,
    /// `[second, hour]`: more than one lets the day run.
    hour: Vec<[f32; 2]>,
    #[serde(default)]
    day: i32,
    #[serde(default)]
    weather: Option<crate::world::weather::Kind>,
    /// Asked of the game at these seconds, as the console does; before 0 is while it settles.
    #[serde(default)]
    asks: Vec<(f32, ToGame)>,
    /// The werewolf stands here from this second on.
    #[serde(default)]
    wolf: Vec<(f32, Option<Call>)>,
    /// Or he goes.
    #[serde(default)]
    prowls: Vec<Prowl>,
    /// `eye` and `at` are then counted from this and turn with it: `ship`, `robot0`, `wolf`; `ship!` tips with her too.
    #[serde(default)]
    eye_on: Option<String>,
    #[serde(default)]
    at_on: Option<String>,
    /// `[second, degrees]`: how much the camera trembles.
    #[serde(default)]
    shake: Vec<[f32; 2]>,
    /// `[second, times]`: how fast the world's time goes; what is laid down here keeps to the film's.
    #[serde(default)]
    pace: Vec<[f32; 2]>,
    #[serde(default)]
    robots: Vec<Robot>,
    #[serde(default)]
    ship: Option<Flight>,
    /// `[second, degrees]`: where the great light points.
    #[serde(default)]
    beacon: Vec<[f32; 2]>,
    #[serde(default)]
    lamps: Vec<Lamp>,
    #[serde(default)]
    props: Vec<Prop>,
    /// `[second, stops]` lighter or darker, `[second, times]` how much colour, `[second, by]` warmer or colder.
    #[serde(default)]
    exposure: Vec<[f32; 2]>,
    #[serde(default)]
    colour: Vec<[f32; 2]>,
    #[serde(default)]
    warmth: Vec<[f32; 2]>,
    /// Dark corners, 0 to 1.
    #[serde(default)]
    corners: Vec<[f32; 2]>,
    /// `[second, metres, f-stop]`: what is sharp.
    #[serde(default)]
    focus: Vec<[f32; 3]>,
    /// `[second, 0..1]`: over all of it a sheet of `fade_to`, black if nothing is said.
    #[serde(default)]
    fade: Vec<[f32; 2]>,
    #[serde(default)]
    fade_to: [f32; 3],
    /// `[second, 0..1]`: black above and below, 1 for a picture 2.39 wide.
    #[serde(default)]
    bars: Vec<[f32; 2]>,
    #[serde(default)]
    titles: Vec<Title>,
    /// Sounds of the world besides those that it makes by itself: when, which, how loud, and where, or in one's head.
    #[serde(default)]
    cues: Vec<(f32, String, f32, Option<[f32; 3]>)>,
    /// `[second, x, y, z, how much]`: something falls into the water, a shower of sparks, a puff of dust.
    #[serde(default)]
    splashes: Vec<[f32; 5]>,
    #[serde(default)]
    sparks: Vec<[f32; 5]>,
    #[serde(default)]
    dust: Vec<[f32; 5]>,
    /// From that second on: the blue one and the orange one, each its middle and the way it looks out of its wall; `null`
    /// shuts them. Those in floor and ceiling lie along x.
    /// Who is to be there from the first: `mermaid`, `pod`. `eye_on` and `at_on` know them by the same names.
    #[serde(default)]
    calls: Vec<String>,
    /// The jellyfish, all of them, gathered here: x, z, how far round, and the second of their drifting at which the shot begins.
    jellies: Option<[f32; 4]>,
    /// From that second on: the blue one and the orange one, each its middle and the way it looks out of its wall; `null`
    /// shuts them. Those in floor and ceiling lie along x.
    #[serde(default)]
    portals: Vec<(f32, Option<[[[f32; 3]; 2]; 2]>)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prowl {
    from: f32,
    to: f32,
    path: Vec<[f32; 4]>,
    /// Degrees; the way he goes if nothing is said.
    #[serde(default)]
    faces: Vec<[f32; 2]>,
    gait: String,
    /// `[second, rounds]` of his gait, for one who goes nowhere; else as far as he goes.
    #[serde(default)]
    rounds: Vec<[f32; 2]>,
    #[serde(default)]
    lifted: Vec<[f32; 2]>,
}

/// One that plays: `stage::Actor` says what the words mean. Everything is `[second, ...]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Robot {
    /// x, y, z and degrees; 0 looks to -z.
    stands: Vec<[f32; 5]>,
    #[serde(default = "yes")]
    grounded: bool,
    #[serde(default)]
    bends: HashMap<String, Vec<[f32; 4]>>,
    #[serde(default)]
    off: Vec<[f32; 4]>,
    /// x, y, z from between its feet, and how much.
    #[serde(default)]
    left: Vec<[f32; 5]>,
    #[serde(default)]
    right: Vec<[f32; 5]>,
    #[serde(default)]
    looks: Vec<[f32; 5]>,
    #[serde(default)]
    fire: Vec<[f32; 2]>,
    /// From the first key to the last this part is not on its joint but here, turned by so many radians.
    #[serde(default)]
    free: HashMap<String, Vec<[f32; 7]>>,
    #[serde(default)]
    lose: Vec<(f32, String, [f32; 3])>,
    #[serde(default)]
    mends: Vec<f32>,
    /// Metres to a pair of steps, and how loud they are.
    #[serde(default = "usual_stride")]
    stride: f32,
    #[serde(default = "usual_steps")]
    steps: f32,
}

fn yes() -> bool {
    true
}

fn usual_stride() -> f32 {
    1.15
}

fn usual_steps() -> f32 {
    0.5
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Flight {
    path: Vec<[f32; 4]>,
    /// Degrees; the way she goes if nothing is said.
    #[serde(default)]
    heading: Vec<[f32; 2]>,
    #[serde(default)]
    power: Vec<[f32; 2]>,
    #[serde(default)]
    burn: Vec<[f32; 2]>,
    #[serde(default)]
    legs: Vec<[f32; 2]>,
    /// Degrees on top of how she leans by herself.
    #[serde(default)]
    roll: Vec<[f32; 2]>,
    #[serde(default)]
    nose: Vec<[f32; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    at: Vec<[f32; 4]>,
    colour: [f32; 3],
    lumens: Vec<[f32; 2]>,
    range: f32,
    #[serde(default)]
    shadows: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prop {
    /// From `assets`.
    model: String,
    /// x, y, z, degrees round, tipped and rolled, and how large.
    place: Vec<[f32; 8]>,
    #[serde(default)]
    on: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Title {
    text: String,
    from: f32,
    to: f32,
    /// Share of the picture's height, and where its middle is.
    size: f32,
    #[serde(default = "middle")]
    at: [f32; 2],
    #[serde(default = "white")]
    colour: [f32; 4],
    /// Seconds to come and to go.
    #[serde(default)]
    soft: f32,
    /// How much it grows while it stands.
    #[serde(default)]
    grows: f32,
    #[serde(default = "usual_font")]
    font: String,
    #[serde(default = "usual_weight")]
    weight: u16,
    /// Share of its height between the letters.
    #[serde(default)]
    spaced: f32,
}

fn middle() -> [f32; 2] {
    [0.5, 0.5]
}

fn white() -> [f32; 4] {
    [1.0; 4]
}

fn usual_weight() -> u16 {
    700
}

fn usual_font() -> String {
    "fonts/outfit/Outfit-Variable.ttf".into()
}

/// A smooth way through the keys, by their seconds; still before the first and after the last. Never past a key that is
/// the end of a movement, so that what is said to stand stands.
fn along<const N: usize, const M: usize>(keys: &[[f32; N]], t: f32) -> [f32; M] {
    let value = |k: usize| -> [f32; M] { std::array::from_fn(|n| keys[k][n + 1]) };
    let last = keys.len() - 1;
    if t <= keys[0][0] || last == 0 {
        return value(0);
    }
    if t >= keys[last][0] {
        return value(last);
    }
    let i = keys.iter().rposition(|k| k[0] <= t).unwrap_or(0).min(last - 1);
    let (from, to) = (value(i), value(i + 1));
    let long = (keys[i + 1][0] - keys[i][0]).max(1e-4);
    let still = |a: usize, b: usize| value(a) == value(b);
    // How fast it goes through a key: as from the one before to the one after, and at rest at both ends.
    let pace = |k: usize, n: usize| {
        if k == 0 || k == last || still(k - 1, k) || still(k, k + 1) {
            return 0.0;
        }
        let (before, here, after) = (value(k - 1)[n], value(k)[n], value(k + 1)[n]);
        let (a, b) = ((here - before) / (keys[k][0] - keys[k - 1][0]).max(1e-4), (after - here) / (keys[k + 1][0] - keys[k][0]).max(1e-4));
        if a * b <= 0.0 { 0.0 } else { ((after - before) / (keys[k + 1][0] - keys[k - 1][0]).max(1e-4)).abs().min(3.0 * a.abs().min(b.abs())).copysign(a) }
    };
    let s = (t - keys[i][0]) / long;
    let (s2, s3) = (s * s, s * s * s);
    std::array::from_fn(|n| {
        (2.0 * s3 - 3.0 * s2 + 1.0) * from[n]
            + (s3 - 2.0 * s2 + s) * long * pace(i, n)
            + (3.0 * s2 - 2.0 * s3) * to[n]
            + (s3 - s2) * long * pace(i + 1, n)
    })
}

fn place(keys: &[[f32; 4]], t: f32) -> Vec3 {
    along::<4, 3>(keys, t).into()
}

fn number(keys: &[[f32; 2]], t: f32, usual: f32) -> f32 {
    if keys.is_empty() { usual } else { along::<2, 1>(keys, t)[0] }
}

/// The way through all keys without ever slowing down at one, for what flies.
fn flown(keys: &[[f32; 4]], t: f32) -> Vec3 {
    let last = keys.len() - 1;
    if last == 0 {
        return Vec3::new(keys[0][1], keys[0][2], keys[0][3]);
    }
    let at = |k: usize| Vec3::new(keys[k][1], keys[k][2], keys[k][3]);
    let pace = |k: usize| {
        let (a, b) = (k.saturating_sub(1), (k + 1).min(last));
        (at(b) - at(a)) / (keys[b][0] - keys[a][0]).max(1e-4)
    };
    if t <= keys[0][0] {
        return at(0) + pace(0) * (t - keys[0][0]);
    }
    if t >= keys[last][0] {
        return at(last) + pace(last) * (t - keys[last][0]);
    }
    let i = keys.iter().rposition(|k| k[0] <= t).unwrap_or(0).min(last - 1);
    let long = (keys[i + 1][0] - keys[i][0]).max(1e-4);
    let s = (t - keys[i][0]) / long;
    let (s2, s3) = (s * s, s * s * s);
    at(i) * (2.0 * s3 - 3.0 * s2 + 1.0) + pace(i) * long * (s3 - 2.0 * s2 + s) + at(i + 1) * (3.0 * s2 - 2.0 * s3) + pace(i + 1) * long * (s3 - s2)
}

/// Degrees to face along this; 0 is -z.
fn facing(way: Vec3) -> f32 {
    (-way.x).atan2(-way.z)
}

impl Flight {
    fn heading(&self, t: f32) -> f32 {
        if self.heading.is_empty() { facing(flown(&self.path, t + 0.05) - flown(&self.path, t - 0.05)) } else { number(&self.heading, t, 0.0).to_radians() }
    }

    fn craft(&self, t: f32) -> Craft {
        const H: f32 = 0.1;
        let mut c = Craft::resting(flown(&self.path, t), self.heading(t));
        c.vel = (flown(&self.path, t + H) - flown(&self.path, t - H)) / (2.0 * H);
        c.turn = between(self.heading(t - H), self.heading(t + H)) / (2.0 * H);
        let flat = c.vel.with_y(0.0).length();
        let going = ((flat - 4.0) / 10.0).clamp(0.0, 1.0);
        c.cruise = going * going * (3.0 - 2.0 * going);
        c.power = number(&self.power, t, 0.6);
        c.burn = number(&self.burn, t, 0.0);
        c.legs = number(&self.legs, t, 1.0 - c.cruise);
        c.bank = (c.turn * (0.05 + 0.03 * flat)).clamp(-1.2, 1.2) + number(&self.roll, t, 0.0).to_radians();
        c.nose = c.vel.y.atan2(flat.max(6.0)) * 0.8 * c.cruise + number(&self.nose, t, 0.0).to_radians();
        c.footing = if c.power < 0.05 && flat < 0.05 { Footing::Ground } else { Footing::Air };
        c
    }
}

impl Robot {
    /// Metres gone by then, turning on the spot counted as a little way, and how fast.
    fn gone(&self, t: f32) -> (f32, f32) {
        let step = 1.0 / 48.0;
        let begins = self.stands[0][0];
        let mut far = 0.0;
        let mut last = along::<5, 4>(&self.stands, begins);
        let mut pace = 0.0;
        for i in 1..=(((t - begins) / step).max(0.0) as usize) {
            let now = along::<5, 4>(&self.stands, begins + i as f32 * step);
            let by = Vec2::new(now[0] - last[0], now[2] - last[2]).length() + (now[3] - last[3]).to_radians().abs() * 0.25;
            far += by;
            pace += (by / step - pace) * 0.3;
            last = now;
        }
        // And what is left of a step, or a foot on the ground would twitch.
        let now = along::<5, 4>(&self.stands, t.max(begins));
        far += Vec2::new(now[0] - last[0], now[2] - last[2]).length() + (now[3] - last[3]).to_radians().abs() * 0.25;
        (far, pace)
    }

    fn acts(&self, t: f32, before: f32) -> Actor {
        let [x, y, z, turned] = along::<5, 4>(&self.stands, t);
        let mut act = Actor::away();
        act.stands = Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turned.to_radians()));
        act.grounded = self.grounded;
        act.off = if self.off.is_empty() { Vec3::ZERO } else { place(&self.off, t) };
        for (part, keys) in &self.bends {
            act.bends[part_called(part)] = place(keys, t);
        }
        let (far, pace) = self.gone(t);
        let much = (pace / 0.35).clamp(0.0, 1.0);
        let (now, then) = (along::<5, 4>(&self.stands, t), along::<5, 4>(&self.stands, t - 0.1));
        let way = act.stands.rotation.inverse() * Vec3::new(now[0] - then[0], 0.0, now[2] - then[2]);
        let way = way.normalize_or(Vec3::ZERO);
        let reach = self.stride * way.length();
        for (i, foot) in act.feet.iter_mut().enumerate() {
            let f = (far / self.stride + 0.5 * i as f32).rem_euclid(1.0);
            let (ahead, up) = if f < 0.5 {
                (reach * (0.25 - f), 0.0)
            } else {
                let g = (f - 0.5) * 2.0;
                (reach * (-0.25 + 0.5 * g * g * (3.0 - 2.0 * g)), (g * std::f32::consts::PI).sin())
            };
            *foot = ((way * ahead + Vec3::Y * 0.10 * up) * much, up * 0.25 * much);
        }
        let round = far / self.stride * std::f32::consts::TAU;
        act.off += Vec3::new((round + 0.6).sin() * 0.035, -0.045 + 0.03 * (2.0 * round).cos(), 0.0) * much;
        let swings = way.dot(Vec3::NEG_Z) * much * (0.5 + 0.5 * pace).min(1.5);
        act.bends[9].x += round.cos() * 0.42 * swings;
        act.bends[12].x -= round.cos() * 0.42 * swings;
        act.bends[1] += Vec3::new(-0.05 * swings, round.cos() * 0.10 * swings, round.sin() * 0.03 * much);
        for (i, keys) in [&self.left, &self.right].into_iter().enumerate() {
            act.reach[i] = (!keys.is_empty()).then(|| along::<5, 4>(keys, t)).map(|[x, y, z, much]| (Vec3::new(x, y, z), much));
        }
        act.looks = (!self.looks.is_empty()).then(|| along::<5, 4>(&self.looks, t)).map(|[x, y, z, much]| (Vec3::new(x, y, z), much));
        act.fire = number(&self.fire, t, 1.0);
        for (part, keys) in &self.free {
            if t >= keys[0][0] && t < keys[keys.len() - 1][0] {
                let [x, y, z, a, b, c] = along::<7, 6>(keys, t);
                act.free.push((part_called(part), Transform::from_xyz(x, y, z).with_rotation(Quat::from_scaled_axis(Vec3::new(a, b, c)))));
            }
        }
        act.lose = self.lose.iter().filter(|l| l.0 > before && l.0 <= t).map(|l| (part_called(&l.1), l.2.into())).collect();
        act.mends = self.mends.iter().any(|m| (*m..*m + 0.5).contains(&t));
        act
    }
}

fn part_called(name: &str) -> usize {
    crate::world::robots::part(name).unwrap_or_else(|| panic!("a robot has no {name}"))
}

/// Where the mermaid and the first of the dolphins are: they go where they like, so a shot can only follow.
static FOUND: Mutex<[Vec3; 2]> = Mutex::new([Vec3::ZERO; 2]);

impl Shot {
    /// The thing something is counted from.
    fn on(&self, what: &Option<String>, t: f32) -> Transform {
        match what.as_deref() {
            None => Transform::IDENTITY,
            Some("ship") => self.ship.as_ref().map(|f| f.craft(t)).map_or(Transform::IDENTITY, |c| Transform::from_translation(c.pos).with_rotation(c.way())),
            Some("ship!") => self.ship.as_ref().map(|f| f.craft(t)).map_or(Transform::IDENTITY, |c| Transform::from_translation(c.pos).with_rotation(c.attitude())),
            Some("mermaid") => Transform::from_translation(FOUND.lock().unwrap()[0]),
            Some("pod") => Transform::from_translation(FOUND.lock().unwrap()[1]),
            Some("wolf") => self.prowls.iter().rfind(|p| p.from <= t).or(self.prowls.first()).map_or(Transform::IDENTITY, |p| {
                let (at, faces) = p.now(t);
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(faces))
            }),
            Some(name) => {
                let robot = name.strip_prefix("robot").and_then(|n| self.robots.get(n.parse::<usize>().ok()?)).unwrap_or_else(|| panic!("{}: no {name}", self.name));
                let [x, y, z, turned] = along::<5, 4>(&robot.stands, t);
                Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turned.to_radians()))
            }
        }
    }

    fn eye(&self, t: f32) -> Vec3 {
        self.on(&self.eye_on, t).transform_point(place(&self.eye, t))
    }

    fn at(&self, t: f32) -> Vec3 {
        self.on(&self.at_on, t).transform_point(place(&self.at, t))
    }
}

impl Prowl {
    fn now(&self, t: f32) -> (Vec3, f32) {
        let at = place(&self.path, t);
        let faces = if self.faces.is_empty() {
            let mut way = place(&self.path, t + 0.1) - place(&self.path, t - 0.1);
            if way.length() < 1e-3 {
                let last = self.path.len() - 1;
                way = place(&self.path, self.path[last][0]) - place(&self.path, self.path[last][0] - 0.2);
            }
            facing(way)
        } else {
            number(&self.faces, t, 0.0).to_radians()
        };
        (at, faces)
    }

    fn call(&self, t: f32) -> Call {
        let (at, faces) = self.now(t);
        let begins = self.path[0][0];
        let mut far = 0.0;
        for i in 0..((t - begins).max(0.0) * 48.0) as usize {
            let (a, b) = (begins + i as f32 / 48.0, begins + (i + 1) as f32 / 48.0);
            far += place(&self.path, a).with_y(0.0).distance(place(&self.path, b).with_y(0.0));
        }
        let share = match self.gait.as_str() {
            _ if !self.rounds.is_empty() => number(&self.rounds, t, 0.0),
            "stalk" => far / 0.78,
            "four" => far / 2.88,
            _ => t / 4.0,
        };
        Call { at: at.into(), faces: faces.to_degrees(), gait: self.gait.clone(), share: share.rem_euclid(1.0), lifted: number(&self.lifted, t, 0.0), flees: false }
    }
}

#[derive(Resource)]
struct Set {
    reel: Reel,
    folder: String,
    every: usize,
    shot: usize,
    /// Pictures since the shot began; below 0 the world is only settling.
    frame: i32,
    begun: bool,
    asked: usize,
    /// Pictures in a row that lacked nothing.
    whole: u32,
    waited: u32,
    /// Seconds since the shot began to settle, and what has been heard in them.
    heard: f64,
    said: Vec<(f64, ToUi)>,
    recordings: Vec<std::thread::JoinHandle<()>>,
    /// One tick to a picture that is kept, for a quick look.
    skips: bool,
}

impl Set {
    fn second(&self) -> f32 {
        self.frame as f32 / self.reel.rate
    }
}

static UNMADE: AtomicUsize = AtomicUsize::new(0);

fn count_unmade(cache: Res<PipelineCache>) {
    let making = cache.pipelines().filter(|p| matches!(p.state, CachedPipelineState::Queued | CachedPipelineState::Creating(_)));
    UNMADE.store(making.count() + cache.waiting_pipelines().count(), Relaxed);
}

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        let path = std::env::var("MINDTIDE_REEL").expect("MINDTIDE_REEL names a file");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}"));
        let mut reel: Reel = serde_json::from_str(&text).unwrap_or_else(|why| panic!("{path}: {why}"));
        if let Ok(only) = std::env::var("MINDTIDE_ONLY") {
            reel.shots.retain(|s| only.split(',').any(|o| o == s.name));
        }
        for shot in &mut reel.shots {
            assert!(!shot.eye.is_empty() && !shot.at.is_empty() && !shot.hour.is_empty(), "{}: needs eye, at and hour", shot.name);
            shot.asks.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let folder = std::env::var("MINDTIDE_SHOTS").expect("MINDTIDE_SHOTS names a folder");
        std::fs::create_dir_all(&folder).expect("the folder for the pictures");
        let every = std::env::var("MINDTIDE_EVERY").ok().and_then(|e| e.parse().ok()).unwrap_or(1).max(1);
        let skips = every > 1 && std::env::var_os("MINDTIDE_SKIP").is_some();
        let wanted = reel.shots.iter().map(|s| s.robots.len()).max().unwrap_or(0);
        app.add_systems(Startup, move |mut stage: ResMut<Stage>, mut time: ResMut<Time<Virtual>>| {
            stage.wanted = wanted;
            stage.actors = vec![Actor::away(); wanted];
            time.set_max_delta(Duration::from_secs(4));
        });
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / reel.rate)))
            .insert_resource(Set { reel, folder, every, shot: 0, frame: 0, begun: false, asked: 0, whole: 0, waited: 0, heard: 0.0, said: vec![], recordings: vec![], skips })
            .add_systems(First, direct.before(bevy::time::TimeSystems).run_if(in_state(AppState::Playing)))
            .add_systems(Update, (furnish, stand.before(CameraSystems), look.after(CameraSystems).before(crate::world::water::wet_eye), write_titles).run_if(in_state(AppState::Playing)))
            .add_systems(Last, (listen, take).run_if(in_state(AppState::Playing)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_unmade.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Next picture: which one it is, and what happens in it. The world stands still while something cannot be drawn yet.
fn direct(
    (mut set, mut clock, mut stage, mut wolf, mut open): (ResMut<Set>, ResMut<TimeUpdateStrategy>, ResMut<Stage>, ResMut<Called>, ResMut<Portals>),
    (mut ask, mut ui, mut exit): (MessageWriter<ToGame>, MessageWriter<ToUi>, MessageWriter<AppExit>),
    (mut splashes, mut bursts, mut dusts): (MessageWriter<Splash>, MessageWriter<Burst>, MessageWriter<Dust>),
    behind: Res<Behind>,
    coming: Query<(), With<Screenshot>>,
    (mut mermaid, mut pod, mut jellies): (ResMut<MermaidAt>, ResMut<PodAt>, ResMut<crate::world::jellies::Afloat>),
) {
    let set = &mut *set;
    *FOUND.lock().unwrap() = [mermaid.at, pod.at];
    let Some(shot) = set.reel.shots.get(set.shot) else {
        // Pictures on their way would be lost.
        if coming.is_empty() {
            for recording in set.recordings.drain(..) {
                recording.join().expect("a recording");
            }
            exit.write(AppExit::Success);
        }
        return;
    };
    let rate = set.reel.rate;
    let mut ticks = 1;
    if !set.begun {
        set.begun = true;
        set.asked = 0;
        (set.whole, set.waited) = (0, 0);
        set.heard = 0.0;
        set.frame = -(shot.settle * rate).ceil() as i32;
        ask.write(ToGame::Weather { kind: shot.weather });
        let begins = set.second();
        let shot = &set.reel.shots[set.shot];
        ask.write(ToGame::Teleport { pos: shot.eye(begins).into(), target: shot.at(begins).into(), walk: false });
        ask.write(ToGame::Clock { hour: Some(shot.hour[0][1].rem_euclid(24.0)), minutes: Some(0.0), day: Some(shot.day) });
        wolf.0 = None;
        (mermaid.now, pod.now) = (shot.calls.iter().any(|c| c == "mermaid"), shot.calls.iter().any(|c| c == "pod"));
        info!("shot {}", shot.name);
    } else {
        let lacking = UNMADE.load(Relaxed) > 0 || behind.0;
        set.whole = if lacking { 0 } else { set.whole + 1 };
        let last = -(rate as i32 / 2).max(1);
        // Half a second before it begins all must be there; later on, at least nothing that is still to be made.
        let wanted = if set.frame == last { 12 } else { 1 };
        if set.frame >= last && set.whole < wanted && set.waited < 600 {
            set.waited += 1;
            *clock = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
            std::thread::sleep(Duration::from_millis(10));
            return;
        }
        if set.frame.rem_euclid(24) == 0 {
            info!("{} {} of {}, waited {} times, {} still to be made", shot.name, set.frame, (shot.seconds * rate).round(), set.waited, UNMADE.load(Relaxed));
        }
        if set.waited >= 600 {
            warn_once!("{}: something is still missing, going on without", shot.name);
        }
        // Nobody sees it settle: larger steps will do.
        if set.frame < last {
            ticks = (rate as i32 / 10).max(1).min(last - set.frame);
        } else if set.skips && set.frame >= 0 {
            ticks = set.every as i32;
        }
        set.frame += ticks;
    }
    let shot = &set.reel.shots[set.shot];
    let long = ticks as f32 / rate;
    set.heard += long as f64;
    let now = set.frame as f32 / rate;
    let before = now - long;
    *clock = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(long * number(&shot.pace, now, 1.0).max(0.001)));
    while let Some((_, what)) = shot.asks.get(set.asked).filter(|a| a.0 <= now) {
        ask.write(what.clone());
        set.asked += 1;
    }
    jellies.1 = shot.jellies.map(|[x, z, wide, begins]| [x, z, wide, begins + now]);
    let two = shot.portals.iter().rfind(|p| p.0 <= now).and_then(|p| p.1);
    let two = two.map_or([None; 2], |two| two.map(|[at, out]| Some(Portal::on(at.into(), out.into(), Vec3::X))));
    if open.0 != two {
        open.0 = two;
    }
    let mut call = shot.wolf.iter().rfind(|w| w.0 <= now).and_then(|w| w.1.clone());
    if let Some(prowl) = shot.prowls.iter().rfind(|p| (p.from..p.to).contains(&now)) {
        call = Some(prowl.call(now));
    }
    if wolf.0 != call {
        wolf.0 = call;
    }
    if shot.hour.len() > 1 {
        ask.write(ToGame::Clock { hour: Some(number(&shot.hour, now, 19.0).rem_euclid(24.0)), minutes: None, day: Some(shot.day + (number(&shot.hour, now, 19.0) / 24.0).floor() as i32) });
    }
    stage.beacon = (!shot.beacon.is_empty()).then(|| number(&shot.beacon, now, 0.0).to_radians());
    stage.ship = shot.ship.as_ref().map(|f| f.craft(now));
    let eye = shot.eye(now);
    for i in 0..stage.wanted {
        stage.actors[i] = shot.robots.get(i).map_or_else(Actor::away, |r| r.acts(now, before));
        if let Some(robot) = shot.robots.get(i)
            && robot.steps > 0.0
        {
            let round = |t: f32| (robot.gone(t).0 / robot.stride * 2.0 + 0.02).floor();
            if round(now) > round(before) {
                let off = stage.actors[i].stands.translation - eye;
                let gain = robot.steps / (1.0 + (off.length() / 7.0).powi(2));
                ui.write(ToUi::Sound { what: "step_wood", gain, way: off.normalize_or(Vec3::NEG_Y).to_array() });
                ui.write(ToUi::Sound { what: "rung", gain: gain * 0.35, way: off.normalize_or(Vec3::NEG_Y).to_array() });
            }
        }
    }
    let due = |k: &&[f32; 5]| k[0] > before && k[0] <= now;
    for &[_, x, y, z, strength] in shot.splashes.iter().filter(due) {
        splashes.write(Splash { at: Vec3::new(x, y, z), strength });
    }
    for &[_, x, y, z, many] in shot.sparks.iter().filter(due) {
        bursts.write(Burst { at: Vec3::new(x, y, z), sparks: many as u32 });
    }
    for &[_, x, y, z, wide] in shot.dust.iter().filter(due) {
        dusts.write(Dust { at: Vec3::new(x, y, z), push: Vec3::Y * 0.4, wide, puffs: 6 });
    }
    for (_, what, gain, from) in shot.cues.iter().filter(|c| c.0 > before && c.0 <= now) {
        let way = from.map_or(Vec3::ZERO, |f| Vec3::from(f) - eye).normalize_or(Vec3::NEG_Y);
        // Names live as long as the program; there are few of them.
        ui.write(ToUi::Sound { what: what.clone().leak(), gain: *gain, way: way.to_array() });
    }
    if set.frame >= (shot.seconds * rate).round() as i32 {
        #[cfg(not(feature = "autotest"))]
        {
            let (said, from, seconds) = (std::mem::take(&mut set.said), shot.settle.max(1.0 / rate) as f64, shot.seconds);
            let file = format!("{}/{}.f32", set.folder, shot.name);
            set.recordings.push(std::thread::spawn(move || {
                let sound = crate::ui::sound::record(said, from, seconds);
                std::fs::write(file, sound.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>()).expect("the sound of a shot");
            }));
        }
        set.said.clear();
        set.shot += 1;
        set.begun = false;
    }
}

fn listen(mut set: ResMut<Set>, mut events: MessageReader<ToUi>) {
    let at = set.heard;
    for event in events.read() {
        if set.begun && matches!(event, ToUi::Ways(_) | ToUi::Sound { .. } | ToUi::Foot { .. } | ToUi::Air { .. } | ToUi::Hum { .. } | ToUi::Songs { .. } | ToUi::Splash { .. } | ToUi::Happens { .. } | ToUi::Knock { .. } | ToUi::Engine { .. }) {
            set.said.push((at, event.clone()));
        }
    }
}

/// Whoever plays is where the camera is, so that land, sound and small things are there too.
fn stand(set: Res<Set>, player: Single<(&mut Motion, &mut MoveMode)>) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let (mut motion, mut mode) = player.into_inner();
    *motion = Motion::standing_at(shot.eye(set.second()) - Vec3::Y * EYE_HEIGHT);
    *mode = MoveMode::Fly;
}

fn look(
    mut commands: Commands,
    set: Res<Set>,
    camera: Single<(Entity, &mut Transform, &mut Projection, Option<&mut ColorGrading>, Option<&mut Vignette>, Option<&mut DepthOfField>), With<PlayerCamera>>,
) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let t = set.second();
    let (camera, mut transform, mut projection, grading, corners, focus) = camera.into_inner();
    *transform = Transform::from_translation(shot.eye(t)).looking_at(shot.at(t), Vec3::Y);
    let much = number(&shot.shake, t, 0.0).to_radians();
    if much > 0.0 {
        // Three slow waves to an axis that never meet twice the same way.
        let wave = |own: f32| ((t * 7.3 + own).sin() + 0.7 * (t * 12.1 + own * 2.3).sin() + 0.45 * (t * 23.7 + own * 3.1).sin()) / 2.15;
        transform.rotate_local(Quat::from_euler(EulerRot::YXZ, wave(0.3) * much, wave(4.1) * much, wave(8.7) * much * 0.6));
    }
    transform.rotate_local_z(number(&shot.roll, t, 0.0).to_radians());
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = number(&shot.fov, t, 50.0).to_radians();
    }
    if let Some(mut grading) = grading {
        grading.global.exposure = number(&shot.exposure, t, 0.0);
        grading.global.post_saturation = number(&shot.colour, t, 1.0);
        grading.global.temperature = number(&shot.warmth, t, 0.0);
    }
    let dark = number(&shot.corners, t, 0.0);
    match corners {
        Some(mut c) if dark > 0.0 => c.intensity = dark,
        Some(_) => _ = commands.entity(camera).remove::<Vignette>(),
        None if dark > 0.0 => _ = commands.entity(camera).insert(Vignette { intensity: dark, radius: 0.85, smoothness: 1.4, ..default() }),
        None => {}
    }
    let sharp = (!shot.focus.is_empty()).then(|| along::<3, 2>(&shot.focus, t));
    match (focus, sharp) {
        (Some(mut f), Some([far, stop])) => (f.focal_distance, f.aperture_f_stops) = (far, stop),
        (Some(_), None) => _ = commands.entity(camera).remove::<DepthOfField>(),
        (None, Some([far, stop])) => {
            _ = commands.entity(camera).insert(DepthOfField { mode: DepthOfFieldMode::Gaussian, focal_distance: far, aperture_f_stops: stop, max_circle_of_confusion_diameter: 48.0, max_depth: 300.0, ..default() });
        }
        (None, None) => {}
    }
}

/// What a film brings along, by the number of its shot.
#[derive(Component)]
struct Brought(usize);

#[derive(Component)]
struct BroughtLamp(usize);

#[derive(Component)]
struct BroughtProp(usize);

/// Lamps and things of this shot: brought when it begins, and gone when the next does.
fn furnish(
    mut commands: Commands,
    set: Res<Set>,
    old: Query<(Entity, &Brought)>,
    mut lamps: Query<(&BroughtLamp, &mut Transform, &mut PointLight), Without<BroughtProp>>,
    mut props: Query<(&BroughtProp, &mut Transform), Without<BroughtLamp>>,
    assets: Res<AssetServer>,
    mut here: Local<Option<usize>>,
) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let t = set.second();
    if *here != Some(set.shot) {
        *here = Some(set.shot);
        for (entity, _) in old.iter().filter(|(_, b)| b.0 != set.shot) {
            commands.entity(entity).despawn();
        }
        for (i, lamp) in shot.lamps.iter().enumerate() {
            let light = PointLight { color: Color::linear_rgb(lamp.colour[0], lamp.colour[1], lamp.colour[2]), intensity: 0.0, range: lamp.range, radius: 0.1, shadow_maps_enabled: lamp.shadows, ..default() };
            commands.spawn((Brought(set.shot), BroughtLamp(i), light, Transform::from_translation(place(&lamp.at, t))));
        }
        for (i, prop) in shot.props.iter().enumerate() {
            crate::world::props::bring(&mut commands, &assets, &prop.model, (Brought(set.shot), BroughtProp(i)));
        }
        return;
    }
    for (which, mut at, mut light) in &mut lamps {
        let Some(lamp) = shot.lamps.get(which.0) else { continue };
        at.translation = place(&lamp.at, t);
        light.intensity = number(&lamp.lumens, t, 0.0);
    }
    for (which, mut at) in &mut props {
        let Some(prop) = shot.props.get(which.0) else { continue };
        let [x, y, z, turn, tip, roll, large] = along::<8, 7>(&prop.place, t);
        let own = Transform::from_xyz(x, y, z).with_rotation(Quat::from_euler(EulerRot::YXZ, turn.to_radians(), tip.to_radians(), roll.to_radians())).with_scale(Vec3::splat(large.max(1e-4)));
        *at = shot.on(&prop.on, t) * own;
    }
}

#[derive(Component)]
struct Overlay;

/// Everything flat: bars, words, and the sheet that hides it all.
fn write_titles(mut commands: Commands, set: Res<Set>, old: Query<Entity, With<Overlay>>, assets: Res<AssetServer>, mut fonts: Local<HashMap<String, Handle<Font>>>) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let t = set.second().max(0.0);
    let size = crate::world::offscreen::size().as_vec2();
    let sheet = |z: i32, colour: Color, node: Node| (Overlay, node, BackgroundColor(colour), GlobalZIndex(z));
    let whole = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    for title in &shot.titles {
        let font = fonts.entry(title.font.clone()).or_insert_with(|| assets.load(title.font.clone())).clone();
        if !(title.from..title.to).contains(&t) {
            continue;
        }
        let soft = title.soft.max(1e-3);
        let seen = ((t - title.from) / soft).min((title.to - t) / soft).clamp(0.0, 1.0);
        let [r, g, b, a] = title.colour;
        let large = title.size * size.y * (1.0 + title.grows * (t - title.from) / (title.to - title.from));
        let node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), left: percent((title.at[0] - 0.5) * 100.0), top: percent((title.at[1] - 0.5) * 100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
        commands.spawn((Overlay, node, GlobalZIndex(9002))).with_child((
            Text::new(title.text.clone()),
            TextFont { font: FontSource::Handle(font), font_size: FontSize::Px(large), weight: FontWeight(title.weight), ..default() },
            LetterSpacing::Px(title.spaced * large),
            TextColor(Color::srgba(r, g, b, a * seen)),
            TextLayout::justify(Justify::Center),
        ));
    }
    let bars = number(&shot.bars, t, 0.0) * 0.5 * (1.0 - size.x / 2.39 / size.y).max(0.0) * 100.0;
    if bars > 0.0 {
        for top in [true, false] {
            let node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(bars), top: if top { percent(0) } else { auto() }, bottom: if top { auto() } else { percent(0) }, ..default() };
            commands.spawn(sheet(9001, Color::BLACK, node));
        }
    }
    let dark = number(&shot.fade, t, 0.0).clamp(0.0, 1.0);
    if dark > 0.0 {
        let [r, g, b] = shot.fade_to;
        commands.spawn(sheet(9000, Color::srgba(r, g, b, dark), whole()));
    }
}

fn take(mut commands: Commands, set: Res<Set>, clock: Res<TimeUpdateStrategy>, picture: Option<Res<Picture>>) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun && set.frame >= 0) else { return };
    if set.frame as usize % set.every != 0 || matches!(*clock, TimeUpdateStrategy::ManualDuration(Duration::ZERO)) {
        return;
    }
    let shoot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
    commands.spawn(shoot).observe(save_to_disk(format!("{}/{}-{:04}.png", set.folder, shot.name, set.frame)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_through_every_key_and_stays_at_its_ends() {
        let keys = [[0.0, 1.0], [2.0, 5.0], [3.0, -4.0]];
        for [t, there] in keys {
            assert!((number(&keys, t, 0.0) - there).abs() < 1e-4);
        }
        assert_eq!(number(&keys, -9.0, 0.0), 1.0);
        assert_eq!(number(&keys, 9.0, 0.0), -4.0);
        assert_eq!(number(&[], 1.0, 50.0), 50.0);
        // What stands between two keys stands.
        let keys = [[0.0, 0.0], [1.0, 1.0], [2.0, 1.0], [3.0, 7.0]];
        assert!((0..=10).all(|i| (number(&keys, 1.0 + i as f32 * 0.1, 0.0) - 1.0).abs() < 1e-4));
    }

    #[test]
    fn what_flies_does_not_stop_on_its_way() {
        let keys: Vec<[f32; 4]> = (0..6).map(|i| [i as f32, 10.0 * i as f32, 3.0, 0.0]).collect();
        for i in 0..50 {
            let t = i as f32 * 0.1;
            assert!((flown(&keys, t).x - 10.0 * t).abs() < 1e-2);
        }
        let ship = Flight { path: keys, heading: vec![], power: vec![], burn: vec![], legs: vec![], roll: vec![], nose: vec![] };
        let craft = ship.craft(2.0);
        assert!((craft.fore() - Vec3::X).length() < 1e-3 && craft.bank.abs() < 1e-3 && craft.cruise > 0.6);
    }

    #[test]
    fn a_foot_on_the_ground_stays_where_it_is() {
        let robot: Robot = serde_json::from_str(r#"{ "stands": [[0, 0, 0, 0, 0], [10, 0, 0, -10, 0]] }"#).unwrap();
        let mut last: Option<Vec3> = None;
        let mut rests = 0;
        for i in 0..60 {
            let act = robot.acts(5.0 + i as f32 / 24.0, 0.0);
            let (step, toes) = act.feet[0];
            let foot = act.stands.transform_point(step);
            if toes < 1e-3 && last.is_some_and(|l| l.distance(foot) < 0.02) {
                rests += 1;
            }
            last = Some(foot);
        }
        assert!(rests > 18, "{rests}");
    }
}
