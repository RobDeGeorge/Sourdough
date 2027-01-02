//! A flight round a large land, for measuring: `?survey=60` in the address, or
//! `MINDTIDE_SURVEY=60` outside the browser, is metres a second. It says how
//! long frames took and how often the land was not ready in time. `high` is
//! metres above the ground or the sea. It is over after a round, or a minute.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use avian3d::prelude::*;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};

use super::origin::Origin;
use super::tiles::{Behind, CEILING};
use crate::area::CurrentArea;
use crate::player::motion::Motion;
use crate::player::{IntentSystems, MoveMode, PlayerIntent};

/// Round the middle, as a share of half the land: along the coast, back over the hills.
const ROUND: [Vec2; 6] = [Vec2::new(0.8, -0.1), Vec2::new(0.8, 0.7), Vec2::new(0.0, 0.8), Vec2::new(-0.8, 0.7), Vec2::new(-0.8, -0.1), Vec2::new(0.0, 0.0)];
/// Seconds to let everything come before the clock starts.
const WAIT: f32 = 8.0;
/// Seconds of flying that are measured, at most.
const LONG: f32 = 60.0;

#[derive(Resource)]
struct Survey {
    /// Seconds: `long` in the address, or MINDTIDE_LONG.
    long: f32,
    speed: f32,
    high: f32,
    leg: usize,
    waited: f32,
    frames: Vec<f32>,
    behind: f32,
    /// How many pictures had bare plots so far, and the second of the first and the last of them.
    bare: (u32, f32, f32),
    ground: f32,
    /// Where it stood still for a moment.
    stops: Vec<Stop>,
    over: bool,
    /// On foot along these places instead, and how long towards the one of now.
    feet: Vec<Vec2>,
    since: f32,
    stuck: usize,
}

/// The places of a walk in tests/routes or tests/looks, up to where it begins again elsewhere.
/// MINDTIDE_ROUTE names the file, outside the browser only.
#[cfg(not(target_arch = "wasm32"))]
fn route() -> Vec<Vec2> {
    let read = || -> Option<Vec<Vec2>> {
        let file = std::fs::read_to_string(std::env::var("MINDTIDE_ROUTE").ok()?).ok()?;
        let route: serde_json::Value = serde_json::from_str(&file).ok()?;
        let number = |v: &serde_json::Value, k: usize| Some(v.get(k)?.as_f64()? as f32);
        let legs = route.get("legs")?.as_array()?;
        let from = legs.first()?.get("from")?;
        let mut feet = vec![Vec2::new(number(from, 0)?, number(from, 2)?)];
        for (k, leg) in legs.iter().enumerate() {
            let Some(to) = leg.get("to").filter(|_| k == 0 || leg.get("from").is_none()) else { break };
            feet.push(Vec2::new(number(to, 0)?, number(to, 1)?));
        }
        Some(feet)
    };
    read().unwrap_or_default()
}

pub struct SurveyPlugin;

/// `name` from the address of the page, or MINDTIDE_NAME.
pub fn asked(name: &str) -> Option<f32> {
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
        .and_then(|q| q.get(name));
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::env::var(format!("MINDTIDE_{}", name.to_uppercase())).ok();
    text?.parse().ok()
}

/// A frame that came late.
struct Stop {
    took: f32,
    news: bool,
    words: String,
}

/// Seconds.
const LATE: f32 = 0.0334;
/// What is slower than this is remembered with what was done in it, so that the slowest hundredth can be told.
const NOTED: f32 = 0.014;

impl Plugin for SurveyPlugin {
    fn build(&self, app: &mut App) {
        let Some(speed) = asked("survey").filter(|s| (1.0..=500.0).contains(s)) else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let feet = route();
        #[cfg(target_arch = "wasm32")]
        let feet = vec![];
        app.insert_resource(Survey { speed, long: asked("long").unwrap_or(LONG), high: asked("high").unwrap_or(90.0).clamp(2.0, CEILING), leg: 0, waited: 0.0, frames: vec![], behind: 0.0, bare: (0, 0.0, 0.0), ground: 0.0, stops: vec![], over: false, feet, since: 0.0, stuck: 0 })
            .add_systems(PreUpdate, steer.after(IntentSystems).in_set(crate::state::Playing))
            .add_systems(Last, count_new);
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var("MINDTIDE_FILM").is_ok() {
            app.init_resource::<Film>().add_systems(Last, film.in_set(crate::state::Playing));
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_ways.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Pictures in which a plot that should have trees had none at all, and how near the nearest was.
static BARE: Mutex<(u32, f32)> = Mutex::new((0, f32::MAX));

pub fn bare(away: f32) {
    if let Ok(mut b) = BARE.lock() {
        *b = (b.0 + 1, b.1.min(away));
    }
}

/// Finer shapes of trees that came when one was past the line for them already: how many metres past, for each.
static LATE_TREES: Mutex<Vec<f32>> = Mutex::new(Vec::new());

pub fn late(metres: f32) {
    if let Ok(mut all) = LATE_TREES.lock()
        && all.len() < 100_000
    {
        all.push(metres);
    }
}

/// Pictures along the way, kept until the end so that writing them holds nothing up.
/// MINDTIDE_FILM names the folder, MINDTIDE_FROM the second at which it begins. MINDTIDE_APART: so many
/// frames from one picture to the next. MINDTIDE_LATE: only while the land is behind.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource, Default)]
struct Film {
    asked: usize,
    frame: usize,
    taken: Vec<(usize, Image)>,
    written: bool,
}

#[cfg(not(target_arch = "wasm32"))]
const FILMED: usize = 48;

#[cfg(not(target_arch = "wasm32"))]
fn film(mut commands: Commands, mut film: ResMut<Film>, flight: Res<Survey>, picture: Option<Res<super::offscreen::Picture>>, behind: Res<Behind>, mut from: Local<Option<f32>>, mut passed: Local<f32>, time: Res<Time<Real>>) {
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
    use std::io::Write;
    if flight.waited < WAIT || film.written {
        return;
    }
    *passed += time.delta_secs();
    let from = *from.get_or_insert_with(|| asked("from").unwrap_or(20.0));
    // What was asked for still has to be written when nothing is late any more.
    let over = film.asked == FILMED;
    if *passed < from || !over && !behind.0 && asked("late").is_some() {
        return;
    }
    film.frame += 1;
    if !over && film.frame.is_multiple_of(asked("apart").map_or(5, |n| n.max(1.0) as usize)) {
        let number = film.asked;
        film.asked += 1;
        let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
        commands.spawn(shot).observe(move |shot: On<ScreenshotCaptured>, mut film: ResMut<Film>| film.taken.push((number, shot.image.clone())));
    } else if film.taken.len() == FILMED {
        film.written = true;
        let folder = std::env::var("MINDTIDE_FILM").unwrap_or_default();
        for (number, image) in std::mem::take(&mut film.taken) {
            let Some(data) = &image.data else { continue };
            let mut out = format!("P6 {} {} 255\n", image.width(), image.height()).into_bytes();
            out.extend(data.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
            if let Err(why) = std::fs::File::create(format!("{folder}/{number:02}.ppm")).and_then(|mut f| f.write_all(&out)) {
                error!("the film: {why}");
            }
        }
    }
}

/// The longest that each part of the work took in one frame, and in all.
static LONGEST: Mutex<Vec<(&'static str, f32, f32)>> = Mutex::new(vec![]);
/// The same for the frame that is under way, whichever thread did it.
static THIS: Mutex<Vec<(&'static str, f32)>> = Mutex::new(vec![]);

/// Times what follows, until it is dropped. Costs next to nothing.
pub struct Watch(&'static str, Instant);

pub fn watch(what: &'static str) -> Watch {
    Watch(what, Instant::now())
}

impl Drop for Watch {
    fn drop(&mut self) {
        let took = self.1.elapsed().as_secs_f32() * 1000.0;
        #[cfg(not(target_arch = "wasm32"))]
        crate::telemetry::took(self.0, took);
        if let Ok(mut now) = THIS.lock() {
            match now.iter_mut().find(|n| n.0 == self.0) {
                Some(n) => n.1 += took,
                None => now.push((self.0, took)),
            }
        }
        let Ok(mut all) = LONGEST.lock() else { return };
        match all.iter_mut().find(|l| l.0 == self.0) {
            Some(l) => (l.1, l.2) = (l.1.max(took), l.2 + took),
            None => all.push((self.0, took, took)),
        }
    }
}

/// Ways of drawing the card has been taught so far, and shapes it has been sent, with their points.
static WAYS: AtomicUsize = AtomicUsize::new(0);
static SHAPES: AtomicUsize = AtomicUsize::new(0);
static POINTS: AtomicUsize = AtomicUsize::new(0);

fn count_ways(cache: Res<PipelineCache>) {
    WAYS.store(cache.pipelines().count(), Relaxed);
}

fn count_new(mut news: MessageReader<AssetEvent<Mesh>>, meshes: Res<Assets<Mesh>>) {
    for new in news.read() {
        if let AssetEvent::Added { id } = new {
            SHAPES.fetch_add(1, Relaxed);
            POINTS.fetch_add(meshes.get(*id).and_then(|m| m.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()).map_or(0, |at| at.len()), Relaxed);
        }
    }
}

fn steer(
    time: Res<Time<Real>>,
    area: Res<CurrentArea>,
    behind: Res<Behind>,
    space: SpatialQuery,
    origin: Res<Origin>,
    mut flight: ResMut<Survey>,
    mut intent: ResMut<PlayerIntent>,
    mut player: Single<(Entity, &mut Motion, &mut MoveMode)>,
    mut before: Local<[usize; 3]>,
    #[cfg(not(target_arch = "wasm32"))] mut exit: MessageWriter<AppExit>,
) {
    if flight.over {
        return;
    }
    let (me, motion, mode) = &mut *player;
    let walking = !flight.feet.is_empty();
    **mode = if walking && flight.waited > WAIT * 0.5 { MoveMode::Walk } else { MoveMode::Fly };
    let dt = time.delta_secs();
    // Over the ground, and not over the boughs that are solid just now.
    let filter = SpatialQueryFilter::from_excluded_entities([*me]).with_mask(!crate::player::motion::BOUGH);
    if let Some(hit) = space.cast_ray(motion.pos.with_y(CEILING), Dir3::NEG_Y, CEILING, true, &filter) {
        flight.ground = CEILING - hit.distance;
    } else {
        flight.ground = 0.0;
    }
    let high = flight.ground.max(0.0) + flight.high;
    if flight.waited < WAIT {
        if flight.waited == 0.0 {
            motion.pos.y = high;
            if let Some(first) = flight.feet.first() {
                (motion.pos.x, motion.pos.z) = (first.x, first.y);
            }
        }
        flight.waited += dt;
        intent.travel = Vec3::ZERO;
        return;
    }
    let edges = area.layout.bounds;
    let half = (edges.max_x - edges.min_x) * 0.5;
    let to = if walking { flight.feet[flight.leg.min(flight.feet.len() - 1)] } else { ROUND[flight.leg % ROUND.len()] * half } - origin.0.as_vec2();
    let gap = to - motion.pos.xz();
    flight.since += dt;
    let stuck = walking && flight.since > 10.0;
    if stuck || gap.length() < if walking { 0.8 } else { flight.speed * 0.5 + 4.0 } {
        flight.leg += 1;
        flight.stuck += stuck as usize;
        flight.since = 0.0;
    }
    if flight.leg >= if walking { flight.feet.len() } else { ROUND.len() + 1 } || flight.frames.iter().sum::<f32>() > flight.long * 1000.0 {
        report(&mut flight);
        flight.over = true;
        #[cfg(not(target_arch = "wasm32"))]
        exit.write(AppExit::Success);
        intent.travel = Vec3::ZERO;
        return;
    }
    if flight.frames.is_empty() && let Ok(mut all) = LONGEST.lock() {
        // What was done while everything came does not count.
        all.clear();
        if let Ok(mut b) = BARE.lock() {
            *b = (0, f32::MAX);
        }
        if let Ok(mut late) = LATE_TREES.lock() {
            late.clear();
        }
    }
    let passed: f32 = flight.frames.iter().sum();
    let sent = [&WAYS, &SHAPES, &POINTS].map(|n| n.load(Relaxed));
    let new: Vec<usize> = sent.iter().zip(*before).map(|(now, was)| now.saturating_sub(was)).collect();
    *before = sent;
    let mut did = THIS.lock().map(|mut now| std::mem::take(&mut *now)).unwrap_or_default();
    if dt > NOTED {
        did.retain(|d| d.1 >= 0.5);
        did.sort_by(|a, b| b.1.total_cmp(&a.1));
        let did: Vec<String> = did.iter().map(|(what, took)| format!("{what} {took:.0}")).collect();
        let words = format!("{:.0} ms after {:.1} s at {:.0} {:.0} (new: {} ways, {} shapes, {} points; did: {})", dt * 1000.0, passed / 1000.0, motion.pos.x, motion.pos.z, new[0], new[1], new[2], did.join(" "));
        flight.stops.push(Stop { took: dt, news: new[1] > 0 || new[0] > 0, words });
    }
    flight.frames.push(dt * 1000.0);
    let bare = BARE.lock().map_or(0, |b| b.0);
    if bare != flight.bare.0 {
        let first = if flight.bare.0 == 0 { passed } else { flight.bare.1 };
        flight.bare = (bare, first, passed);
    }
    if behind.0 {
        flight.behind += dt;
    }
    // Up and down with the land, always looking ahead.
    if !walking {
        motion.pos.y += (high - motion.pos.y) * (dt * 3.0).min(1.0);
    }
    intent.look_along(Vec3::new(gap.x, 0.0, gap.y).normalize_or(Vec3::X) - Vec3::Y * 0.08);
    intent.travel = Vec3::Z;
    // MINDTIDE_SURVEY above 5: at a run, for whoever goes on foot.
    intent.sprint = walking && flight.speed > 5.0;
    // Flying is 10.5 metres a second: `FLY_SPEED`.
    intent.pace = if walking { 1.0 } else { flight.speed / 10.5 };
}

fn report(flight: &mut Survey) {
    let mut frames = std::mem::take(&mut flight.frames);
    frames.sort_by(f32::total_cmp);
    let total: f32 = frames.iter().sum();
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    let late = flight.stops.iter().filter(|s| s.took > LATE).count();
    let news = flight.stops.iter().filter(|s| s.took > LATE && s.news).count();
    flight.stops.sort_by(|a, b| b.took.total_cmp(&a.took));
    for (n, stop) in flight.stops.iter().take((frames.len() / 100).min(400)).enumerate() {
        error!("SURVEY SLOW {} {}", n + 1, stop.words);
    }
    let stops: Vec<&str> = flight.stops.iter().filter(|s| s.took > LATE).take(12).map(|s| s.words.as_str()).collect();
    let parts: Vec<String> = LONGEST.lock().map(|all| all.iter().map(|(what, most, sum)| format!("{what} {most:.1} ({:.2} a frame)", sum / frames.len() as f32)).collect()).unwrap_or_default();
    let bare = BARE.lock().map(|b| if b.0 == 0 { "never".to_string() } else { format!("in {} pictures from {:.1} to {:.1} s, the nearest {:.0} m off", b.0, flight.bare.1 / 1000.0, flight.bare.2 / 1000.0, b.1) }).unwrap_or_default();
    if let Ok(mut late) = LATE_TREES.lock().map(|mut all| std::mem::take(&mut *all)) {
        late.sort_by(f32::total_cmp);
        let at = |share: f32| late.get((late.len().saturating_sub(1) as f32 * share) as usize).copied().unwrap_or(0.0);
        error!("SURVEY finer trees that came past their line: {}, half by {:.1} m or less, 9 in 10 by {:.1}, the worst {:.1}", late.len(), at(0.5), at(0.9), at(1.0));
    }
    // An error only so that it is heard wherever the game runs.
    error!(
        "SURVEY {}: mean {:.1} ms, half under {:.1}, 99 in 100 under {:.1}, worst {:.1}; {late} of {} frames over 33 ms, {news} of those with something new to draw; land behind {:.0}% of {:.0} s; plots without their trees {bare}; longest ms: {}; slowest: {}",
        if flight.feet.is_empty() { format!("{} m/s at {} m", flight.speed, flight.high) } else { format!("on foot, {} of {} places, stuck {} times", flight.leg.min(flight.feet.len()), flight.feet.len(), flight.stuck) }, total / frames.len() as f32, at(0.5), at(0.99), at(1.0), frames.len(), flight.behind * 100_000.0 / total, total / 1000.0, parts.join(", "), if stops.is_empty() { "none".into() } else { stops.join(", ") },
    );
}
