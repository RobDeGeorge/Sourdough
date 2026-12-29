//! Build mode's line to kora, and its panel. What is placed is kept there, in one list for all hands (`build.py` beside the
//! server); `scripts/build` on kora is the other pair. The list comes with the news of `/api/live`.
//!
//! Beside the game lies the last list that came, and every change kora has not taken yet: `~/.config/mindtide/build/`. So what
//! was placed stands also with kora switched off, and nothing is lost if the game ends. A change goes again until it is taken;
//! kora knows it by its number and does it once.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

use super::hud::Tell;
use super::look::{Theme, bold, font, gold, muted, pearl, window};
use super::net::{Failed, Heard, Net};
use super::{Panel, keep, unattended};
use crate::messages::{ToGame, ToUi};
use crate::world::placing::Shown;
use crate::world::tiles::brush::{GROUND, Kind};
use crate::world::things::{Thing, plain};

type Things = HashMap<String, Value>;

/// As in build.py.
const LARGEST: usize = 32 << 20;

fn folder() -> Option<PathBuf> {
    Some(keep::folder()?.join("build"))
}

/// Where models lie that kora handed out: the engine reads them as `made://`.
pub fn made_folder() -> Option<PathBuf> {
    let folder = folder()?.join("models");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// One change, until kora has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Change {
    id: String,
    area: String,
    /// Whole things by name, null for one that is gone. Empty: undo, or save.
    #[serde(default)]
    set: Things,
    #[serde(default)]
    undo: bool,
    #[serde(default)]
    save: bool,
}

#[derive(Resource, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    areas: HashMap<String, Things>,
    /// Name and stamp of every model that has come.
    made: HashMap<String, String>,
    waiting: Vec<Change>,
    #[serde(skip)]
    rev: u64,
    #[serde(skip)]
    ask: Option<u64>,
    #[serde(skip)]
    unsaved: Vec<String>,
    #[serde(skip)]
    sent: Option<Duration>,
    #[serde(skip)]
    again: Option<Duration>,
    #[serde(skip)]
    fetching: Option<String>,
    /// Models that would not come, by name and stamp, and when to ask again: never, if it came and was none.
    #[serde(skip)]
    missed: HashMap<String, (String, Option<Duration>)>,
    /// Why kora cannot take changes just now; said once.
    #[serde(skip)]
    trouble: Option<String>,
    #[serde(skip)]
    wanted: HashMap<String, String>,
    #[serde(skip)]
    changed: bool,
    #[serde(skip)]
    count: u32,
}

impl Book {
    /// What kora has, and over it what is on its way there.
    fn all(&self) -> HashMap<String, Things> {
        let mut areas = self.areas.clone();
        let mut on_their_way: Vec<&Change> = vec![];
        for change in &self.waiting {
            if change.undo {
                // Taken back before it ever left.
                on_their_way.pop();
            } else if !change.save {
                on_their_way.push(change);
            }
        }
        for change in on_their_way {
            lay(&mut areas, &change.area, &change.set);
        }
        areas
    }

    fn files(&self) -> HashMap<String, String> {
        self.made.iter().map(|(name, stamp)| (name.clone(), format!("made://{}", file(name, stamp)))).collect()
    }

    /// The numbers must be new also after the game was started again.
    fn note(&mut self, area: &str, set: Things, undo: bool, save: bool) {
        self.count += 1;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        self.waiting.push(Change { id: format!("game-{now}-{}-{}", std::process::id(), self.count), area: area.into(), set, undo, save });
        self.changed = true;
    }

    /// The news from kora. What it has not heard of yet stays laid over it.
    fn hear(&mut self, news: &Value) {
        let Ok(areas) = serde_json::from_value::<HashMap<String, Things>>(news["areas"].clone()) else { return };
        let rev = news["rev"].as_u64().unwrap_or(0);
        self.unsaved = serde_json::from_value(news["unsaved"].clone()).unwrap_or_default();
        self.wanted = serde_json::from_value::<HashMap<String, String>>(news["models"].clone()).unwrap_or_default();
        self.wanted.retain(|name, stamp| plain(name) && stamp.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'));
        // Said before our last change was taken: that is old by now.
        if rev < self.rev && rev + 50 > self.rev {
            return;
        }
        self.rev = rev;
        if self.areas != areas {
            self.areas = areas;
            self.changed = true;
        }
    }

    /// It did not work: whether the first that waits goes again, and what to say to whoever plays.
    fn failed(&mut self, why: &Failed, now: Duration) -> Option<String> {
        match why {
            Failed::Later(why) => {
                self.again = Some(now + Duration::from_secs(4));
                (self.trouble.replace(why.clone()).as_ref() != Some(why)).then(|| format!("Kora cannot take it now: {why}. It is safe here and goes there later"))
            }
            Failed::Never(why) => {
                if !self.waiting.is_empty() {
                    let refused = self.waiting.remove(0);
                    warn!("kora refused {refused:?}: {why}");
                    self.changed = true;
                }
                Some(why.clone())
            }
        }
    }

    /// The next model to send for.
    fn lacking(&self, now: Duration) -> Option<(String, String)> {
        let missed = |name: &str, stamp: &str| self.missed.get(name).is_some_and(|(s, again)| s == stamp && again.is_none_or(|t| now < t));
        self.wanted.iter().find(|(name, stamp)| self.made.get(*name) != Some(*stamp) && !missed(name, stamp)).map(|(n, s)| (n.clone(), s.clone()))
    }

    /// What kora says to the first that waits.
    fn answered(&mut self, said: &Value) -> Option<String> {
        if self.waiting.is_empty() {
            return None;
        }
        let change = self.waiting.remove(0);
        self.trouble = None;
        self.rev = said["rev"].as_u64().unwrap_or(self.rev);
        self.changed = true;
        if said["again"] == true && (change.undo || change.save) {
            // It was done the first time, and only the answer was lost: the news tell the rest.
            return Some(if change.undo { "Taken back" } else { "Saved" }.into());
        }
        if change.save {
            self.unsaved.retain(|a| *a != change.area);
            return Some(format!("Saved: {} things", said["things"]));
        }
        if !change.undo {
            lay(&mut self.areas, &change.area, &change.set);
            return None;
        }
        let was: Things = serde_json::from_value(said["set"].clone()).unwrap_or_default();
        lay(&mut self.areas, said["area"].as_str().unwrap_or(&change.area), &was);
        // One of the ground: what stood there went along with it.
        if was.keys().any(|n| n.starts_with(GROUND)) {
            return Some("Taken back: one stroke of the ground".into());
        }
        let names: Vec<&String> = was.keys().collect();
        let who = match said["by"].as_str() {
            Some("game") | None => String::new(),
            Some(who) => format!(", which {who} had changed"),
        };
        Some(format!("Taken back: {}{who}", names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")))
    }
}

fn lay(areas: &mut HashMap<String, Things>, area: &str, set: &Things) {
    let things = areas.entry(area.into()).or_default();
    for (name, words) in set {
        if words.is_null() {
            things.remove(name);
        } else {
            things.insert(name.clone(), words.clone());
        }
    }
}

fn file(name: &str, stamp: &str) -> String {
    format!("{name}.{stamp}.glb")
}

pub struct BuildPlugin;

impl Plugin for BuildPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (dress, tell_panel).chain());
        if !unattended() {
            app.insert_resource(open(folder())).add_systems(Update, (hear_game, hear_kora, send, fetch, pass_on).chain());
        }
    }
}

/// As it was left. One that cannot be read is put aside, and nothing is thrown away.
fn open(folder: Option<PathBuf>) -> Book {
    let mut book = Book::default();
    if let Some(folder) = folder {
        let path = folder.join("list.json");
        if let Ok(text) = std::fs::read(&path) {
            match serde_json::from_slice(&text) {
                Ok(read) => book = read,
                Err(err) => {
                    error!("{}: {err}. Put aside as list.damaged.json", path.display());
                    _ = std::fs::rename(&path, folder.join("list.damaged.json"));
                }
            }
        }
        book.made.retain(|name, stamp| folder.join("models").join(file(name, stamp)).is_file());
    }
    book.changed = true;
    book
}

fn hear_game(mut events: MessageReader<ToUi>, mut book: ResMut<Book>, here: Res<super::here::Here>, net: Res<Net>) {
    for event in events.read() {
        match event {
            ToUi::Placed { area, set } => {
                let words = |t: &Option<Thing>| t.as_ref().and_then(|t| serde_json::to_value(t).ok()).unwrap_or(Value::Null);
                book.note(area, set.iter().map(|(n, t)| (n.clone(), words(t))).collect(), false, false);
            }
            ToUi::Shaped { area, set } => book.note(area, set.iter().map(|(n, w)| (n.clone(), w.clone())).collect(), false, false),
            ToUi::UndoPlaced => book.note(&here.area.clone(), default(), true, false),
            ToUi::SavePlaced => book.note(&here.area.clone(), default(), false, true),
            ToUi::Pointed { ask, here } => {
                let mut here = here.clone();
                here["ask"] = json!(ask);
                net.post("/api/build/here", here, |_| Heard::Told(Ok(())));
            }
            _ => {}
        }
    }
}

fn hear_kora(mut heard: MessageReader<Heard>, time: Res<Time<Real>>, mut book: ResMut<Book>, mut game: MessageWriter<ToGame>, mut tell: MessageWriter<Tell>) {
    for one in heard.read() {
        match one {
            Heard::Live(Ok(news)) if news["build"].is_object() => {
                let news = &news["build"];
                book.hear(news);
                let ask = news["ask"].as_u64().unwrap_or(0);
                // The first is one that was asked before this game was there.
                if book.ask.replace(ask).is_some_and(|old| old != ask) && ask > 0 {
                    game.write(ToGame::Point { ask });
                }
                // It is there after all.
                book.again = None;
            }
            Heard::Built(Ok(said)) => {
                book.sent = None;
                if let Some(words) = book.answered(said) {
                    tell.write(Tell(words));
                }
            }
            Heard::Built(Err(why)) => {
                book.sent = None;
                if let Some(words) = book.failed(why, time.elapsed()) {
                    tell.write(Tell(words));
                }
            }
            Heard::Model(name, stamp, came) => {
                book.fetching = None;
                match came {
                    Ok(()) => {
                        let old = book.made.insert(name.clone(), stamp.clone());
                        if let (Some(old), Some(folder)) = (old.filter(|o| o != stamp), made_folder()) {
                            _ = std::fs::remove_file(folder.join(file(name, &old)));
                        }
                        book.changed = true;
                    }
                    Err(why) => {
                        warn!("the model {name} did not come: {why:?}");
                        let again = matches!(why, Failed::Later(_)).then(|| time.elapsed() + Duration::from_secs(20));
                        book.missed.insert(name.clone(), (stamp.clone(), again));
                    }
                }
            }
            _ => {}
        }
    }
}

/// One after the other, so that kora has them in the order in which they were made.
fn send(net: Res<Net>, time: Res<Time<Real>>, mut book: ResMut<Book>) {
    if book.sent.is_some() || book.again.is_some_and(|t| time.elapsed() < t) {
        return;
    }
    let Some(change) = book.waiting.first() else { return };
    let body = match (change.undo, change.save) {
        (true, _) => json!({ "id": change.id, "by": "game", "undo": true }),
        (_, true) => json!({ "id": change.id, "by": "game", "area": change.area, "save": true }),
        _ => json!({ "id": change.id, "by": "game", "area": change.area, "set": change.set }),
    };
    let door = net.open();
    net.apart(move |send| {
        let said = match door.ask("POST", "/api/build", Some(body.to_string()), 20) {
            Ok((code, body)) => sorted_out(code, &serde_json::from_slice(&body).unwrap_or_default()),
            Err(why) => Err(Failed::Later(why)),
        };
        _ = send.send(Heard::Built(said));
    });
    book.sent = Some(time.elapsed());
}

/// Only 400 is a no: all else is trouble that can pass, and no change may be lost to it.
fn sorted_out(code: u16, said: &Value) -> Result<Value, Failed> {
    match code {
        200..300 if said["ok"] == true => Ok(said.clone()),
        400 => Err(Failed::Never(said["error"].as_str().unwrap_or("kora refused it").into())),
        _ => Err(Failed::Later(said["error"].as_str().map_or_else(|| format!("the server said {code}"), |why| why.trim_end_matches('.').into()))),
    }
}

/// New models, one at a time.
fn fetch(net: Res<Net>, time: Res<Time<Real>>, mut book: ResMut<Book>) {
    if book.fetching.is_some() {
        return;
    }
    let (Some((name, stamp)), Some(folder)) = (book.lacking(time.elapsed()), made_folder()) else { return };
    book.fetching = Some(name.clone());
    let door = net.open();
    net.apart(move |send| {
        let got = door.ask("GET", &format!("/api/build/models/{name}.glb"), None, 30).map_err(Failed::Later).and_then(|(code, body)| match code {
            200 if body.starts_with(b"glTF") && body.len() <= LARGEST => {
                let path = folder.join(file(&name, &stamp));
                let fresh = path.with_extension("new");
                std::fs::write(&fresh, &body).and_then(|()| std::fs::rename(&fresh, &path)).map_err(|e| Failed::Later(e.to_string()))
            }
            200 => Err(Failed::Never("that is no model".into())),
            _ => Err(Failed::Later(format!("the server said {code}"))),
        });
        _ = send.send(Heard::Model(name, stamp, got));
    });
}

/// Whatever is new goes to the game, and on to the disk before anything else can happen to it.
fn pass_on(mut book: ResMut<Book>, mut game: MessageWriter<ToGame>) {
    if !book.changed {
        return;
    }
    book.changed = false;
    game.write(ToGame::Things { areas: book.all(), made: book.files() });
    let (Some(folder), Ok(text)) = (folder(), serde_json::to_string(&*book)) else { return };
    if let Err(err) = keep::write(&folder.join("list.json"), &text) {
        warn!("what is placed could not be kept here: {err}");
    }
}

#[derive(Component)]
struct Board;
#[derive(Component)]
struct Words(usize);

/// So many big ones close together cost about 3 ms a picture, of the 16 there are: measured on kora, 56 trees 5.5 ms.
const HEAVY: usize = 30;
const ROWS: usize = 10;

/// There only while build mode is on.
fn dress(mut commands: Commands, mut events: MessageReader<ToUi>, theme: Res<Theme>, board: Query<Entity, With<Board>>, mut worn: Local<Theme>) {
    let Some(on) = events.read().filter_map(|e| if let ToUi::Placing { now } = e { Some(now.is_some()) } else { None }).last() else { return };
    if on && !board.is_empty() && *worn == *theme {
        return;
    }
    board.iter().for_each(|e| commands.entity(e).despawn());
    if !on {
        return;
    }
    *worn = *theme;
    let top = commands.spawn((Board, GlobalZIndex(24), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(48), width: px(400), flex_direction: FlexDirection::Column, ..default() })).id();
    let into = window(&mut commands, top, "build", true, Node { width: percent(100), ..default() });
    for row in 0..ROWS {
        let face = if row == 0 { bold(15.0) } else { font(13.0) };
        let color = if row == 0 { gold() } else if row < 3 || row == ROWS - 2 { pearl() } else { muted() };
        commands.spawn((Words(row), Text::new(""), face, TextColor(color), ChildOf(into)));
    }
}

fn tell_panel(book: Option<Res<Book>>, mut events: MessageReader<ToUi>, panel: Res<Panel>, mut board: Query<&mut Visibility, With<Board>>, mut rows: Query<(&Words, &mut Text)>, mut now: Local<Option<Shown>>) {
    for event in events.read() {
        if let ToUi::Placing { now: said } = event {
            now.clone_from(said);
        }
    }
    let (Some(now), Ok(mut seen)) = (&*now, board.single_mut()) else { return };
    seen.set_if_neq(if matches!(*panel, Panel::None) { Visibility::Inherited } else { Visibility::Hidden });
    let (waiting, unsaved) = book.map_or((0, false), |b| (b.waiting.len(), !b.unsaved.is_empty()));
    let lines = words(now, waiting, unsaved);
    for (row, mut text) in &mut rows {
        if text.0 != lines[row.0] {
            text.0.clone_from(&lines[row.0]);
        }
    }
}

fn words(now: &Shown, waiting: usize, unsaved: bool) -> [String; ROWS] {
    let mut out: [String; ROWS] = default();
    let kept = match (waiting, unsaved) {
        (0, false) => "saved".to_string(),
        (0, true) => "not saved yet".into(),
        (1, _) => "1 change waits for kora".into(),
        (n, _) => format!("{n} changes wait for kora"),
    };
    if let Some((kind, wide, strokes, why)) = now.ground {
        out[0] = format!("ground: {}", format!("{kind:?}").to_lowercase());
        out[1] = format!("{wide:.0} m wide");
        out[2] = match strokes {
            0 => "nothing shaped here yet".into(),
            1 => format!("1 stroke here, {kept}"),
            n => format!("{n} strokes here, {kept}"),
        };
        let hold = match kind {
            Kind::Raise => "Hold click  raise, with Shift lower",
            Kind::Lower => "Hold click  lower",
            Kind::Smooth => "Hold click  smooth the bumps",
            Kind::Flatten => "Hold click  as high as where you begin",
        };
        for (line, keys) in out[3..].iter_mut().zip([hold, "Wheel       raise, smooth, flatten", "Alt+wheel   wider or narrower", "Z undo    F5 save    G things    M leave"]) {
            *line = keys.into();
        }
        out[ROWS - 2] = why.unwrap_or_default().into();
        return out;
    }
    match &now.thing {
        Some((name, t)) => {
            out[0] = if now.carried { format!("carrying {name}") } else { name.clone() };
            out[1] = format!("{}, turned {:.0}°, size {:.2}", t.model.replace('_', " "), t.turn, t.size);
        }
        None => {
            out[0] = format!("next: {}", now.kind.replace('_', " "));
            out[1] = format!("{} of {}, the wheel chooses", now.which[0], now.which[1]);
        }
    }
    out[2] = format!("{} things here, {kept}", now.standing);
    let keys: &[&str] = if now.carried {
        &["Click       put it down", "Wheel       turn it", "Shift+wheel size    Alt+wheel height", "Right click let go    X away with it"]
    } else if now.thing.is_some() {
        &["Click       take it up", "Wheel       turn it", "Shift+wheel size    Alt+wheel height", "X away with it    E a new one", "Z undo    F5 save    M leave"]
    } else {
        &["E           a new one in the hand", "G           the ground itself", "Z undo    F5 save    M leave"]
    };
    for (line, keys) in out[3..].iter_mut().zip(keys) {
        *line = (*keys).into();
    }
    if now.heavy >= HEAVY {
        out[ROWS - 2] = format!("Heavy here: {} big things close by slow the game", now.heavy);
    }
    out[ROWS - 1] = now.fault.clone().unwrap_or_default();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(name: &str, at: f32) -> Things {
        [(name.to_string(), json!({ "model": "log", "at": [at, 0.0] }))].into_iter().collect()
    }

    fn at(book: &Book, name: &str) -> Option<f64> {
        book.all().get("isle")?.get(name)?["at"][0].as_f64()
    }

    #[test]
    fn what_kora_has_not_heard_of_is_not_lost() {
        let folder = std::env::temp_dir().join(format!("mindtide-build-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut book = Book::default();
        book.hear(&json!({ "rev": 4, "areas": { "isle": { "log_1": { "model": "log", "at": [1.0, 0.0] } } }, "models": {} }));
        book.note("isle", set("log_g1", 7.0), false, false);
        std::fs::write(folder.join("list.json"), serde_json::to_string(&book).unwrap()).unwrap();
        // The game ended here. Another begins.
        let mut book = open(Some(folder.clone()));
        assert_eq!((at(&book, "log_1"), at(&book, "log_g1"), book.waiting.len()), (Some(1.0), Some(7.0), 1));
        // Kora moved the other one meanwhile: both count.
        book.hear(&json!({ "rev": 5, "areas": { "isle": { "log_1": { "model": "log", "at": [2.0, 0.0] } } }, "models": {} }));
        assert_eq!((at(&book, "log_1"), at(&book, "log_g1")), (Some(2.0), Some(7.0)));
        book.answered(&json!({ "ok": true, "rev": 6 }));
        assert_eq!((at(&book, "log_g1"), book.waiting.len()), (Some(7.0), 0));
        // Said before it was taken, and heard after.
        book.hear(&json!({ "rev": 5, "areas": { "isle": {} }, "models": {} }));
        assert_eq!(at(&book, "log_g1"), Some(7.0));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn undo_takes_back_what_is_on_its_way_and_else_asks_kora() {
        let mut book = Book::default();
        book.note("isle", set("log_g1", 1.0), false, false);
        book.note("isle", set("log_g1", 2.0), false, false);
        book.note("isle", default(), true, false);
        assert_eq!(at(&book, "log_g1"), Some(1.0));
        let mut book = Book::default();
        book.hear(&json!({ "rev": 9, "areas": { "isle": set("log_1", 3.0) }, "models": {} }));
        book.note("isle", default(), true, false);
        assert_eq!(at(&book, "log_1"), Some(3.0), "kora knows what was before");
        let said = book.answered(&json!({ "rev": 10, "area": "isle", "set": { "log_1": null }, "by": "claude-9" })).unwrap();
        assert!(at(&book, "log_1").is_none() && said.contains("log_1") && said.contains("claude-9"), "{said}");
    }

    #[test]
    fn trouble_at_koras_loses_nothing() {
        let mut book = Book::default();
        book.note("isle", set("log_g1", 1.0), false, false);
        let full = sorted_out(500, &json!({ "ok": false, "error": "It could not be kept" })).unwrap_err();
        assert!(book.failed(&full, Duration::ZERO).unwrap().contains("could not be kept"), "said once");
        assert_eq!((book.failed(&full, Duration::ZERO), book.waiting.len(), at(&book, "log_g1")), (None, 1, Some(1.0)));
        assert!(book.again.is_some());
        for code in [403, 404, 502] {
            assert!(matches!(sorted_out(code, &Value::Null), Err(Failed::Later(_))), "{code}");
        }
        assert!(matches!(sorted_out(200, &Value::Null), Err(Failed::Later(_))), "somebody else answers there");
        let no = sorted_out(400, &json!({ "error": "at takes two numbers" })).unwrap_err();
        assert_eq!((book.failed(&no, Duration::ZERO), book.waiting.len()), (Some("at takes two numbers".into()), 0));
    }

    #[test]
    fn a_model_that_did_not_come_is_asked_for_again_and_a_bad_one_is_not() {
        let mut book = Book::default();
        book.hear(&json!({ "rev": 1, "areas": {}, "models": { "rock": "1a" } }));
        let rock = Some(("rock".to_string(), "1a".to_string()));
        let s = Duration::from_secs;
        assert_eq!(book.lacking(s(0)), rock);
        book.missed.insert("rock".into(), ("1a".into(), Some(s(20))));
        assert_eq!((book.lacking(s(19)), book.lacking(s(21))), (None, rock));
        book.missed.insert("rock".into(), ("1a".into(), None));
        assert_eq!(book.lacking(s(9999)), None);
        book.hear(&json!({ "rev": 2, "areas": {}, "models": { "rock": "2b" } }));
        assert_eq!(book.lacking(s(9999)), Some(("rock".into(), "2b".into())), "a mended one is another");
    }

    #[test]
    fn a_damaged_list_is_put_aside() {
        let folder = std::env::temp_dir().join(format!("mindtide-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("list.json"), "{\"areas\": {\"isle\"").unwrap();
        assert!(open(Some(folder.clone())).areas.is_empty());
        assert!(folder.join("list.damaged.json").is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn models_with_odd_names_are_not_asked_for() {
        let mut book = Book::default();
        book.hear(&json!({ "rev": 1, "areas": {}, "models": { "rock": "1a-2b", "../x": "1a", "tree": "/etc" } }));
        assert_eq!(book.wanted.keys().collect::<Vec<_>>(), ["rock"]);
    }
}
