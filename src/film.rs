//! Films. `MINDTIDE_REEL=films/x/reel.json` names a list of shots, `MINDTIDE_SHOTS` the folder the
//! pictures go to. Nobody plays: the camera goes where the shot says, and every picture is one tick of the
//! world's time however long it took to draw, so a slow machine makes the same film as a fast one.
//! `MINDTIDE_ONLY=a,b` takes only these shots, `MINDTIDE_EVERY=12` only every twelfth picture, to look
//! quickly. Goes with `MINDTIDE_OFFSCREEN=1280x720`: `scripts/film`.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use serde::Deserialize;

use crate::messages::ToGame;
use crate::player::motion::Motion;
use crate::player::{CameraSystems, EYE_HEIGHT, MoveMode, PlayerCamera};
use crate::state::AppState;
use crate::world::offscreen::Picture;
use crate::world::tiles::Behind;
use crate::world::werewolf::{Call, Called};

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
}

/// A smooth way through the keys, by their seconds; still before the first and after the last.
fn along<const N: usize>(keys: &[(f32, [f32; N])], t: f32) -> [f32; N] {
    let last = keys.len() - 1;
    if t <= keys[0].0 || last == 0 {
        return keys[0].1;
    }
    if t >= keys[last].0 {
        return keys[last].1;
    }
    let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(last - 1);
    let (from, to) = (keys[i], keys[i + 1]);
    let long = (to.0 - from.0).max(1e-4);
    // How fast it goes through a key: as from the one before to the one after, and at rest at both ends.
    let pace = |k: usize, n: usize| if k == 0 || k == last { 0.0 } else { (keys[k + 1].1[n] - keys[k - 1].1[n]) / (keys[k + 1].0 - keys[k - 1].0).max(1e-4) };
    let s = (t - from.0) / long;
    let (s2, s3) = (s * s, s * s * s);
    std::array::from_fn(|n| {
        (2.0 * s3 - 3.0 * s2 + 1.0) * from.1[n]
            + (s3 - 2.0 * s2 + s) * long * pace(i, n)
            + (3.0 * s2 - 2.0 * s3) * to.1[n]
            + (s3 - s2) * long * pace(i + 1, n)
    })
}

fn place(keys: &[[f32; 4]], t: f32) -> Vec3 {
    let keys: Vec<_> = keys.iter().map(|k| (k[0], [k[1], k[2], k[3]])).collect();
    along(&keys, t).into()
}

fn number(keys: &[[f32; 2]], t: f32, usual: f32) -> f32 {
    if keys.is_empty() {
        return usual;
    }
    let keys: Vec<_> = keys.iter().map(|k| (k[0], [k[1]])).collect();
    along(&keys, t)[0]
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
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / reel.rate)))
            .insert_resource(Set { reel, folder, every, shot: 0, frame: 0, begun: false, asked: 0, whole: 0, waited: 0 })
            .add_systems(First, direct.before(bevy::time::TimeSystems).run_if(in_state(AppState::Playing)))
            .add_systems(Update, (stand.before(CameraSystems), look.after(CameraSystems)).run_if(in_state(AppState::Playing)))
            .add_systems(Last, take.run_if(in_state(AppState::Playing)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_unmade.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Next picture: which one it is, and what happens in it. The world stands still while something cannot be drawn yet.
fn direct(mut set: ResMut<Set>, mut clock: ResMut<TimeUpdateStrategy>, mut ask: MessageWriter<ToGame>, mut wolf: ResMut<Called>, behind: Res<Behind>, coming: Query<(), With<Screenshot>>, mut exit: MessageWriter<AppExit>) {
    let set = &mut *set;
    let Some(shot) = set.reel.shots.get(set.shot) else {
        // Pictures on their way would be lost.
        if coming.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    let tick = Duration::from_secs_f32(1.0 / set.reel.rate);
    if !set.begun {
        set.begun = true;
        set.asked = 0;
        (set.whole, set.waited) = (0, 0);
        set.frame = -(shot.settle * set.reel.rate).ceil() as i32;
        ask.write(ToGame::Weather { kind: shot.weather });
        ask.write(ToGame::Teleport { pos: place(&shot.eye, 0.0).into(), target: place(&shot.at, 0.0).into(), walk: false });
        ask.write(ToGame::Clock { hour: Some(shot.hour[0][1]), minutes: Some(0.0), day: Some(shot.day) });
        wolf.0 = None;
        info!("shot {}", shot.name);
    } else {
        let lacking = UNMADE.load(Relaxed) > 0 || behind.0;
        set.whole = if lacking { 0 } else { set.whole + 1 };
        // Half a second before it begins all must be there; later on, at least nothing that is still to be made.
        let wanted = if set.frame == -(set.reel.rate as i32 / 2).max(1) { 20 } else { 1 };
        if set.frame >= -(set.reel.rate as i32 / 2).max(1) && set.whole < wanted && set.waited < 3000 {
            set.waited += 1;
            *clock = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
            std::thread::sleep(Duration::from_millis(10));
            return;
        }
        if set.frame % 24 == 0 {
            info!("{} {} of {}, waited {} times, {} still to be made", shot.name, set.frame, (shot.seconds * set.reel.rate).round(), set.waited, UNMADE.load(Relaxed));
        }
        if set.waited >= 3000 {
            warn_once!("{}: something is still missing, going on without", shot.name);
        }
        set.frame += 1;
    }
    *clock = TimeUpdateStrategy::ManualDuration(tick);
    let now = set.frame as f32 / set.reel.rate;
    while let Some((_, what)) = shot.asks.get(set.asked).filter(|a| a.0 <= now) {
        ask.write(what.clone());
        set.asked += 1;
    }
    let call = shot.wolf.iter().rfind(|w| w.0 <= now).and_then(|w| w.1.clone());
    if wolf.0 != call {
        wolf.0 = call;
    }
    if shot.hour.len() > 1 {
        ask.write(ToGame::Clock { hour: Some(number(&shot.hour, now, 19.0).rem_euclid(24.0)), minutes: None, day: Some(shot.day) });
    }
    if set.frame >= (shot.seconds * set.reel.rate).round() as i32 {
        set.shot += 1;
        set.begun = false;
    }
}

/// Whoever plays is where the camera is, so that land, sound and small things are there too.
fn stand(set: Res<Set>, player: Single<(&mut Motion, &mut MoveMode)>) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let (mut motion, mut mode) = player.into_inner();
    *motion = Motion::standing_at(place(&shot.eye, set.second()) - Vec3::Y * EYE_HEIGHT);
    *mode = MoveMode::Fly;
}

fn look(set: Res<Set>, camera: Single<(&mut Transform, &mut Projection), With<PlayerCamera>>) {
    let Some(shot) = set.reel.shots.get(set.shot).filter(|_| set.begun) else { return };
    let t = set.second();
    let (mut transform, mut projection) = camera.into_inner();
    let (eye, at) = (place(&shot.eye, t), place(&shot.at, t));
    *transform = Transform::from_translation(eye).looking_at(at, Vec3::Y);
    transform.rotate_local_z(number(&shot.roll, t, 0.0).to_radians());
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = number(&shot.fov, t, 50.0).to_radians();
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
    }
}
