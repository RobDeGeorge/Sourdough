//! What can still be read after the computer froze: `~/.local/state/mindtide/starts.log`.
//! A line for every start, with the card, its driver, the screen and the version; one every
//! ten seconds while the game runs; one when its window is left, hidden or taken up again; one for a
//! picture that took longer than a tenth of a second; and one when it was left as it should be. Each is on the
//! disk before the game goes on. Desktop only.

use std::fs::{File, OpenOptions, create_dir_all};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::time::common_conditions::on_timer;
use bevy::window::{Monitor, PrimaryWindow, WindowFocused, WindowOccluded};

const EVERY: std::time::Duration = std::time::Duration::from_secs(10);
/// Past this size the old lines go.
const FULL: u64 = 1_000_000;

/// Written by a thread of its own, for a disk can be slow.
#[derive(Resource)]
struct Journal {
    to: Option<Sender<String>>,
    writer: Option<JoinHandle<()>>,
}

impl Journal {
    fn note(&self, line: String) {
        if let Some(to) = &self.to {
            _ = to.send(line);
        }
    }
}

/// So that the last line is there before the program ends.
impl Drop for Journal {
    fn drop(&mut self) {
        self.to = None;
        if let Some(writer) = self.writer.take() {
            _ = writer.join();
        }
    }
}

fn open() -> Option<File> {
    let state = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "XDG_STATE_HOME" }).map(PathBuf::from).filter(|p| p.is_absolute());
    let dir = state.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?.join("mindtide");
    create_dir_all(&dir).ok()?;
    let file = dir.join("starts.log");
    let fresh = file.metadata().is_ok_and(|m| m.len() > FULL);
    OpenOptions::new().create(true).write(true).append(!fresh).truncate(fresh).open(file).ok()
}

/// One line from where there is no game yet or no more.
pub fn at_once(line: &str) {
    let Some(mut file) = open() else { return };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    _ = writeln!(file, "{now} {line}");
    _ = file.sync_data();
}

pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        let Some(mut file) = open() else { return };
        let (to, lines) = channel::<String>();
        let writer = std::thread::spawn(move || {
            for line in lines {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                _ = writeln!(file, "{now} {line}");
                _ = file.sync_data();
            }
        });
        let journal = Journal { to: Some(to), writer: Some(writer) };
        journal.note(format!("starting, version {}, process {}", version(), std::process::id()));
        app.insert_resource(journal)
            .add_systems(PostStartup, begin)
            .add_systems(Update, (go_on.run_if(on_timer(EVERY)), window_left, long_pictures))
            .add_systems(Last, leave.run_if(on_message::<AppExit>).in_set(bevy::app::OnAppExitSystems));
    }
}

/// The commit, from the file that `scripts/desktop.sh` puts beside the program.
fn version() -> String {
    let beside = std::env::current_exe().ok().and_then(|p| std::fs::read_to_string(p.with_file_name("VERSION")).ok());
    beside.map_or_else(|| "unknown".into(), |v| v.trim().to_string())
}

fn begin(journal: Res<Journal>, card: Option<Res<RenderAdapterInfo>>, window: Option<Single<&Window, With<PrimaryWindow>>>) {
    let card = card.map_or_else(|| "no card".into(), |c| format!("card {}, driver {} {}, by {:?}", c.name, c.driver, c.driver_info, c.backend));
    let window = window.map_or_else(|| "no window".into(), |w| format!("window {} by {}, {:?}", w.physical_width(), w.physical_height(), w.mode));
    let desktop = ["XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"].map(|n| std::env::var(n).unwrap_or_else(|_| "?".into())).join(" ");
    let line = format!("{card}; {window}; desktop {desktop}");
    info!("{line}");
    journal.note(line);
}

fn go_on(journal: Res<Journal>, time: Res<Time<Real>>, screens: Query<&Monitor>, mut before: Local<(f32, u32)>, frames: Res<bevy::diagnostic::FrameCount>, mut told: Local<bool>) {
    if !*told {
        for s in &screens {
            *told = true;
            journal.note(format!("screen {} {} by {} at {:?} mHz", s.name.as_deref().unwrap_or("?"), s.physical_width, s.physical_height, s.refresh_rate_millihertz));
        }
    }
    let now = (time.elapsed_secs(), frames.0);
    let each = (now.0 - before.0) * 1000.0 / now.1.wrapping_sub(before.1).max(1) as f32;
    journal.note(format!("running for {:.0} s, {each:.1} ms a picture", now.0));
    *before = now;
}

fn window_left(journal: Res<Journal>, time: Res<Time<Real>>, mut focus: MessageReader<WindowFocused>, mut hidden: MessageReader<WindowOccluded>) {
    let now = time.elapsed_secs();
    for f in focus.read() {
        journal.note(format!("at {now:.1} s the window {}", if f.focused { "has the keyboard" } else { "was left for another" }));
    }
    for h in hidden.read() {
        journal.note(format!("at {now:.1} s the window {}", if h.occluded { "is hidden" } else { "is to be seen" }));
    }
}

/// A picture longer than this is written down, in seconds.
const LONG: f32 = 0.1;
/// So many of them in ten seconds one by one, the others only counted.
const ONE_BY_ONE: u32 = 5;

/// How many long pictures there were in these ten seconds, and when they began.
#[derive(Default)]
struct Long {
    since: f32,
    count: u32,
}

impl Long {
    /// A picture took `dt`, and it is `now`. What to write, if anything.
    fn went(&mut self, now: f32, dt: f32) -> Vec<String> {
        let mut lines = vec![];
        if now - self.since >= 10.0 {
            if self.count > ONE_BY_ONE {
                lines.push(format!("and {} more long pictures until {:.1} s", self.count - ONE_BY_ONE, self.since + 10.0));
            }
            *self = Self { since: now, count: 0 };
        }
        if dt > LONG {
            self.count += 1;
            if self.count <= ONE_BY_ONE {
                lines.push(format!("at {now:.1} s a picture took {:.0} ms", dt * 1000.0));
            }
        }
        lines
    }
}

fn long_pictures(journal: Res<Journal>, time: Res<Time<Real>>, windows: Query<&Window, With<PrimaryWindow>>, mut long: Local<Long>) {
    let away = windows.iter().any(|w| !w.focused);
    for line in long.went(time.elapsed_secs(), time.delta_secs()) {
        journal.note(if away { line + ", in the background" } else { line });
    }
}

fn leave(journal: Res<Journal>) {
    journal.note("left as it should be".into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_pictures_are_written_down_but_never_flood_the_disk() {
        let mut long = Long::default();
        let (mut now, mut lines) = (0.0, vec![]);
        for _ in 0..100 {
            now += 0.15;
            lines.extend(long.went(now, 0.15));
        }
        assert_eq!(lines[0], "at 0.2 s a picture took 150 ms");
        assert!(lines.len() <= 12 && lines.iter().any(|l| l.contains("more long pictures")), "{lines:?}");
        let mut calm = Long::default();
        assert!((0..1000).all(|n| calm.went(n as f32 * 0.02, 0.02).is_empty()));
    }
}
