//! "Movement" on the page dev: every number of how one moves, to be changed in the middle of a run. What was moved is kept in
//! `~/.config/mindtide/movement.json`, and told to whoever builds the world, so that it can be built in: a line in the talk.
//! From outside: `scripts/talk tune moves.slide_drag=5`. The numbers: `player/movement.rs`. Switch `movement_page`.

use bevy::prelude::*;
use std::collections::BTreeMap;

use super::moved::{self, Page, parts, tidy};
use crate::dev::Tool;
use crate::player::movement::{LINES, Line, Movement, Moves, PARTS, Set, leap, slide};
use crate::switches::{Switches, assets_folder};

impl Page for Movement {
    type Of = Moves;
    const NAME: &'static str = "Movement";
    const FILE: &'static str = "movement.json";
    const GROUP: &'static str = "moves";
    const SWITCH: &'static str = "movement_page";

    fn sane(self) -> Self {
        Self { tries: self.tries.sane(), ..self }
    }

    fn as_it_came(&self) -> bool {
        self.moved.is_empty() && self.before.is_empty() && self.outside.is_empty() && !self.holds
    }

    fn is_news(&self) -> bool {
        self.told != self.moved || self.told_holds != self.holds
    }

    fn is_told(&mut self) {
        (self.tries.told, self.told_holds) = (self.moved.clone(), self.holds);
    }

    fn tells(&self) -> String {
        told(self, &sets())
    }
}

/// As it was built: the set with nothing in it.
const OURS: &str = "Ours";

/// The ready ones, `assets/movement_sets.json`: by name, what differs from ours.
fn sets() -> Vec<(String, Set)> {
    let read = std::fs::read(assets_folder().join("movement_sets.json")).ok().and_then(|text| serde_json::from_slice::<BTreeMap<String, Set>>(&text).ok());
    let others = read.unwrap_or_default().into_iter().filter(|(name, _)| !name.starts_with('_'));
    std::iter::once((OURS.into(), Set::new())).chain(others).collect()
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
    LINES.iter().for_each(|l| m.put(l.name, f32::MAX, 0.0));
    LINES.iter().map(|l| format!("{}\n\n{}", l.what, more(&m, l))).collect()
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
    // The first part stands right at the top, without a headline.
    lines.extend(parts(&PARTS, || LINES.iter(), says, more).into_iter().skip(1));
    lines
}

/// In words both people and `scripts/talk tune` can read.
fn told(m: &Movement, sets: &[(String, Set)]) -> String {
    let all: Vec<String> = m.moved.iter().map(|(name, to)| format!("{name}={} (usually {})", tidy(*to), tidy(m.as_built(name)))).collect();
    format!("{TOLD} {}{}", called(m, sets), if all.is_empty() { String::new() } else { format!(": {}", all.join(", ")) }) + if m.holds { "; runs only while Shift is held" } else { "" }
}

/// How such a line in the talk begins: the game sends it by itself, nobody has said it.
const TOLD: &str = "[sent by the Movement page]";

pub struct MovementPagePlugin;

impl Plugin for MovementPagePlugin {
    fn build(&self, app: &mut App) {
        // The first of the list, and what the page opens with.
        moved::hang_in::<Movement>(app, 0, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::super::moved::{along, asked, bar, owners};
    use super::*;
    use crate::player::movement::{LIMITS, numbers};
    use serde_json::Value;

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
        assert!(bar::<Moves>(slides, 2.0) > bar::<Moves>(slides, 5.0), "to the right is longer");
        for line in &LINES {
            for v in [0.0, 0.5, 1.0] {
                let (least, most) = LIMITS[line.name];
                assert!((bar::<Moves>(line, along::<Moves>(line, v).clamp(least, most)) - v).abs() <= line.step / (most - least) + 1e-4, "{}", line.name);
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
        let asked = asked::<Movement>(&serde_json::json!({ "moves": { "slide_drag": 5, "nonsense": 1, "jump": "high" }, "numbers": {} }));
        assert_eq!(asked, Set::from([("slide_drag".into(), 5.0)]));
    }

    #[test]
    fn a_number_beyond_its_limits_can_be_taken_back() {
        let from = |v: f32| asked::<Movement>(&serde_json::json!({ "moves": { "jump": v } }));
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
