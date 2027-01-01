//! Some processors are two in one: each half has a fast memory of its own, and what one half has just written the other must
//! fetch from far. The engine spreads each picture over both, in hundreds of small pieces, so its threads wait for each other
//! more than they work, and the clock never rises. Kept together on one half a picture took 9 ms instead of 12 (Ryzen 3700X,
//! 29 December 2026). So once the door is open the threads that make the pictures stay on one half; while the world is loading
//! they have it all. The sound's own threads go where they like. A processor in one piece, or with fast and slow cores, is left
//! alone. Switch `one_half`, `cores` in the console.
//!
//! And where the systems are small and hardly two of them can ever run beside each other, in the steps of movement above all,
//! handing each to another thread costs more than it brings: those run one after the other on the first thread. It gave 0.5 to
//! 0.7 ms a picture (1 January 2027). `Update` and `PostUpdate` stay spread out, with `Update` it gave nothing. Switch `in_a_row`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use bevy::ecs::schedule::{InternedScheduleLabel, MultiThreadedExecutor, ScheduleLabel, SingleThreadedExecutor};
use bevy::prelude::*;

use crate::state::AppState;
use crate::switches::Switches;

/// A half needs as many whole cores as this.
const WHOLE: usize = 4;
/// The threads that make the pictures, besides the first; the system cuts their names short.
const NAMES: [&str; 4] = ["Compute Task Po", "Async Compute T", "IO Task Pool", "Render thread"];

/// The loader is in front of the world, and may have every core.
pub static LOADING: AtomicBool = AtomicBool::new(false);

pub struct CoresPlugin;

impl Plugin for CoresPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, in_a_row.run_if(resource_exists_and_changed::<Switches>)).add_systems(Last, keep_together);
    }
}

/// The parts of a picture whose systems go one after the other.
fn small_parts() -> [InternedScheduleLabel; 8] {
    [PreUpdate.intern(), FixedFirst.intern(), FixedPreUpdate.intern(), FixedUpdate.intern(), FixedPostUpdate.intern(), FixedLast.intern(), SpawnScene.intern(), Last.intern()]
}

/// What has to come before what stays as it was; only who runs it changes. It sits in `First`, when none of these parts is at work.
pub fn in_a_row(switches: Res<Switches>, mut parts: ResMut<Schedules>, mut were: Local<bool>) {
    let row = switches.on("in_a_row");
    if row == std::mem::replace(&mut *were, row) {
        return;
    }
    for label in small_parts() {
        // One in which nobody has anything to do is not there.
        let Some(part) = parts.get_mut(label) else { continue };
        if row {
            part.set_executor(SingleThreadedExecutor::new());
        } else {
            part.set_executor(MultiThreadedExecutor::new());
        }
    }
}

fn keep_together(state: Res<State<AppState>>, switches: Res<Switches>, mut were: Local<bool>, mut halves: Local<Option<Option<(Vec<usize>, Vec<usize>)>>>) {
    let together = *state.get() == AppState::Playing && !LOADING.load(Relaxed) && switches.on("one_half");
    if together == *were {
        return;
    }
    *were = together;
    let Some((half, all)) = halves.get_or_insert_with(|| half(Path::new("/sys/devices/system/cpu"), &allowed()).map(|h| (h, allowed()))) else { return };
    let to = if together { half } else { all };
    info!("cores: {} threads on {to:?}", send(to));
}

/// `0-3,8-11`
fn list(text: &str) -> Vec<usize> {
    let number = |n: &str| n.trim().parse::<usize>().ok();
    text.trim()
        .split(',')
        .filter_map(|part| match part.split_once('-') {
            Some((a, b)) => Some(number(a)?..=number(b)?),
            None => number(part).map(|n| n..=n),
        })
        .flatten()
        .collect()
}

/// The better half of those we may use, if there are halves: the one with more of the fast memory, else the last, for the
/// system itself likes to work on the first.
fn half(cpus: &Path, ours: &[usize]) -> Option<Vec<usize>> {
    let read = |cpu: usize, what: &str| std::fs::read_to_string(cpus.join(format!("cpu{cpu}")).join(what)).ok();
    let speeds: BTreeSet<String> = ours.iter().filter_map(|c| read(*c, "cpu_capacity")).collect();
    if speeds.len() > 1 {
        return None;
    }
    let mut halves: Vec<(usize, Vec<usize>)> = Vec::new();
    for cpu in ours {
        let share = list(&read(*cpu, "cache/index3/shared_cpu_list")?);
        if !halves.iter().any(|h| h.1 == share) {
            let size = read(*cpu, "cache/index3/size").and_then(|s| s.trim().trim_end_matches('K').parse().ok()).unwrap_or(0);
            halves.push((size, share));
        }
    }
    // Somebody has already said where we are to run.
    if halves.len() < 2 || halves.iter().any(|h| h.1.iter().any(|c| !ours.contains(c))) {
        return None;
    }
    let whole = |h: &[usize]| h.iter().filter_map(|c| read(*c, "topology/thread_siblings_list")).collect::<BTreeSet<_>>().len();
    halves.into_iter().filter(|h| whole(&h.1) >= WHOLE).max_by_key(|h| h.0).map(|h| h.1)
}

/// As many as the C library counts, in its own form.
type Set = [u64; 16];

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn sched_setaffinity(thread: i32, size: usize, set: *const Set) -> i32;
    fn sched_getaffinity(thread: i32, size: usize, set: *mut Set) -> i32;
}

#[cfg(target_os = "linux")]
fn allowed() -> Vec<usize> {
    let mut set: Set = [0; 16];
    // SAFETY: the set is as large as we say, and the call only writes into it.
    if unsafe { sched_getaffinity(0, size_of::<Set>(), &mut set) } < 0 {
        return Vec::new();
    }
    (0..1024).filter(|c| set[c / 64] >> (c % 64) & 1 == 1).collect()
}

/// How many threads were sent there.
#[cfg(target_os = "linux")]
fn send(to: &[usize]) -> usize {
    let mut set: Set = [0; 16];
    to.iter().filter(|c| **c < 1024).for_each(|c| set[c / 64] |= 1 << (c % 64));
    let own = std::process::id() as i32;
    let Ok(threads) = std::fs::read_dir("/proc/self/task") else { return 0 };
    threads
        .flatten()
        .filter(|t| {
            let Some(id) = t.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { return false };
            let name = std::fs::read_to_string(t.path().join("comm")).unwrap_or_default();
            // SAFETY: the set is as large as we say, and the call only reads it.
            (id == own || NAMES.iter().any(|n| name.starts_with(n))) && unsafe { sched_setaffinity(id, size_of::<Set>(), &set) } == 0
        })
        .count()
}

#[cfg(not(target_os = "linux"))]
fn allowed() -> Vec<usize> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
fn send(_: &[usize]) -> usize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up computer: for every core its half, its size, its other thread and its strength.
    fn computer(name: &str, cores: &[(&str, &str, &str, &str)]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("mindtide-cores-{name}-{}", std::process::id()));
        for (n, (share, size, pair, strong)) in cores.iter().enumerate() {
            let cpu = root.join(format!("cpu{n}"));
            std::fs::create_dir_all(cpu.join("cache/index3")).unwrap();
            std::fs::create_dir_all(cpu.join("topology")).unwrap();
            for (file, says) in [("cache/index3/shared_cpu_list", share), ("cache/index3/size", size), ("topology/thread_siblings_list", pair), ("cpu_capacity", strong)] {
                std::fs::write(cpu.join(file), format!("{says}\n")).unwrap();
            }
        }
        root
    }

    #[derive(Resource, Default)]
    struct Ran(std::sync::Mutex<Vec<(usize, std::thread::ThreadId)>>);

    #[derive(Component)]
    struct Mark;

    /// Turned on, off and on again while it runs: every system once a step, in the order asked for, what one spawns is there for the
    /// next, and in a row means on the first thread.
    #[test]
    fn small_parts_run_in_a_row_and_lose_nothing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, CoresPlugin)).insert_state(AppState::Building).insert_resource(Switches::with(&[])).init_resource::<Ran>();
        let note = |n: usize| move |ran: Res<Ran>| ran.0.lock().unwrap().push((n, std::thread::current().id()));
        app.add_systems(PreUpdate, (note(0), |mut commands: Commands| drop(commands.spawn(Mark)), |all: Query<&Mark>, ran: Res<Ran>| ran.0.lock().unwrap().push((100 + all.iter().len(), std::thread::current().id())), note(1)).chain());
        for n in 2..20 {
            app.add_systems(PreUpdate, note(n));
        }
        let first = std::thread::current().id();
        for (turn, on) in [false, true, true, false, true].into_iter().enumerate() {
            app.insert_resource(Switches::with(if on { &["in_a_row"] } else { &[] }));
            app.update();
            let ran = std::mem::take(&mut *app.world().resource::<Ran>().0.lock().unwrap());
            let mut all: Vec<usize> = ran.iter().map(|r| r.0).collect();
            let place = |n: usize| all.iter().position(|a| *a == n).unwrap();
            assert!(place(0) < place(101 + turn) && place(101 + turn) < place(1), "turn {turn}: {all:?}");
            all.sort();
            assert_eq!(all, (0..20).chain([101 + turn]).collect::<Vec<_>>());
            assert!(!on || ran.iter().all(|r| r.1 == first), "turn {turn}: not all on the first thread");
        }
    }

    #[test]
    fn a_list_is_read() {
        assert_eq!(list("0-3,8-11\n"), [0, 1, 2, 3, 8, 9, 10, 11]);
        assert_eq!(list("5"), [5]);
        assert!(list("").is_empty());
    }

    #[test]
    fn only_a_processor_in_two_halves_is_halved() {
        let pairs: Vec<String> = (0..16).map(|c| format!("{},{}", c % 8, c % 8 + 8)).collect();
        let ryzen = |first: &'static str, last: &'static str| -> Vec<_> { (0..16).map(|c| if c % 8 < 4 { ("0-3,8-11", first, pairs[c].as_str(), "1024") } else { ("4-7,12-15", last, pairs[c].as_str(), "1024") }).collect() };
        let all: Vec<usize> = (0..16).collect();
        assert_eq!(half(&computer("same", &ryzen("16384K", "16384K")), &all), Some(vec![4, 5, 6, 7, 12, 13, 14, 15]));
        assert_eq!(half(&computer("large", &ryzen("98304K", "32768K")), &all), Some(vec![0, 1, 2, 3, 8, 9, 10, 11]));
        assert_eq!(half(&computer("told", &ryzen("16384K", "16384K")), &[0, 1, 2, 3]), None);
        let one: Vec<_> = (0..16).map(|c| ("0-15", "32768K", pairs[c].as_str(), "1024")).collect();
        assert_eq!(half(&computer("one", &one), &all), None);
        let mut mixed = ryzen("16384K", "16384K");
        mixed[3].3 = "600";
        assert_eq!(half(&computer("mixed", &mixed), &all), None);
        let small: Vec<_> = (0..8).map(|c| (if c < 4 { "0-3" } else { "4-7" }, "8192K", if c % 4 < 2 { "0,1" } else { "2,3" }, "1024")).collect();
        assert_eq!(half(&computer("small", &small), &(0..8).collect::<Vec<_>>()), None);
    }
}
