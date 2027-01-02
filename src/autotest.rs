//! Walks the real player through the real area and checks where it gets to.
//!
//! `MINDTIDE_ROUTE=tests/routes/x.json mindtide` drives `PlayerIntent`, the
//! same thing the keyboard drives, then exits 0 if every leg went as expected.
//! Screenshots land in `MINDTIDE_SHOTS`.
//!
//! With `MINDTIDE_BLIND=1` as well nothing is drawn: no window, no graphics
//! card, no pictures. Every frame is a sixtieth of a second of the world's time
//! however long it took, so the walk goes as fast as the processor can.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevy::app::{PluginGroupBuilder, ScheduleRunnerPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::settings::WgpuSettings;
use bevy::render::{Render, RenderApp, RenderPlugin, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformSystems;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::ExitCondition;
use serde::Deserialize;

use crate::area::CurrentArea;
use crate::messages::{ToGame, ToUi};
use crate::player::motion::Motion;
use crate::player::moves::Moves;
use crate::player::swim::Swim;
use crate::player::{IntentSystems, MoveMode, PlayerCamera, PlayerIntent};
use crate::state::{AppState, PanelOpen};

#[derive(Deserialize)]
struct Route {
    legs: Vec<Leg>,
}

#[derive(Deserialize, Clone)]
struct Leg {
    name: String,
    /// Walk towards this x, z.
    #[serde(default)]
    to: [f32; 2],
    /// On the way there, past each of these, without stopping: up a winding stair.
    #[serde(default)]
    through: Vec<[f32; 2]>,
    /// Instead of `from` and `to`: walk at the first object whose name starts
    /// with this, from 2.5 m to its left. Keeps working when the land moves.
    #[serde(default)]
    at: Option<String>,
    expect: Expect,
    /// Feet height wanted at the end, within 0.35 m.
    #[serde(default)]
    height: Option<f32>,
    /// That height goes up and down with the tide.
    #[serde(default)]
    afloat: bool,
    /// Start from here (feet) instead of where the last leg ended.
    #[serde(default)]
    from: Option<[f32; 3]>,
    /// Before the screenshot, look at this.
    #[serde(default)]
    look: Option<[f32; 3]>,
    /// On arrival press E, and expect to be taken to this area.
    #[serde(default)]
    door_to: Option<String>,
    /// Before the screenshot, throw a stone the way we are looking.
    #[serde(default)]
    throw: bool,
    /// Before that, pick up what we are looking at.
    #[serde(default)]
    grab: bool,
    /// Sprint there, and press these as each point is passed: `["jump", [x, z]]` or `["crouch", [x, z]]`; `["jump:14.3", ...]` waits
    /// until the feet are so high: off a rope. `["grab", ...]` lets go of what one carries, `["throw", ...]` throws it,
    /// `["use", ...]` uses what is in the hand for an instant: the hop glass flies.
    #[serde(default)]
    sprint: Option<Vec<(String, [f32; 2])>>,
    /// So many metres on the way it jumps: for `"expect": "free"`.
    #[serde(default)]
    jumps: f32,
    /// On the way there, so many walls must have been run along.
    #[serde(default)]
    walls: usize,
    /// `from`, `to` and `look` are across and along the object with this name, as it lies when this leg begins: a boat at anchor swings.
    #[serde(default)]
    along: Option<String>,
    /// By the end, the object with this name must have moved half a metre.
    #[serde(default)]
    moves: Option<String>,
    /// By the end, the object with this name must be out of sight: burnt, or in pieces.
    #[serde(default)]
    gone: Option<String>,
    /// On arrival, take the oars, row through these x, z points and step out.
    #[serde(default)]
    row: Vec<[f32; 2]>,
    /// Into the boat by walking or swimming against her, and out of her with a jump, wherever that leads: no E.
    #[serde(default)]
    by_foot: bool,
    /// Instead of `to`: straight away from the rowboat, so many metres, on whichever side of her one is.
    #[serde(default)]
    leave_boat: Option<f32>,
    /// Into the boat: standing in her counts, and so does sitting at her oars, for since note 91 a step on to her boards
    /// takes one there, often before the place itself is reached.
    #[serde(default)]
    into_boat: bool,
    /// On arrival, take the sword from its place and strike the practice post: twice lightly, once with all one has.
    #[serde(default)]
    strike: bool,
    /// Strike this instead of the post, by its name; what one struck has to be that.
    #[serde(default)]
    strikes: Option<String>,
    /// The ship has been put down here first: x, y, z and where her bow points.
    #[serde(default)]
    ship: Option<[f32; 4]>,
    /// On arrival, look at the thing of this name and take it with G: a weapon from its peg.
    #[serde(default)]
    take: Option<String>,
    /// On arrival these two stand open, each its middle and the way it looks out of its wall: to see oneself in one of them.
    #[serde(default)]
    portals: Option<[[[f32; 3]; 2]; 2]>,
    /// With the portal gun in the hand: the blue one there, the orange one there, and then into the blue one.
    #[serde(default)]
    shoot: Option<[[f32; 3]; 2]>,
    /// With the rifle in the hand: at this place, once from the hip and once through the scope.
    #[serde(default)]
    aim: Option<[f32; 3]>,
    /// On arrival, hold these keys one after another: for the ship.
    #[serde(default)]
    fly: Vec<Hold>,
    /// On arrival, press E and expect to end up sitting.
    #[serde(default)]
    sit: bool,
    /// On arrival, press E: for a door. `linger` while it swings.
    #[serde(default)]
    press: bool,
    /// On arrival, press Ctrl: down, or up again.
    #[serde(default)]
    crouch: bool,
    /// Swim there this far under the water.
    #[serde(default)]
    dive: Option<f32>,
    /// On arrival in the water, press Space and expect to end up standing on something.
    #[serde(default)]
    climb: bool,
    /// On arrival, stand and look for this many seconds before the picture.
    #[serde(default)]
    linger: f32,
    /// On arrival, put out every lantern that can be carried.
    #[serde(default)]
    douse: bool,
    /// By the end, whether such a lantern should be alight.
    #[serde(default)]
    lamp: Option<bool>,
    /// By the end, which lamps that stay put should be alight, by name.
    #[serde(default)]
    burns: std::collections::BTreeMap<String, bool>,
    /// On arrival, ask this of the game, as the console does.
    #[serde(default)]
    ask: Vec<ToGame>,
    /// And by the end it must have answered with these words.
    #[serde(default)]
    says: Option<String>,
    /// As this leg begins, "thin", "normal" or "thick" is chosen on the page "graphics", and one walks on meanwhile.
    #[serde(default)]
    plants: Option<String>,
    /// Walk there backward, with one's back to it.
    #[serde(default)]
    backward: bool,
    /// On the way there, a picture every half second.
    #[serde(default)]
    film: bool,
    /// This part is filmed from outside: as `MINDTIDE_OUTSIDE` has it.
    #[serde(default)]
    outside: Option<[f32; 4]>,
}

/// Keys held for a while in the ship.
#[derive(Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
struct Hold {
    seconds: f32,
    ahead: f32,
    turn: f32,
    rise: f32,
    hurry: bool,
    /// Press E, or V, as it begins.
    board: bool,
    view: bool,
    /// Press F as it begins.
    light: bool,
    /// The picture is taken from here, in the ship's own space, looking at the arm of her lamp.
    watch: Option<[f32; 3]>,
    /// Look this way, in degrees: 0 north, 90 east, and up.
    look: Option<[f32; 2]>,
    /// Take a picture at the end, and call it this.
    shot: Option<String>,
    /// This part goes on until one sits in or on something, E pressed every second: what one boards may be late.
    aboard: bool,
    /// And until all shaders are built: before a film.
    ready: bool,
    /// All the while so many pictures a second, as jpg: a film, with `MINDTIDE_STEADY=1` at an even pace.
    film: f32,
    /// What she must then be on: `Air`, `Ground`, `Water`; or `Walk`: out of her.
    on: Option<String>,
    /// How high one's feet must be, within a hand.
    feet: Option<f32>,
    /// And no lower than this, no slower than this.
    above: Option<f32>,
    pace: Option<f32>,
    /// By then she must be in the middle of a barrel roll.
    rolls: bool,
    /// As it begins, harm the ship: `worse` by one stage, or `end`.
    harm: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Expect {
    /// Gets there.
    Reach,
    /// Something solid is in the way.
    Blocked,
    /// Falls in deep water and is put back on dry ground.
    Rescued,
    /// Runs there and jumps, and wherever that ends one has the ground underfoot again: whoever hangs in the air jumps, then lets go.
    Free,
}

#[derive(Resource)]
struct Run {
    legs: Vec<Leg>,
    index: usize,
    elapsed: f32,
    /// Where this leg began, where the body was last frame, and what happened.
    start: Vec3,
    last: Vec3,
    furthest: f32,
    /// How many of the leg's `through` are behind us.
    past: usize,
    /// And how many of the keys in its `sprint`.
    keyed: usize,
    /// How many walls it ran along, and whether it is on one now.
    walled: (usize, bool),
    /// Whether it had the ground underfoot before it set off, how long it has hung still in the air, and the longest of that.
    hangs: (bool, f32, f32),
    /// Most it was pushed to one side of the straight line.
    aside: f32,
    rescued: bool,
    /// Where the thing that should move was.
    thing_was: Option<Vec3>,
    failures: u32,
    begun: bool,
    shots: Option<String>,
    /// Counts down after the walk so the picture settles before it is taken.
    settling: Option<u32>,
    /// Seconds spent in the boat, and how many points are behind us.
    rowing: f32,
    passed: usize,
    lingered: f32,
    /// How often Space was pressed to climb out, and whether it is down.
    presses: (u32, bool),
    /// Out of the water and on one's feet, now or up to 14 pictures ago.
    stood: bool,
    /// How long each picture took meanwhile, in milliseconds.
    ticks: Vec<f32>,
    /// The same while walking there.
    strides: Vec<f32>,
    ticked: Option<std::time::Instant>,
    heard: String,
    /// Frames waited for shaders before closing.
    waited: u32,
    /// Seconds waited for a thing to be where it belongs.
    late: f32,
}

/// A place to take a picture from: eye and target.
#[derive(Deserialize)]
struct View {
    name: String,
    pos: [f32; 3],
    target: [f32; 3],
    /// Dusk if left out.
    #[serde(default)]
    hour: Option<f32>,
    /// Midnights since the first dusk.
    #[serde(default)]
    day: i32,
    /// Stand on the ground at this x and z instead of `pos`.
    #[serde(default)]
    stand: Option<[f32; 2]>,
    /// Put the hand lantern down here first. It stays for the views after.
    #[serde(default)]
    lantern: Option<[f32; 3]>,
    /// Carry it instead.
    #[serde(default)]
    held: bool,
    /// The dolphins are off the cove now, and the place is measured from the first: `dolphins.rs`.
    #[serde(default)]
    pod: Option<bool>,
    /// The lamp one wears is on.
    #[serde(default)]
    worn: bool,
    /// How much detail a slow computer has given up: `Ease`.
    #[serde(default)]
    ease: u8,
    /// Something falls into the sea first: x, z, how hard, and how many
    /// sixtieths of a second before the picture (27 at most).
    #[serde(default)]
    splash: Option<[f32; 4]>,
    /// The ship lies here: x, y, z and where her bow points, in degrees. She stays for the views after.
    #[serde(default)]
    ship: Option<[f32; 4]>,
    /// The sword in the hand, in one moment of a blow: `Tool::show` in in_hand.rs. It stays for the views after.
    #[serde(default)]
    sword: Option<String>,
    /// Two portals, each its middle and the way it looks out of its wall: `see_through.rs`.
    #[serde(default)]
    portals: Option<[[[f32; 3]; 2]; 2]>,
    /// The rowing boat's bow has just come this way: from x and z, to x and z, in so many seconds.
    /// The water is pushed as `boat.rs` does it; the boat itself stays at the dock.
    #[serde(default)]
    wake: Option<[f32; 5]>,
    /// That way was waded, not rowed: as hard as `ripples.rs` does it for two legs.
    #[serde(default)]
    waded: bool,
    /// `pos` and `target` count from the middle of this shoal, wherever it is by then. 0 is the cove's, 1 the lagoon's.
    #[serde(default)]
    shoal: Option<usize>,
    /// The same, from this crab: `crabs.rs`.
    #[serde(default)]
    crab: Option<usize>,
    /// The same, from this one of the jellyfish that are about: `jellies.rs`.
    #[serde(default)]
    jelly: Option<usize>,
    /// `true`: the mermaid is here now. `false`: the same, measured from her throat: `mermaid.rs`.
    #[serde(default)]
    mermaid: Option<bool>,
    /// The werewolf stands here, in this moment of a gait: `werewolf.rs`.
    #[serde(default)]
    wolf: Option<crate::world::werewolf::Call>,
    /// Hit the robots now: "arm", "head", "door", "furnace" or anything else for a push. The next views show what comes of it: `robots.rs`.
    #[serde(default)]
    robots: Option<String>,
    /// The same, from the seal: `beasts.rs`.
    #[serde(default)]
    seal: bool,
    /// As if notes had been left here: eye, then what it looked at.
    #[serde(default)]
    marks: Vec<[[f32; 3]; 2]>,
    /// `clear` if it does not say; MINDTIDE_WEATHER gives all of them another, for measuring.
    #[serde(default)]
    weather: Option<crate::world::weather::Kind>,
    /// "thin", "normal" or "thick", as on the page "graphics", chosen so many frames before the picture (28 at most). Under 8 and the picture
    /// shows it while it changes. It stays for the views after.
    #[serde(default)]
    plants: Option<(String, usize)>,
}

/// How many shaders are still being built, on other threads. What waits for one is not drawn,
/// and the graphics driver crashes if the game closes meanwhile.
static UNBUILT: AtomicUsize = AtomicUsize::new(0);

/// Whether all of one's own body can be drawn.
static DRESSED: AtomicBool = AtomicBool::new(false);

fn dressed(shown: Res<crate::world::body::Shown>) {
    DRESSED.store(shown.whole, Ordering::Relaxed);
}

fn count_unbuilt(cache: Res<PipelineCache>) {
    let unbuilt = cache.pipelines().filter(|p| matches!(p.state, CachedPipelineState::Queued | CachedPipelineState::Creating(_)));
    UNBUILT.store(unbuilt.count() + cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// Whether to wait for shaders, `waited` frames so far. Not for ever: one may be broken, and is then
/// tried again and again. Given up once, it is given up for good, or every picture would wait anew.
fn unbuilt(waited: &mut u32) -> bool {
    const LIMIT: u32 = 1200;
    let left = UNBUILT.load(Ordering::Relaxed);
    if *waited >= LIMIT {
        return false;
    }
    // A hot machine is slow at it, and that is no fault: only when none gets done any more does the time run.
    static LEAST: AtomicUsize = AtomicUsize::new(usize::MAX);
    let fewer = LEAST.fetch_min(left, Ordering::Relaxed) > left;
    *waited = if left > 0 && !fewer { *waited + 1 } else { 0 };
    if left == 0 {
        LEAST.store(usize::MAX, Ordering::Relaxed);
    }
    if left > 0 {
        // Frames alone are no time: with the menu open there are thousands a second.
        std::thread::sleep(Duration::from_millis(20));
    }
    if *waited == LIMIT {
        println!("NOTE  {left} shaders are still not built after {LIMIT} frames: going on without. Is one broken?");
    }
    left > 0 && *waited < LIMIT
}

/// Every picture comes out the same, however fast the machine.
const TICK: Duration = Duration::from_micros(16_667);

#[derive(Resource)]
struct Photos {
    views: Vec<View>,
    frame: usize,
}

const PHOTO_FRAMES: usize = 40;

/// `MINDTIDE_RESTLESS=1` names, every two seconds, what physics cannot put to rest: a thing
/// that moves more than half its thickness a step is swept, and that is dear.
fn restless(
    time: Res<Time<Fixed>>,
    mut step: Local<u32>,
    bodies: Query<(&Name, &avian3d::prelude::RigidBody, &Transform, &avian3d::prelude::LinearVelocity, &avian3d::prelude::AngularVelocity, &avian3d::dynamics::rigid_body::body_size_metrics::BodySizeMetrics), Without<avian3d::prelude::Sleeping>>,
) {
    *step += 1;
    if *step % 120 != 0 {
        return;
    }
    let awake: Vec<_> = bodies.iter().filter(|b| *b.1 == avian3d::prelude::RigidBody::Dynamic).collect();
    println!("awake after {} steps: {}", *step, awake.len());
    for (name, _, at, v, w, size) in awake {
        let far = (v.length() + w.length() * size.sweep_radius) * time.delta_secs();
        let swept = if far > 0.5 * size.ccd_thickness { "SWEPT" } else { "" };
        println!("  {name} at {:.1} moves {:.1} mm a step, {:.1} mm thick {swept}", at.translation, far * 1000.0, size.ccd_thickness * 1000.0);
    }
}

fn take_photos(
    mut commands: Commands,
    mut photos: ResMut<Photos>,
    mut settled: Local<u32>,
    mut waited: Local<u32>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut held: Local<u32>,
    mut requests: MessageWriter<crate::messages::ToGame>,
    (mut hands, mut worn, mut wolf): (ResMut<crate::world::loose::Hands>, ResMut<crate::world::worn_lamp::Worn>, ResMut<crate::world::werewolf::Called>),
    sea: crate::world::water::Sea,
    mut splashes: MessageWriter<crate::world::Splash>,
    mut stirs: MessageWriter<crate::world::Stir>,
    mut lanterns: Query<(Entity, &mut Transform, &mut avian3d::prelude::LinearVelocity), With<crate::world::hand_lamp::HandLamp>>,
    mut exit: MessageWriter<AppExit>,
    behind: Res<crate::world::tiles::Behind>,
    mut patience: Local<u32>,
    (picture, shoal, crabs, seal, afloat, mut mermaid, mut pod, mut ships, mut tools, mut practice, mut portals, mut graphics): (Option<Res<crate::world::offscreen::Picture>>, Res<crate::world::shoal::Heart>, Res<crate::world::crabs::Whereabouts>, Res<crate::world::beasts::SealAt>, Res<crate::world::jellies::Afloat>, ResMut<crate::world::mermaid::MermaidAt>, ResMut<crate::world::dolphins::PodAt>, Query<&mut crate::world::ship::Ship>, Query<(&mut crate::world::in_hand::Carried, Option<&mut crate::world::in_hand::Tool>, &mut Transform), Without<crate::world::hand_lamp::HandLamp>>, ResMut<crate::world::robots::Practice>, ResMut<crate::world::see_through::Portals>, ResMut<crate::graphics::Graphics>),
) {
    // Pictures are only fair once everything has arrived.
    if *settled < 90 {
        *settled += 1;
        return;
    }
    let (index, step) = (photos.frame / PHOTO_FRAMES, photos.frame % PHOTO_FRAMES);
    // The world stands still while something is not ready to be drawn.
    let wait = step > 2 && unbuilt(&mut waited);
    *clock = TimeUpdateStrategy::ManualDuration(if wait { Duration::ZERO } else { TICK });
    if wait {
        return;
    }
    if index >= photos.views.len() && unbuilt(&mut waited) {
        return;
    }
    // A ring needs seconds to spread. There is room for 27 frames of that; wait here for the rest.
    let wake = photos.views.get(index).and_then(|v| v.wake);
    let more = photos.views.get(index).and_then(|v| v.splash).map_or(0, |s| (s[3] as u32).saturating_sub(27))
        .max(wake.map_or(0, |w| (w[4] * 60.0) as u32));
    if step == 2 {
        if *held < more {
            *held += 1;
            if let Some([x, z, to_x, to_z, seconds]) = wake {
                let way = Vec3::new(to_x - x, 0.0, to_z - z);
                let at = Vec3::new(x, sea.tide.height, z) + way * (*held as f32 / more as f32);
                if photos.views[index].waded {
                    let stride = (*held as f32 / 60.0 * 7.0).sin();
                    let aside = Vec3::new(-way.z, 0.0, way.x).normalize_or_zero() * 0.14 * stride.signum();
                    stirs.write(crate::world::Stir { at: at + aside, radius: 0.42, push: way / seconds * 13.0 / 60.0 * (0.5 + 0.5 * stride.abs()) });
                } else {
                    stirs.write(crate::world::Stir { at, radius: 0.85, push: way / seconds * 3.6 / 60.0 });
                }
            }
            return;
        }
        *held = 0;
    }
    // Land in tiles has to catch up first.
    if step == PHOTO_FRAMES / 2 && behind.0 {
        if *patience < 6000 {
            *patience += 1;
            return;
        }
        warn!("a picture is taken before all the land has come");
    }
    let dir = std::env::var("MINDTIDE_SHOTS").unwrap_or_default();
    if index >= photos.views.len() {
        // The last ones may still be on their way to the disk.
        let missing: Vec<_> = photos.views.iter().map(|v| &*v.name).filter(|n| !std::path::Path::new(&format!("{dir}/{n}.png")).exists()).collect();
        if missing.is_empty() {
            exit.write(AppExit::Success);
        } else if *patience < 200 {
            *patience += 1;
            std::thread::sleep(Duration::from_millis(20));
        } else {
            println!("FAIL  {} of {} pictures were not taken: {}", missing.len(), photos.views.len(), missing.join(", "));
            exit.write(AppExit::error());
        }
        return;
    }
    *patience = 0;
    photos.frame += 1;
    let crab = photos.views[index].crab.map(|n| crabs.0.get(n).copied().unwrap_or_default().truncate());
    if step == 0 && let Some(middle) = crab.or(photos.views[index].shoal.and_then(|n| shoal.0.get(n).copied())).or(photos.views[index].seal.then_some(seal.0)).or(photos.views[index].mermaid.filter(|call| !call).map(|_| mermaid.at)).or(photos.views[index].pod.filter(|call| !call).map(|_| pod.at)).or(photos.views[index].jelly.and_then(|n| afloat.0.get(n).copied())) {
        let view = &mut photos.views[index];
        (view.pos, view.target) = ((middle + Vec3::from(view.pos)).into(), (middle + Vec3::from(view.target)).into());
    }
    let view = &photos.views[index];
    if let Some((word, ago)) = &view.plants
        && step == PHOTO_FRAMES - 12 - (*ago).min(PHOTO_FRAMES - 12)
    {
        graphics.name(crate::graphics::What::Plants, word);
    }
    if step == 0 && view.robots.is_some() {
        practice.0 = view.robots.clone();
    }
    if step == 0 && view.wolf.is_some() {
        wolf.0 = view.wolf.clone();
    }
    if step == 0 && view.mermaid == Some(true) {
        mermaid.now = true;
    }
    if step == PHOTO_FRAMES / 2 && let Some(place) = view.ship {
        ships.iter_mut().for_each(|mut ship| ship.park(place));
    }
    if step == 1 && let Some(two) = view.portals {
        portals.0 = two.map(|[at, out]| Some(crate::world::portal::Portal::on(at.into(), out.into(), Vec3::X)));
    }
    if step == PHOTO_FRAMES / 2 && let Some(what) = &view.sword {
        tools.iter_mut().for_each(|(mut carried, tool, mut at)| {
            carried.show(what, &mut at);
            if let Some(mut tool) = tool {
                tool.show(what);
            }
        });
    }
    if step == 0 && view.pod == Some(true) {
        pod.now = true;
    }
    if let Some([x, z, strength, ago]) = view.splash
        && step == PHOTO_FRAMES - 12 - (ago as usize).min(27)
    {
        // Whatever water is there: the sea, a pond, a stream.
        let level = sea.here(Vec3::new(x, view.target[1] + 1.0, z)).map_or(sea.tide.height, |(_, level)| level);
        splashes.write(crate::world::Splash { at: Vec3::new(x, level, z), strength });
    }
    if step == 0 {
        requests.write(crate::messages::ToGame::Teleport { pos: view.pos, target: view.target, walk: false });
        if let Some([x, z]) = view.stand {
            let look = Some((Vec3::from(view.target) - Vec3::from(view.pos)).into());
            requests.write(crate::messages::ToGame::Stand { x, z, look });
        }
        requests.write(crate::messages::ToGame::Clock { hour: Some(view.hour.unwrap_or(19.0)), minutes: None, day: Some(view.day) });
        let all = std::env::var("MINDTIDE_WEATHER").ok().and_then(|w| serde_json::from_value(w.into()).ok());
        requests.write(crate::messages::ToGame::Weather { kind: view.weather.or(all) });
        requests.write(crate::messages::ToGame::Ease { level: view.ease });
        worn.on = view.worn;
        requests.write(crate::messages::ToGame::Marks {
            at: view.marks.iter().zip(1..).map(|([pos, target], id)| crate::messages::Mark { id, pos: *pos, target: *target }).collect(),
        });
        if let Some((lantern, mut at, mut speed)) = lanterns.iter_mut().next() {
            hands.0 = view.held.then_some(lantern);
            if let Some(put) = view.lantern {
                (at.translation, at.rotation, speed.0) = (put.into(), Quat::IDENTITY, Vec3::ZERO);
                commands.entity(lantern).remove::<avian3d::prelude::Sleeping>();
            }
        }
    } else if step == PHOTO_FRAMES - 12 {
        let file = format!("{dir}/{}.png", view.name);
        _ = std::fs::remove_file(&file); // one of an earlier run would pass for this one
        let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
        commands.spawn(shot).observe(save_to_disk(file));
    }
}

/// Flying stays above the sea. A view from under it is held there, tick after tick.
fn hold_under(photos: Res<Photos>, player: Single<&mut Motion>) {
    let step = photos.frame.saturating_sub(1);
    if let Some(view) = photos.views.get(step / PHOTO_FRAMES).filter(|v| step % PHOTO_FRAMES > 0 && v.stand.is_none() && v.pos[1] < 0.5) {
        *player.into_inner() = Motion::standing_at(Vec3::from(view.pos) - Vec3::Y * crate::player::EYE_HEIGHT);
    }
}

const ARRIVED: f32 = 0.45;
const TIME_LIMIT: f32 = 9.0;
const SETTLE_FRAMES: u32 = 45;
/// Pulling oneself out of the water takes two seconds and more.
const CLIMB_FRAMES: u32 = 130;
/// Time for a stone to land and its rings to spread before the picture.
const THROW_FRAME: u32 = 75;

/// How long a thing is carried before it is thrown.
const GRAB_TIME: u32 = 60;

/// Whether to walk without drawing anything.
pub fn blind() -> bool {
    std::env::var("MINDTIDE_BLIND").is_ok() && (std::env::var("MINDTIDE_ROUTE").is_ok() || std::env::var("MINDTIDE_SIEVE").is_ok() || std::env::var("MINDTIDE_CRAWL").is_ok())
}

/// The engine without a window or a renderer.
pub fn without_drawing(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    plugins
        .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
        .set(RenderPlugin { render_creation: WgpuSettings { backends: None, ..default() }.into(), ..default() })
        .disable::<bevy::winit::WinitPlugin>()
        .add(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
}

pub struct AutotestPlugin;

impl Plugin for AutotestPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("MINDTIDE_RESTLESS").is_ok() {
            app.add_systems(FixedPostUpdate, restless.in_set(crate::state::Playing));
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_unbuilt.in_set(RenderSystems::Cleanup));
        }
        if let Ok(path) = std::env::var("MINDTIDE_PHOTOS") {
            let text = std::fs::read_to_string(&path).expect("MINDTIDE_PHOTOS should be readable");
            let views: Vec<View> = serde_json::from_str(&text).expect("views should be valid");
            app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK));
            app.insert_resource(Photos { views, frame: 0 }).add_systems(
                Update,
                (
                    take_photos.in_set(crate::state::Playing),
                    hold_under.before(crate::player::CameraSystems).in_set(crate::state::Playing),
                    give_up.run_if(not(in_state(AppState::Playing))),
                ),
            );
            return;
        }
        if let Some(crawl) = crate::sieve::crawls() {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK)).insert_resource(crawl);
            app.add_systems(Update, (crate::sieve::crawl.in_set(crate::state::Playing), give_up.run_if(not(in_state(AppState::Playing)))));
            return;
        }
        if let Some(sieve) = crate::sieve::wanted() {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK)).insert_resource(sieve);
            app.add_systems(Update, (crate::sieve::sift.in_set(crate::state::Playing), give_up.run_if(not(in_state(AppState::Playing)))));
            return;
        }
        let Ok(path) = std::env::var("MINDTIDE_ROUTE") else { return };
        let text = std::fs::read_to_string(&path).expect("MINDTIDE_ROUTE should be readable");
        let route: Route = serde_json::from_str(&text).expect("route should be valid");
        // `MINDTIDE_STEADY=1`: each picture is a thirtieth of a second of the world's time, however long it took: for films of what is quick.
        // `tick` or `60`: a sixtieth, for what shakes, and as much as in a walk that draws nothing, to film one that fails only there.
        if let Some(pace) = std::env::var_os("MINDTIDE_STEADY").filter(|_| !blind()) {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(if pace == "tick" || pace == "60" { TICK } else { TICK * 2 }));
        }
        if blind() {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(TICK));
        }
        app.insert_resource(Run {
            legs: route.legs,
            index: 0,
            elapsed: 0.0,
            start: Vec3::ZERO,
            last: Vec3::ZERO,
            furthest: 0.0,
            past: 0,
            keyed: 0,
            walled: (0, false),
            hangs: (false, 0.0, 0.0),
            aside: 0.0,
            rescued: false,
            thing_was: None,
            failures: 0,
            begun: false,
            shots: std::env::var("MINDTIDE_SHOTS").ok().filter(|_| !blind()),
            settling: None,
 rowing: 0.0,
 passed: 0,
            lingered: 0.0,
            presses: (0, false),
            stood: false,
            ticks: vec![],
            strides: vec![],
            ticked: None,
            heard: String::new(),
            waited: 0,
            late: 0.0,
        })
        .add_systems(
            PreUpdate,
            drive.after(IntentSystems).before(crate::world::ship::Tapping).in_set(crate::state::Playing),
        )
        .init_resource::<Watched>()
        .add_systems(Update, (give_up.run_if(not(in_state(AppState::Playing))), hurry_up, dressed))
        .add_systems(PostUpdate, watch.before(TransformSystems::Propagate).in_set(crate::state::Playing));
    }
}

/// Where a flight is watched from: `Hold::watch`.
#[derive(Resource, Default)]
struct Watched(Option<Vec3>);

fn watch(from: Res<Watched>, ships: Query<&Transform, (With<crate::world::ship::Ship>, Without<PlayerCamera>)>, mut eye: Single<&mut Transform, With<PlayerCamera>>) {
    if let (Some(from), Some(ship)) = (from.0, ships.iter().next()) {
        **eye = Transform::from_translation(ship.transform_point(from)).looking_at(ship.transform_point(Vec3::new(0.0, -0.15, -3.55)), Vec3::Y);
    }
}

/// Seconds by the clock on the wall, which the world's time need not follow. A
/// frame counts for a second at most: `mt spare` may have had us stand still.
#[derive(Default)]
struct Stopwatch(Option<Instant>, f32);

impl Stopwatch {
    fn read(&mut self) -> f32 {
        let since = self.0.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
        self.1 += since.min(1.0);
        self.1
    }
}

fn give_up(mut watch: Local<Stopwatch>, mut exit: MessageWriter<AppExit>) {
    if watch.read() > 180.0 {
        println!("FAIL  the area never finished loading");
        exit.write(AppExit::error());
    }
    // With nothing to draw this would go round thousands of times a second.
    if blind() {
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Each leg has a limit in the world's time; this is for a world that hangs or crawls.
fn hurry_up(mut watch: Local<Stopwatch>, run: Res<Run>, mut exit: MessageWriter<AppExit>) {
    // Drawn by a processor, a film of thirty seconds takes most of an hour: `MINDTIDE_PATIENCE` in seconds.
    let patience = std::env::var("MINDTIDE_PATIENCE").ok().and_then(|p| p.parse().ok()).unwrap_or(900.0);
    if watch.read() > patience {
        println!("FAIL  not done after {:.0} minutes, at leg {} of {}", patience / 60.0, run.index + 1, run.legs.len());
        exit.write(AppExit::error());
    }
}

fn drive(
    time: Res<Time>,
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut intent: ResMut<PlayerIntent>,
    (panel, area): (Res<PanelOpen>, Res<CurrentArea>),
    sea: crate::world::water::Sea,
    player: Single<(&mut Motion, &mut MoveMode, &mut Swim, &Moves)>,
    (things, sights): (Query<(&Name, &GlobalTransform)>, Query<(&Name, &Visibility)>),
    (mut lamps, standing, picture): (Query<&mut crate::world::hand_lamp::HandLamp>, Query<&crate::world::lamps::StandingLamp>, Option<Res<crate::world::offscreen::Picture>>),
    mut ships: Query<&mut crate::world::ship::Ship>,
    mut asks: MessageWriter<ToGame>,
    mut told: MessageReader<ToUi>,
    mut exit: MessageWriter<AppExit>,
    (now, tent): (Option<Res<crate::world::day::Now>>, Res<crate::world::big_tent::Doorway>),
    (space, solids): (avian3d::prelude::SpatialQuery, Query<(Option<&Name>, Option<&ChildOf>, &avian3d::prelude::CollisionLayers, &avian3d::prelude::Position), Without<Motion>>),
    (mut struck, mut portals, mut graphics, mut switches): (MessageReader<crate::world::Struck>, ResMut<crate::world::see_through::Portals>, ResMut<crate::graphics::Graphics>, ResMut<crate::switches::Switches>),
) {
    if !run.begun {
        run.begun = true;
        // `mt walk` waits for this line before it starts the next one: everything is loaded.
        println!("the walk begins");
    }
    let (mut motion, mut mode, mut swim, moves) = player.into_inner();
    let run = &mut *run;
    intent.travel = Vec3::ZERO;
    for word in told.read() {
        if let ToUi::Answer { text, .. } = word {
            println!("      it says: {text}");
            run.heard.push_str(text);
        }
    }

    let Some(mut leg) = run.legs.get(run.index).cloned() else {
        if unbuilt(&mut run.waited) {
            return;
        }
        // The last pictures of a film are still on their way to the disk.
        if run.shots.is_some() && run.lingered < 4.0 {
            run.lingered += time.delta_secs();
            if let Ok(mut outside) = crate::world::body::OUTSIDE.lock() {
                *outside = None;
            }
            return;
        }
        println!("{} legs, {} failed", run.legs.len(), run.failures);
        let [searches, longest] = [&crate::player::motion::SEARCHES, &crate::player::motion::LONGEST_SEARCH].map(|n| n.load(std::sync::atomic::Ordering::Relaxed));
        if searches > 0 {
            println!("a way round a trunk: looked for {searches} times, at the longest {:.2} ms", longest as f32 / 1000.0);
        }
        exit.write(if run.failures == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };

    if let Ok(mut outside) = crate::world::body::OUTSIDE.lock() {
        *outside = leg.outside;
    }
    if let Some(what) = &leg.at {
        let found = things.iter().filter(|(n, _)| n.starts_with(what.as_str())).min_by_key(|(n, _)| n.as_str());
        let Some((_, there)) = found else {
            println!("FAIL  {}: nothing here is called {what}", leg.name);
            run.failures += 1;
            run.index += 1;
            return;
        };
        let p = there.translation();
        leg.from = Some([p.x - 2.5, p.y + 0.9, p.z]);
        leg.to = [p.x + 2.5, p.z];
    }

    let thing = leg.moves.as_ref().and_then(|w| things.iter().find(|(n, _)| n.as_str() == w)).map(|(_, t)| t.translation());
    if run.settling.is_some() && leg.strike {
        let place = |name: &str| things.iter().find(|(n, _)| n.as_str() == name).map(|(_, t)| t.translation());
        let (Some(sword), Some(post)) = (place("Sword"), place(leg.strikes.as_deref().unwrap_or("Practice_Post"))) else {
            println!("FAIL  no sword or no post at {}", leg.name);
            run.failures += 1;
            (run.settling, run.index) = (None, run.index + 1);
            return;
        };
        // Seconds since arriving; what was struck so far is counted in `passed`.
        let before = run.rowing;
        run.rowing += time.delta_secs();
        let now = run.rowing;
        let at = |t: f32| before < t && now >= t;
        intent.look_towards(motion.pos + Vec3::Y * 0.75, if now < 0.8 { sword } else { post + Vec3::Y * 1.2 });
        // Unless it is in the hand already.
        intent.grab = at(0.5) && sword.distance(motion.pos) > 1.2;
        intent.use_hand = [1.2, 2.2, 3.2].into_iter().any(at);
        intent.using = (3.2..4.0).contains(&now);
        for hit in struck.read() {
            let what = things.get(hit.body).map_or("something without a name", |(n, _)| n.as_str());
            println!("      struck {what} at {:.2?}, as hard as {:.2}, {now:.2} s after arriving", hit.at, hit.push.length());
            run.passed += leg.strikes.as_ref().is_none_or(|it| it == what) as usize;
        }
        if let Some(dir) = &run.shots {
            for (t, name) in [(1.0, "in-the-hand"), (1.42, "light"), (3.9, "lifted"), (4.12, "heavy"), (4.3, "after")] {
                if at(t) {
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-{name}.png", run.index)));
                }
            }
        }
        if now > 5.5 {
            let ok = run.passed == 3;
            println!("{}  {} was struck {} times of 3", if ok { "ok  " } else { "FAIL" }, leg.strikes.as_deref().unwrap_or("the post"), run.passed);
            run.failures += !ok as u32;
            (run.settling, run.rowing, run.passed, run.index) = (None, 0.0, 0, run.index + 1);
        }
        return;
    }
    let hits = struck.read().copied().collect::<Vec<_>>();
    if run.settling.is_some() && let Some(name) = &leg.take {
        let there = things.iter().find(|(n, _)| n.as_str() == name).map(|(_, t)| t.translation());
        // Its stand may come later than the ground does. A minute of it is enough.
        if run.rowing == 0.0 && run.late < 60.0 && there.is_none_or(|t| t.distance(motion.pos) > 5.0) {
            run.late += time.delta_secs();
            return;
        }
        let before = run.rowing;
        run.rowing += time.delta_secs();
        let now = run.rowing;
        let Some(there) = there else {
            println!("FAIL  there is no {name} at {}", leg.name);
            run.failures += 1;
            (run.settling, run.rowing, run.index) = (None, 0.0, run.index + 1);
            return;
        };
        if now < 0.7 {
            intent.look_towards(motion.pos + Vec3::Y * 0.75, there);
        }
        intent.grab = before < 0.5 && now >= 0.5;
        if now > 1.0 {
            // What one holds is with one, wherever one looks.
            let far = there.distance(motion.pos + Vec3::Y * 0.75);
            let ok = far < 1.1;
            println!("{}  {name} is {far:.2} m from the eye after G", if ok { "ok  " } else { "FAIL" });
            run.failures += !ok as u32;
            if let Some(dir) = &run.shots {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-take-{name}.png", run.index)));
            }
            (run.settling, run.rowing, run.index) = (None, 0.0, run.index + 1);
        }
        return;
    }
    if run.settling.is_some() && let Some(target) = leg.aim.map(Vec3::from) {
        let before = run.rowing;
        run.rowing += time.delta_secs();
        let now = run.rowing;
        let at = |t: f32| before < t && now >= t;
        intent.look_towards(motion.pos + Vec3::Y * 0.75, target);
        intent.second = (2.0..5.0).contains(&now);
        intent.use_hand = at(1.0) || at(3.5);
        run.passed += hits.len();
        if let Some(dir) = &run.shots {
            for (t, name) in [(0.8, "held"), (1.05, "beam"), (1.9, "mark"), (3.2, "scope"), (3.56, "scope-beam"), (5.8, "marks")] {
                if at(t) {
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-{name}.png", run.index)));
                }
            }
        }
        if now > 6.0 {
            let ok = run.passed == 2;
            println!("{}  the beam struck {} times of 2 at {}", if ok { "ok  " } else { "FAIL" }, run.passed, leg.name);
            run.failures += !ok as u32;
            (run.settling, run.rowing, run.passed, run.index) = (None, 0.0, 0, run.index + 1);
        }
        return;
    }
    if run.settling.is_some() && let Some(two) = leg.portals {
        portals.0 = two.map(|[at, out]| Some(crate::world::portal::Portal::on(at.into(), out.into(), Vec3::X)));
    }
    if run.settling.is_some() && let Some([blue, orange]) = leg.shoot.map(|two| two.map(Vec3::from)) {
        let before = run.rowing;
        run.rowing += time.delta_secs();
        let now = run.rowing;
        let at = |t: f32| before < t && now >= t;
        let eye = motion.pos + Vec3::Y * 0.75;
        if now < 5.0 {
            intent.look_towards(eye, if (1.0..2.0).contains(&now) { orange } else { blue });
        }
        intent.use_hand = at(0.5);
        // However long a picture takes, one of them has it pressed.
        intent.second = before < 1.6 && now >= 1.5;
        let [Some(first), Some(second)] = portals.0 else {
            if now > 4.0 {
                println!("FAIL  only {:?} opened at {}", portals.0.map(|p| p.map(|p| p.at)), leg.name);
                run.failures += 1;
                (run.settling, run.rowing, run.index) = (None, 0.0, run.index + 1);
            }
            return;
        };
        // In it goes, and stands still once it is through.
        let through = motion.pos.distance(second.at) < motion.pos.distance(first.at);
        run.passed |= through as usize;
        intent.travel = if now > 3.5 && run.passed == 0 { Vec3::Z } else { Vec3::ZERO };
        if let Some(dir) = &run.shots {
            for (t, name) in [(0.6, "shot"), (3.4, "both-open"), (4.3, "going"), (6.9, "after")] {
                if at(t) {
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-{name}.png", run.index)));
                }
            }
        }
        if now > 7.0 {
            // And the orange one is where it was shot to, not where an earlier shot had left it.
            let ok = run.passed == 1 && second.at.distance(orange) < 1.5;
            println!("{}  through a portal: from {:.1?} to {:.1?} (shot at {orange:.1?}), now at {:.1?}", if ok { "ok  " } else { "FAIL" }, first.at, second.at, motion.pos);
            run.failures += !ok as u32;
            (run.settling, run.rowing, run.passed, run.index) = (None, 0.0, 0, run.index + 1);
        }
        return;
    }
    if run.settling.is_some() && !leg.fly.is_empty() {
        let Some(hold) = leg.fly.get(run.passed) else {
            (run.settling, run.rowing, run.passed) = (None, 0.0, 0);
            run.index += 1;
            return;
        };
        let first = run.rowing == 0.0;
        run.rowing += time.delta_secs();
        run.strides.push(time.delta_secs() * 1000.0);
        intent.travel = Vec3::new(hold.turn, hold.rise, hold.ahead);
        intent.sprint = hold.hurry;
        let each = |s: f32| (run.rowing / s).floor() != ((run.rowing - time.delta_secs()) / s).floor();
        intent.interact = first && hold.board || hold.aboard && *mode != MoveMode::Ride && each(1.0);
        intent.change_view = first && hold.view;
        intent.light = first && hold.light;
        commands.insert_resource(Watched(hold.watch.map(Vec3::from)));
        if first
            && let Some(harm) = &hold.harm
            && let Ok(mut ship) = ships.single_mut()
        {
            // Off for whoever plays, it is still walked.
            if !switches.on("ship_breaks") {
                switches.turn("ship_breaks");
            }
            if harm == "end" { ship.blow_up() } else { ship.worse() }
        }
        if let Some([way, up]) = hold.look {
            let (way, up) = (way.to_radians(), up.to_radians());
            intent.look_along(Vec3::new(way.cos() * up.cos(), up.sin(), way.sin() * up.cos()));
        }
        let nth = (run.rowing * hold.film) as u32;
        if hold.film > 0.0
            && nth != ((run.rowing - time.delta_secs()).max(0.0) * hold.film) as u32
            && let Some(dir) = &run.shots
        {
            let shot = picture.as_ref().map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
            commands.spawn(shot).observe(save_to_disk(format!("{dir}/{:02}-{:02}-{nth:03}.jpg", run.index, run.passed)));
        }
        // A film without the one it is about is no use: on a slow machine one's own body comes last.
        let undressed = run.shots.is_some() && !DRESSED.load(Ordering::Relaxed);
        // Not for ever, or a fault in boarding would never be told.
        if run.rowing < hold.seconds || hold.aboard && *mode != MoveMode::Ride && run.rowing < 120.0 || hold.ready && (unbuilt(&mut run.waited) || undressed && run.rowing < 60.0) {
            return;
        }
        if hold.aboard && *mode != MoveMode::Ride {
            println!("FAIL  {}: never got aboard", leg.name);
            run.failures += 1;
        }
        let Ok(ship) = ships.single_mut() else {
            println!("FAIL  there is no ship");
            run.failures += 1;
            run.index += 1;
            (run.settling, run.rowing, run.passed) = (None, 0.0, 0);
            return;
        };
        let c = ship.craft();
        let on = if *mode == MoveMode::Ride { format!("{:?}", c.footing) } else { mode.label().into() };
        let ok = hold.on.as_ref().is_none_or(|want| *want == on)
            && hold.feet.is_none_or(|h| (motion.feet().y - h).abs() < 0.12)
            && hold.above.is_none_or(|h| c.pos.y >= h)
            && hold.pace.is_none_or(|p| c.vel.length() >= p)
            && (!hold.rolls || c.whirl() != 0.0);
        println!("{}  {} part {}: on {on}, at {:.1?}, {:.1} m/s, power {:.2}, feet {:.2?}", if ok { "ok  " } else { "FAIL" }, leg.name, run.passed, c.pos, c.vel.length(), c.power, motion.feet());
        run.failures += !ok as u32;
        // What this part of the flight cost, picture by picture: only a drawn walk says something by it.
        let strides = std::mem::take(&mut run.strides);
        let late = strides.iter().filter(|ms| **ms > 33.0).count();
        println!("      {} pictures, {:.1} ms on average, the slowest {:.1}, {late} over 33 ms", strides.len(), strides.iter().sum::<f32>() / strides.len().max(1) as f32, strides.iter().copied().fold(0.0, f32::max));
        if let (Some(shot), Some(dir)) = (&hold.shot, &run.shots) {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-{shot}.png", run.index)));
        }
        run.passed += 1;
        run.rowing = 0.0;
        return;
    }
    if run.settling.is_some() && !leg.row.is_empty() {
        let before = run.rowing;
        run.rowing += time.delta_secs();
        let every = |s: f32| (before / s).floor() != (run.rowing / s).floor();
        let done = if run.rowing > 60.0 {
            Some(false)
        } else if run.passed < leg.row.len() {
            if *mode != MoveMode::Row {
                if leg.by_foot {
                    let here = motion.feet();
                    let boat = things.iter().filter(|(n, _)| n.contains("Rowboat")).map(|(_, t)| t.translation());
                    if let Some(boat) = boat.min_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here))) {
                        intent.look_along((boat - here).with_y(0.0));
                    }
                    intent.travel.z = 1.0;
                } else {
                    intent.interact = every(0.5);
                }
                (run.rowing > if leg.by_foot { 15.0 } else { 5.0 }).then_some(false)
            } else {
                // The one that is being rowed: on the island an old one lies ashore by the lagoon too.
                let here = motion.feet();
                let boat = things
                    .iter()
                    .filter(|(n, _)| n.contains("Rowboat"))
                    .map(|(_, t)| *t)
                    .min_by(|a, b| a.translation().distance_squared(here).total_cmp(&b.translation().distance_squared(here)))
                    .unwrap_or_default();
                let goal = Vec3::new(leg.row[run.passed][0], 0.0, leg.row[run.passed][1]);
                let way = (goal - boat.translation()).with_y(0.0);
                let off = boat.right().dot(way.normalize_or_zero());
                let ahead = boat.forward().dot(way) > 0.0;
                intent.travel.x = if ahead { (off * 2.5).clamp(-1.0, 1.0) } else { off.signum() };
                intent.travel.z = if ahead && off.abs() < 0.5 { 1.0 } else { 0.0 };
                if every(2.5) {
                    println!("      {:5.1} s  at {:6.1?}  bow {:5.2?}  off {off:.2}", run.rowing, boat.translation(), boat.forward().as_vec3());
                }
                if every(2.5) && let Some(dir) = &run.shots {
                    let file = format!("{dir}/{:02}-row-{:02}.png", run.index, run.rowing as u32);
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
                }
                // Once she took her rower for a sandbank, and rose under them.
                let high = boat.translation().y - sea.level().unwrap_or(0.0);
                let flies = leg.by_foot && high > 0.8;
                if flies {
                    println!("      the boat is {high:.1} m over the water");
                }
                if way.length() < 2.0 {
                    println!("      rowed to {:.1?} in {:.1} s", boat.translation(), run.rowing);
                    run.passed += 1;
                }
                flies.then_some(false)
            }
        } else if leg.by_foot {
            // Nothing held, or one would walk straight into her again.
            intent.travel = Vec3::ZERO;
            if *mode == MoveMode::Row {
                intent.jump = every(0.5);
                None
            } else {
                Some(true)
            }
        } else if *mode == MoveMode::Row {
            // Still gliding in: keep asking to be let off.
            intent.travel.z = 0.6;
            intent.interact = every(0.5);
            None
        } else {
            motion.ground.is_some().then_some(true)
        };
        if let Some(ok) = done {
            let feet = motion.feet();
            println!("{}  rowed {} of {} points in {:.1} s and stood at {feet:.2?}", if ok { "ok  " } else { "FAIL" }, run.passed, leg.row.len(), run.rowing);
            if !ok {
                println!("      by then: {:?}", *mode);
            }
            run.failures += !ok as u32;
            (run.settling, run.rowing, run.passed) = (None, 0.0, 0);
            run.index += 1;
        }
        return;
    }
    if let Some(frames) = &mut run.settling {
        if let Some(there) = &leg.door_to {
            if area.id == *there {
                println!("ok    the door led to {there}");
                run.settling = None;
                run.index += 1;
                return;
            }
            // Give the interaction a moment to notice the door, then press E once.
            intent.interact = *frames == 20;
            *frames -= 1;
            if *frames == 0 {
                println!("FAIL  the door did not lead to {there}");
                run.failures += 1;
                run.settling = None;
                run.index += 1;
            }
            return;
        }
        if let Some(look) = leg.look {
            // Eyes on the thing until it is in our hands.
            let first = thing.filter(|_| leg.grab && *frames > THROW_FRAME + GRAB_TIME - 3);
            intent.look_towards(motion.pos + Vec3::Y * 0.75, first.map_or(look.into(), |t| t + Vec3::Y * 0.1));
        }
        let start = if leg.grab { THROW_FRAME + GRAB_TIME } else { THROW_FRAME };
        intent.grab = leg.grab && *frames == start - 2;
        intent.throw = leg.throw && leg.grab && *frames == THROW_FRAME;
        intent.pebble = leg.throw && !leg.grab && *frames == THROW_FRAME;
        if leg.press && *frames == SETTLE_FRAMES - 5 {
            intent.interact = true;
        }
        if leg.crouch && *frames == SETTLE_FRAMES - 5 {
            intent.crouch = true;
        }
        if leg.climb {
            // Once it is offered, and again if a wave came in between.
            let press = *frames <= CLIMB_FRAMES - 5 && *frames > CLIMB_FRAMES - 60 && matches!(*swim, Swim::Yes { under: false, ledge: true, .. });
            intent.jump = press;
            run.presses = (run.presses.0 + (press && !run.presses.1) as u32, press);
            // A deck in the swell drops away from under the feet for a moment: to have stood on it just before counts.
            run.stood = *swim == Swim::No && (motion.ground.is_some() || run.stood && *frames < 20);
            if *frames == 5 {
                let ok = run.stood;
                println!("{}  climbed out at {}, feet at {:.2}", if ok { "ok  " } else { "FAIL" }, leg.name, motion.feet().y);
                println!("      Space pressed {} time(s); now {:?}, on ground {}", run.presses.0, *swim, motion.ground.is_some());
                if !ok {
                    println!("FAIL  {}: {:?}, on ground {}", leg.name, *swim, motion.ground.is_some());
                }
                run.failures += !ok as u32;
            }
        }
        if leg.sit {
            intent.interact = *frames == SETTLE_FRAMES - 5;
            if *frames == 5 {
                let ok = *mode == MoveMode::Sit;
                println!("{}  sat down on {}", if ok { "ok  " } else { "FAIL" }, leg.name);
                run.failures += !ok as u32;
            }
        }
        if *frames == 25 && leg.douse {
            lamps.iter_mut().for_each(|mut l| l.lit = false);
        }
        // The step to the seat takes its time.
        if *frames == 20 && leg.sit && *mode != MoveMode::Sit && run.lingered < 1.5 {
            run.lingered += time.delta_secs();
            return;
        }
        if *frames == 20 && run.lingered < leg.linger {
            run.lingered += time.delta_secs();
            // Where one is meanwhile, twice a second: nobody is to slip off a roof, and off steep rock everybody.
            if leg.outside.is_some() && (run.lingered * 2.0).floor() > ((run.lingered - time.delta_secs()) * 2.0).floor() {
                let (feet, lies) = (motion.feet(), motion.ground.map_or(-1.0, |up| up.y.clamp(-1.0, 1.0).acos().to_degrees()));
                println!("      {:.1} s: feet at {:.2}, {:.2}, {:.2}, it slopes by {lies:.0}, slips {:.2?}", run.lingered, feet.x, feet.y, feet.z, moves.slips().map(|s| s.speed));
            }
            let now = std::time::Instant::now();
            if let Some(before) = run.ticked.replace(now) {
                run.ticks.push((now - before).as_secs_f32() * 1000.0);
            }
            return;
        }
        // What waits for its shader is missing from the picture: the pond stood empty in the first ones of a walk.
        if *frames == 16 && run.shots.is_some() && unbuilt(&mut run.waited) {
            return;
        }
        *frames -= 1;
        if *frames == 15
            && let Some(dir) = &run.shots
        {
            let file = format!("{dir}/{:02}-{}.png", run.index, leg.name.replace(' ', "-"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        }
        if *frames == 0 {
            if let Some(what) = &leg.moves {
                let far = thing.zip(run.thing_was).map_or(0.0, |(now, was)| now.distance(was));
                println!("{}  {what} moved {far:.2} m, to {:.3?}", if far > 0.5 { "ok  " } else { "FAIL" }, thing.unwrap_or_default());
                run.failures += (far <= 0.5) as u32;
            }
            if let Some(what) = &leg.gone {
                let ok = sights.iter().find(|(n, _)| n.as_str() == what).is_some_and(|(_, seen)| *seen == Visibility::Hidden);
                println!("{}  {what} is {}", if ok { "ok  " } else { "FAIL" }, if ok { "gone" } else { "still there, or was never" });
                run.failures += !ok as u32;
            }
            if let Some(want) = leg.lamp {
                let lit = lamps.iter().any(|l| l.lit);
                println!("{}  the lantern is {}", if lit == want { "ok  " } else { "FAIL" }, if lit { "alight" } else { "out" });
                run.failures += (lit != want) as u32;
            }
            for (name, want) in &leg.burns {
                let which = area.layout.lights.iter().position(|l| l.name == *name).map(|i| i + area.layout.beacons.len()).or((name == "great_light").then_some(0));
                let of_its_own = standing.iter().find(|l| l.name() == name).map(|l| l.lit);
                let bright = of_its_own.or(which.zip(now.as_ref()).map(|(i, now)| now.lamps[i])).unwrap_or(-1.0);
                let ok = bright == if *want { 1.0 } else { 0.0 };
                println!("{}  {name} burns at {bright:.2}", if ok { "ok  " } else { "FAIL" });
                run.failures += !ok as u32;
            }
            if let Some(words) = &leg.says {
                let ok = run.heard.contains(words.as_str());
                println!("{}  it should say: {words}", if ok { "ok  " } else { "FAIL" });
                run.failures += !ok as u32;
            }
            run.settling = None;
            run.lingered = 0.0;
            run.ticked = None;
            if run.ticks.len() > 20 {
                let mut ticks = std::mem::take(&mut run.ticks);
                ticks.sort_by(f32::total_cmp);
                println!("      {} pictures meanwhile: {:.1} ms on average, one in twenty over {:.1}, the slowest {:.1}", ticks.len(), ticks.iter().sum::<f32>() / ticks.len() as f32, ticks[ticks.len() * 19 / 20], ticks[ticks.len() - 1]);
            }
            run.ticks.clear();
            run.index += 1;
        }
        return;
    }

    if run.elapsed == 0.0 {
        if let Some(name) = leg.along.take() {
            let Some(there) = things.iter().find(|(n, _)| n.as_str() == name).map(|(_, t)| *t) else {
                println!("FAIL  there is no {name} for {}", leg.name);
                run.failures += 1;
                run.index += 1;
                return;
            };
            let place = |x: f32, z: f32| there.transform_point(Vec3::new(x, 0.0, z)).xz();
            let level = |[x, y, z]: [f32; 3]| { let p = place(x, z); [p.x, y, p.y] };
            (leg.from, leg.look, leg.to) = (leg.from.map(level), leg.look.map(level), place(leg.to[0], leg.to[1]).into());
            run.legs[run.index] = leg.clone();
        }
        if let Some(place) = leg.ship {
            ships.iter_mut().for_each(|mut ship| ship.park(place));
        }
        if let Some(from) = leg.from {
            *motion = Motion::standing_at(from.into());
            *mode = MoveMode::Walk;
            *swim = Swim::No;
        }
        if let Some(far) = leg.leave_boat {
            let boat = things.iter().filter(|(n, _)| n.contains("Rowboat")).map(|(_, t)| t.translation());
            let boat = boat.min_by(|a, b| a.distance_squared(motion.pos).total_cmp(&b.distance_squared(motion.pos)));
            let away = boat.map_or(Vec3::ZERO, |b| (motion.pos - b).with_y(0.0).normalize_or_zero());
            leg.to = (motion.pos + away * far).xz().into();
            run.legs[run.index].to = leg.to;
        }
        run.start = motion.pos;
        run.last = motion.pos;
        run.furthest = 0.0;
        run.past = 0;
        run.keyed = 0;
        run.walled = (0, false);
        run.hangs = (false, 0.0, 0.0);
        run.aside = 0.0;
        run.rescued = false;
        run.thing_was = thing;
        run.strides.clear();
        if let Some(word) = &leg.plants {
            graphics.name(crate::graphics::What::Plants, word);
        }
    } else {
        run.strides.push(time.delta_secs() * 1000.0);
    }
    run.elapsed += time.delta_secs();
    if leg.film
        && (run.elapsed * 2.0) as u32 != ((run.elapsed - time.delta_secs()) * 2.0) as u32
        && let Some(dir) = &run.shots
    {
        let name = leg.name.replace(' ', "-");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:02}-{name}-{:04}.png", run.index, (run.elapsed * 100.0) as u32)));
    }
    run.furthest = run.furthest.max((motion.pos - run.start).with_y(0.0).length());
    let line = (Vec3::new(leg.to[0], 0.0, leg.to[1]) - run.start).with_y(0.0).normalize_or_zero();
    run.aside = run.aside.max((motion.pos - run.start).with_y(0.0).cross(line).y.abs());
    // Nothing but a rescue moves the body this far in one frame, unless that took long at a run.
    // Nor does the tent's opening, which lets one down into its hall or lifts one out.
    let through = tent.holds(motion.pos) != tent.holds(run.last) && tent.0.is_some_and(|(_, down)| ((motion.pos.y - run.last.y).abs() - down).abs() < 0.5);
    // Nor does the hop glass, which whoever throws it goes after.
    let through = through || leg.sprint.as_ref().is_some_and(|keys| keys.iter().any(|(key, _)| key == "use"));
    let leapt = !through && motion.pos.distance(run.last) > 1.5f32.max(20.0 * time.delta_secs());
    if leapt {
        println!("      from {:.2} to {:.2} in one frame of {:.0} ms", run.last, motion.pos, time.delta_secs() * 1000.0);
    }
    run.rescued |= leapt;
    let on_wall = moves.wall().is_some();
    run.walled = (run.walled.0 + usize::from(on_wall && !run.walled.1), on_wall);
    if leg.sprint.is_some() && (run.elapsed / 0.1) as u32 != ((run.elapsed - time.delta_secs()) / 0.1) as u32 {
        let (f, v) = (motion.feet(), motion.vel);
        let how = match (motion.low, motion.ground.is_some()) {
            (true, true) => "low",
            (true, false) => "low, in the air",
            (false, true) => "upright",
            _ if on_wall => "on the wall",
            (false, false) => "in the air",
        };
        println!("      {:.1} s  {:.2} {:.2} {:.2}  {:.1} m/s  {how}", run.elapsed, f.x, f.y, f.z, v.with_y(0.0).length());
    }
    run.last = motion.pos;

    if matches!(leg.expect, Expect::Free) {
        const JUMPS: f32 = 0.9;
        const LETS_GO: f32 = 1.8;
        const STUCK: f32 = 3.0;
        let dt = time.delta_secs();
        (intent.jump, intent.crouch, intent.travel, intent.sprint) = (false, false, Vec3::ZERO, false);
        let stands = motion.ground.is_some() || matches!(*swim, Swim::Yes { .. });
        if !run.hangs.0 {
            // It is set down a little above the ground. Where that is inside of something it does not count.
            run.hangs.0 = stands;
            if stands {
                (run.start, run.elapsed) = (motion.pos, dt);
            } else if run.elapsed < 3.0 {
                return;
            }
        }
        let still = !stands && motion.vel.length() < 0.3;
        let was = run.hangs.1;
        run.hangs.1 = if still { was + dt } else { 0.0 };
        run.hangs.2 = run.hangs.2.max(run.hangs.1);
        let passed = |at: f32| was < at && run.hangs.1 >= at;
        (intent.jump, intent.crouch) = (passed(JUMPS), passed(LETS_GO));
        let gone = Vec2::from(leg.to).distance(motion.pos.xz()) < ARRIVED;
        if run.hangs.0 && run.hangs.1 < STUCK && run.elapsed < 9.0 && !(run.elapsed > 2.2 && stands) {
            if run.elapsed < 2.0 && !gone {
                intent.look_towards(motion.pos, Vec3::new(leg.to[0], motion.pos.y, leg.to[1]));
                (intent.travel, intent.sprint) = (Vec3::Z, leg.sprint.is_some());
                if run.keyed == 0 && run.furthest > leg.jumps {
                    (intent.jump, run.keyed) = (true, 1);
                }
            }
            return;
        }
        let ok = !run.hangs.0 || stands && !run.rescued;
        run.failures += !ok as u32;
        let (feet, how) = (motion.feet(), if !run.hangs.0 { "never stood" } else if run.rescued { "was thrown" } else if stands { "stands" } else { "HANGS" });
        println!("{}  {} {how}: feet at {:.2} {:.2} {:.2}, hung {:.1} s", if ok { "ok  " } else { "FAIL" }, leg.name, feet.x, feet.y, feet.z, run.hangs.2);
        run.elapsed = 0.0;
        run.settling = Some(2);
        return;
    }

    if leg.through.get(run.past).is_some_and(|p| Vec2::from(*p).distance(motion.pos.xz()) < 0.3) {
        run.past += 1;
    }
    let to = leg.through.get(run.past).unwrap_or(&leg.to);
    let goal = Vec3::new(to[0], motion.pos.y, to[1]);
    let left = Vec2::from(leg.to).distance(motion.pos.xz()) + (leg.through.len() - run.past) as f32;
    let time_limit = TIME_LIMIT + leg.through.len() as f32;
    let seated = leg.into_boat && *mode == MoveMode::Row;
    let arrived = left < ARRIVED || seated;
    // A step down into something afloat is longer at low water: land first.
    if arrived && leg.afloat && motion.ground.is_none() && *swim == Swim::No && run.elapsed < time_limit {
        intent.travel = Vec3::ZERO;
        return;
    }
    // Under the crest of a wave nobody is offered the edge. As a player does, come up and wait for it, in the time there is.
    let offered = matches!(*swim, Swim::Yes { under: false, ledge: true, .. });
    if arrived && leg.climb && !offered && run.elapsed < time_limit {
        intent.look_towards(motion.pos, goal);
        intent.travel = Vec3::ZERO;
        return;
    }
    if !arrived && !run.rescued && run.elapsed < time_limit {
        let from = motion.pos;
        let down = leg.dive.map_or(0.0, |d| (from.y - (sea.here(from).map_or(sea.tide.height, |(_, level)| level) - d)).clamp(-2.0, 2.0));
        intent.look_towards(from, if leg.backward { from * 2.0 - goal } else { goal - Vec3::Y * down });
        intent.travel = if leg.backward { Vec3::NEG_Z } else { Vec3::Z };
        intent.sprint = leg.sprint.is_some();
        (intent.grab, intent.throw, intent.use_hand) = (false, false, false);
        if let Some((key, at)) = leg.sprint.as_ref().and_then(|keys| keys.get(run.keyed))
            && Vec2::from(*at).distance(from.xz()) < 0.4
            && key.split_once(':').is_none_or(|(_, high)| high.parse().is_ok_and(|high: f32| motion.feet().y >= high))
        {
            println!("      {key} at {:.1?}, feet at {:.2}, {:.1} m/s", from.xz(), motion.feet().y, motion.vel.with_y(0.0).length());
            (intent.jump, intent.crouch) = (key.starts_with("jump"), key == "crouch");
            (intent.grab, intent.throw, intent.use_hand) = (key == "grab", key == "throw", key == "use");
            run.keyed += 1;
        }
        return;
    }

    let feet = motion.feet();
    // Whoever sits lower than they would stand is no less in her.
    let height_ok = seated || leg.height.is_none_or(|h| (h + if leg.afloat { sea.tide.height } else { 0.0 } - feet.y).abs() < 0.35);
    let ok = !panel.0
        && height_ok
        && run.walled.0 >= leg.walls
        && match leg.expect {
            // Whoever is to leave the boat must not have been taken aboard on the way.
            Expect::Reach => arrived && (leg.leave_boat.is_none() || *mode != MoveMode::Row),
            // It has to have walked up to the thing, not just stood still.
            // Sliding round a trunk counts: it was not walked through.
            Expect::Blocked => (!arrived || run.aside > 0.2) && !run.rescued && run.furthest > 0.25,
            Expect::Rescued => run.rescued && feet.y > 0.0,
            Expect::Free => false,
        };
    run.failures += !ok as u32;
    println!(
        "{}  {} (expected {:?}): feet at {:.2}, {:.2}, {:.2}, walked {:.2} m, {:.2} m aside, {:.2} m short, {:.1} s, {}",
        if ok { "ok  " } else { "FAIL" },
        leg.name, leg.expect, feet.x, feet.y, feet.z, run.furthest, run.aside, left, run.elapsed,
        motion.ground.map_or("no ground".into(), |up| format!("the ground slopes by {:.0} degrees", up.y.clamp(-1.0, 1.0).acos().to_degrees()))
    );
    if !ok {
        // What is right beside the body: that is what holds it.
        use avian3d::math::*;
        let round = avian3d::prelude::Collider::capsule(crate::player::motion::BODY_RADIUS + 0.06, 2.0 * motion.half() - 2.0 * crate::player::motion::BODY_RADIUS);
        let filter = avian3d::prelude::SpatialQueryFilter::from_mask(!crate::player::motion::LOOSE);
        let holds = crate::player::motion::boughs_hold(&space, &motion);
        for one in space.shape_intersections(&round, motion.pos.real(), Quat::IDENTITY, &filter) {
            let Ok((name, of, layers, at)) = solids.get(one) else { continue };
            let name = name.or_else(|| of.and_then(|of| solids.get(of.parent()).ok()?.0)).map_or("nameless", |n| n.as_str());
            println!("      beside it: {name}, layers {:#x}, at {:.1} {:.1} {:.1}; ground {}, low {}, boughs hold {holds}", layers.memberships.0, at.x, at.y, at.z, motion.ground.is_some(), motion.low);
        }
    }
    if leg.plants.is_some() && run.strides.len() > 20 {
        let mut strides = std::mem::take(&mut run.strides);
        strides.sort_by(f32::total_cmp);
        let late = strides.iter().filter(|ms| **ms > 33.0).count();
        println!("      {} pictures while walking: middle {:.1} ms, one in twenty over {:.1}, the slowest {:.1}, {late} over 33 ms", strides.len(), strides[strides.len() / 2], strides[strides.len() * 19 / 20], strides[strides.len() - 1]);
    }
    if leg.into_boat {
        println!("      {}", if seated { "at the oars already" } else { "stands in her" });
    }
    run.elapsed = 0.0;
    run.presses = (0, false);
    run.stood = false;
    run.heard.clear();
    asks.write_batch(leg.ask.iter().cloned());
    run.settling = Some(if leg.grab { THROW_FRAME + GRAB_TIME } else if leg.throw || leg.moves.is_some() { THROW_FRAME + 1 } else if leg.climb { CLIMB_FRAMES } else { SETTLE_FRAMES });
}
