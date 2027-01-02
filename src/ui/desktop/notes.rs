//! Notes left in the world for whoever is building it (N), their stakes and their words close by,
//! and the board (B): `web/notes.js` in the browser. The server keeps them; `scripts/notes` reads them.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::{EditableText, LineBreak, TextLayout};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::here::{Here, Seen, clock_face};
use super::hud::Tell;
use super::keep::Kept;
use super::look::{Act, rim, gold, muted, glass, pearl, link, write_plain, words};
use super::menu::tiles::{InShort, NO_NEWS};
use super::menu::{Menu, Page, Pane, title};
use super::net::{Heard, Net};
use super::terminal::{Terminals, Which};
use super::typing::{Typed, line, set_words, take_keys};
use super::{Panel, unattended};
use crate::messages::{Mark, ToGame, ToUi};

#[derive(Debug, Clone, Deserialize)]
pub struct Note {
    id: u32,
    #[serde(default)]
    text: String,
    #[serde(default)]
    area: String,
    #[serde(default)]
    near: Option<String>,
    pos: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    hour: f32,
    #[serde(default)]
    left_iso: String,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    replies: Vec<Reply>,
    #[serde(default)]
    picture: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Reply {
    #[serde(default)]
    who: String,
    #[serde(default)]
    text: String,
}

/// One damaged note costs only itself.
fn read_notes(said: &Value) -> Vec<Note> {
    let mut notes: Vec<Note> = said["notes"].as_array().into_iter().flatten().filter_map(|n| serde_json::from_value(n.clone()).ok()).collect();
    notes.sort_by_key(|n| (n.done, std::cmp::Reverse(n.id)));
    notes
}

/// Seconds since 1970 in `2026-12-26T21:00:12Z`, whatever fraction follows.
fn seconds(iso: &str) -> Option<i64> {
    let part = |from: usize, to: usize| iso.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    // Days from the civil calendar, with the year beginning in March.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 1 - 719468;
    Some(days * 86400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?)
}

/// How long ago that was, in seconds.
pub fn since(iso: &str) -> Option<i64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    seconds(iso).map(|then| now - then)
}

/// What the clock on the wall is ahead of UTC, in seconds: the computer knows, Rust does not say.
fn ahead() -> i64 {
    AHEAD.get().copied().unwrap_or(0)
}

static AHEAD: OnceLock<i64> = OnceLock::new();

/// Once, at the start and beside the game: no picture waits for it.
fn learn_ahead() {
    _ = std::thread::Builder::new().name("time zone".into()).spawn(|| {
        let said = std::process::Command::new("date").arg("+%z").output().ok();
        AHEAD.get_or_init(|| said.and_then(|o| zone(String::from_utf8_lossy(&o.stdout).trim())).unwrap_or(0));
    });
}

fn zone(text: &str) -> Option<i64> {
    let n: i64 = text.parse().ok()?;
    Some((n / 100 * 60 + n % 100) * 60)
}

/// `26 Dec 21:00`
fn day(iso: &str, ahead: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some(at) = seconds(iso).map(|s| s + ahead) else { return String::new() };
    let z = at.div_euclid(86400) + 719468;
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    let (date, month) = (doy - (153 * m + 2) / 5 + 1, (m + 2) % 12);
    let time = at.rem_euclid(86400);
    format!("{date} {} {:02}:{:02}", MONTHS[month as usize], time / 3600, time / 60 % 60)
}

/// The board as sections, what matters most to the owner first.
const ORDER: [&str; 7] = ["Needs the owner", "Doing now", "Next", "Done", "Decided", "Ideas", "Where I left off"];

#[derive(Debug, Clone, PartialEq, Default)]
struct Item {
    text: String,
    who: String,
    latest: String,
}

fn read_board(text: &str) -> Vec<(String, Vec<Item>)> {
    let mut parts: Vec<(String, Vec<Item>)> = vec![];
    for row in text.lines() {
        if let Some(title) = row.strip_prefix("## ") {
            parts.push((title.trim().into(), vec![]));
            continue;
        }
        let Some((_, items)) = parts.last_mut().filter(|_| !row.trim().is_empty()) else { continue };
        let numbered = || row.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map(|(_, rest)| rest);
        if let Some(point) = row.strip_prefix("- ").or_else(numbered) {
            // "... [claude, since 21:00]"
            let claim = point.strip_suffix(']').and_then(|p| p.rsplit_once(" [")).and_then(|(text, who)| Some((text, who.split_once(", since ")?.0)));
            let (text, who) = claim.unwrap_or((point, ""));
            items.push(Item { text: text.into(), who: who.into(), latest: String::new() });
        } else if let Some(last) = items.last_mut() {
            if row.starts_with("  Latest: ") {
                last.latest = row.trim().into();
            } else {
                last.text += &format!(" {}", row.trim());
            }
        } else {
            items.push(Item { text: row.trim().into(), ..default() });
        }
    }
    parts.sort_by_key(|(title, _)| ORDER.iter().position(|o| o == title).unwrap_or(ORDER.len()));
    parts
}

/// The note whose stake one stands by.
fn beside(notes: &[Note], here: &Here) -> Option<usize> {
    let eye = here.pos;
    let far = |n: &Note| {
        let (pos, target) = n.pos.zip(n.target).filter(|(pos, _)| !n.done && here.has(&n.area, *pos))?;
        let way = Vec2::new(target[0] - pos[0], target[2] - pos[2]);
        let stake = Vec2::new(pos[0], pos[2]) + way / if way.length() > 0.0 { way.length() } else { 1.0 };
        let far = stake.distance(Vec2::new(eye[0], eye[2]));
        (far < 1.9 && (pos[1] - eye[1]).abs() < 2.5).then_some(far)
    };
    notes.iter().enumerate().filter_map(|(i, n)| Some((i, far(n)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// A note on its way to the server.
#[derive(Resource, Default)]
pub struct Leaving {
    note: Option<(Here, f32, String, bool)>,
    since: Option<Duration>,
}

pub fn leave(leaving: &mut Leaving, here: &Here, hour: f32, text: String, from_console: bool) {
    *leaving = Leaving { note: Some((here.clone(), hour, text, from_console)), since: None };
}

#[derive(Debug, PartialEq, Clone)]
struct Bus {
    hour: String,
    /// In the owner's words, and whether it is aboard already.
    parts: Vec<(String, bool)>,
}

/// The first that has not left yet, as `scripts/desk bus` wrote it, without what will not come after all.
fn next_bus(all: &Value) -> Option<Bus> {
    let state = |v: &Value| v["state"].as_str().unwrap_or_default().to_string();
    let bus = all["bus"]["buses"].as_array()?.iter().find(|b| !matches!(state(b).as_str(), "offered" | "left" | "cancelled"))?;
    let parts = bus["parts"].as_array()?.iter().filter(|p| !matches!(state(p).as_str(), "out" | "next"));
    Some(Bus {
        // The hour on the wall at home, as it was written.
        hour: bus["at"].as_str()?.get(11..16)?.into(),
        parts: parts.filter_map(|p| Some((p["what"].as_str()?.to_string(), matches!(state(p).as_str(), "aboard" | "good")))).collect(),
    })
}

#[derive(Resource, Default)]
struct Book {
    notes: Vec<Note>,
    board: Option<Value>,
    /// The next build everybody shares: its hour, and what comes with it.
    bus: Option<Bus>,
    /// Sections of the board that were folded or unfolded by hand.
    turned: Vec<u8>,
    /// Where the stakes stand, as last told to the game.
    told: Vec<u32>,
    /// What the server said when it would not give the notes.
    trouble: Option<String>,
    /// The page must be written afresh.
    stale: bool,
    /// The box: where it was opened.
    from: Option<(Here, f32)>,
    from_console: bool,
}

#[derive(Component)]
struct NoteBox;
#[derive(Component)]
struct Where;
#[derive(Component)]
struct Says;
#[derive(Component)]
struct NoteLine;
#[derive(Component)]
struct Beside;
#[derive(Component)]
struct BesideWords;
#[derive(Component)]
struct Large;

pub struct NotesPlugin;

impl Plugin for NotesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Book>().init_resource::<Leaving>().add_systems(Startup, setup);
        if !unattended() {
            learn_ahead();
            app.add_systems(Last, last_words.in_set(bevy::app::OnAppExitSystems).run_if(on_message::<AppExit>));
            app.add_systems(Update, (note_box, send, hear, acts, ask, (page, in_short).chain().in_set(super::Pages), stakes, by_the_way).chain().after(super::press_keys));
        }
    }
}

const SAYS: &str = "Enter leaves it here · Shift+Enter new line · Esc closes";

fn setup(mut commands: Commands) {
    commands.spawn((
        NoteBox,
        Visibility::Hidden,
        GlobalZIndex(44),
        BackgroundColor(glass()),
        BorderColor::from(gold()),
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            bottom: px(24),
            width: px(680),
            max_width: percent(94),
            border: UiRect::all(px(1)),
            padding: UiRect::axes(px(14), px(12)),
            row_gap: px(8),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![
            (Where, words("", 13.0, muted())),
            (Node { height: px(90), ..default() }, children![(NoteLine, line(true, 14.0), TextLayout { linebreak: LineBreak::WordOrCharacter, ..default() })]),
            (Says, words(SAYS, 13.0, muted())),
        ],
    ));
    commands.spawn((
        GlobalZIndex(23),
        Node { position_type: PositionType::Absolute, bottom: px(112), width: percent(100), justify_content: JustifyContent::Center, ..default() },
        children![(
            Beside,
            Visibility::Hidden,
            BackgroundColor(glass().with_alpha(0.8)),
            BorderColor::from(gold()),
            Node { max_width: px(460), max_height: vh(30), overflow: Overflow::clip(), border: UiRect::left(px(2)), padding: UiRect::axes(px(14), px(8)), ..default() },
            children![(BesideWords, words("", 14.0, pearl()))],
        )],
    ));
    commands.spawn((
        Large,
        super::look::Sheet { always: false },
        Visibility::Hidden,
        GlobalZIndex(60),
        BackgroundColor(Color::srgba(0.027, 0.020, 0.047, 0.94)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::all(px(24)),
            row_gap: px(12),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ));
}

/// The box (N): opens with the keys on its line; Enter sends.
fn note_box(
    mut typed: MessageReader<Typed>,
    mut panel: ResMut<Panel>,
    here: Res<Here>,
    kept: Res<Kept>,
    mut book: ResMut<Book>,
    mut leaving: ResMut<Leaving>,
    mut focus: ResMut<InputFocus>,
    mut frame: Single<&mut Visibility, With<NoteBox>>,
    line: Single<(Entity, &EditableText), With<NoteLine>>,
    mut place: Single<&mut Text, (With<Where>, Without<Says>)>,
    mut says: Single<&mut Text, With<Says>>,
    mut was: Local<bool>,
) {
    let open = matches!(*panel, Panel::Note);
    if open != *was {
        *was = open;
        frame.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
        if open {
            let near = here.near().map_or_else(|| here.name.clone(), |near| format!("near {near}"));
            place.0 = format!("{near}  {:.1} {:.1} {:.1}  {}", here.pos[0], here.pos[1], here.pos[2], clock_face(kept.hour));
            says.0 = SAYS.into();
            book.from = Some((here.clone(), kept.hour));
            take_keys(&mut focus, line.0);
        } else if focus.get() == Some(line.0) {
            focus.clear();
        }
    }
    for key in typed.read() {
        if !open || *key != Typed::Enter || leaving.note.is_some() {
            continue;
        }
        let text = line.1.value().to_string().trim().to_string();
        if text.is_empty() {
            *panel = Panel::None;
            return;
        }
        if let Some((here, hour)) = &book.from {
            says.0 = "Leaving it…".into();
            leave(&mut leaving, here, *hour, text, false);
        }
    }
}

/// Off it goes, as soon as its picture is there.
fn send(net: Res<Net>, seen: Res<Seen>, time: Res<Time<Real>>, mut book: ResMut<Book>, mut leaving: ResMut<Leaving>) {
    if leaving.note.is_none() {
        return;
    }
    let since = *leaving.since.get_or_insert(time.elapsed());
    if seen.on_its_way && time.elapsed() - since < Duration::from_secs(3) {
        return;
    }
    if let Some((here, hour, text, from_console)) = leaving.note.take() {
        book.from_console = from_console;
        net.post("/api/notes", here.say(&text, hour, seen.picture.as_deref()), |said| Heard::Left(said.map(|s| s["note"]["id"].as_u64().unwrap_or(0))));
    }
}

/// Whoever leaves the game right after leaving a note has still left it: it goes now, with
/// its picture or without, and what is on its way gets a moment to arrive.
fn last_words(net: Res<Net>, seen: Res<Seen>, mut leaving: ResMut<Leaving>) {
    if let Some((here, hour, text, _)) = leaving.note.take() {
        net.post("/api/notes", here.say(&text, hour, seen.picture.as_deref().filter(|_| !seen.on_its_way)), |said| Heard::Left(said.map(|_| 0)));
    }
    net.finish(Duration::from_secs(2));
}

fn hear(
    mut commands: Commands,
    mut heard: MessageReader<Heard>,
    net: Res<Net>,
    mut panel: ResMut<Panel>,
    mut book: ResMut<Book>,
    mut terminals: ResMut<Terminals>,
    mut tell: MessageWriter<Tell>,
    mut pictures: ResMut<Assets<Image>>,
    mut line: Single<&mut EditableText, With<NoteLine>>,
    mut says: Single<&mut Text, With<Says>>,
    large: Single<Entity, With<Large>>,
) {
    for one in heard.read() {
        match one {
            Heard::Notes(Ok(said)) => {
                book.notes = read_notes(said);
                (book.trouble, book.stale) = (None, true);
            }
            Heard::Notes(Err(why)) => (book.trouble, book.stale) = (Some(format!("The notes could not be read: {why}.")), true),
            Heard::Board(said) => {
                book.trouble = said.as_ref().err().map(|why| format!("The board could not be read: {why}."));
                book.board = said.clone().ok();
                book.stale = true;
            }
            Heard::Bus(said) => book.bus = said.as_ref().ok().and_then(next_bus),
            Heard::Left(said) => {
                let words = said.clone().map(|id| format!("Note {id} left here."));
                if said.is_ok() {
                    net.get("/api/notes", Heard::Notes);
                }
                match (book.from_console, words) {
                    (true, words) => terminals.answer(Which::Console, words.map_err(|why| format!("Not left: {why}."))),
                    (false, Ok(words)) => {
                        set_words(&mut line, "");
                        if matches!(*panel, Panel::Note) {
                            *panel = Panel::None;
                        }
                        tell.write(Tell(words));
                    }
                    // What was written stays in the box.
                    (false, Err(why)) => {
                        let words = format!("Not left: {why}. Enter tries again.");
                        if !matches!(*panel, Panel::Note) {
                            tell.write(Tell(format!("Not left: {why}. N shows it again.")));
                        }
                        says.0 = words;
                    }
                }
            }
            Heard::Settled(said) => {
                if let Err(why) = said {
                    tell.write(Tell(format!("Not changed: {why}.")));
                }
                net.get("/api/notes", Heard::Notes);
            }
            Heard::Bookmarked(said) => {
                tell.write(Tell(said.as_ref().map_or_else(|why| format!("Not bookmarked: {why}."), |()| "This view is bookmarked.".into())));
            }
            Heard::Picture(said) => {
                let picture = said.clone().and_then(|bytes| image::load_from_memory(&bytes).map_err(|_| "it is damaged".into()));
                match picture {
                    Ok(picture) => {
                        let shape = picture.width() as f32 / picture.height().max(1) as f32;
                        let image = pictures.add(Image::from_dynamic(picture, true, bevy::asset::RenderAssetUsages::RENDER_WORLD));
                        commands.entity(*large).despawn_children();
                        commands.spawn((ChildOf(*large), ImageNode::new(image), Node { max_width: percent(94), height: percent(86), aspect_ratio: Some(shape), ..default() }));
                        commands.spawn((ChildOf(*large), words("Esc or a click goes back", 13.0, muted())));
                        *panel = Panel::Picture;
                    }
                    Err(why) => _ = tell.write(Tell(format!("No picture: {why}."))),
                }
            }
            _ => {}
        }
    }
}

fn acts(
    mut acts: MessageReader<Act>,
    mut events: MessageReader<ToUi>,
    net: Res<Net>,
    here: Res<Here>,
    mut panel: ResMut<Panel>,
    mut book: ResMut<Book>,
    mut game: MessageWriter<ToGame>,
    mut large: Single<&mut Visibility, With<Large>>,
) {
    for act in acts.read() {
        match *act {
            Act::GoTo(id) => {
                let Some((pos, target, mode)) = book.notes.iter().find(|n| n.id == id).and_then(|n| Some((n.pos?, n.target?, n.mode.clone()))) else { continue };
                game.write(ToGame::Teleport { pos, target, walk: mode == "Walk" });
                *panel = Panel::None;
            }
            Act::Settle(id, done) => net.post(&format!("/api/notes/{id}"), json!({ "done": done }), |said| Heard::Settled(said.map(drop))),
            Act::Show(id) => {
                if let Some(path) = book.notes.iter().find(|n| n.id == id).and_then(|n| n.picture.clone()) {
                    net.fetch(&path, Heard::Picture);
                }
            }
            Act::Fold(part) => {
                match book.turned.iter().position(|p| *p == part) {
                    Some(at) => _ = book.turned.remove(at),
                    None => book.turned.push(part),
                }
                book.stale = true;
            }
            _ => {}
        }
    }
    for event in events.read() {
        if let ToUi::Bookmark { pos, target } = event {
            net.post("/api/bookmarks", json!({ "pos": pos, "target": target, "biome": here.filed() }), |said| Heard::Bookmarked(said.map(drop)));
        }
    }
    large.set_if_neq(if matches!(*panel, Panel::Picture) { Visibility::Inherited } else { Visibility::Hidden });
}

/// Asks for what a page shows when it opens, and for the stakes on arriving and every minute.
fn ask(
    net: Res<Net>,
    menu: Res<Menu>,
    panel: Res<Panel>,
    time: Res<Time<Real>>,
    mut events: MessageReader<ToUi>,
    mut book: ResMut<Book>,
    mut open: Local<Option<Page>>,
    mut next: Local<Duration>,
) {
    let now = matches!(*panel, Panel::Paused | Panel::Picture).then_some(menu.page);
    if *open != now {
        *open = now;
        book.stale = true;
        match now {
            Some(Page::Notes) => net.get("/api/notes", Heard::Notes),
            Some(Page::Board) => net.get("/api/board", Heard::Board),
            Some(Page::Main) => net.get("/api/dashboard", Heard::Bus),
            _ => {}
        }
    }
    let arrived = events.read().any(|e| matches!(e, ToUi::Ready { .. }));
    if arrived {
        // Nothing stands here yet.
        book.told = vec![u32::MAX];
    }
    if arrived || time.elapsed() > *next {
        *next = time.elapsed() + Duration::from_secs(60);
        net.get("/api/notes", Heard::Notes);
    }
}

/// A stake stands where each open note was left: `src/world/marks.rs`.
fn stakes(here: Res<Here>, mut book: ResMut<Book>, mut game: MessageWriter<ToGame>) {
    if !here.known || (book.notes.is_empty() && book.told.is_empty()) {
        return;
    }
    let open = || book.notes.iter().filter(|n| !n.done && n.pos.is_some_and(|at| here.has(&n.area, at))).filter_map(|n| Some(Mark { id: n.id, pos: n.pos?, target: n.target? }));
    if open().map(|m| m.id).eq(book.told.iter().copied()) {
        return;
    }
    let at: Vec<Mark> = open().collect();
    book.told = at.iter().map(|m| m.id).collect();
    game.write(ToGame::Marks { at });
}

/// The words of a note, to whoever comes up to its stake.
fn by_the_way(
    mut commands: Commands,
    here: Res<Here>,
    panel: Res<Panel>,
    book: Res<Book>,
    mut frame: Single<&mut Visibility, With<Beside>>,
    text: Single<Entity, With<BesideWords>>,
    mut shown: Local<Option<u32>>,
) {
    let near = beside(&book.notes, &here).filter(|_| here.known && matches!(*panel, Panel::None)).map(|i| &book.notes[i]);
    if near.map(|n| n.id) == *shown {
        return;
    }
    *shown = near.map(|n| n.id);
    frame.set_if_neq(if near.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(note) = near {
        write_plain(&mut commands, *text, &[(&format!("Note {}  {}\n", note.id, day(&note.left_iso, ahead())), muted()), (&note.text, pearl())], 14.0);
    }
}

/// When the next build comes and what is in it, for the menu's first page.
fn in_short(mut commands: Commands, menu: Res<Menu>, panel: Res<Panel>, book: Res<Book>, into: Option<Single<Entity, With<InShort>>>, mut shown: Local<Option<(Entity, Option<Bus>)>>) {
    let Some(into) = into.map(|i| *i).filter(|_| matches!(*panel, Panel::Paused) && menu.page == Page::Main) else { return };
    if shown.as_ref().is_some_and(|(there, bus)| *there == into && *bus == book.bus) {
        return;
    }
    *shown = Some((into, book.bus.clone()));
    commands.entity(into).despawn_children();
    let Some(bus) = &book.bus else {
        commands.spawn((ChildOf(into), words(NO_NEWS, 14.0, muted())));
        return;
    };
    commands.spawn((ChildOf(into), words(format!("Next bus {}", bus.hour), 14.0, gold()), Node { margin: UiRect::bottom(px(4)), flex_shrink: 0.0, ..default() }));
    if bus.parts.is_empty() {
        commands.spawn((ChildOf(into), words("Nothing aboard yet", 14.0, muted())));
    }
    for (what, aboard) in bus.parts.iter().take(4) {
        let (sign, color, letters) = if *aboard { ("◐", gold(), pearl()) } else { ("○", muted(), muted()) };
        let row = commands.spawn((ChildOf(into), Node { column_gap: px(8), flex_shrink: 0.0, ..default() })).id();
        commands.spawn((ChildOf(row), words(sign, 14.0, color)));
        commands.spawn((ChildOf(row), words(first_words(what, 48), 14.0, letters), TextLayout::no_wrap()));
    }
}

/// As many whole words as there is room for.
fn first_words(text: &str, room: usize) -> String {
    let text = text.replace('`', "");
    if text.chars().count() <= room {
        return text;
    }
    let mut short = String::new();
    for word in text.split_whitespace() {
        if short.chars().count() + word.chars().count() + 2 > room {
            break;
        }
        if !short.is_empty() {
            short.push(' ');
        }
        short.push_str(word);
    }
    if short.is_empty() {
        short = text.chars().take(room - 1).collect();
    }
    short + "…"
}

/// Writes the page of notes or the board.
fn page(mut commands: Commands, menu: Res<Menu>, panel: Res<Panel>, here: Res<Here>, mut book: ResMut<Book>, pane: Single<Entity, With<Pane>>) {
    if !matches!(*panel, Panel::Paused) || !matches!(menu.page, Page::Notes | Page::Board) || !std::mem::take(&mut book.stale) {
        return;
    }
    let into = *pane;
    commands.entity(into).despawn_children();
    let wrap = TextLayout { linebreak: LineBreak::WordOrCharacter, ..default() };
    let mut say = |text: &str, color| _ = commands.spawn((ChildOf(into), words(text, 13.0, color)));
    if let Some(trouble) = &book.trouble {
        return say(trouble, Color::srgb(1.0, 0.612, 0.541));
    }
    if menu.page == Page::Notes {
        if book.notes.is_empty() {
            return say("No notes yet. Press N anywhere in the world to leave one.", muted());
        }
        for note in &book.notes {
            let row = commands
                .spawn((
                    ChildOf(into),
                    BorderColor::from(if note.done { rim() } else { gold() }),
                    Node { border: UiRect::left(px(2)), padding: UiRect::new(px(14), px(0), px(2), px(2)), margin: UiRect::bottom(px(12)), flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() },
                ))
                .id();
            let place = note.near.as_deref().filter(|n| !n.is_empty()).map_or_else(|| title(&note.area), |near| format!("near {near}"));
            let head = format!("{} {}  {}  {place}  {}", if note.done { "[x]" } else { "[ ]" }, note.id, day(&note.left_iso, ahead()), clock_face(note.hour));
            commands.spawn((ChildOf(row), words(head, 13.0, muted())));
            commands.spawn((ChildOf(row), words(note.text.clone(), 14.0, if note.done { muted() } else { pearl() }), wrap));
            for reply in &note.replies {
                commands.spawn((ChildOf(row), words(format!("{}: {}", reply.who, reply.text), 14.0, gold()), wrap));
            }
            let does = commands.spawn((ChildOf(row), Node { column_gap: px(14), ..default() })).id();
            if note.pos.is_some_and(|at| here.has(&note.area, at)) {
                commands.spawn((ChildOf(does), link(Act::GoTo(note.id), "[go there]", 13.0)));
            }
            if note.picture.is_some() {
                commands.spawn((ChildOf(does), link(Act::Show(note.id), "[picture]", 13.0)));
            }
            commands.spawn((ChildOf(does), link(Act::Settle(note.id, !note.done), if note.done { "[open again]" } else { "[settled]" }, 13.0)));
        }
        return;
    }
    let Some(board) = &book.board else { return say("Reading…", muted()) };
    say(&format!("changed {}", day(board["updated_iso"].as_str().unwrap_or_default(), ahead())), muted());
    for (part, (title, items)) in read_board(board["text"].as_str().unwrap_or_default()).iter().enumerate() {
        let part = part as u8;
        // The first three stand open, until somebody folds them.
        let open = ORDER[..3].contains(&title.as_str()) != book.turned.contains(&part);
        let many = items.iter().filter(|i| i.text != "Nothing right now.").count();
        let head = commands.spawn((ChildOf(into), BorderColor::from(rim()), Node { border: UiRect::bottom(px(1)), margin: UiRect::top(px(10)), flex_shrink: 0.0, ..default() })).id();
        commands.spawn((ChildOf(head), link(Act::Fold(part), &format!("{} {title} ({many})", if open { "-" } else { "+" }), 14.0)));
        for item in items.iter().filter(|_| open) {
            let row = commands.spawn((ChildOf(into), Node { padding: UiRect::vertical(px(6)), column_gap: px(8), flex_shrink: 0.0, ..default() })).id();
            commands.spawn((ChildOf(row), words("·", 14.0, gold())));
            let text = commands.spawn((ChildOf(row), words("", 14.0, pearl()), wrap, Node { flex_shrink: 1.0, ..default() })).id();
            let latest = if item.latest.is_empty() { String::new() } else { format!("\n{}", item.latest.replace('`', "")) };
            write_plain(&mut commands, text, &[(&item.text.replace('`', ""), pearl()), (&format!(" {}", item.who), gold()), (&latest, muted())], 14.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_are_cut_between_words() {
        assert_eq!(first_words("The smithy", 20), "The smithy");
        assert_eq!(first_words("The smithy with its `forge` by the road", 24), "The smithy with its…");
        assert_eq!(first_words(&"x".repeat(60), 10).chars().count(), 10);
    }

    #[test]
    fn dates_are_told_by_the_clock_on_the_wall() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2026-12-26T21:05:09.123+00:00"), Some(1798319109));
        assert_eq!(day("2026-12-26T21:05:09Z", zone("-0500").unwrap()), "26 Dec 16:05");
        assert_eq!(day("2026-12-31T23:30:00Z", zone("+0530").unwrap()), "1 Jan 05:00");
        assert_eq!(day("2028-02-29T10:00:00Z", 0), "29 Feb 10:00");
        assert_eq!((day("", 0), since("rubbish")), (String::new(), None));
    }

    #[test]
    fn a_damaged_note_costs_only_itself() {
        let said = json!({ "notes": [
            { "id": 3, "text": "a", "done": true, "pos": [0, 0, 0], "target": [1, 0, 0] },
            { "id": "x" },
            { "id": 4, "text": "b", "near": null, "pos": [0, 0, 0], "target": [5, 0, 0], "area": "cove", "fps": 60, "replies": [{ "who": "claude", "text": "yes" }] },
        ] });
        let notes = read_notes(&said);
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [4, 3]);
        assert!(read_notes(&json!({})).is_empty());
        // The stake stands a metre ahead of where the eye was.
        let beside = |area: &str, pos| beside(&notes, &Here { area: area.into(), pos, ..default() });
        assert_eq!(beside("cove", [1.0, 0.0, 1.8]), Some(0));
        assert_eq!(beside("cove", [-1.0, 0.0, 0.0]), None);
        assert_eq!(beside("elsewhere", [1.0, 0.0, 0.0]), None);
    }

    #[test]
    fn the_next_bus_is_the_first_that_has_not_left() {
        let part = |what: &str, state: &str| serde_json::json!({ "what": what, "state": state });
        let bus = |at: &str, state: &str, parts: Vec<Value>| serde_json::json!({ "at": at, "state": state, "parts": parts });
        let all = serde_json::json!({ "bus": { "buses": [
            bus("2026-12-28T04:30:00-07:00", "offered", vec![part("Gone", "good")]),
            bus("2026-12-28T06:30:00-07:00", "looking", vec![part("Not this one", "out"), part("Kelp", "aboard"), part("Boat", "coming")]),
            bus("2026-12-28T08:30:00-07:00", "planned", vec![]),
        ] } });
        assert_eq!(next_bus(&all), Some(Bus { hour: "06:30".into(), parts: vec![("Kelp".into(), true), ("Boat".into(), false)] }));
        assert_eq!(next_bus(&serde_json::json!({ "bus": null })), None);
        assert_eq!(next_bus(&serde_json::json!({ "bus": { "buses": [] } })), None);
    }

    #[test]
    fn the_board_in_the_owners_order() {
        let text = "# Board\nwords\n\n## Next\n1. Paint `the` door\n   and the step\n2. Sleep\n\n## Doing now\n- A roof [claude-2, since 21:00]\n  Latest: half of it\n\n## Needs the owner\nNothing right now.\n\n## Other\n";
        let parts = read_board(text);
        assert_eq!(parts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Needs the owner", "Doing now", "Next", "Other"]);
        assert_eq!(parts[1].1, [Item { text: "A roof".into(), who: "claude-2".into(), latest: "Latest: half of it".into() }]);
        assert_eq!(parts[2].1[0].text, "Paint `the` door and the step");
        assert_eq!(parts[2].1.len(), 2);
    }
}
