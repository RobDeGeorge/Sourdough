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
use crate::state::AppState;

/// Round the middle, as a share of half the land: along the coast, back over the hills.
const ROUND: [Vec2; 6] = [Vec2::new(0.8, -0.1), Vec2::new(0.8, 0.7), Vec2::new(0.0, 0.8), Vec2::new(-0.8, 0.7), Vec2::new(-0.8, -0.1), Vec2::new(0.0, 0.0)];
/// Seconds to let everything come before the clock starts.
const WAIT: f32 = 8.0;
/// Seconds of flying that are measured, at most.
const LONG: f32 = 60.0;

#[derive(Resource)]
struct Survey {
    speed: f32,
    high: f32,
    leg: usize,
    waited: f32,
    frames: Vec<f32>,
    behind: f32,
    ground: f32,
    /// Where it stood still for a moment.
    stops: Vec<String>,
    over: bool,
}

pub struct SurveyPlugin;

/// `name` from the address of the page, or MINDTIDE_NAME.
fn asked(name: &str) -> Option<f32> {
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
        .and_then(|q| q.get(name));
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::env::var(format!("MINDTIDE_{}", name.to_uppercase())).ok();
    text?.parse().ok()
}

impl Plugin for SurveyPlugin {
    fn build(&self, app: &mut App) {
        let Some(speed) = asked("survey").filter(|s| (1.0..=500.0).contains(s)) else { return };
        app.insert_resource(Survey { speed, high: asked("high").unwrap_or(90.0).clamp(2.0, CEILING), leg: 0, waited: 0.0, frames: vec![], behind: 0.0, ground: 0.0, stops: vec![], over: false })
            .add_systems(PreUpdate, steer.after(IntentSystems).run_if(in_state(AppState::Playing)))
            .add_systems(Last, count_new);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_ways.in_set(RenderSystems::Cleanup));
        }
    }
}

/// The longest that each part of the work took in one frame, and in all.
static LONGEST: Mutex<Vec<(&'static str, f32, f32)>> = Mutex::new(vec![]);

/// Times what follows, until it is dropped. Costs next to nothing.
pub struct Watch(&'static str, Instant);

pub fn watch(what: &'static str) -> Watch {
    Watch(what, Instant::now())
}

impl Drop for Watch {
    fn drop(&mut self) {
        let took = self.1.elapsed().as_secs_f32() * 1000.0;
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
    **mode = MoveMode::Fly;
    let dt = time.delta_secs();
    let filter = SpatialQueryFilter::from_excluded_entities([*me]);
    if let Some(hit) = space.cast_ray(motion.pos.with_y(CEILING), Dir3::NEG_Y, CEILING, true, &filter) {
        flight.ground = CEILING - hit.distance;
    } else {
        flight.ground = 0.0;
    }
    let high = flight.ground.max(0.0) + flight.high;
    if flight.waited < WAIT {
        if flight.waited == 0.0 {
            motion.pos.y = high;
        }
        flight.waited += dt;
        intent.travel = Vec3::ZERO;
        return;
    }
    let edges = area.layout.bounds;
    let half = (edges.max_x - edges.min_x) * 0.5;
    let to = ROUND[flight.leg % ROUND.len()] * half - origin.0.as_vec2();
    let gap = to - motion.pos.xz();
    if gap.length() < flight.speed * 0.5 + 4.0 {
        flight.leg += 1;
    }
    if flight.leg > ROUND.len() || flight.frames.iter().sum::<f32>() > LONG * 1000.0 {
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
    }
    let passed: f32 = flight.frames.iter().sum();
    let sent = [&WAYS, &SHAPES, &POINTS].map(|n| n.load(Relaxed));
    let new: Vec<usize> = sent.iter().zip(*before).map(|(now, was)| now.saturating_sub(was)).collect();
    *before = sent;
    if dt > 0.1 {
        flight.stops.push(format!("{:.0} ms after {:.1} s at {:.0} {:.0} (new: {} ways, {} shapes, {} points)", dt * 1000.0, passed / 1000.0, motion.pos.x, motion.pos.z, new[0], new[1], new[2]));
    }
    flight.frames.push(dt * 1000.0);
    if behind.0 {
        flight.behind += dt;
    }
    // Up and down with the land, always looking ahead.
    motion.pos.y += (high - motion.pos.y) * (dt * 3.0).min(1.0);
    intent.look_along(Vec3::new(gap.x, 0.0, gap.y).normalize_or(Vec3::X) - Vec3::Y * 0.08);
    intent.travel = Vec3::Z;
    intent.sprint = false;
    // Flying is 10.5 metres a second: `FLY_SPEED`.
    intent.pace = flight.speed / 10.5;
}

fn report(flight: &mut Survey) {
    let mut frames = std::mem::take(&mut flight.frames);
    frames.sort_by(f32::total_cmp);
    let total: f32 = frames.iter().sum();
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    let late = frames.iter().filter(|f| **f > 33.4).count();
    let parts: Vec<String> = LONGEST.lock().map(|all| all.iter().map(|(what, most, sum)| format!("{what} {most:.1} ({:.2} a frame)", sum / frames.len() as f32)).collect()).unwrap_or_default();
    // An error only so that it is heard wherever the game runs.
    error!(
        "SURVEY {} m/s at {} m: mean {:.1} ms, half under {:.1}, 99 in 100 under {:.1}, worst {:.1}; {late} of {} frames over 33 ms; land behind {:.0}% of {:.0} s; longest ms: {}; stops: {}",
        flight.speed, flight.high, total / frames.len() as f32, at(0.5), at(0.99), at(1.0), frames.len(), flight.behind * 100_000.0 / total, total / 1000.0, parts.join(", "), if flight.stops.is_empty() { "none".into() } else { flight.stops.join(", ") },
    );
}
