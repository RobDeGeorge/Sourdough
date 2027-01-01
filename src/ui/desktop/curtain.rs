//! The loader stays until all that can be seen here can be drawn. Outside the browser the engine
//! gets its programs for the graphics card ready beside the game, and leaves out what still waits
//! for one: the world would begin black, and grass come up as one turns round. So behind the
//! loader the camera looks about once where one arrives, and then we wait for what it asked for.
//! `MINDTIDE_TOUR=all` goes on to every named place, to see in the log what they ask for beyond that.

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor};
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use super::keep::Kept;
use super::{Panel, Tell, loads};
use crate::switches::Switches;
use crate::world::body::Shown;
use crate::world::islanders::Folk;
use crate::area::{AreaHandles, Places};
use crate::messages::ToUi;
use crate::player::{CameraSystems, PlayerCamera};
use crate::ready::{Unseen, Untried};
use crate::state::NotYet;

/// Pictures in a row with nothing left to wait for: the card is told of a view some pictures late.
pub(super) const QUIET: u32 = 12;
/// Rather a thing that comes late than a loader for ever.
const LONGEST: f32 = 150.0;
/// Things that are not there to be tried out for so many seconds hold nobody up any longer.
const STUCK: f32 = 2.0;
/// So long do bodies hold up a world that is ready otherwise.
const FOR_BODIES: f32 = 10.0;

/// How many programs are still being made, and how many there are in all.
#[derive(Resource, Clone, Default)]
pub(super) struct Waiting(Arc<AtomicUsize>, Arc<AtomicUsize>, Missing);

impl Waiting {
    /// Whether the graphics card has all it was asked for so far.
    pub fn over(&self) -> bool {
        self.0.load(Relaxed) == 0
    }
}

/// Whether somebody wants to know what is missing, and then the names of it.
#[derive(Clone, Default)]
pub(super) struct Missing(Arc<AtomicBool>, Arc<Mutex<Vec<String>>>);

/// Whether the window has shown anything yet.
#[derive(Resource)]
pub struct Drawn(pub bool);

/// The views still to be had, and since when we wait.
#[derive(Resource, Default)]
pub struct Curtain {
    /// What the loader says we are at.
    pub doing: String,
    views: Vec<Transform>,
    /// The other places, if they are asked for.
    later: Vec<Transform>,
    down: bool,
    since: f32,
    quiet: u32,
    /// How many things have not been tried out yet, and when that last changed.
    untried: (usize, f32),
    /// Since when nothing but somebody's body can be missing.
    ready: Option<f32>,
}

impl Curtain {
    /// The world stands and the loader still hides it: whatever of the interface is seen while playing is shown
    /// already, under the loader. It is drawn by the world's camera, by programs that would else be asked for only
    /// once the loader has gone, and then the player stands there without map, card and menu until they are made.
    pub fn hides(&self) -> bool {
        self.down
    }

    /// The same, but only until all is made: what should not be seen for even one picture when the loader goes, as the
    /// blur behind the menu, has gone again by then.
    pub fn still_makes(&self) -> bool {
        self.down && self.quiet == 0
    }
}

pub struct CurtainPlugin;

impl Plugin for CurtainPlugin {
    fn build(&self, app: &mut App) {
        let waiting = Waiting::default();
        app.init_resource::<Curtain>().insert_resource(Drawn(!loads())).insert_resource(waiting.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(waiting).add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
        if !loads() {
            return;
        }
        app.insert_resource(NotYet(true))
            .add_systems(Update, loader_first.run_if(|wait: Res<NotYet>, drawn: Res<Drawn>| wait.0 || !drawn.0))
            .add_systems(Update, look_about.after(CameraSystems).after(super::hear_game));
    }
}

/// How long the texts of the programs took to put together so far, one after the other (#312).
fn texts() -> String {
    let (all, checks, many) = wesl::spent();
    format!("the texts of {many} programs took {all:.1} s, {checks:.1} s of it to check them; {} were kept from before", wesl::found())
}

/// Lets the world be built once the loader can be seen, which needs programs of its own; nothing
/// moves while it is built. A computer that is slow about them builds without waiting for ever.
/// Only what was drawn may go over the whole screen, and that gets a moment: time and not pictures,
/// for a desktop may make a show of it.
fn loader_first(waiting: Res<Waiting>, time: Res<Time<Real>>, kept: Res<Kept>, mut drawn: ResMut<Drawn>, mut wait: ResMut<NotYet>, mut quiet: Local<u32>, mut since: Local<Option<f32>>) {
    let now = time.elapsed_secs();
    let ready = waiting.1.load(Relaxed) > 0 && waiting.0.load(Relaxed) == 0;
    *quiet = if ready { *quiet + 1 } else { 0 };
    if *quiet > 4 && !drawn.0 {
        drawn.0 = true;
        *since = Some(now);
    }
    let settled = since.is_some_and(|since| now - since >= if kept.full_screen { 0.5 } else { 0.0 });
    if wait.0 && (settled || now > 4.0) {
        wait.0 = false;
        info!("start: the loader shows after {now:.1} s");
    }
}

fn count(cache: Res<PipelineCache>, waiting: Res<Waiting>) {
    waiting.0.store(cache.waiting_pipelines().count(), Relaxed);
    waiting.1.store(cache.pipelines().count(), Relaxed);
    if waiting.2.0.load(Relaxed) && let Ok(mut names) = waiting.2.1.lock() {
        *names = cache.pipelines().filter(|p| matches!(p.state, CachedPipelineState::Queued | CachedPipelineState::Creating(_))).map(|p| name_of(&p.descriptor)).collect();
        names.sort();
        names.dedup();
    }
}

/// The file it is drawn by, or what the engine calls it.
fn name_of(of: &PipelineDescriptor) -> String {
    let PipelineDescriptor::RenderPipelineDescriptor(of) = of else { return "a calculation".into() };
    let file = of.fragment.as_ref().and_then(|f| f.shader.path()).and_then(|p| p.path().file_stem()).map(|s| s.to_string_lossy().into_owned());
    file.or_else(|| of.label.as_ref().map(|l| l.to_string())).unwrap_or_else(|| "something without a name".into())
}

/// From each place its own view, and the three to the sides and behind.
fn views(places: impl Iterator<Item = ([f32; 3], [f32; 3])>) -> Vec<Transform> {
    places
        .flat_map(|(pos, target)| {
            let ahead = Transform::from_translation(pos.into()).looking_at(target.into(), Vec3::Y);
            (0..4).map(move |i| Transform { rotation: Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2) * ahead.rotation, ..ahead })
        })
        .collect()
}

fn look_about(
    mut events: MessageReader<ToUi>,
    waiting: Res<Waiting>,
    time: Res<Time<Real>>,
    named: Res<Assets<Places>>,
    handles: Option<Res<AreaHandles>>,
    mut curtain: ResMut<Curtain>,
    mut panel: ResMut<Panel>,
    mut camera: Query<&mut Transform, With<PlayerCamera>>,
    mut tell: MessageWriter<Tell>,
    (switches, body, folk, mut unseen, untried): (Res<Switches>, Res<Shown>, Res<Folk>, ResMut<Unseen>, Res<Untried>),
) {
    let now = time.elapsed_secs();
    for event in events.read() {
        if matches!(event, ToUi::Ready { .. }) {
            let places = handles.as_ref().and_then(|h| named.get(&h.places)).map(|l| &l.places);
            let spots = places.into_iter().flat_map(|p| p.values()).map(|s| (s.pos, s.target));
            crate::hands::all_now();
            crate::cores::LOADING.store(true, Relaxed);
            *curtain = Curtain { doing: String::new(), down: true, since: now, ..default() };
            if std::env::var("MINDTIDE_TOUR").is_ok_and(|v| v == "all") {
                curtain.later = views(spots);
            }
            curtain.views = camera.single().map(|c| views([(c.translation.into(), (c.translation + *c.forward()).into())].into_iter())).unwrap_or_default();
            info!("start: the world stands after {now:.1} s; {}", texts());
        }
    }
    if !curtain.down {
        return;
    }
    let Ok(mut camera) = camera.single_mut() else { return };
    if let Some(view) = curtain.views.pop() {
        *camera = view;
        curtain.doing = format!("Looking round: {} views to go", curtain.views.len() + 1);
        if curtain.views.len() % 4 == 0 {
            info!("start: {now:.1} s, {} views to go, {} of {} programs to go", curtain.views.len(), waiting.0.load(Relaxed), waiting.1.load(Relaxed));
        }
        if curtain.views.is_empty() {
            info!("start: looked round after {now:.1} s, {} of {} programs to go", waiting.0.load(Relaxed), waiting.1.load(Relaxed));
        }
        return;
    }
    // From here on it is where the player stands.
    let more = untried.all();
    if curtain.untried.0 != more {
        curtain.untried = (more, now);
    }
    // What has not come within a while may never come: a shape that is empty, a picture that is missing.
    let tried = more == 0 || now - curtain.untried.1 > STUCK;
    curtain.quiet = if waiting.0.load(Relaxed) == 0 && tried { curtain.quiet + 1 } else { 0 };
    let left = waiting.0.load(Relaxed);
    // Both: ten of the hundred take nearly all the time, so how many are left may stand still, and the seconds never do.
    let seconds = (now - curtain.since) as u32;
    curtain.doing = if left > 0 { format!("Getting the graphics card ready: {left} to go, {seconds} s. The first time takes longest") } else { "Opening the door".into() };
    let late = now - curtain.since > LONGEST;
    // Asked for in good time: the names come from the other world.
    waiting.2.0.store(now - curtain.since > LONGEST - 5.0, Relaxed);
    if curtain.quiet >= QUIET && !curtain.later.is_empty() {
        info!("start: ready where one arrives after {now:.1} s, {} programs", waiting.1.load(Relaxed));
        curtain.views = std::mem::take(&mut curtain.later);
        curtain.quiet = 0;
        return;
    }
    // Nobody arrives without their body, nor before the islanders are themselves, unless they do not come.
    let own = body.whole || !switches.on("own_body");
    if curtain.quiet >= QUIET && curtain.ready.is_none() {
        curtain.ready = Some(now);
        info!("start: the world is ready after {now:.1} s; one's own body {}, the islanders {}", if own { "too" } else { "not yet" }, if folk.waits { "not yet" } else { "too" });
    }
    let enough = curtain.ready.is_some_and(|ready| now - ready > FOR_BODIES);
    let whole = own && !folk.waits || enough;
    if curtain.quiet >= QUIET && whole || late {
        if late {
            let names = waiting.2.1.lock().map(|n| n.join(", ")).unwrap_or_default();
            warn!("{left} drawing programs are still not ready after {now:.1} s: {names}");
            tell.write(Tell(format!("Not everything can be drawn yet and comes by itself: {names}")));
        } else {
            info!("start: all can be drawn after {now:.1} s, {} programs; {}", waiting.1.load(Relaxed), texts());
        }
        if !own || folk.waits {
            warn!("begun without {} after {now:.1} s: the figures of old stay until it comes", if own { "an islander's new body" } else { "one's own body" });
        }
        waiting.2.0.store(false, Relaxed);
        curtain.down = false;
        unseen.0 = false;
        crate::hands::few_now();
        crate::cores::LOADING.store(false, Relaxed);
        if matches!(*panel, Panel::Arriving) {
            *panel = Panel::None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_all_round() {
        let views = views([([1.0, 2.0, 3.0], [1.0, 2.0, 9.0])].into_iter());
        let ahead: Vec<Vec3> = views.iter().map(|v| v.forward().round()).collect();
        assert!(views.iter().all(|v| v.translation == Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(ahead.iter().copied().sum::<Vec3>(), Vec3::ZERO);
        assert_eq!(ahead[0], Vec3::Z);
    }
}
