//! What every picture cost, and why one came late: for the owner's words "real dial down into everything" (note 119).
//!
//! `Ring` keeps the last pictures: the stages each went through on the processor, here and where it is drawn, the dearest named parts
//! (`survey::watch`), and what was new. A picture over `SLOW` ms is written down with the second before and after it and with its cause:
//! whatever grew most against its own middle value just before. Where nothing explains it, it says "unknown": the share of
//! those tells how good this is. One file for a run, `~/.local/state/mindtide/runs/<seconds>-<version>.jsonl`, by a thread of its own:
//! a line a second, one for every slow picture, one a minute with how many pictures took how long. Numbers and places only.
//! The switch is `telemetry`, read when the game starts. Desktop only.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use avian3d::prelude::PhysicsSystems;
use bevy::app::MainScheduleOrder;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::ui::UiSystems;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;
use serde_json::{Value, json};

use crate::dev::{DevList, Tool};
use crate::graphics::Graphics;
use crate::player::motion::Motion;
use crate::state::AppState;
use crate::switches::Switches;
use crate::world::origin::Origin;

/// Milliseconds: a picture longer than this is written down.
const SLOW: f32 = 25.0;
/// So many pictures are kept: two minutes at 164 a second.
const KEPT: usize = 20_000;
/// The middle value is that of so many pictures before.
const BEFORE: usize = 90;
/// Seconds before and after a slow picture that go with it.
const ROUND: f32 = 1.0;
/// So many records in ten seconds, the others only counted.
const MOST_IN_TEN: u32 = 500;
/// Bytes of one run, and of all of them.
const RUN: u64 = 5_000_000;
const ALL: u64 = 100_000_000;

/// The game's end waits so long for its run to reach the server. What does not arrive goes at the next start.
const PATIENCE: Duration = Duration::from_millis(2500);
/// Seconds after the start before older runs are sent: the world comes first.
const LATER: u64 = 30;
/// Work on threads beside the picture: named, but never the cause.
const BESIDE: [&str; 2] = ["one bed", "one piece"];

/// The stages of a picture. First those of the world, one after the other, then those of the drawing, which goes on beside the next world.
const STAGES: [&str; 11] = [
    "input", "physics", "world", "places", "end", "handing over", // the world
    "takes in", "waits for card or screen", "sorts", "orders", "clears", // the drawing
];
/// Where the drawing begins.
const DRAWING: usize = 6;
/// In this the world waits for the drawing: it is not a cause but the shadow of one.
const HANDING: usize = 5;
const CARD: usize = 7;
const NAMED: usize = 10;

#[derive(Clone, Copy, Default, Debug)]
pub struct Picture {
    /// Seconds since the game began, and milliseconds it took.
    pub at: f32,
    pub took: f32,
    pub stages: [f32; STAGES.len()],
    /// The dearest named parts: which of `names`, in which stage, milliseconds.
    pub parts: [(u8, u8, f32); NAMED],
    /// Ways of drawing learnt, shapes that came.
    pub ways: u16,
    pub shapes: u16,
    pub place: [f32; 3],
    /// One was playing, with the window in front.
    pub counts: bool,
}

/// What a picture was slow by.
#[derive(Debug, PartialEq, Clone)]
pub struct Cause {
    /// A stage, or a part in it. "unknown": nothing explains it.
    pub what: String,
    /// Whether a part is named, or the stage says enough by itself.
    pub known: bool,
    /// Milliseconds over what is usual.
    pub over: f32,
}

#[derive(Resource, Default)]
pub struct Ring {
    pictures: Vec<Picture>,
    next: usize,
    pub names: Vec<&'static str>,
}

impl Ring {
    fn put(&mut self, one: Picture) {
        if self.pictures.len() < KEPT {
            self.pictures.push(one);
        } else {
            self.pictures[self.next] = one;
        }
        self.next = (self.next + 1) % KEPT;
    }

    /// The last one first.
    pub fn back(&self) -> impl Iterator<Item = &Picture> {
        let n = self.pictures.len();
        (0..n).map(move |i| &self.pictures[(self.next + n - 1 - i) % n])
    }

    fn number(&mut self, name: &'static str) -> u8 {
        let known = self.names.iter().position(|n| *n == name);
        known.unwrap_or_else(|| {
            self.names.push(name);
            self.names.len() - 1
        }) as u8
    }

    /// Why the picture that is `ago` pictures old was slow.
    pub fn why(&self, ago: usize) -> Cause {
        let Some(slow) = self.back().nth(ago) else { return Cause { what: "unknown".into(), known: false, over: 0.0 } };
        let before: Vec<&Picture> = self.back().skip(ago + 1).take(BEFORE).collect();
        let usual = |of: &dyn Fn(&Picture) -> f32| {
            let mut all: Vec<f32> = before.iter().map(|p| of(p)).collect();
            all.sort_by(f32::total_cmp);
            all.get(all.len() / 2).copied().unwrap_or(0.0)
        };
        let over = slow.took - usual(&|p| p.took);
        let unknown = Cause { what: "unknown".into(), known: false, over };
        let grew = |s: usize| slow.stages[s] - usual(&|p| p.stages[s]);
        let most = |of: std::ops::Range<usize>| of.map(|s| (s, grew(s))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        let mut stage = most(0..DRAWING);
        if stage.0 == HANDING {
            let drawing = most(DRAWING..STAGES.len());
            // Handing over itself can be dear: what is copied there. Then the drawing did not take longer.
            if drawing.1 > stage.1 * 0.5 {
                stage = drawing;
            }
        }
        if over <= 0.0 || stage.1 < over * 0.5 {
            return unknown;
        }
        let of = |p: &Picture, n: u8| p.parts.iter().filter(|q| q.2 > 0.0 && q.0 == n).map(|q| q.2).sum::<f32>();
        let part = slow
            .parts
            .iter()
            .filter(|p| p.2 > 0.0 && p.1 as usize == stage.0 && !BESIDE.contains(&self.names[p.0 as usize]))
            .map(|p| (p.0, p.2 - usual(&|q| of(q, p.0))))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|p| p.1 > stage.1 * 0.5);
        let name = STAGES[stage.0];
        match part {
            Some((n, _)) => Cause { what: format!("{name}: {}", self.names[n as usize]), known: true, over },
            None if stage.0 >= DRAWING && slow.ways > 0 => Cause { what: format!("{name}: {} new ways of drawing", slow.ways), known: true, over },
            None if stage.0 >= DRAWING && slow.shapes > 20 => Cause { what: format!("{name}: {} new shapes", slow.shapes), known: true, over },
            None => Cause { what: name.into(), known: stage.0 == CARD, over },
        }
    }

    /// All that belongs to a slow picture, as one line of the file.
    fn record(&self, ago: usize) -> Value {
        let slow = self.back().nth(ago).copied().unwrap_or_default();
        let cause = self.why(ago);
        let mut round: Vec<f64> = self.back().skip_while(|p| p.at > slow.at + ROUND).take_while(|p| p.at > slow.at - ROUND).map(|p| tenth(p.took)).collect();
        round.reverse();
        json!({
            "slow": tenth(slow.took), "at": tenth(slow.at), "why": cause.what, "known": cause.known, "over": tenth(cause.over),
            "stages": STAGES.iter().zip(slow.stages).filter(|s| s.1 >= 0.05).map(|(n, t)| (n.to_string(), json!(tenth(t)))).collect::<serde_json::Map<_, _>>(),
            "parts": slow.parts.iter().filter(|p| p.2 >= 0.05).map(|p| (self.names[p.0 as usize].to_string(), json!(tenth(p.2)))).collect::<serde_json::Map<_, _>>(),
            "ways": slow.ways, "shapes": slow.shapes, "place": slow.place.map(tenth), "round": round,
        })
    }
}

/// Not as f32: 16.7 would stand in the file with fifteen figures.
fn tenth(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

/// Which stage the world is in just now.
static STAGE: AtomicU8 = AtomicU8::new(0);
/// When the last mark of the world was set, and what the stages took since the picture began.
static WORLD: Mutex<Marks> = Mutex::new(Marks::new());
static DRAWS: Mutex<Marks> = Mutex::new(Marks::new());
static PARTS: Mutex<Vec<(&'static str, u8, f32)>> = Mutex::new(Vec::new());
static WAYS: AtomicUsize = AtomicUsize::new(0);
/// Whether anybody keeps count: else `took` has nobody to tell.
static ON: AtomicU8 = AtomicU8::new(0);
/// Megabytes that are the game's own; the writer looks, for the world has no time to.
static HOLDS: AtomicU32 = AtomicU32::new(0);

/// The last line is in the file.
static WRITTEN: AtomicBool = AtomicBool::new(false);

struct Marks {
    last: Option<Instant>,
    took: [f32; STAGES.len()],
}

impl Marks {
    const fn new() -> Self {
        Self { last: None, took: [0.0; STAGES.len()] }
    }

    /// Stage `s` is over.
    fn over(&mut self, s: usize) {
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            self.took[s] += (now - last).as_secs_f32() * 1000.0;
        }
    }
}

/// `survey::watch` tells of every named part here.
pub fn took(what: &'static str, ms: f32) {
    if ON.load(Relaxed) == 0 {
        return;
    }
    took_in(what, STAGE.load(Relaxed), ms);
}

fn took_in(what: &'static str, stage: u8, ms: f32) {
    if let Ok(mut all) = PARTS.lock() {
        match all.iter_mut().find(|p| p.0 == what && p.1 == stage) {
            Some(p) => p.2 += ms,
            None => all.push((what, stage, ms)),
        }
    }
}

/// Work of the engine that has a name here: from one system to another round a whole set of its systems.
const SPANS: [&str; 6] = ["solid things", "everything's place", "how large things are", "what is seen", "the interface", "paint and pictures"];
static SINCE: [Mutex<Option<Instant>>; SPANS.len()] = [const { Mutex::new(None) }; SPANS.len()];

fn from<const N: usize>() {
    if let Ok(mut since) = SINCE[N].lock() {
        *since = Some(Instant::now());
    }
}

/// `stage` is one of the drawing's, or 0: whichever the world is in.
fn to<const N: usize, const STAGE_OF_DRAWING: u8>() {
    if let Ok(Some(since)) = SINCE[N].lock().map(|mut s| s.take()) {
        let stage = if STAGE_OF_DRAWING == 0 { STAGE.load(Relaxed) } else { STAGE_OF_DRAWING };
        took_in(SPANS[N], stage, since.elapsed().as_secs_f32() * 1000.0);
    }
}

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct Mark(u8);

fn world_mark<const S: usize>() {
    if let Ok(mut marks) = WORLD.lock() {
        marks.over(S);
    }
    STAGE.store(S as u8 + 1, Relaxed);
}

fn draw_mark<const S: usize>() {
    if let Ok(mut marks) = DRAWS.lock() {
        marks.over(S);
    }
}

/// The drawing begins: whatever lay between is nobody's time.
fn draw_begins() {
    if let Ok(mut marks) = DRAWS.lock() {
        marks.last = Some(Instant::now());
    }
}

fn count_ways(cache: Res<PipelineCache>) {
    WAYS.store(cache.pipelines().count(), Relaxed);
}

/// What the writer is given.
enum Line {
    /// Written as it is; `safe`: on the disk before anything else is done.
    Plain { line: Value, safe: bool },
    /// The same, with the memory of the moment.
    Second(Value),
}

#[derive(Resource)]
struct Writer {
    to: Option<Sender<Line>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    fn put(&self, line: Line) {
        if let Some(to) = &self.to {
            _ = to.send(line);
        }
    }
}

/// So that the last line is there before the program ends.
impl Drop for Writer {
    fn drop(&mut self) {
        self.to = None;
        if let Some(thread) = self.thread.take() {
            let began = Instant::now();
            while !thread.is_finished() && (!WRITTEN.load(Relaxed) || began.elapsed() < PATIENCE) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// What has been counted since the last line of its kind.
#[derive(Resource)]
struct Sums {
    second: f32,
    many: u32,
    longest: f32,
    whole: f32,
    stages: [f32; STAGES.len()],
    from: Vec3,
    minute: f32,
    /// How many took 0 to 1 ms, 1 to 2 and so on; the last is all beyond.
    spread: [u32; 101],
    slow: u32,
    unknown: u32,
    ways: usize,
    /// Slow pictures that still wait for the second after them.
    waiting: Vec<f32>,
    ten: (f32, u32),
    began: Option<Instant>,
}

impl Default for Sums {
    fn default() -> Self {
        Self {
            second: 0.0,
            many: 0,
            longest: 0.0,
            whole: 0.0,
            stages: [0.0; STAGES.len()],
            from: Vec3::ZERO,
            minute: 0.0,
            spread: [0; 101],
            slow: 0,
            unknown: 0,
            ways: 0,
            waiting: vec![],
            ten: (0.0, 0),
            began: None,
        }
    }
}

impl Sums {
    fn minute(&mut self, now: f32) -> Value {
        let last = self.spread.iter().rposition(|n| *n > 0).map_or(0, |i| i + 1);
        let line = json!({ "minute": tenth(now), "spread": self.spread[..last], "slow": self.slow, "unknown": self.unknown });
        (self.minute, self.spread, self.slow, self.unknown) = (now, [0; 101], 0, 0);
        line
    }
}

pub struct TelemetryPlugin;

impl Plugin for TelemetryPlugin {
    fn build(&self, app: &mut App) {
        let switches = app.world().resource::<Switches>();
        // Nobody's run is sent that nobody played.
        let (wanted, sends) = (switches.on("telemetry"), switches.on("runs_to_kora") && !crate::ui::unattended());
        if !wanted {
            return;
        }
        ON.store(1, Relaxed);
        app.init_resource::<Ring>().init_resource::<Sums>().dev_list("What It Costs", costs);
        if let Some(writer) = begin(sends) {
            app.insert_resource(writer);
        }
        app.add_systems(Mark(0), world_mark::<0>)
            .add_systems(Mark(1), world_mark::<1>)
            .add_systems(Mark(2), world_mark::<2>)
            .add_systems(Mark(3), world_mark::<3>)
            .add_systems(Mark(4), world_mark::<4>)
            .add_systems(Mark(5), picture)
            .add_systems(FixedPostUpdate, (from::<0>.before(PhysicsSystems::First), to::<0, 0>.after(PhysicsSystems::Last)))
            .add_systems(
                PostUpdate,
                (
                    (from::<1>.before(TransformSystems::Propagate), to::<1, 0>.after(TransformSystems::Propagate)),
                    (from::<2>.before(VisibilitySystems::CalculateBounds), to::<2, 0>.after(VisibilitySystems::CalculateBounds)),
                    (from::<3>.before(VisibilitySystems::CheckVisibility), to::<3, 0>.after(VisibilitySystems::CheckVisibility)),
                    (from::<4>.before(UiSystems::Layout), to::<4, 0>.after(UiSystems::Layout)),
                ),
            )
            .add_systems(Last, last.run_if(on_message::<AppExit>));
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        // The picture before ends where this one begins.
        order.insert_before(First, Mark(5));
        // Not after PreUpdate: entering a state comes there too, and is no physics.
        order.insert_before(RunFixedMainLoop, Mark(0));
        order.insert_after(RunFixedMainLoop, Mark(1));
        order.insert_after(Update, Mark(2));
        order.insert_after(PostUpdate, Mark(3));
        order.insert_after(Last, Mark(4));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            // What is copied from the world to the drawing, while neither can go on: the part of handing over that is no waiting.
            if let Some(mut hand_over) = render.take_extract() {
                render.set_extract(move |world, drawing| {
                    let began = Instant::now();
                    hand_over(world, drawing);
                    took_in("copying", HANDING as u8, began.elapsed().as_secs_f32() * 1000.0);
                });
            }
            use RenderSystems as R;
            render.add_systems(
                Render,
                (
                    draw_begins.before(R::ExtractCommands),
                    // The surface is waited for in PrepareViews (`prepare_windows`).
                    (from::<5>.after(R::ExtractCommands).before(R::PrepareAssets), to::<5, 6>.after(R::PrepareAssets).before(R::PrepareMeshes)),
                    draw_mark::<6>.after(R::Specialize).before(R::PrepareViews),
                    draw_mark::<7>.after(R::PrepareViews).before(R::Queue),
                    draw_mark::<8>.after(R::Prepare).before(R::Render),
                    draw_mark::<9>.after(R::Render).before(R::Cleanup),
                    (count_ways, draw_mark::<10>).chain().after(R::PostCleanup),
                ),
            );
        }
    }
}

/// Milliseconds of a picture at 60 a second: where a bar is full.
const FULL: f32 = 16.7;
/// Dearest named parts on the page.
const SHOWN: usize = 14;

impl Ring {
    /// Mean and longest of the last second, in milliseconds.
    fn lately(&self, of: impl Fn(&Picture) -> f32) -> (f32, f32) {
        let now = self.back().next().map_or(0.0, |p| p.at);
        let (n, sum, most) = self.back().take_while(|p| p.at > now - 1.0).map(of).fold((0, 0.0, 0.0f32), |(n, sum, most), v| (n + 1, sum + v, most.max(v)));
        (sum / n.max(1) as f32, most)
    }

    /// The longest picture of each of the last 30 seconds, the oldest first; 0 where there was none.
    fn seconds(&self) -> [f32; 30] {
        let now = self.back().next().map_or(0.0, |p| p.at);
        let mut all = [0.0f32; 30];
        for p in self.back() {
            let Some(at) = 29usize.checked_sub((now - p.at) as usize) else { break };
            all[at] = all[at].max(p.took);
        }
        all
    }

    fn part(&self, p: &Picture, name: &str) -> f32 {
        p.parts.iter().filter(|q| q.2 > 0.0 && self.names[q.0 as usize] == name).map(|q| q.2).sum()
    }
}

/// Eight heights: the lowest up to 8 ms, the fourth up to 17, the highest over 33.
fn step(ms: f32) -> char {
    let lines = [8.0, 11.0, 14.0, FULL, 20.0, SLOW, 33.4];
    ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][lines.iter().filter(|l| ms > **l).count()]
}

/// The part "What It Costs" of the Dev page: nothing of it is worked out while it is closed.
fn costs(world: &World) -> Vec<Tool> {
    let line = |name: String, what: &str, of: Box<dyn Fn(&Ring, &Picture) -> f32 + Send + Sync>| {
        let of = std::sync::Arc::new(of);
        let bar = of.clone();
        let says = move |w: &World| {
            let ring = w.resource::<Ring>();
            let (mean, most) = ring.lately(|p| of(ring, p));
            format!("{mean:.1} ms, longest {most:.1}")
        };
        let full = move |w: &World| {
            let ring = w.resource::<Ring>();
            (ring.lately(|p| bar(ring, p)).0 / FULL).min(1.0)
        };
        Tool::moved(name, what, says, |_, _| {}).with_bar(full, |_, _| {})
    };
    let mut lines = vec![line("Whole Picture".into(), "Over the last second. The bar is full at 16.7 ms, which is 60 pictures a second.", Box::new(|_, p| p.took))];
    let graph = |w: &World| w.resource::<Ring>().seconds().map(|s| if s > 0.0 { step(s) } else { ' ' }).iter().collect();
    lines.push(Tool::moved("Last 30 Seconds", "The longest picture of every second. Up to half height it is under 16.7 ms, at full height over 33.", graph, |_, _| {}));
    let slow = |w: &World| {
        let ring = w.resource::<Ring>();
        let now = ring.back().next().map_or(0.0, |p| p.at);
        ring.back().position(|p| p.took > SLOW && p.counts).map_or("none yet".into(), |ago| {
            let p = ring.back().nth(ago).copied().unwrap_or_default();
            format!("{:.0} ms, {:.0} s ago: {}", p.took, now - p.at, ring.why(ago).what)
        })
    };
    lines.push(Tool::moved("Last Slow Picture", "The last one over 25 ms, and what grew most in it. \"unknown\" where nothing explains it.", slow, |_, _| {}));
    lines.push(Tool::moved("Memory", "What the game itself holds, without the graphics card's.", |_| format!("{} MB", HOLDS.load(Relaxed)), |_, _| {}));
    for (s, name) in STAGES.iter().enumerate() {
        let (side, what) = if s < DRAWING { ("World", "One stage of the world. They come one after the other and together make the whole picture. In \"handing over\" it waits for the drawing.") } else { ("Drawing", "One stage of the drawing, which goes on beside the next world.") };
        lines.push(line(format!("{side}: {name}"), what, Box::new(move |_, p| p.stages[s])));
    }
    let ring = world.resource::<Ring>();
    let mut names: Vec<_> = ring.names.iter().map(|n| (*n, ring.lately(|p| ring.part(p, n)).0)).collect();
    names.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (name, _) in names.into_iter().take(SHOWN) {
        lines.push(line(format!("· {name}"), "A part with a name of its own. It belongs to one of the stages above, and some go on beside each other.", Box::new(move |ring, p| ring.part(p, name))));
    }
    lines
}

fn folder() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    Some(state.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?.join("mindtide/runs"))
}

/// Our own files there, the oldest first, with their bytes.
fn runs(folder: &Path) -> Vec<(PathBuf, u64)> {
    let ours = |p: &Path| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.strip_suffix(".jsonl").and_then(|n| n.split_once('-')).is_some_and(|(when, _)| when.len() == 10 && when.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && ours(&e.path()))
        .map(|e| (e.path(), e.metadata().map_or(0, |m| m.len())))
        .collect();
    all.sort();
    all
}

/// The oldest runs go until the others and a new one have room.
fn make_room(folder: &Path, all: u64) {
    let there = runs(folder);
    let mut bytes: u64 = there.iter().map(|r| r.1).sum();
    for (path, size) in there {
        if bytes + RUN <= all {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            bytes -= size;
        }
    }
}

/// It has reached the server, or never will: told by its name, so that it goes once.
fn sent(path: &Path) -> bool {
    path.to_str().is_some_and(|p| p.ends_with(".sent.jsonl"))
}

fn send(path: &Path, to: impl Fn(&str, String) -> Result<(), bool>) {
    let (Some(name), Ok(text)) = (path.file_name().and_then(|n| n.to_str()), std::fs::read_to_string(path)) else { return };
    if to(name, text) != Err(false) {
        _ = std::fs::rename(path, path.with_extension("sent.jsonl"));
    }
}

/// Runs that broke off, or found nobody at home. One that grew within the last two minutes belongs to a game that is still going.
fn left_over(folder: &Path, but: &Path) -> Vec<PathBuf> {
    let quiet = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 120);
    runs(folder).into_iter().map(|r| r.0).filter(|p| !sent(p) && p != but && quiet(p)).collect()
}

fn begin(sends: bool) -> Option<Writer> {
    let folder = folder()?;
    std::fs::create_dir_all(&folder).ok()?;
    make_room(&folder, ALL);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let version = crate::journal::version();
    let short: String = version.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    let path = folder.join(format!("{now:010}-{short}.jsonl"));
    let file = OpenOptions::new().create_new(true).write(true).open(&path).ok()?;
    let (to, lines) = channel();
    let thread = std::thread::Builder::new().name("Telemetry".into()).spawn({
        let path = path.clone();
        move || {
            write(file, lines);
            WRITTEN.store(true, Relaxed);
            if sends {
                send(&path, crate::ui::send_run);
            }
        }
    }).ok()?;
    if sends {
        _ = std::thread::Builder::new().name("Older runs".into()).spawn(move || {
            std::thread::sleep(Duration::from_secs(LATER));
            left_over(&folder, &path).iter().for_each(|p| send(p, crate::ui::send_run));
        });
    }
    let writer = Writer { to: Some(to), thread: Some(thread) };
    // Whoever compares runs must know which of them nobody played.
    writer.put(Line::Plain { line: json!({ "run": now, "version": version, "test": crate::ui::unattended(), "stages": STAGES, "form": 1 }), safe: true });
    Some(writer)
}

fn write(mut file: File, lines: Receiver<Line>) {
    let (mut bytes, mut unsafe_lines) = (0u64, 0);
    for line in lines {
        let (line, safe) = match line {
            Line::Plain { line, safe } => (line, safe),
            Line::Second(mut line) => {
                let own = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("RssAnon:")?.split_whitespace().next()?.parse::<u32>().ok()));
                if let Some(kb) = own {
                    HOLDS.store(kb / 1024, Relaxed);
                    line["memory"] = json!(kb / 1024);
                }
                // What the whole computer has left: a run that breaks off with next to none was ended by the system.
                let free = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.split_whitespace().next()?.parse::<u64>().ok()));
                if let Some(kb) = free {
                    line["free"] = json!(kb / 1024);
                }
                (line, false)
            }
        };
        if bytes > RUN {
            continue;
        }
        let mut text = line.to_string();
        text.push('\n');
        bytes += text.len() as u64;
        if bytes > RUN {
            text = "{\"full\":true}\n".into();
        }
        // In one go: whoever reads after a crash finds whole lines.
        _ = file.write_all(text.as_bytes());
        unsafe_lines += 1;
        if safe || unsafe_lines >= 10 {
            _ = file.sync_data();
            unsafe_lines = 0;
        }
    }
}

/// A picture is over and the next begins: what it took goes into the ring, and into the file what is due.
fn picture(
    mut ring: ResMut<Ring>,
    mut sums: ResMut<Sums>,
    writer: Option<Res<Writer>>,
    state: Option<Res<State<AppState>>>,
    window: Query<&Window, With<PrimaryWindow>>,
    body: Query<&Motion>,
    origin: Option<Res<Origin>>,
    graphics: Option<Res<Graphics>>,
    time: Res<Time<Real>>,
    mut news: MessageReader<AssetEvent<Mesh>>,
) {
    let mut one = Picture { at: time.elapsed_secs(), ..default() };
    if let Ok(mut marks) = WORLD.lock() {
        marks.over(HANDING);
        one.stages = std::mem::take(&mut marks.took);
    }
    STAGE.store(0, Relaxed);
    if let Ok(mut marks) = DRAWS.lock() {
        let drawing = std::mem::take(&mut marks.took);
        one.stages[DRAWING..].copy_from_slice(&drawing[DRAWING..]);
    }
    one.took = one.stages[..DRAWING].iter().sum();
    let mut parts = PARTS.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
    parts.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (to, (name, stage, ms)) in one.parts.iter_mut().zip(&parts) {
        *to = (ring.number(name), *stage, *ms);
    }
    parts.clear();
    // The same piece of memory again.
    if let Ok(mut p) = PARTS.lock()
        && p.is_empty()
    {
        *p = parts;
    }
    let ways = WAYS.load(Relaxed);
    one.ways = ways.saturating_sub(std::mem::replace(&mut sums.ways, ways)).min(u16::MAX as usize) as u16;
    one.shapes = news.read().filter(|n| matches!(n, AssetEvent::Added { .. })).count().min(u16::MAX as usize) as u16;
    let here = body.iter().next().map_or(Vec3::ZERO, |m| m.pos) + origin.map_or(Vec3::ZERO, |o| Vec3::new(o.0.x as f32, 0.0, o.0.y as f32));
    one.place = here.to_array();
    one.counts = state.is_some_and(|s| *s.get() == AppState::Playing) && window.iter().all(|w| w.focused);
    // The first has no beginning.
    if sums.began.replace(Instant::now()).is_none() {
        sums.from = here;
        return;
    }
    let level = graphics.as_ref().map_or("?", |g| g.level.name());
    for line in follow(&mut ring, &mut sums, one, here, level) {
        if let Some(writer) = &writer {
            writer.put(line);
        }
    }
}

/// One more picture: what of it goes into the file.
fn follow(ring: &mut Ring, sums: &mut Sums, one: Picture, here: Vec3, level: &str) -> Vec<Line> {
    let mut lines = vec![];
    ring.put(one);
    let now = one.at;
    if one.counts {
        sums.spread[(one.took as usize).min(100)] += 1;
        if one.took > SLOW {
            sums.slow += 1;
            sums.unknown += u32::from(!ring.why(0).known);
            if now - sums.ten.0 > 10.0 {
                sums.ten = (now, 0);
            }
            sums.ten.1 += 1;
            if sums.ten.1 <= MOST_IN_TEN {
                sums.waiting.push(now);
            }
        }
    }
    if sums.waiting.first().is_some_and(|at| now > at + ROUND) {
        let at = sums.waiting.remove(0);
        if let Some(ago) = ring.back().position(|p| p.at <= at) {
            lines.push(Line::Plain { line: ring.record(ago), safe: true });
        }
    }
    sums.many += 1;
    sums.whole += one.took;
    sums.longest = sums.longest.max(one.took);
    sums.stages.iter_mut().zip(one.stages).for_each(|(s, t)| *s += t);
    if now - sums.second >= 1.0 {
        let many = sums.many.max(1) as f32;
        lines.push(Line::Second(json!({
            "at": tenth(now), "many": sums.many, "mean": tenth(sums.whole / many), "longest": tenth(sums.longest),
            "stages": sums.stages.map(|s| tenth(s / many)), "place": here.to_array().map(tenth),
            "speed": tenth(here.distance(sums.from) / (now - sums.second)), "level": level, "counts": one.counts,
        })));
        (sums.second, sums.many, sums.whole, sums.longest, sums.stages, sums.from) = (now, 0, 0.0, 0.0, [0.0; STAGES.len()], here);
    }
    if now - sums.minute >= 60.0 {
        lines.push(Line::Plain { line: sums.minute(now), safe: true });
    }
    lines
}

fn last(writer: Option<Res<Writer>>, mut sums: ResMut<Sums>, time: Res<Time<Real>>) {
    let Some(writer) = writer else { return };
    writer.put(Line::Plain { line: sums.minute(time.elapsed_secs()), safe: false });
    writer.put(Line::Plain { line: json!({ "left": tenth(time.elapsed_secs()) }), safe: true });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quiet picture: 10 ms, of which the world takes 6 and waits 4 for the drawing.
    fn quiet(at: f32) -> Picture {
        let mut one = Picture { at, took: 10.0, counts: true, ..default() };
        one.stages = [0.5, 1.0, 3.0, 1.0, 0.5, 4.0, 1.0, 5.0, 1.0, 2.0, 0.2];
        one.parts[0] = (0, 2, 1.0);
        one.parts[1] = (1, 2, 0.5);
        one
    }

    fn ring() -> Ring {
        let mut ring = Ring { names: vec!["water", "trees", "one bed"], ..default() };
        (0..200).for_each(|i| ring.put(quiet(i as f32 * 0.01)));
        ring
    }

    /// The quiet one with so many milliseconds more in a stage.
    fn late(stages: &[(usize, f32)]) -> Picture {
        let mut one = quiet(2.0);
        for (s, more) in stages {
            one.stages[*s] += more;
        }
        one.took = one.stages[..DRAWING].iter().sum();
        one
    }

    #[test]
    fn a_slow_picture_is_told_by_the_part_that_grew_and_not_by_the_dearest() {
        let mut ring = ring();
        let mut one = late(&[(2, 40.0)]);
        one.parts[1].2 += 38.0;
        one.parts[2] = (2, 2, 90.0);
        ring.put(one);
        let why = ring.why(0);
        assert_eq!((why.what.as_str(), why.known), ("world: trees", true));
        assert!((why.over - 40.0).abs() < 0.1, "{}", why.over);
        // It is found again when more have come.
        (0..100).for_each(|i| ring.put(quiet(2.1 + i as f32 * 0.01)));
        assert_eq!(ring.why(100).what, "world: trees");
    }

    #[test]
    fn a_stage_without_a_name_in_it_is_not_known() {
        let mut ring = ring();
        ring.put(late(&[(1, 30.0)]));
        assert_eq!(ring.why(0), Cause { what: "physics".into(), known: false, over: 30.0 });
        ring.put(late(&[(0, 9.0), (1, 9.0), (2, 9.0), (3, 9.0)]));
        assert_eq!(ring.why(0).what, "unknown");
    }

    #[test]
    fn waiting_for_the_drawing_is_never_the_cause_itself() {
        let mut ring = ring();
        ring.put(late(&[(HANDING, 30.0), (CARD, 29.0)]));
        assert_eq!((ring.why(0).what.as_str(), ring.why(0).known), (STAGES[CARD], true));
        let mut one = late(&[(HANDING, 30.0), (6, 29.0)]);
        one.ways = 4;
        ring.put(one);
        assert_eq!(ring.why(0).what, "takes in: 4 new ways of drawing");
        ring.put(late(&[(HANDING, 30.0)]));
        assert_eq!((ring.why(0).what.as_str(), ring.why(0).known), ("handing over", false));
    }

    #[test]
    fn the_file_gets_a_line_a_second_and_a_record_a_second_after_each_slow_picture() {
        let (mut ring, mut sums) = (Ring { names: vec!["water", "trees"], ..default() }, Sums::default());
        let (mut seconds, mut records, mut minutes) = (0, vec![], vec![]);
        for i in 0..6500 {
            let at = i as f32 * 0.01;
            let mut one = quiet(at);
            if i == 1500 || (3000..3020).contains(&i) {
                one = late(&[(2, 40.0)]);
                one.at = at;
            }
            for line in follow(&mut ring, &mut sums, one, Vec3::X * at, "High") {
                match line {
                    Line::Second(l) => {
                        seconds += 1;
                        assert!(seconds < 3 || (l["speed"].as_f64().unwrap() - 1.0).abs() < 0.11, "{l}");
                    }
                    Line::Plain { line, .. } if line.get("slow").is_some() && line.get("why").is_some() => records.push((at, line)),
                    Line::Plain { line, .. } => minutes.push(line),
                }
            }
        }
        assert!((63..=65).contains(&seconds), "{seconds}");
        assert_eq!(records.len(), 1 + MOST_IN_TEN as usize);
        let (at, first) = &records[0];
        assert!((at - 16.0).abs() < 0.03, "{at}");
        assert_eq!((first["slow"].as_f64(), first["why"].as_str()), (Some(50.0), Some("world")));
        let round = first["round"].as_array().unwrap();
        assert!((195..=205).contains(&round.len()) && round[round.len() / 2 - 3..][..6].iter().any(|t| t.as_f64() == Some(50.0)), "{round:?}");
        assert_eq!((minutes.len(), minutes[0]["slow"].as_u64(), minutes[0]["unknown"].as_u64()), (1, Some(21), Some(21)));
        let told: u64 = minutes[0]["spread"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
        assert!((5999..=6002).contains(&told), "{told}");
    }

    #[test]
    fn the_page_shows_the_last_second_and_the_longest_of_each_of_thirty() {
        let mut ring = Ring { names: vec!["water", "trees"], ..default() };
        for i in 0..4000 {
            let mut one = quiet(i as f32 * 0.01);
            if i == 3499 {
                one.took = 40.0;
            }
            ring.put(one);
        }
        let (mean, most) = ring.lately(|p| p.took);
        assert!((mean - 10.0).abs() < 0.01 && most == 10.0, "{mean} {most}");
        assert!((ring.lately(|p| ring.part(p, "trees")).0 - 0.5).abs() < 0.01);
        let seconds = ring.seconds();
        assert_eq!(seconds.iter().filter(|s| **s == 40.0).count(), 1);
        assert!(seconds[24] == 40.0 || seconds[25] == 40.0, "{seconds:?}");
        assert_eq!([5.0, 16.0, 17.0, 26.0, 50.0].map(step), ['▁', '▄', '▅', '▇', '█']);
        let mut app = App::new();
        app.insert_resource(ring);
        let lines = costs(app.world());
        assert_eq!(lines.len(), 4 + STAGES.len() + 2);
        for l in &lines {
            assert!(!l.says.as_ref().unwrap()(app.world()).is_empty(), "{}", l.name);
        }
    }

    #[test]
    fn a_run_goes_once_and_one_that_finds_nobody_goes_later() {
        let dir = std::env::temp_dir().join(format!("mindtide-sent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = SystemTime::now() - Duration::from_secs(600);
        for (name, when) in [("1700000001-aaaa.jsonl", old), ("1700000002-bbbb.jsonl", old), ("1700000003-cccc.jsonl", old), ("1700000004-dddd.jsonl", SystemTime::now()), ("mine.jsonl", old)] {
            std::fs::write(dir.join(name), name).unwrap();
            File::options().write(true).open(dir.join(name)).unwrap().set_modified(when).unwrap();
        }
        let mine = dir.join("1700000003-cccc.jsonl");
        let asked = Mutex::new(vec![]);
        let to = |answer: Result<(), bool>| {
            let asked = &asked;
            move |name: &str, text: String| {
                assert_eq!(name, text);
                asked.lock().unwrap().push(name.to_string());
                answer
            }
        };
        left_over(&dir, &mine).iter().for_each(|p| send(p, to(Err(false))));
        assert_eq!(std::mem::take(&mut *asked.lock().unwrap()), ["1700000001-aaaa.jsonl", "1700000002-bbbb.jsonl"]);
        left_over(&dir, &mine).iter().for_each(|p| send(p, to(Ok(()))));
        assert_eq!(std::mem::take(&mut *asked.lock().unwrap()).len(), 2);
        assert!(left_over(&dir, &mine).is_empty() && dir.join("1700000001-aaaa.sent.jsonl").exists());
        assert_eq!(runs(&dir).len(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn old_runs_go_and_what_is_not_ours_stays() {
        let dir = std::env::temp_dir().join(format!("mindtide-runs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["1700000001-aaaa.jsonl", "1700000002-bbbb.jsonl", "1700000003-cccc.jsonl", "mine.jsonl", "17-x.txt"] {
            std::fs::write(dir.join(name), vec![b' '; 1000]).unwrap();
        }
        make_room(&dir, RUN + 2000);
        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left, ["17-x.txt", "1700000002-bbbb.jsonl", "1700000003-cccc.jsonl", "mine.jsonl"]);
    }
}
