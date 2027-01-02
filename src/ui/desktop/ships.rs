//! "Ships" on the page dev, beside "Movement": every number of how the ship and the Skimmer go, to be changed while one flies or rides.
//! What was moved is kept in `~/.config/mindtide/ships.json` and told to whoever builds the world. From outside:
//! `scripts/talk tune ships.ship_cruise=25`. The numbers: `world/ships.rs`. Switch `ships_page`.

use bevy::prelude::*;

use super::moved::{self, Page, all_back, as_before, listed, parts, shown};
use crate::dev::Tool;
use crate::switches::Switches;
use crate::tries::Line;
use crate::world::ships::{ANGLE, Goes, NUMBERS, PARTS, RATE, SPINS, Ships, TAKES};

/// How such a line in the talk begins: the game sends it by itself, nobody has said it.
const TOLD: &str = "[sent by the Ships page]";

impl Page for Ships {
    type Of = Goes;
    const NAME: &'static str = "Ships";
    const FILE: &'static str = "ships.json";
    const GROUP: &'static str = "ships";
    const SWITCH: &'static str = "ships_page";

    fn sane(self) -> Self {
        Self(self.0.sane())
    }

    fn tells(&self) -> String {
        format!("{TOLD} {}{}", called(self), listed(self))
    }
}

fn called(s: &Ships) -> String {
    match s.moved.len() {
        0 => "as built".into(),
        n => format!("yours, {n} moved"),
    }
}

/// In what one can picture: a rate as the seconds till nine tenths of it are done, a turn in degrees, speed in km/h as well.
fn meant(line: &Line, v: f32) -> String {
    /// Nine tenths are done when so many times the rate has gone by.
    const MOST: f32 = std::f32::consts::LN_10;
    match line.unit {
        // The burner's comes on top of what she does without it.
        RATE if line.name == "ship_push" => format!("+{:.0} %", v / 0.75 * 100.0),
        RATE => format!("{:.1} s", MOST / v),
        TAKES => format!("{:.1} s", MOST * v),
        ANGLE => format!("{:.0}°", v.to_degrees()),
        SPINS => format!("{:.0}° a second", v.to_degrees()),
        _ => shown(line, v),
    }
}

/// On the line, seventeen letters at most; a star where it is not as built.
fn says(s: &Ships, line: &Line) -> String {
    format!("{}{}", if s.moved.contains_key(line.name) { "* " } else { "" }, meant(line, s.get(line.name)))
}

fn more(s: &Ships, line: &Line) -> String {
    let (now, usual) = (meant(line, s.get(line.name)), meant(line, s.as_built(line.name)));
    let fast = if line.unit == "m/s" { format!("\nThat is {:.0} km/h.", s.get(line.name) * 3.6) } else { String::new() };
    let till = if matches!(line.unit, RATE | TAKES) && line.name != "ship_push" { "\nSo long until most of it is done." } else { "" };
    if s.moved.contains_key(line.name) { format!("Now {now}, usually {usual}.\nEnter: back to usual.{fast}{till}") } else { format!("As usual: {usual}.{fast}{till}") }
}

/// The longest there is to say beside the list, to see that there is room for it.
#[cfg(test)]
pub fn longest() -> Vec<String> {
    let mut s = Ships::default();
    NUMBERS.iter().for_each(|n| s.put(n.line.name, f32::MAX, 0.0));
    NUMBERS.iter().map(|n| format!("{}\n\n{}", n.line.what, more(&s, &n.line))).collect()
}

fn lines(world: &World) -> Vec<Tool> {
    if !world.resource::<Switches>().on("ships_page") {
        return vec![Tool::button("Switched Off", "The switch ships page brings it back. Meanwhile the ship and the Skimmer go as built.", |_| ())];
    }
    let mut lines = vec![as_before::<Ships>(), all_back::<Ships>()];
    lines.extend(parts(&PARTS, || NUMBERS.iter().map(|n| &n.line), says, more));
    lines
}

pub struct ShipsPagePlugin;

impl Plugin for ShipsPagePlugin {
    fn build(&self, app: &mut App) {
        // Right after Movement.
        moved::hang_in::<Ships>(app, 1, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::super::moved::{along, asked, bar};
    use super::*;
    use crate::tries::{Numbers, Set};

    #[test]
    fn every_bar_goes_from_end_to_end_and_every_word_has_room() {
        for line in NUMBERS.iter().map(|n| &n.line) {
            let (least, most) = Goes::limits(line.name).unwrap();
            for v in [0.0, 0.5, 1.0] {
                assert!((bar::<Goes>(line, along::<Goes>(line, v).clamp(least, most)) - v).abs() <= line.step / (most - least) + 1e-4, "{}", line.name);
            }
            for to in [least, most] {
                let mut s = Ships::default();
                s.put(line.name, to, 0.0);
                let says = says(&s, line);
                assert!(says.starts_with("* ") && says.chars().count() <= 17, "{says}");
            }
        }
    }

    #[test]
    fn to_the_right_is_more_of_what_the_words_say() {
        let of = |name: &str| NUMBERS.iter().map(|n| &n.line).find(|l| l.name == name).unwrap();
        for name in ["ship_grips", "skimmer_grip", "skimmer_catches", "skimmer_eager"] {
            assert!(bar::<Goes>(of(name), 1.0) > bar::<Goes>(of(name), 2.0), "{name}");
        }
        let s = Ships::default();
        assert_eq!(says(&s, of("ship_cruise")), "17 m/s");
        assert_eq!(says(&s, of("ship_gathers")), "3.1 s");
        assert_eq!(says(&s, of("ship_turns")), "83° a second");
        assert_eq!(more(&s, of("ship_hurry")), "As usual: 61 m/s.\nThat is 220 km/h.");
    }

    #[test]
    fn what_was_moved_is_told_kept_and_asked_for() {
        let mut s = Ships::default();
        assert!(s.as_it_came() && !s.is_news());
        s.put("ship_cruise", 25.0, 0.0);
        s.put("skimmer_hop", 3.0, 1.0);
        assert!(s.is_news() && !s.as_it_came());
        assert_eq!(s.tells(), "[sent by the Ships page] yours, 2 moved: ship_cruise=25 (usually 17), skimmer_hop=3 (usually 1.5)");
        s.is_told();
        assert!(!s.is_news());
        let again = serde_json::from_str::<Ships>(&serde_json::to_string(&s).unwrap()).unwrap().sane();
        assert_eq!((&again.moved, &again.told), (&s.moved, &s.told));
        let nonsense: Ships = serde_json::from_str(r#"{"moved": {"ship_cruise": 900, "no_such": 3}, "other": 1}"#).unwrap();
        assert_eq!(nonsense.sane().moved, Set::from([("ship_cruise".into(), 38.0)]));
        let outside = asked::<Ships>(&serde_json::json!({ "ships": { "ship_cruise": 99, "nonsense": 1 }, "moves": { "jump": 5 } }));
        assert_eq!(outside, Set::from([("ship_cruise".into(), 38.0)]));
    }

    #[test]
    fn a_walk_flies_as_built_and_keeps_nothing() {
        let mut app = App::new();
        app.init_resource::<Ships>().add_plugins(ShipsPagePlugin);
        // With any of its systems in it this would stop: nothing that they ask for is there.
        app.update();
        assert!(app.world().resource::<Ships>().moved.is_empty());
    }
}
