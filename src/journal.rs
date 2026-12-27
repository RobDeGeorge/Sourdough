//! What can still be read after the computer froze: `~/.local/state/mindtide/starts.log`.
//! A line for every start, with the card, its driver, the screen and the version; one every
//! ten seconds while the game runs; and one when it was left as it should be. Each is on the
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
use bevy::window::{Monitor, PrimaryWindow};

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
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let dir = state.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?.join("mindtide");
    create_dir_all(&dir).ok()?;
    let file = dir.join("starts.log");
    let fresh = file.metadata().is_ok_and(|m| m.len() > FULL);
    OpenOptions::new().create(true).write(true).append(!fresh).truncate(fresh).open(file).ok()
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
            .add_systems(Update, go_on.run_if(on_timer(EVERY)))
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

fn leave(journal: Res<Journal>) {
    journal.note("left as it should be".into());
}
