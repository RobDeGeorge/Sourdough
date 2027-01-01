//! "Movement" on the page dev: every number of how one moves, to be changed in the middle of a run. What was moved is kept in
//! `~/.config/mindtide/movement.json`, and told to whoever builds the world, so that it can be built in: a line in the talk.
//! From outside: `scripts/talk tune moves.slide_drag=5`. The numbers: `player/movement.rs`. Switch `movement_page`.

use bevy::app::OnAppExitSystems;
use bevy::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

use super::here::Here;
use super::keep::{self, Kept};
use super::net::{Heard, Net};
use super::unattended;
use crate::dev::{DevTools, Tool};
use crate::player::movement::{LIMITS, LINES, Line, Movement, PARTS, Set, leap, slide};
use crate::switches::{Switches, assets_folder};

const FILE: &str = "movement.json";
/// As it was built: the set with nothing in it.
const OURS: &str = "Ours";

/// The ready ones, `assets/movement_sets.json`: by name, what differs from ours.
fn sets() -> Vec<(String, Set)> {
    let read = std::fs::read(assets_folder().join("movement_sets.json")).ok().and_then(|text| serde_json::from_slice::<BTreeMap<String, Set>>(&text).ok());
    let others = read.unwrap_or_default().into_iter().filter(|(name, _)| !name.starts_with('_'));
    std::iter::once((OURS.into(), Set::new())).chain(others).collect()
}

/// As many places as its step has.
fn shown(line: &Line, v: f32) -> String {
    let places = if line.step >= 1.0 { 0 } else if line.step.fract() * 10.0 % 1.0 < 0.001 { 1 } else { 2 };
    let v = format!("{v:.places$}");
    if line.unit.is_empty() { v } else { format!("{v} {}", line.unit) }
}

/// On the line, sixteen letters at most; a star where it is not as built.
fn says(m: &Movement, line: &Line) -> String {
    let r = m.now();
    let text = match line.name {
        "jump" => {
            let (high, long) = leap(&r);
            format!("{high:.1} m, {long:.2} s")
        }
        "slide_drag" => match slide(&r) {
            (0.0, _) => "no slide".into(),
            (far, secs) => format!("{far:.1} m, {secs:.1} s"),
        },
        _ => shown(line, m.get(line.name)),
    };
    format!("{}{text}", if m.moved.contains_key(line.name) { "* " } else { "" })
}

/// Beside the list: the number itself and the usual one.
fn more(m: &Movement, line: &Line) -> String {
    let (now, usual) = (shown(line, m.get(line.name)), shown(line, m.as_built(line.name)));
    let far = if line.name == "jump" { format!("\nAt a run you get {:.1} m far.", leap(&m.now()).1 * m.now().run) } else { String::new() };
    if m.moved.contains_key(line.name) { format!("Now {now}, usually {usual}.\nEnter: back to usual.{far}") } else { format!("As usual: {usual}.{far}") }
}

/// The longest there is to say beside the list, to see that there is room for it.
#[cfg(test)]
pub fn longest() -> Vec<String> {
    let mut m = Movement::default();
    LINES.iter().for_each(|l| m.put(l.name, LIMITS[l.name].1, 0.0));
    LINES.iter().map(|l| format!("{}\n\n{}", l.what, more(&m, l))).collect()
}

fn along(line: &Line, part: f32) -> f32 {
    let (least, most) = LIMITS[line.name];
    let part = if line.turned { 1.0 - part } else { part };
    let to = least + part.clamp(0.0, 1.0) * (most - least);
    (to / line.step).round() * line.step
}

fn bar(line: &Line, v: f32) -> f32 {
    let (least, most) = LIMITS[line.name];
    let part = (v - least) / (most - least);
    if line.turned { 1.0 - part } else { part }
}

fn put(world: &mut World, name: &str, to: f32) {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    world.resource_mut::<Movement>().put(name, to, now);
}

fn tool(line: &'static Line) -> Tool {
    Tool::moved(
        line.title,
        line.what,
        |w| says(w.resource::<Movement>(), line),
        |w, step| {
            let m = w.resource::<Movement>();
            let to = if step == 0 { m.as_built(line.name) } else { ((m.get(line.name) + step as f32 * line.step * if line.turned { -1.0 } else { 1.0 }) / line.step).round() * line.step };
            put(w, line.name, to);
        },
    )
    .with_more(|w| more(w.resource::<Movement>(), line))
    .with_bar(|w| bar(line, w.resource::<Movement>().get(line.name)), |w, part| put(w, line.name, along(line, part)))
}

/// Which of the ready sets it is, or how much it differs from ours.
fn called(m: &Movement, sets: &[(String, Set)]) -> String {
    if let Some((name, _)) = sets.iter().find(|(_, set)| alike(m, set)) {
        return name.clone();
    }
    match m.moved.len() {
        1 => "yours, 1 moved".into(),
        n => format!("yours, {n} moved"),
    }
}

fn alike(m: &Movement, set: &Set) -> bool {
    let mut other = m.clone();
    other.take(set);
    other.moved == m.moved
}

fn lines(world: &World) -> Vec<Tool> {
    if !world.resource::<Switches>().on("movement_page") {
        return vec![Tool::button("Switched Off", "The switch movement page brings it back. Meanwhile everything moves as built.", |_| ())];
    }
    let (all, ready) = (sets(), sets());
    let mut lines = vec![
        Tool::moved("Which Set", "← and → go through the ready sets. What you have set yourself is not lost: As Before brings it back.\n\nHigh and far runs slower than ours, but jumps twice as high.", move |w| called(w.resource::<Movement>(), &all), move |w, step| {
            let mut m = w.resource_mut::<Movement>();
            let at = ready.iter().position(|(_, set)| alike(&m, set)).map_or(0, |at| (at as i32 + if step < 0 { -1 } else { 1 }).rem_euclid(ready.len() as i32) as usize);
            m.take(&ready[at].1);
        }),
        Tool::moved(
            "As Before",
            "Goes back and forth between what you have now and what you had before your last changes, so that you can feel the two one after the other.",
            |w| {
                let m = w.resource::<Movement>();
                if m.before == m.moved { "the same".into() } else { format!("other: {} moved", m.before.len()) }
            },
            |w, _| w.resource_mut::<Movement>().swap(),
        ),
        Tool::button("All Back to Usual", "Every number as it was built. As Before brings yours back.\n\nWhat you move here stays after you close the game, and is sent to whoever builds the world, so that it can be built in.", |w| w.resource_mut::<Movement>().take(&Set::new())),
        Tool::moved(
            "Tap Shift to Keep Running",
            "On: one tap on Shift and you run on, with your hand free for Ctrl and Space, until you let go of the walking keys or tap it again. Holding Shift works as ever.\n\nOff: you run only while you hold it.",
            |w| if w.resource::<Movement>().holds { "off" } else { "on" }.into(),
            |w, _| {
                let mut m = w.resource_mut::<Movement>();
                m.holds = !m.holds;
            },
        ),
    ];
    for (part, name) in PARTS.iter().enumerate() {
        let of = move || LINES.iter().filter(move |l| l.part == part);
        if part > 0 {
            lines.push(Tool::moved(
                name.to_uppercase(),
                "Enter or a click puts everything in this part back to usual.",
                move |w| {
                    let n = of().filter(|l| w.resource::<Movement>().moved.contains_key(l.name)).count();
                    if n == 0 { String::new() } else { format!("{n} changed") }
                },
                move |w, step| {
                    if step == 0 {
                        of().for_each(|l| {
                            let usual = w.resource::<Movement>().as_built(l.name);
                            put(w, l.name, usual);
                        });
                    }
                },
            ));
        }
        lines.extend(of().map(tool));
    }
    lines
}

/// In words both people and `scripts/talk tune` can read.
fn told(m: &Movement, sets: &[(String, Set)]) -> String {
    let all: Vec<String> = m.moved.iter().map(|(name, to)| format!("{name}={} (usually {})", tidy(*to), tidy(m.as_built(name)))).collect();
    format!("{TOLD} {}{}", called(m, sets), if all.is_empty() { String::new() } else { format!(": {}", all.join(", ")) }) + if m.holds { "; runs only while Shift is held" } else { "" }
}

/// How such a line in the talk begins: the game sends it by itself, nobody has said it.
const TOLD: &str = "[sent by the Movement page]";

fn tidy(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// Whether this is the game of whoever plays here, brought up by the launcher. Any other, a walk, a measurement, a photo, a hidden
/// window or one that an agent began, moves as built: it neither reads what was kept nor what is asked from outside, keeps nothing
/// and tells nobody. The sliders do work there, for that one game.
fn owners(unattended: bool, env: impl Fn(&str) -> Option<String>) -> bool {
    let set = |name: &str| env(name).is_some_and(|v| !v.is_empty());
    let launched = set("MINDTIDE_VERSION") || set("MINDTIDE_TEST");
    // The marks of agents' programs; their own account on the other computers; and a folder of its own for the settings.
    let agents = ["CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CODEX_SANDBOX", "GEMINI_CLI"].into_iter().any(set) || ["USER", "LOGNAME"].into_iter().any(|name| env(name).as_deref() == Some("mindtide"));
    let usual = env("HOME").map(|home| format!("{home}/.config"));
    let elsewhere = env("XDG_CONFIG_HOME").is_some_and(|folder| !folder.is_empty() && Some(folder.trim_end_matches('/')) != usual.as_deref());
    !unattended && launched && !agents && !elsewhere
}

pub struct MovementPagePlugin;

impl Plugin for MovementPagePlugin {
    fn build(&self, app: &mut App) {
        // The first of the list, and what the page opens with.
        app.world_mut().get_resource_or_init::<DevTools>().0.insert(0, ("Movement", lines));
        if owners(unattended(), |name| std::env::var(name).ok()) {
            app.add_systems(Startup, remembered).add_systems(Update, (outside, tell)).add_systems(Last, remember.in_set(OnAppExitSystems));
        }
    }
}

fn remembered(mut movement: ResMut<Movement>) {
    let Some(text) = keep::folder().and_then(|f| std::fs::read_to_string(f.join(FILE)).ok()) else { return };
    match serde_json::from_str::<Movement>(&text) {
        Ok(kept) => *movement = kept.sane(),
        Err(err) => warn!("{FILE} makes no sense, so one moves as built: {err}"),
    }
}

/// A second after the last change, and when the game is left.
fn remember(movement: Res<Movement>, time: Res<Time<Real>>, mut quits: MessageReader<AppExit>, mut kept: Local<Option<String>>, mut due: Local<Option<Duration>>) {
    if movement.is_changed() {
        *due = Some(time.elapsed() + Duration::from_secs(1));
    }
    let quits = quits.read().next().is_some();
    if !due.is_some_and(|due| quits || time.elapsed() >= due) {
        return;
    }
    *due = None;
    let Ok(text) = serde_json::to_string_pretty(&*movement) else { return };
    // What was just read need not be written.
    if kept.as_ref() != Some(&text)
        && !(kept.is_none() && movement.moved.is_empty() && movement.before.is_empty() && movement.outside.is_empty() && !movement.holds)
        && let Some(path) = keep::folder().map(|f| f.join(FILE))
    {
        match keep::write(&path, &text) {
            Ok(()) => *kept = Some(text),
            Err(err) => warn!("{FILE} could not be written: {err}"),
        }
    }
}

/// `settings.moves` of what the server says: `scripts/talk tune moves.…`.
fn outside(mut heard: MessageReader<Heard>, mut movement: ResMut<Movement>) {
    for one in heard.read() {
        let Heard::Live(Ok(news)) = one else { continue };
        let asked = asked(&news["settings"]);
        if asked != movement.outside && movement.told(&asked) {
            info!("movement from outside: {:?}", movement.moved);
        }
    }
}

/// Within the limits from the start: what is set is, and the two are compared, here and after the next start.
fn asked(settings: &Value) -> Set {
    let all = settings["moves"].as_object().into_iter().flatten();
    all.filter_map(|(name, v)| Some((name.clone(), (v.as_f64()? as f32, LIMITS.get(name)?)))).map(|(name, (v, (least, most)))| (name, v.clamp(*least, *most))).collect()
}

/// To whoever builds the world, once nobody has moved anything for a while: not every step of a hand on a bar.
fn tell(mut movement: ResMut<Movement>, switches: Res<Switches>, net: Res<Net>, here: Res<Here>, kept: Res<Kept>, time: Res<Time<Real>>, mut due: Local<Option<Duration>>) {
    const QUIET: Duration = Duration::from_secs(12);
    if movement.is_changed() {
        *due = (movement.told != movement.moved || movement.told_holds != movement.holds).then(|| time.elapsed() + QUIET);
    }
    if !due.is_some_and(|due| time.elapsed() >= due) || !here.known || !switches.on("movement_page") {
        return;
    }
    *due = None;
    (movement.told, movement.told_holds) = (movement.moved.clone(), movement.holds);
    // Nobody waits for an answer, and where no server is there is nobody to tell.
    net.post("/api/talk", here.say(&told(&movement, &sets()), kept.hour, None), |_| Heard::Movement);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::movement::numbers;

    #[test]
    fn the_ready_sets_name_what_there_is_and_keep_within_its_limits() {
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/movement_sets.json")).unwrap();
        let all: BTreeMap<String, Value> = serde_json::from_str(&text).unwrap();
        let mut ready = 0;
        for (name, set) in all.iter().filter(|(name, _)| !name.starts_with('_')) {
            let set: Set = serde_json::from_value(set.clone()).unwrap();
            for (number, v) in &set {
                let (least, most) = LIMITS[number];
                assert!((least..=most).contains(v), "{name}: {number} {v}");
            }
            let mut m = Movement::default();
            m.take(&set);
            assert_eq!(numbers(&m.now())["gravity"], set.get("gravity").copied().unwrap_or(14.5));
            assert!(alike(&m, &set) && !alike(&m, &Set::new()));
            ready += 1;
        }
        assert!(ready >= 1);
    }

    #[test]
    fn a_bar_goes_where_the_words_say() {
        let of = |name: &str| LINES.iter().find(|l| l.name == name).unwrap();
        let slides = of("slide_drag");
        assert!(bar(slides, 2.0) > bar(slides, 5.0), "to the right is longer");
        for line in &LINES {
            for v in [0.0, 0.5, 1.0] {
                let (least, most) = LIMITS[line.name];
                assert!((bar(line, along(line, v).clamp(least, most)) - v).abs() <= line.step / (most - least) + 1e-4, "{}", line.name);
            }
        }
    }

    #[test]
    fn what_was_moved_is_marked_and_told() {
        let mut m = Movement::default();
        let of = |name: &str| LINES.iter().find(|l| l.name == name).unwrap();
        assert_eq!(says(&m, of("run")), "8.4 m/s");
        assert_eq!((says(&m, of("jump")), says(&m, of("slide_drag"))), ("1.0 m, 0.74 s".into(), "14.6 m, 2.2 s".into()));
        assert_eq!(more(&m, of("jump")), "As usual: 5.4 m/s.\nAt a run you get 6.3 m far.");
        m.put("run", 7.6, 0.0);
        m.put("slide_drag", 5.0, 0.0);
        assert_eq!((says(&m, of("run")), more(&m, of("run"))), ("* 7.6 m/s".into(), "Now 7.6 m/s, usually 8.4 m/s.\nEnter: back to usual.".into()));
        for line in &LINES {
            for to in [LIMITS[line.name].0, LIMITS[line.name].1] {
                let mut far = Movement::default();
                far.put(line.name, to, 0.0);
                assert!(says(&far, line).chars().count() <= 17, "{}", says(&far, line));
            }
        }
        let ready = [(OURS.to_string(), Set::new())];
        assert_eq!(told(&m, &ready), "[sent by the Movement page] yours, 2 moved: run=7.6 (usually 8.4), slide_drag=5 (usually 3.4)");
        m.take(&Set::new());
        assert_eq!(told(&m, &ready), "[sent by the Movement page] Ours");
    }

    #[test]
    fn only_the_owners_own_game_keeps_and_tells() {
        let of = |more: &[(&str, &str)]| {
            let all: BTreeMap<String, String> = [("HOME", "/there"), ("USER", "a")].iter().chain(more).map(|(k, v)| (k.to_string(), v.to_string())).collect();
            move |name: &str| all.get(name).cloned()
        };
        let live = ("MINDTIDE_VERSION", "abc");
        assert!(owners(false, of(&[live])) && owners(false, of(&[("MINDTIDE_TEST", "abc")])));
        assert!(owners(false, of(&[live, ("XDG_CONFIG_HOME", "/there/.config/")])));
        // A walk, a measurement, a photo.
        assert!(!owners(true, of(&[live])));
        // Begun by hand, by an agent, on an agents' account, with a folder of its own.
        assert!(!owners(false, of(&[])));
        for mark in [("CLAUDECODE", "1"), ("CLAUDE_CODE_SESSION_ID", "x"), ("USER", "mindtide"), ("LOGNAME", "mindtide"), ("XDG_CONFIG_HOME", "/tmp/try")] {
            assert!(!owners(false, of(&[live, mark])), "{mark:?}");
        }
    }

    #[test]
    fn a_walk_moves_as_built_and_keeps_nothing() {
        let mut app = App::new();
        app.init_resource::<Movement>().add_plugins(MovementPagePlugin);
        // With any of its systems in it this would stop: nothing that they ask for is there.
        app.update();
        let m = app.world().resource::<Movement>();
        assert!(m.moved.is_empty() && m.now() == m.usual());
    }

    #[test]
    fn what_is_asked_from_outside_is_read() {
        let asked = asked(&serde_json::json!({ "moves": { "slide_drag": 5, "nonsense": 1, "jump": "high" }, "numbers": {} }));
        assert_eq!(asked, Set::from([("slide_drag".into(), 5.0)]));
    }

    #[test]
    fn a_number_beyond_its_limits_can_be_taken_back() {
        let from = |v: f32| asked(&serde_json::json!({ "moves": { "jump": v } }));
        let mut m = Movement::default();
        assert!(m.told(&from(99.0)));
        assert_eq!(m.get("jump"), LIMITS["jump"].1);
        // The player moves it, and the game is started again: the same asked for once more changes nothing.
        m.put("jump", 6.0, 0.0);
        let mut again = serde_json::from_str::<Movement>(&serde_json::to_string(&m).unwrap()).unwrap().sane();
        assert!(!again.told(&from(99.0)) && again.get("jump") == 6.0);
        let mut m = Movement::default();
        m.told(&from(99.0));
        m.told(&Set::new());
        assert!(m.moved.is_empty());
    }
}
