//! What is remembered from one visit to the next: settings, and the hour it was.
//! `~/.config/mindtide/settings.json`, and beside it `people.json`. A damaged file means the usual settings, never a stop.

use bevy::app::OnAppExitSystems;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use super::folk::Folk;
use super::someone::Someone;
use super::unattended;
use crate::graphics::{Graphics, Level};
use crate::messages::{ToGame, ToUi};

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub sensitivity: f32,
    pub fov: f32,
    /// How much the view goes along with what the body does, 0 to 100: its roll, its width, its dips and steps.
    pub sways: f32,
    /// 0 to 100.
    pub volume: f32,
    /// The sea beside all other sounds, in percent.
    pub sea: f32,
    pub dot: bool,
    /// The row of keys at the bottom of the screen. Off, unless asked for (note 71).
    pub hints: bool,
    /// The round map and the card (H), and the open notes on the map.
    pub chart: bool,
    pub chart_notes: bool,
    pub compass: bool,
    /// How many pictures a second, top right.
    pub fps: bool,
    /// Whether the menu is heard (note 113).
    pub menu_sounds: bool,
    /// Lightning flickers as it does, or only swells softly.
    pub flashes: bool,
    pub full_screen: bool,
    #[serde(deserialize_with = "crate::graphics::read")]
    pub graphics: Graphics,
    /// The two there were before the page "graphics". Written still, for a game from before it reads the same
    /// file, and read where it says nothing else.
    pub(super) finer: bool,
    pub(super) further: f32,
    /// The colours of menus, map and card: one of `look::THEMES`.
    pub theme: String,
    pub hour: f32,
    /// Midnights since the first dusk.
    pub day: i32,
    /// How many real minutes a day lasts; 0 stands still.
    pub minutes: f32,
    /// How long it was before time was stopped.
    pub running: f32,
    /// The last thing Claude said that was heard.
    pub heard: u64,
    /// What one carries, and on which numbers.
    #[serde(deserialize_with = "crate::bag::read")]
    pub bag: crate::bag::Bag,
    /// Lamps that were put out (false) or lit by hand, by name.
    pub lamps: BTreeMap<String, bool>,
    /// The best time over the course, in seconds.
    pub course_best: Option<f32>,
    /// Who one is: the character page.
    #[serde(deserialize_with = "super::someone::read")]
    pub someone: Someone,
    /// The same from the page after it, and all others one has made.
    /// In a file of its own, `people.json`: a game from before that page leaves lines it does not know out of the settings.
    #[serde(skip)]
    pub folk: Folk,
}

impl Default for Kept {
    fn default() -> Self {
        Self { sensitivity: 1.0, fov: 60.0, sways: 60.0, volume: 70.0, sea: 100.0, dot: true, hints: false, chart: true, chart_notes: false, compass: true, fps: true, menu_sounds: true, flashes: true, full_screen: false, graphics: Graphics::default(), finer: true, further: 0.0, theme: super::look::THEMES[0].1.into(), hour: 19.0, day: 0, minutes: 48.0, running: 48.0, heard: 0, bag: default(), lamps: BTreeMap::new(), course_best: None, someone: Someone::default(), folk: Folk::default() }
    }
}

impl Kept {
    /// Line by line, so that one bad line costs only itself.
    fn read(text: &str) -> Self {
        let mut kept = serde_json::to_value(Self::default()).unwrap_or_default();
        let mut older = true;
        if let (Some(kept), Ok(serde_json::Value::Object(said))) = (kept.as_object_mut(), serde_json::from_str(text)) {
            for (name, value) in said {
                older &= name != "graphics";
                if let Some(old) = kept.get_mut(&name).filter(|old| std::mem::discriminant(*old) == std::mem::discriminant(&value)) {
                    *old = value;
                }
            }
        }
        let mut kept = serde_json::from_value::<Self>(kept).unwrap_or_default();
        if older && (!kept.finer || kept.further > 0.0) {
            kept.graphics = Graphics { level: Level::Custom, sharp: if kept.finer { 0.0 } else { 1.0 }, far: kept.further, ..default() };
        }
        kept.within()
    }

    /// Whoever was made on the character page, from their own file. If a game from before that page has made
    /// somebody else since, they join the others, and one is them.
    fn meet(&mut self, text: &str) {
        let mut said = serde_json::Deserializer::from_str(text);
        self.folk = super::folk::read(&mut said).unwrap_or_default();
        if self.someone.made && self.folk.now().is_some_and(|who| who.someone() != self.someone) {
            if self.folk.all.len() < super::folk::MOST {
                self.folk.all.push(super::folk::Person::of(&self.someone));
                self.folk.who = self.folk.all.len() - 1;
            } else if let Some(who) = self.folk.now() {
                // No room: whoever was made with all the sliders is worth more than one from the older page.
                self.someone = who.someone();
            }
        }
    }

    /// Nothing the game could not live with, whoever wrote the file.
    fn within(mut self) -> Self {
        self.sensitivity = self.sensitivity.clamp(0.3, 2.5);
        self.fov = self.fov.clamp(48.0, 88.0);
        self.sways = self.sways.clamp(0.0, 100.0);
        self.volume = self.volume.clamp(0.0, 100.0);
        self.sea = self.sea.clamp(0.0, 200.0);
        self.graphics = self.graphics.within();
        (self.finer, self.further) = (self.graphics.sharp != 1.0, self.graphics.far);
        self.hour = self.hour.rem_euclid(24.0);
        self.day = self.day.clamp(0, 9999);
        self.minutes = self.minutes.clamp(0.0, 1440.0);
        self.running = self.running.clamp(1.0, 1440.0);
        self
    }

    /// A day lasts so many minutes from now on; 0 stands still.
    pub fn last(&mut self, minutes: f32) {
        self.minutes = minutes;
        if minutes > 0.0 {
            self.running = minutes;
        }
    }

    pub fn settings(&self) -> ToGame {
        ToGame::Settings { sensitivity: Some(self.sensitivity), fov_deg: Some(self.fov), sways: Some(self.sways) }
    }
}

/// The hour that was asked for, while the sky is still on its way there: several taps add up.
#[derive(Resource, Default)]
pub struct Heading(Option<(f32, f32)>);

impl Heading {
    pub fn or(&self, hour: f32, now: f32) -> f32 {
        self.0.filter(|(_, since)| now - since < 3.0).map_or(hour, |(to, _)| to)
    }

    pub fn go_to(&mut self, hour: f32, now: f32) -> ToGame {
        let hour = hour.rem_euclid(24.0);
        self.0 = Some((hour, now));
        ToGame::Clock { hour: Some(hour), minutes: None, day: None }
    }

    fn there(&mut self, hour: f32) {
        if self.0.is_some_and(|(to, _)| ((hour - to + 36.0) % 24.0 - 12.0).abs() < 0.05) {
            self.0 = None;
        }
    }
}

/// The player's own folder, whatever this computer calls it.
pub fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))).map(|p| p.join("mindtide"))
}

/// Where what was made once lies, to be made again whenever it is gone: beside the graphics driver's own such things.
pub fn cache_folder() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache"))).map(|p| p.join("mindtide"))
}

/// Something that can only be there from the start on, and costs too much to be there always: asked for in one game, there in the next
/// one, and only in that. A file with its name in the player's folder.
pub struct NextStart(pub &'static str);

impl NextStart {
    fn path(&self) -> Option<PathBuf> {
        // Tests and photos leave the player's folder alone.
        (!unattended()).then(folder)?.map(|f| f.join(self.0))
    }

    pub fn asked(&self) -> bool {
        self.path().is_some_and(|p| p.exists())
    }

    pub fn ask(&self, on: bool) {
        let Some(path) = self.path() else { return };
        let done = if on { write(&path, "") } else { std::fs::remove_file(&path) };
        if let Err(err) = done {
            warn!("{} could not be asked for: {err}", self.0);
        }
    }

    /// At the start: whether it was asked for, and then no longer.
    pub fn take(&self) -> bool {
        let asked = self.asked();
        if asked {
            self.ask(false);
        }
        asked
    }
}

/// Beside the old one first, so that a stop halfway leaves the old one whole.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, text)?;
    std::fs::rename(fresh, path)
}

pub struct KeepPlugin;

impl Plugin for KeepPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Heading>();
        // Tests and photos neither see the player's settings nor change them. What is measured
        // is what is played: with the compass, and the counter unless `MINDTIDE_NO_RATE` asks what that costs.
        let full = std::env::args().any(|a| a == "--full");
        if unattended() {
            // `MINDTIDE_OPEN=play`: a picture with all that lies over the world.
            let playing = std::env::var_os("MINDTIDE_SPOTS").is_some() || matches!(super::opened().0.as_str(), "play" | "person-done");
            // `person-done`: the same with somebody already made, for a picture of their card.
            let made = super::opened().0 == "person-done";
            let someone = if made { Someone { made, name: "Wren".into(), head: "sailor".into(), skin: 4, hair: 0, cut: "curls".into(), beard: "full".into(), top: "shirt".into() } } else { default() };
            let mut kept = Kept { dot: playing, compass: playing, fps: playing && std::env::var_os("MINDTIDE_NO_RATE").is_none(), chart: playing, someone, full_screen: full, ..default() };
            // Whoever takes the pictures can say who stands there, in the words of `people.json`.
            if let Ok(text) = std::env::var("MINDTIDE_PERSON") {
                kept.meet(&text);
            }
            app.insert_resource(kept);
            return;
        }
        let mut kept = folder().and_then(|f| std::fs::read_to_string(f.join("settings.json")).ok()).map(|text| Kept::read(&text)).unwrap_or_default();
        if let Some(text) = folder().and_then(|f| std::fs::read_to_string(f.join(PEOPLE)).ok()) {
            kept.meet(&text);
        }
        kept.full_screen |= full;
        app.insert_resource(kept).add_systems(Startup, tell).add_systems(Update, hear_clock).add_systems(Last, save.in_set(OnAppExitSystems));
    }
}

fn tell(kept: Res<Kept>, mut game: MessageWriter<ToGame>) {
    game.write(kept.settings());
    game.write(ToGame::Flashes { soft: !kept.flashes });
    game.write(ToGame::Lamps { set: kept.lamps.clone() });
    game.write(ToGame::CourseBest { secs: kept.course_best });
    game.write(ToGame::Clock { hour: Some(kept.hour), minutes: Some(kept.minutes), day: Some(kept.day) });
}

fn hear_clock(mut events: MessageReader<ToUi>, mut kept: ResMut<Kept>, mut heading: ResMut<Heading>) {
    for event in events.read() {
        if let ToUi::Clock { hour, day } = event {
            heading.there(*hour);
            kept.bypass_change_detection().hour = *hour;
            kept.bypass_change_detection().day = *day;
        }
        if let ToUi::Lamps { set } = event {
            kept.lamps = set.clone();
        }
        if let ToUi::CourseBest { secs } = event {
            kept.course_best = Some(*secs);
        }
    }
}

const PEOPLE: &str = "people.json";
/// What was changed is kept soon; the hour, which always changes, only now and then.
const SOON: Duration = Duration::from_secs(5);
const NOW_AND_THEN: Duration = Duration::from_secs(180);

impl Kept {
    /// Whether `old`, written so long ago, should be written anew.
    fn due(&self, old: &Self, ago: Duration) -> bool {
        let same_but_later = Self { hour: self.hour, day: self.day, ..old.clone() };
        *self != *old && ago > if *self == same_but_later { NOW_AND_THEN } else { SOON }
    }
}

/// A disk can be slow, so a thread does it while one plays. At the end it is done on the spot,
/// after the window's own system has said that it is the end.
fn save(kept: Res<Kept>, time: Res<Time<Real>>, mut ends: MessageReader<AppExit>, mut last: Local<Option<(Kept, Duration, u32)>>) {
    let now = time.elapsed();
    let (old, when, turn) = last.get_or_insert_with(|| (kept.clone(), now, 0));
    let ending = ends.read().count() > 0;
    if !kept.due(old, now - *when) && !(ending && *old != *kept) {
        return;
    }
    // Every time, not only when they changed: a later turn may overtake the one that had them, and that is then left out.
    let people = (!kept.folk.all.is_empty()).then(|| serde_json::to_string_pretty(&kept.folk).ok()).flatten();
    (*old, *when, *turn) = (kept.clone(), now, *turn + 1);
    let Some(folder) = folder() else { return };
    let path = folder.join("settings.json");
    let Ok(text) = serde_json::to_string_pretty(&kept.clone().within()) else { return };
    let turn = *turn;
    let work = move || {
        // People first: were only the settings written, whoever one is would seem to come from an older game.
        let both = || people.map_or(Ok(()), |p| write(&folder.join(PEOPLE), &p)).and_then(|()| write(&path, &text));
        if let Err(err) = in_turn(turn, both) {
            warn!("the settings could not be kept: {err}");
        }
    };
    if ending {
        work();
    } else {
        _ = std::thread::Builder::new().name("settings".into()).spawn(work);
    }
}

/// One at a time, and never an older one over a newer.
fn in_turn(turn: u32, work: impl FnOnce() -> std::io::Result<()>) -> std::io::Result<()> {
    static DONE: Mutex<u32> = Mutex::new(0);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if turn <= *done {
        return Ok(());
    }
    *done = turn;
    work()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_asks_for_nothing_at_the_next_start() {
        let one = NextStart("never");
        one.ask(true);
        assert!(one.path().is_none() && !one.asked() && !one.take());
    }

    #[test]
    fn people_outlive_a_game_that_does_not_know_them() {
        use super::super::folk::Person;
        let folk = Folk { who: 1, all: vec![Person::anybody(3), Person::anybody(4)] };
        let kept = Kept { someone: folk.all[1].someone(), folk: folk.clone(), ..default() };
        let people = serde_json::to_string(&kept.folk).unwrap();
        // What the older game writes has no line about them.
        let settings = serde_json::to_string(&kept).unwrap();
        assert!(!settings.contains("folk"));
        let mut again = Kept::read(&settings);
        again.meet(&people);
        assert_eq!(again.folk, folk);
        // Somebody made there joins them.
        again.someone = Person::anybody(9).someone();
        again.meet(&people);
        assert_eq!((again.folk.all.len(), again.folk.who), (3, 2));
        assert_eq!(again.folk.all[..2], folk.all[..]);
        // Where there is no room, nobody has to go for them.
        let full = Folk { who: 2, all: (0..super::super::folk::MOST as u64).map(Person::anybody).collect() };
        again.someone = Person::anybody(99).someone();
        again.meet(&serde_json::to_string(&full).unwrap());
        assert_eq!((&again.folk, &again.someone), (&full, &full.all[2].someone()));
        // A damaged file is nobody, and no stop.
        again.meet("{ not");
        assert!(again.folk.all.is_empty());
    }

    #[test]
    fn what_was_kept_comes_back() {
        let kept = Kept { fov: 72.0, compass: false, day: 5, lamps: [("house_table".to_string(), false)].into(), ..default() };
        assert_eq!(Kept::read(&serde_json::to_string(&kept).unwrap()), kept);
    }

    #[test]
    fn a_damaged_file_costs_only_what_is_damaged() {
        for broken in ["", "{", "[]", "null", "{\"fov\":"] {
            assert_eq!(Kept::read(broken), Kept::default());
        }
        let kept = Kept::read(r#"{"fov":"wide","sensitivity":2.0,"unheard":1,"dot":null,"hour":-1,"minutes":1e9}"#);
        assert_eq!(kept, Kept { sensitivity: 2.0, hour: 23.0, minutes: 1440.0, ..default() });
        // Fits its kind, but not the number the game wants: then all of it is the usual.
        assert_eq!(Kept::read(r#"{"day":1.5}"#), Kept::default());
    }

    #[test]
    fn who_one_is_is_kept_and_a_bad_word_costs_only_that() {
        let someone = Someone { made: true, name: "Wren".into(), head: "sailor".into(), skin: 3, ..default() };
        let kept = Kept { fov: 70.0, someone, ..default() };
        assert_eq!(Kept::read(&serde_json::to_string(&kept).unwrap()), kept);
        assert_eq!(Kept::read(r#"{"fov":70.0,"someone":{"made":true,"skin":"blue"}}"#), Kept { fov: 70.0, ..default() });
    }

    #[test]
    fn a_file_from_before_the_page_graphics_is_still_understood() {
        assert_eq!(Kept::read(r#"{"finer":true,"further":0.0}"#).graphics, Graphics::default());
        let old = Kept::read(r#"{"finer":false,"further":3.0}"#).graphics;
        assert_eq!((old.level, old.sharp, old.far), (Level::Custom, 1.0, 3.0));
        // And one from today by a game from before it.
        let today = Kept { graphics: old, ..default() }.within();
        assert_eq!((today.finer, today.further), (false, 3.0));
        // What it says itself counts, and one bad word costs only itself.
        let kept = Kept::read(r#"{"fov":70.0,"further":3.0,"graphics":{"level":"dazzling","sync":false,"far":"wide","frames":61.0}}"#);
        assert_eq!((kept.fov, kept.graphics), (70.0, Graphics { sync: false, frames: 60.0, ..default() }));
        assert_eq!(Kept::read(r#"{"fov":70.0,"graphics":{"level":"high","far":1.0}}"#).graphics, Graphics::of(Level::High));
        assert_eq!(Kept::read(r#"{"fov":70.0,"graphics":7}"#), Kept { fov: 70.0, ..default() });
    }

    #[test]
    fn the_hour_alone_is_no_reason_to_write_all_the_time() {
        let old = Kept::default();
        let later = Kept { hour: 20.0, day: 1, ..default() };
        let changed = Kept { fov: 70.0, ..later.clone() };
        let after = Duration::from_secs;
        assert!(!old.due(&old, after(9999)) && !later.due(&old, after(60)) && later.due(&old, after(200)));
        assert!(!changed.due(&old, after(1)) && changed.due(&old, after(6)));
    }

    #[test]
    fn a_late_writer_does_not_undo_the_last() {
        let wrote = Mutex::new(vec![]);
        for turn in [1, 3, 2] {
            in_turn(turn, || Ok(wrote.lock().unwrap().push(turn))).unwrap();
        }
        assert_eq!(*wrote.lock().unwrap(), [1, 3]);
    }

    #[test]
    fn a_file_is_replaced_whole() {
        let path = std::env::temp_dir().join(format!("mindtide-keep-{}", std::process::id())).join("settings.json");
        write(&path, "one").unwrap();
        write(&path, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
