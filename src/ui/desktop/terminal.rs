//! A box to type in with a log above it: the console (T) and the Claude terminal (Enter) are
//! one each. What was half typed is still there after closing it.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::{EditableText, LineBreak, TextLayout};
use bevy::ui::{UiGlobalTransform, UiSystems};
use std::collections::BTreeMap;

use super::Panel;
use super::console::{Desk, Does, Marks, use_of};
use super::here::{Here, Seen, look};
use super::keep::{Heading, Kept, folder, write};
use super::look::{Act, BORDER, GOLD, MUTED, PEARL, words};
use super::menu::{Menu, Scrolls, areas, scroll_bar};
use super::notes::{Leaving, leave};
use super::talk::Talk;
use super::typing::{Typed, line, set_words, take_keys};
use super::unattended;
use crate::messages::{ToGame, ToUi};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Console,
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Said,
    Asked,
    Wrong,
    Step,
}

/// What one of the two remembers.
#[derive(Default)]
struct Term {
    log: Vec<(Kind, String)>,
    /// How many rows were ever said: the screen catches up with this.
    said: usize,
    past: Vec<String>,
    /// How far back in `past` the line shows; 0 is what is being typed.
    back: usize,
    draft: String,
    cycle: Option<(Vec<String>, usize)>,
}

#[derive(Resource, Default)]
pub struct Terminals {
    console: Term,
    claude: Term,
}

const MOST: usize = 200;

impl Terminals {
    fn of(&mut self, which: Which) -> &mut Term {
        match which {
            Which::Console => &mut self.console,
            Which::Claude => &mut self.claude,
        }
    }

    pub fn say(&mut self, which: Which, kind: Kind, text: impl Into<String>) {
        let term = self.of(which);
        term.log.push((kind, text.into()));
        term.said += 1;
        if term.log.len() > MOST {
            term.log.remove(0);
        }
    }

    pub fn answer(&mut self, which: Which, said: Result<String, String>) {
        match said {
            Ok(text) if text.is_empty() => {}
            Ok(text) => self.say(which, Kind::Said, text),
            Err(text) => self.say(which, Kind::Wrong, text),
        }
    }
}

/// Neither shown nor remembered.
fn secret(which: Which, text: &str, known: bool) -> bool {
    let text = text.trim().trim_start_matches('/').to_lowercase();
    match which {
        Which::Console => text.strip_prefix("claude").is_some_and(|rest| rest.trim_start().starts_with("passcode")),
        Which::Claude => !known || text.starts_with("passcode"),
    }
}

/// Steps to an older line (1) or a newer one (-1).
fn turn_back(term: &mut Term, line: &str, by: isize) -> String {
    if term.back == 0 {
        term.draft = line.to_string();
    }
    term.back = term.back.saturating_add_signed(by).min(term.past.len());
    if term.back == 0 { term.draft.clone() } else { term.past[term.past.len() - term.back].clone() }
}

/// Tab: the next whole line this could become, and round again.
fn complete(term: &mut Term, line: &str, back: bool, endings: impl FnOnce(&str) -> Vec<String>) -> Option<String> {
    let (all, at) = match term.cycle.take() {
        Some((all, at)) => {
            let at = (at + if back { all.len() - 1 } else { 1 }) % all.len();
            (all, at)
        }
        None => (endings(line), 0),
    };
    let text = all.get(at)?.clone();
    if all.len() == 1 {
        // One match: the next word can follow at once.
        return Some(text + " ");
    }
    term.cycle = Some((all, at));
    Some(text)
}

const SHOWN: usize = 9;

/// Names may have several words: all but the command.
fn brief(line: &str) -> &str {
    line.trim_start_matches('/').split_once(' ').map_or(line, |(_, rest)| rest)
}

fn choices(all: &[String], at: Option<usize>) -> String {
    let from = at.map_or(0, |at| at - at % SHOWN);
    let some = all.iter().enumerate().skip(from).take(SHOWN).map(|(i, e)| if Some(i) == at { format!("[{}]", brief(e)) } else { brief(e).to_string() });
    let some = some.collect::<Vec<_>>().join("   ");
    format!("{}{some}{}", if from > 0 { "… " } else { "" }, if all.len() > from + SHOWN { " …" } else { "" })
}

#[derive(Component)]
struct Frame;
#[derive(Component)]
struct Log;
#[derive(Component)]
struct Sign;
#[derive(Component)]
struct Entry;
#[derive(Component)]
struct HintLine;

/// The console's own things.
#[derive(Resource)]
struct Bench {
    pace: f32,
    marks: Marks,
    areas: BTreeMap<String, String>,
}

pub struct TerminalPlugin;

impl Plugin for TerminalPlugin {
    fn build(&self, app: &mut App) {
        let read = |name: &str| folder().filter(|_| !unattended()).and_then(|f| std::fs::read_to_string(f.join(name)).ok());
        let marks = read("marks.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let past = read("console.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut terminals = Terminals { console: Term { past, ..default() }, ..default() };
        terminals.say(Which::Console, Kind::Said, "Type a command and press Enter. Try: time noon");
        app.insert_resource(terminals)
            .insert_resource(Bench { pace: 1.0, marks, areas: areas() })
            .add_systems(Startup, setup)
            .add_systems(Update, (hear, work, show, hints).chain().after(super::press_keys))
            .add_systems(PostUpdate, scroll.after(UiSystems::PostLayout).before(super::menu::wheel));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Frame,
        Visibility::Hidden,
        GlobalZIndex(44),
        BackgroundColor(Color::srgba(0.043, 0.039, 0.047, 0.86)),
        BorderColor::from(BORDER),
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            bottom: px(24),
            width: px(680),
            max_width: percent(94),
            max_height: vh(46),
            border: UiRect::all(px(1)),
            padding: UiRect::axes(px(14), px(12)),
            row_gap: px(8),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![
            (Log, Scrolls, Node { flex_direction: FlexDirection::Column, min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() }),
            scroll_bar(),
            (
                Node { column_gap: px(8), border: UiRect::top(px(1)), padding: UiRect::top(px(8)), flex_shrink: 0.0, ..default() },
                BorderColor::from(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                children![(Sign, words(">", 13.0, GOLD)), (Entry, line(false, 13.0))],
            ),
            (HintLine, words("", 12.0, MUTED), Node { min_height: px(18), flex_shrink: 0.0, ..default() }),
        ],
    ));
}

fn open(panel: &Panel) -> Option<Which> {
    match panel {
        Panel::Console => Some(Which::Console),
        Panel::Claude => Some(Which::Claude),
        _ => None,
    }
}

fn hear(mut events: MessageReader<ToUi>, panel: Res<Panel>, mut terminals: ResMut<Terminals>, mut tell: MessageWriter<super::hud::Tell>) {
    for event in events.read() {
        if let ToUi::Answer { text, ok } = event {
            terminals.answer(Which::Console, if *ok { Ok(text.clone()) } else { Err(text.clone()) });
            if !matches!(*panel, Panel::Console) {
                tell.write(super::hud::Tell(text.clone()));
            }
        }
    }
}

/// The keys that are not letters, and what a finished line does.
fn work(
    mut commands: Commands,
    mut typed: MessageReader<Typed>,
    mut panel: ResMut<Panel>,
    mut terminals: ResMut<Terminals>,
    mut bench: ResMut<Bench>,
    mut talk: ResMut<Talk>,
    (mut kept, mut heading, mut menu, mut seen, mut leaving): (ResMut<Kept>, ResMut<Heading>, ResMut<Menu>, ResMut<Seen>, ResMut<Leaving>),
    here: Res<Here>,
    time: Res<Time<Real>>,
    mut line: Single<&mut EditableText, With<Entry>>,
    mut log: Single<(&mut ScrollPosition, &ComputedNode), With<Log>>,
    mut game: MessageWriter<ToGame>,
    mut acts: MessageWriter<Act>,
) {
    let Some(which) = open(&panel) else {
        typed.clear();
        return;
    };
    let known = talk.known;
    for key in typed.read().copied() {
        let text = line.value().to_string();
        match key {
            Typed::Words => {
                let term = terminals.of(which);
                (term.back, term.cycle) = (0, None);
            }
            Typed::Older | Typed::Newer => {
                let term = terminals.of(which);
                term.cycle = None;
                let words = turn_back(term, &text, if key == Typed::Older { 1 } else { -1 });
                set_words(&mut line, &words);
            }
            Typed::PageUp | Typed::PageDown => {
                let page = (log.1.size.y * log.1.inverse_scale_factor - 40.0).max(40.0);
                log.0.0.y += if key == Typed::PageUp { -page } else { page };
            }
            Typed::Tab { back } if which == Which::Console => {
                let Bench { pace, marks, areas } = &mut *bench;
                let desk = Desk { here: &here, kept: &mut kept.clone(), marks, pace, areas, game: vec![], does: vec![] };
                if let Some(words) = complete(terminals.of(which), &text, back, |t| desk.endings(t)) {
                    set_words(&mut line, &words);
                }
            }
            Typed::Tab { .. } => {}
            Typed::Enter if text.trim().is_empty() => *panel = Panel::None,
            Typed::Enter => {
                let text = text.trim().to_string();
                let hidden = secret(which, &text, known);
                line.clear();
                let term = terminals.of(which);
                (term.back, term.cycle) = (0, None);
                if !hidden && term.past.last() != Some(&text) {
                    term.past.push(text.clone());
                    let from = term.past.len().saturating_sub(50);
                    term.past.drain(..from);
                    if which == Which::Console {
                        save("console.json", &term.past);
                    }
                }
                terminals.say(which, Kind::Asked, format!("> {}", if hidden { "••••••" } else { &text }));
                if which == Which::Claude {
                    talk.asked.push(text);
                    continue;
                }
                let Bench { pace, marks, areas } = &mut *bench;
                let mut desk = Desk { here: &here, kept: &mut kept, marks, pace, areas, game: vec![], does: vec![] };
                let said = desk.run(&text);
                let (sent, does) = (desk.game, desk.does);
                game.write_batch(sent);
                terminals.answer(which, said);
                for one in does {
                    match one {
                        Does::Close => *panel = Panel::None,
                        Does::Open(page) => {
                            menu.turn_to(page);
                            *panel = Panel::Paused;
                        }
                        Does::Note(text) => {
                            if !seen.on_its_way && seen.picture.is_none() {
                                look(&mut commands, &mut seen, time.elapsed_secs());
                            }
                            leave(&mut leaving, &here, kept.hour, text, true);
                        }
                        Does::Claude(text) => {
                            if !text.is_empty() {
                                let hidden = secret(Which::Claude, &text, known);
                                terminals.say(Which::Claude, Kind::Asked, format!("> {}", if hidden { "••••••" } else { &text }));
                                talk.asked.push(text);
                            }
                            acts.write(Act::OpenClaude);
                        }
                        Does::Clear => terminals.console.log.clear(),
                        Does::Fps => terminals.say(which, Kind::Said, format!("{:.0} frames a second.", here.fps)),
                        Does::KeepMarks => save("marks.json", &bench.marks),
                        Does::Hour(hour) => _ = game.write(heading.go_to(hour, time.elapsed_secs())),
                    }
                }
            }
        }
    }
}

fn save(name: &str, what: &impl serde::Serialize) {
    let Some(path) = folder().filter(|_| !unattended()).map(|f| f.join(name)) else { return };
    let done = serde_json::to_string(what).map_err(std::io::Error::from).and_then(|text| write(&path, &text));
    if let Err(err) = done {
        warn!("{name} could not be kept: {err}");
    }
}

/// Where the log should stand once the new rows have found their places.
#[derive(Component)]
struct ReadFrom;

fn show(
    mut commands: Commands,
    panel: Res<Panel>,
    mut terminals: ResMut<Terminals>,
    mut focus: ResMut<InputFocus>,
    mut frame: Single<&mut Visibility, With<Frame>>,
    mut entry: Single<(Entity, &mut EditableText), With<Entry>>,
    log: Single<(Entity, &ComputedNode, &mut ScrollPosition), With<Log>>,
    mut sign: Single<&mut Text, With<Sign>>,
    mut shown: Local<Option<(Which, usize)>>,
    mut half: Local<[String; 2]>,
    mut was: Local<Option<Which>>,
) {
    let now = open(&panel);
    let (into, node, mut place) = log.into_inner();
    if now != *was {
        frame.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        // One line serves both; each has its own half-typed words.
        if let Some(old) = *was {
            half[old as usize] = entry.1.value().to_string();
        }
        match now {
            Some(which) => {
                let words = std::mem::take(&mut half[which as usize]);
                set_words(&mut entry.1, &words);
                take_keys(&mut focus, entry.0);
                sign.0 = if which == Which::Claude { "claude >" } else { ">" }.into();
                place.0.y = f32::MAX;
            }
            None => focus.clear(),
        }
        *was = now;
    }
    let Some(which) = now else { return };
    let term = terminals.bypass_change_detection().of(which);
    let new = match *shown {
        Some((old, said)) if old == which && term.said >= said && !term.log.is_empty() => (term.said - said).min(term.log.len()),
        _ => {
            commands.entity(into).despawn_children();
            term.log.len()
        }
    };
    *shown = Some((which, term.said));
    if new == 0 {
        return;
    }
    let most = (node.content_size.y - node.size.y) * node.inverse_scale_factor;
    // Somebody reading further up is left there.
    let below = most - place.0.y < 40.0;
    for (kind, text) in &term.log[term.log.len() - new..] {
        let color = match kind {
            Kind::Said => PEARL,
            Kind::Asked | Kind::Step => MUTED,
            Kind::Wrong => Color::srgb(1.0, 0.612, 0.541),
        };
        let row = commands.spawn((ChildOf(into), words(text.clone(), 13.0, color), TextLayout { linebreak: LineBreak::WordOrCharacter, ..default() }, Node { flex_shrink: 0.0, ..default() })).id();
        if which == Which::Console && *kind == Kind::Asked {
            commands.entity(row).insert(ReadFrom);
        }
        if below || *kind == Kind::Asked {
            place.0.y = f32::MAX;
        }
    }
}

/// A long answer in the console is read from its top.
fn scroll(
    mut commands: Commands,
    log: Single<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<Log>>,
    rows: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<ReadFrom>>,
) {
    let (node, place, mut to) = log.into_inner();
    let top = |node: &ComputedNode, place: &UiGlobalTransform| place.translation.y - node.size.y / 2.0;
    for (row, its, at) in &rows {
        if its.is_empty() {
            continue; // laid out in the next frame
        }
        to.0.y = (top(its, at) - top(node, place) + node.scroll_position.y) * node.inverse_scale_factor;
        commands.entity(row).remove::<ReadFrom>();
    }
}

fn hints(
    panel: Res<Panel>,
    mut terminals: ResMut<Terminals>,
    talk: Res<Talk>,
    mut bench: ResMut<Bench>,
    here: Res<Here>,
    kept: Res<Kept>,
    line: Single<&EditableText, With<Entry>>,
    mut hint: Single<&mut Text, With<HintLine>>,
) {
    let Some(which) = open(&panel) else { return };
    let text = line.value().to_string();
    let said = match which {
        Which::Claude if !talk.known => "the passcode · Esc closes".into(),
        Which::Claude => format!("{} · Enter sends · Esc closes", if talk.listening { "Claude is listening" } else { "nobody is listening just now; what you say is kept" }),
        Which::Console => match &terminals.bypass_change_detection().console.cycle {
            Some((all, at)) => choices(all, Some(*at)),
            None if text.trim().is_empty() => "help lists the commands · Tab completes · Esc closes".into(),
            None => {
                let Bench { pace, marks, areas } = bench.bypass_change_detection();
                let desk = Desk { here: &here, kept: &mut kept.clone(), marks, pace, areas, game: vec![], does: vec![] };
                let all: Vec<String> = desk.endings(&text).into_iter().filter(|e| *e != text.trim_start()).collect();
                let name = text.trim().trim_start_matches('/').split_whitespace().next().unwrap_or_default();
                if all.is_empty() { use_of(name).unwrap_or_default() } else { choices(&all, None) }
            }
        },
    };
    hint.set_if_neq(Text(said));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passcode_is_neither_shown_nor_remembered() {
        assert!(secret(Which::Claude, "whatever it is", false));
        assert!(secret(Which::Claude, "Passcode abc", true) && secret(Which::Console, "/claude passcode abc", true));
        assert!(!secret(Which::Claude, "hello", true) && !secret(Which::Console, "claude hello", true));
    }

    #[test]
    fn older_lines_come_back_and_so_does_the_half_typed_one() {
        let mut term = Term { past: vec!["one".into(), "two".into()], ..default() };
        let mut line = "thr".to_string();
        for (by, words) in [(1, "two"), (1, "one"), (1, "one"), (-1, "two"), (-1, "thr"), (-1, "thr")] {
            line = turn_back(&mut term, &line, by);
            assert_eq!(line, words);
        }
    }

    #[test]
    fn tab_goes_round() {
        let mut term = Term::default();
        let three = |_: &str| ["a", "b", "c"].map(String::from).to_vec();
        let mut got = vec![];
        for back in [false, false, false, false, true] {
            got.push(complete(&mut term, "", back, three).unwrap());
        }
        assert_eq!(got, ["a", "b", "c", "a", "c"]);
        assert_eq!(complete(&mut Term::default(), "x", false, |_| vec![]), None);
        assert_eq!(complete(&mut Term::default(), "x", false, |_| vec!["xy".into()]), Some("xy ".into()));
    }

    #[test]
    fn many_choices_come_nine_at_a_time() {
        let all: Vec<String> = (0..12).map(|i| format!("tp {i}")).collect();
        assert_eq!(choices(&all[..2], None), "0   1");
        assert!(choices(&all, None).ends_with("8 …"));
        assert_eq!(choices(&all, Some(10)), "… 9   [10]   11");
    }

    #[test]
    fn the_log_does_not_grow_for_ever() {
        let mut all = Terminals::default();
        (0..MOST + 5).for_each(|i| all.say(Which::Claude, Kind::Said, i.to_string()));
        assert_eq!((all.claude.log.len(), all.claude.said, all.claude.log[0].1.as_str()), (MOST, MOST + 5, "5"));
    }
}
