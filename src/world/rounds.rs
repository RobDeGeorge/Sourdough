//! Measuring outside the browser what `scripts/look/tour.mjs` measures in it: the same spots
//! at the same hour, a second and a half to settle and as long to count. Asked for with
//! `MINDTIDE_SPOTS=scripts/look/spots.json`; pictures go to `MINDTIDE_SHOTS`, if that is set.
//! Nothing else about the game changes, so what is measured is what is played.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use serde::Deserialize;

use super::offscreen::Picture;
use super::origin::Origin;
use super::tiles::brush::{Brush, Kind};
use crate::messages::ToGame;
use crate::state::AppState;

const SETTLE: f32 = 1.5;
const COUNT: f32 = 1.5;
/// The brush: until all has grown there, how long it is held, and how long one waits after.
const BRUSH: [f32; 3] = [6.0, 2.0, 5.0];
/// Milliseconds over which a picture comes late: two turns of a 60 Hz screen. `scripts/look/late.py` has the same.
const LATE: f32 = 33.3;
/// Pictures in a row that lack nothing before a spot counts, and the seconds after which it is measured all the same, and said.
const WHOLE: u32 = 30;
const LONGEST: f32 = 120.0;
/// Programs for the graphics card still being made. What waits for one is not drawn: on 28 December the grass was
/// missing for ten seconds and more, and an island without it was measured.
static UNMADE: AtomicUsize = AtomicUsize::new(0);

fn count_unmade(cache: Res<PipelineCache>) {
    let making = cache.pipelines().filter(|p| matches!(p.state, CachedPipelineState::Queued | CachedPipelineState::Creating(_)));
    UNMADE.store(making.count() + cache.waiting_pipelines().count(), Relaxed);
}

/// Frames that a picture may take to be written.
const DEVELOP: u32 = 40;

#[derive(Deserialize)]
struct Spot {
    name: String,
    pos: [f32; 3],
    target: [f32; 3],
    /// Hold the ground brush there: x, z, how wide, and which one. It tells the log how that went.
    #[serde(default)]
    brush: Option<(f32, f32, f32, Kind)>,
    /// Put the ship there before: x, y, z and where her bow points.
    #[serde(default)]
    ship: Option<[f32; 4]>,
    /// Measured in this weather; what the hour brings if it does not say.
    #[serde(default)]
    weather: Option<super::weather::Kind>,
    /// So many seconds of film from here, twelve pictures a second: name-000.png and on. Nothing is measured then.
    #[serde(default)]
    film: f32,
    #[serde(default)]
    hour: Option<f32>,
}

#[derive(Resource)]
struct Rounds {
    spots: Vec<Spot>,
    at: usize,
    /// Since arriving at the spot.
    since: Option<Instant>,
    last: Instant,
    frames: Vec<f32>,
    developing: u32,
    means: Vec<f32>,
    filmed: u32,
}

pub fn asked() -> bool {
    std::env::var("MINDTIDE_SPOTS").is_ok()
}

pub struct RoundsPlugin;

impl Plugin for RoundsPlugin {
    fn build(&self, app: &mut App) {
        let Ok(file) = std::env::var("MINDTIDE_SPOTS") else { return };
        let spots = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Vec<Spot>>(&t).ok());
        let Some(spots) = spots.filter(|s| !s.is_empty()) else {
            error!("no spots to measure in {file}");
            return;
        };
        app.insert_resource(Rounds { spots, at: 0, since: None, last: Instant::now(), frames: vec![], developing: 0, means: vec![], filmed: 0 })
            .add_systems(Last, go_round.run_if(in_state(AppState::Playing)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_unmade.in_set(RenderSystems::Cleanup));
        }
    }
}

fn go_round(
    mut commands: Commands,
    mut rounds: ResMut<Rounds>,
    mut ask: MessageWriter<ToGame>,
    picture: Option<Res<Picture>>,
    mut exit: MessageWriter<AppExit>,
    mut whole: Local<(u32, f32)>,
    (mut brush, origin, mut ships): (ResMut<Brush>, Res<Origin>, Query<&mut super::ship::Ship>),
) {
    let now = Instant::now();
    let took = now.duration_since(std::mem::replace(&mut rounds.last, now)).as_secs_f32() * 1000.0;
    let Some(spot) = rounds.spots.get(rounds.at) else {
        let mean = rounds.means.iter().sum::<f32>() / rounds.means.len() as f32;
        println!("SPOT average {mean:.2}");
        exit.write(AppExit::Success);
        return;
    };
    let Some(since) = rounds.since else {
        // Time stands still, or it is evening with all lamps lit by the last spot: on 28 December that made the woods 5 ms dearer.
        if rounds.at == 0 {
            ask.write(ToGame::Clock { hour: Some(17.0), minutes: Some(0.0), day: Some(0) });
        }
        if spot.hour.is_some() {
            ask.write(ToGame::Clock { hour: spot.hour, minutes: None, day: Some(0) });
        }
        if let Some([x, y, z, bow]) = spot.ship {
            let off = origin.here(IVec2::ZERO);
            ships.iter_mut().for_each(|mut ship| ship.park([x + off.x, y, z + off.y, bow]));
        }
        ask.write(ToGame::Weather { kind: spot.weather });
        ask.write(ToGame::Teleport { pos: spot.pos, target: spot.target, walk: false });
        // The first spot also waits for what still arrives, as the page does.
        rounds.since = Some(now + std::time::Duration::from_secs_f32(if rounds.at == 0 { 3.0 } else { 0.0 }));
        return;
    };
    // The time to settle begins when all there is to see here can be drawn.
    if whole.0 < WHOLE {
        whole.0 = if UNMADE.load(Relaxed) == 0 { whole.0 + 1 } else { 0 };
        whole.1 += took / 1000.0;
        if whole.0 < WHOLE && whole.1 < LONGEST {
            rounds.since = Some(since.max(now));
            return;
        }
        if whole.0 < WHOLE {
            println!("NOTE  {}: {} programs are still not made after {LONGEST} s; measured without what they draw", spot.name, UNMADE.load(Relaxed));
        }
        *whole = (WHOLE, whole.1);
    }
    let gone = now.saturating_duration_since(since).as_secs_f32();
    if let Some((x, z, wide, kind)) = spot.brush {
        let off = origin.here(IVec2::ZERO);
        let [settle, hold, rest] = BRUSH;
        let held = (settle..settle + hold).contains(&gone);
        *brush = Brush { on: gone < settle + hold + rest, at: Some(Vec3::new(x + off.x, spot.pos[1], z + off.y)), wide, kind, held, ..default() };
        if gone < settle + hold + rest {
            return;
        }
    } else if gone < SETTLE {
        return;
    }
    if spot.film > 0.0 && rounds.developing == 0 {
        let (long, name) = (spot.film, spot.name.clone());
        // Longer to settle: what still comes in would be seen.
        let at = gone - SETTLE * 2.0;
        if at >= rounds.filmed as f32 / 12.0
            && let Ok(dir) = std::env::var("MINDTIDE_SHOTS")
        {
            let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
            commands.spawn(shot).observe(save_to_disk(format!("{dir}/{name}-{:03}.png", rounds.filmed)));
            rounds.filmed += 1;
        }
        if at > long {
            rounds.filmed = 0;
            rounds.developing = DEVELOP;
        }
        return;
    }
    if rounds.developing == 0 {
        rounds.frames.push(took);
        if gone < SETTLE + COUNT {
            return;
        }
        let mut frames = std::mem::take(&mut rounds.frames);
        frames.sort_by(f32::total_cmp);
        let of = |f: &[f32]| f.iter().sum::<f32>() / f.len().max(1) as f32;
        let slowest = &frames[frames.len() - (frames.len() / 20).max(1)..];
        let late = frames.iter().filter(|ms| **ms > LATE).count();
        println!("SPOT {} {:.2} {:.2} {:.2} {} {late}", rounds.spots[rounds.at].name, of(&frames), of(slowest), frames[frames.len() - 1], frames.len());
        // The middle one: what one late picture does not shift.
        println!("MIDDLE {} {:.3}", rounds.spots[rounds.at].name, frames[frames.len() / 2]);
        rounds.means.push(of(&frames));
        if let Some(dir) = std::env::var("MINDTIDE_SHOTS").ok().filter(|d| !d.is_empty()) {
            let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
            commands.spawn(shot).observe(save_to_disk(format!("{dir}/{}.png", rounds.spots[rounds.at].name)));
            rounds.developing = DEVELOP;
            return;
        }
    } else if rounds.developing > 1 {
        rounds.developing -= 1;
        return;
    }
    rounds.developing = 0;
    rounds.at += 1;
    rounds.since = None;
    *whole = (0, 0.0);
}
