//! What the console (T) understands: the commands of `web/console.js`. Nothing here touches the
//! screen; `terminal.rs` shows the words and carries out what is asked for in `Does`.

use std::collections::BTreeMap;

use super::here::{Here, clock_face};
use super::keep::Kept;
use super::menu::Page;
use super::place::{compass, whereabouts};
use crate::area::Spot;
use crate::messages::{Meet, ToGame};

/// Your own names for spots, a set for each area.
pub type Marks = BTreeMap<String, BTreeMap<String, Spot>>;

/// What a command wants beyond words and messages to the game.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    Close,
    Open(Page),
    Note(String),
    Claude(String),
    Clear,
    Fps,
    KeepMarks,
    Hour(f32),
}

pub struct Desk<'a> {
    pub here: &'a Here,
    pub kept: &'a mut Kept,
    pub marks: &'a mut Marks,
    pub pace: &'a mut f32,
    pub areas: &'a BTreeMap<String, String>,
    pub game: Vec<ToGame>,
    pub does: Vec<Does>,
}

struct Command {
    name: &'static str,
    takes: &'static str,
    does: &'static str,
    also: &'static [&'static str],
    more: &'static str,
}

const fn command(name: &'static str, takes: &'static str, does: &'static str) -> Command {
    Command { name, takes, does, also: &[], more: "" }
}

const COMMANDS: [Command; 36] = [
    command("help", "[command]", "list the commands, or explain one"),
    Command { more: "names: midnight, night, dawn, sunrise, morning, day, noon, midday, afternoon, evening, sunset, dusk", ..command("time", "[noon | 7:30 | 9pm | +2]", "see or set the time of day") },
    command("day", "[minutes | stop]", "how many real minutes a day lasts"),
    command("night", "[1 to 9999]", "which night it is, or go to it"),
    command("weather", "[clear | clouds | wind | fog | rain | storm | after | auto]", "the weather; after is just after rain; auto lets it come and go by itself"),
    command("fly", "", "fly: Space up, Q down"),
    command("walk", "", "come back to the ground"),
    command("speed", "[0.1 to 10]", "how fast you go: 1 is usual"),
    command("credits", "", "whose work is in here besides ours"),
    command("face", "<smile | anger | surprise | fear | sadness | say | rest> [0 to 1]", "what your face shows, and the face of the islander you look at; say moves the mouth"),
    Command {
        also: &["go", "goto", "teleport"],
        more: "to a named place, to x z on the ground, or to x y z\n  x runs north, z runs east, y is height\n  ~ is where you are, ~5 is five metres on: tp ~ ~-10\n  end with a direction to face it: tp dock west\n  mark names the spot you are on",
        ..command("tp", "<place | x z | x y z> [north | 90]", "go somewhere: help tp tells more")
    },
    Command { also: &["where", "coords"], ..command("pos", "[on | off]", "where you are, and which way you look") },
    command("mark", "<name>", "name the spot you are on, for tp"),
    command("unmark", "<name>", "forget a mark"),
    Command { also: &["home"], ..command("spawn", "", "back to where you arrived") },
    command("travel", "<area>", "go to another area"),
    Command { also: &["give", "summon"], ..command("bring", "<thing>", "fetch one of the things lying about") },
    Command { also: &["reset"], ..command("tidy", "", "put everything back where it began") },
    command("ship", "", "send the ship back to the beach"),
    Command { more: "whoever can reach this computer on the network can then join and be seen here: there is no passcode\n  your hour and night count for all\n  the usual port is 8801", ..command("host", "[port]", "let others into your world") },
    command("join", "<computer | address>[:port]", "go into the world of somebody who hosts"),
    command("leave", "", "be alone again: stop hosting, or leave the host"),
    command("who", "", "who is here with you, and how far off"),
    command("fov", "[48 to 88]", "how wide you see"),
    command("sway", "[0 to 100]", "how much the view goes along with running, walls and landings"),
    command("sens", "[0.3 to 2.5]", "mouse sensitivity"),
    command("volume", "[0 to 100]", "how loud it is"),
    Command {
        more: "sound see: the world as you hear it, lit by what sounds; sound see 1 at its real speed, 10 if you say nothing\n  sound see rays: every ray and echo, 40 times slowed; see step, see splash for just one kind\n  sound clap: clap once, sound off: stop showing\n  sound beat: something claps here again and again, walk about and listen; sound beat off\n  sound old echo, sound new echo: without and with the walls\n  sound ear: listen from this spot and walk about; sound ear off\n  sound room: an empty room with three walls to try it in, spawn leads home",
        ..command("sound", "<see | clap | beat | ear | room | off | new | old> [...]", "see a sound spread; or the new and old sounds of nature")
    },
    command("fps", "[on | off]", "how many frames a second; on shows it top right"),
    command("depth", "<on | off>", "paint only what is in front, or all of it as before: compare with fps on"),
    command("cores", "<on | off>", "make pictures on one half of a processor that has two: compare with fps on"),
    command("claude", "[words]", "open the Claude terminal, or press Enter"),
    command("note", "<words>", "leave a note here for whoever is building"),
    command("notes", "", "the notes you have left"),
    command("board", "", "what is being worked on"),
    command("clear", "", "empty this console"),
];

const HOURS: [(&str, f32); 12] = [
    ("midnight", 0.0),
    ("night", 23.0),
    ("dawn", 5.5),
    ("sunrise", 6.0),
    ("morning", 8.0),
    ("day", 11.0),
    ("noon", 12.0),
    ("midday", 12.0),
    ("afternoon", 15.0),
    ("evening", 18.0),
    ("sunset", 18.5),
    ("dusk", 19.0),
];

const POINTS: [(&str, f32); 16] = [
    ("north", 0.0),
    ("northeast", 45.0),
    ("east", 90.0),
    ("southeast", 135.0),
    ("south", 180.0),
    ("southwest", 225.0),
    ("west", 270.0),
    ("northwest", 315.0),
    ("n", 0.0),
    ("ne", 45.0),
    ("e", 90.0),
    ("se", 135.0),
    ("s", 180.0),
    ("sw", 225.0),
    ("w", 270.0),
    ("nw", 315.0),
];

/// What the sound engine makes: how one says it, its switch, and what is said back.
const SOUNDS: [(&[&str], &str); 10] = [
    (&["rain"], "nature_rain"),
    (&["roof", "tent"], "nature_roof"),
    (&["wind"], "nature_wind"),
    (&["fire", "campfire"], "nature_fire"),
    (&["steps", "footsteps", "feet"], "nature_steps"),
    (&["waterfall", "fall", "falls"], "nature_fall"),
    (&["brook", "stream", "river"], "nature_brook"),
    (&["sea", "waves", "ocean"], "nature_sea"),
    (&["things", "knocks"], "nature_things"),
    (&["echo", "echoes", "space"], "real_space"),
];

type Said = Result<String, String>;

fn find(name: &str) -> Option<&'static Command> {
    let name = name.to_lowercase();
    COMMANDS.iter().find(|c| c.name == name || c.also.contains(&name.as_str()))
}

fn how(command: &Command) -> String {
    format!("{} {}", command.name, command.takes).trim_end().to_string()
}

pub fn use_of(name: &str) -> Option<String> {
    find(name).map(how)
}

fn point(name: &str) -> Option<f32> {
    POINTS.iter().find(|(n, _)| *n == name).map(|(_, turn)| *turn)
}

/// A number as people write it: `inf` and the like are none.
fn plain_number(text: &str) -> Option<f32> {
    text.parse::<f32>().ok().filter(|n| n.is_finite() && !text.starts_with(|c: char| c.is_ascii_alphabetic()))
}

fn number(text: &str, what: &str) -> Result<f32, String> {
    plain_number(text).ok_or(format!("{what} should be a number."))
}

/// "7", "7:30", "7pm", "noon", "+2" or "-1": 0 to 24.
fn read_hour(text: &str, now: f32) -> Option<f32> {
    let text: String = text.to_lowercase().split_whitespace().collect();
    if let Some((_, hour)) = HOURS.iter().find(|(name, _)| *name == text) {
        return Some(*hour);
    }
    if text.starts_with(['+', '-']) {
        let by = text.strip_suffix('h').unwrap_or(&text);
        return plain_number(by).map(|by| (now + by).rem_euclid(24.0));
    }
    let (rest, half) = match (text.strip_suffix("am"), text.strip_suffix("pm")) {
        (Some(rest), _) => (rest, Some(0.0)),
        (_, Some(rest)) => (rest, Some(12.0)),
        _ => (text.as_str(), None),
    };
    let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "00"));
    if minutes.len() != 2 || hours.is_empty() || !hours.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let (mut hour, minutes) = (plain_number(hours)?, minutes.parse::<u8>().ok().filter(|m| *m < 60)?);
    if let Some(half) = half {
        if !(1.0..13.0).contains(&hour) {
            return None;
        }
        hour = hour % 12.0 + half;
    }
    hour += minutes as f32 / 60.0;
    (0.0..=24.0).contains(&hour).then_some(hour % 24.0)
}

/// Twelve metres that way, level.
fn look_to(turn: f32) -> [f32; 3] {
    let (sin, cos) = turn.to_radians().sin_cos();
    [12.0 * cos, 0.0, 12.0 * sin]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn list<'a>(names: impl Iterator<Item = &'a String>, or: &str) -> String {
    let all: Vec<&str> = names.map(String::as_str).collect();
    if all.is_empty() { or.into() } else { all.join(", ") }
}

impl Desk<'_> {
    fn marks_here(&self) -> impl Iterator<Item = &String> {
        self.of_here().map(|(name, _)| name)
    }

    /// Your marks that lie in this place, with those of the place that was set into it.
    fn of_here(&self) -> impl Iterator<Item = (&String, &Spot)> {
        self.marks.iter().flat_map(move |(area, marks)| marks.iter().filter(move |(_, spot)| self.here.has(area, spot.pos)))
    }

    /// One of this place, if there is one of that name.
    fn forget(&mut self, name: &str) -> bool {
        let here = self.here;
        let mut gone = false;
        for (area, marks) in self.marks.iter_mut() {
            if marks.get(name).is_some_and(|spot| here.has(area, spot.pos)) {
                gone |= marks.remove(name).is_some();
            }
        }
        gone
    }

    fn spot(&self, name: &str) -> Option<&Spot> {
        let find = |name: &str| self.here.places.get(name).or_else(|| self.of_here().find(|(n, _)| *n == name).map(|(_, spot)| spot));
        // Other words for the same; the smithy was called the workshop before.
        let other = match name {
            "workshop" | "forge" => "smithy",
            "waterfall" | "fall" => "falls",
            "laboratory" => "lab",
            "glowworms" | "glow-worms" | "worms" => "glow worms",
            "fisherman" | "fishingboat" => "fishing boat",
            "parkour" => "course",
            _ => return find(name),
        };
        find(name).or_else(|| find(other))
    }

    fn slider(&mut self, text: Option<&str>, what: &str, (low, high): (f32, f32), get: fn(&mut Self) -> &mut f32, unit: &str) -> Said {
        let Some(text) = text else { return Ok(format!("{what} is {}{unit}.", get(self))) };
        let n = number(text, what)?;
        if !(low..=high).contains(&n) {
            return Err(format!("{what} goes from {low} to {high}."));
        }
        *get(self) = n;
        Ok(format!("{what} is now {n}{unit}."))
    }

    /// Runs one line, with or without a slash before it.
    pub fn run(&mut self, text: &str) -> Said {
        let mut typed = text.trim().trim_start_matches('/').split_whitespace();
        let name = typed.next().unwrap_or_default();
        let command = find(name).ok_or_else(|| format!("There is no command called {name}. Try help."))?;
        let typed: Vec<&str> = typed.collect();
        let lower: Vec<String> = typed.iter().map(|w| w.to_lowercase()).collect();
        let words: Vec<&str> = lower.iter().map(String::as_str).collect();
        let first = words.first().copied();
        let quiet = Ok(String::new());
        let known = || if self.here.known { Ok(()) } else { Err("Not in the world yet.".to_string()) };
        match command.name {
            "help" => help(first),
            "time" => self.time(&words),
            "day" => {
                if let Some(text) = first {
                    let n = match text {
                        "stop" => 0.0,
                        "real" => 1440.0,
                        _ => number(text, "Minutes")?,
                    };
                    if n != 0.0 && !(1.0..=1440.0).contains(&n) {
                        return Err("A day lasts from 1 to 1440 minutes, or stop.".into());
                    }
                    self.kept.last(n);
                    self.game.push(ToGame::Clock { hour: None, minutes: Some(n), day: None });
                }
                Ok(match self.kept.minutes {
                    0.0 => "Time stands still.".into(),
                    1.0 => "A day lasts one minute.".into(),
                    n => format!("A day lasts {n} minutes."),
                })
            }
            "night" => {
                // The first dusk begins night one, and midnight does not end it.
                let before_midnight = (self.kept.hour >= 12.0) as i32;
                let Some(text) = first else { return Ok(format!("It is night {}.", self.kept.day + before_midnight)) };
                let n = number(text, "The night")?;
                if n.fract() != 0.0 || !(1.0..=9999.0).contains(&n) {
                    return Err("Nights are counted from 1 to 9999.".into());
                }
                self.game.push(ToGame::Clock { hour: None, minutes: None, day: Some(n as i32 - before_midnight) });
                Ok(format!("It is now night {n}."))
            }
            "weather" => {
                use crate::world::weather::Kind;
                let (kind, said) = match first {
                    Some("clear") => (Some(Kind::Clear), "It clears up."),
                    Some("clouds" | "cloudy" | "grey" | "gray") => (Some(Kind::Clouds), "The sky clouds over."),
                    Some("wind" | "windy") => (Some(Kind::Wind), "The wind gets up."),
                    Some("fog" | "mist") => (Some(Kind::Fog), "Fog comes in off the sea."),
                    Some("rain") => (Some(Kind::Rain), "It clouds over, and starts to rain."),
                    Some("storm" | "thunder" | "thunderstorm") => (Some(Kind::Storm), "A thunderstorm comes up."),
                    Some("after" | "rainbow") => (Some(Kind::After), "All is wet, and the sun comes through."),
                    Some("auto") => (None, "The weather goes its own way."),
                    _ => return Err("Say weather clear, clouds, wind, fog, rain, storm, after, or auto.".into()),
                };
                self.game.push(ToGame::Weather { kind });
                Ok(said.into())
            }
            "fly" => {
                self.game.push(ToGame::Mode { fly: true });
                Ok("Flying.".into())
            }
            "walk" => match self.here.mode {
                "Row" => Err("You are in the boat: step out with E, or fly.".into()),
                "Ship" => Err("You are in the ship: land her and climb out with E, or fly.".into()),
                _ => {
                    self.game.push(ToGame::Mode { fly: false });
                    Ok("Walking.".into())
                }
            },
            "speed" => {
                let said = self.slider(first, "Speed", (0.1, 10.0), |d| &mut *d.pace, " times the usual")?;
                self.game.push(ToGame::Pace { times: *self.pace });
                Ok(said)
            }
            "credits" => Ok(include_str!("../../../assets/credits.txt").trim().to_string()),
            "face" => {
                let shows = first.filter(|w| crate::world::FEELINGS.contains(w) || matches!(*w, "say" | "rest")).ok_or("Say one of these: smile, anger, surprise, fear, sadness, say, rest.")?;
                let much = words.get(1).map_or(Ok(1.0), |w| w.parse::<f32>().map_err(|_| "How much is a number from 0 to 1.".to_string()))?.clamp(0.0, 1.0);
                self.game.push(ToGame::Face { shows: shows.to_string(), much });
                Ok(match shows {
                    "say" => "Your mouth moves as if you spoke.".into(),
                    "rest" => "Your face is at rest.".into(),
                    _ => format!("Your face shows {shows}. A mirror tells."),
                })
            }
            "tp" => known().and_then(|()| self.go(&words)),
            "pos" => match first {
                Some("on") => {
                    self.kept.compass = true;
                    Ok("The compass is showing. P hides it.".into())
                }
                Some("off") => {
                    self.kept.compass = false;
                    Ok("The compass is hidden. P shows it.".into())
                }
                _ => known().map(|()| format!("{}, facing {}, {}", whereabouts(self.here.pos, self.here.feet), compass(self.here.turn), self.here.mode)),
            },
            "mark" => {
                let name = words.join(" ");
                if name.is_empty() {
                    return Ok(format!("Your marks: {}.", list(self.marks_here(), "none yet")));
                }
                let fine = name.len() <= 31 && name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || " '-".contains(c));
                if !fine || point(&name).is_some() {
                    return Err("A name starts with a letter, and is not a direction.".into());
                }
                if self.here.places.contains_key(&name) {
                    return Err(format!("There is a place called {name} already."));
                }
                known()?;
                let spot = Spot { pos: self.here.pos, target: self.here.target, flying: self.here.mode == "Free-Fly" };
                self.forget(&name);
                self.marks.entry(self.here.filed().into()).or_default().insert(name.clone(), spot);
                self.does.push(Does::KeepMarks);
                Ok(format!("Marked. tp {name} brings you back."))
            }
            "unmark" => {
                let name = words.join(" ");
                if !self.forget(&name) {
                    return Err(format!("Your marks: {}.", list(self.marks_here(), "none yet")));
                }
                self.does.push(Does::KeepMarks);
                Ok(format!("Forgot {name}."))
            }
            "spawn" => {
                self.game.push(ToGame::ReturnToSpawn);
                Ok("Back at the start.".into())
            }
            "travel" => {
                let Some(area) = first.filter(|a| self.areas.contains_key(*a)) else {
                    return Err(format!("Areas: {}.", list(self.areas.keys(), "none")));
                };
                self.game.push(ToGame::Travel { area: area.into(), spawn: None });
                self.does.push(Does::Close);
                quiet
            }
            "bring" => {
                let asked = words.join(" ");
                let asked = asked.strip_prefix("an ").or(asked.strip_prefix("a ")).unwrap_or(&asked);
                let one = asked.strip_suffix('s').unwrap_or(asked);
                let things = &self.here.things;
                let Some(what) = [asked.to_string(), one.to_string(), format!("{asked} float"), format!("{one} float")].into_iter().find(|n| things.contains(&n.as_str())) else {
                    return Err(if things.is_empty() { "There is nothing here to bring.".into() } else { format!("I can bring: {}.", things.join(", ")) });
                };
                self.game.push(ToGame::Bring { what });
                quiet
            }
            "tidy" => {
                self.game.push(ToGame::TidyUp);
                quiet
            }
            // What came of these is said by `world/guests.rs`, when it is known.
            "host" => {
                let port = match first {
                    Some(text) => Some(text.parse::<u16>().ok().filter(|p| *p >= 1024).ok_or("A port is a number from 1024 to 65535.")?),
                    None => None,
                };
                self.game.push(ToGame::Company { ask: Meet::Host { port } });
                quiet
            }
            "join" => {
                let at = typed.first().ok_or("Say whom to join: join zion, or join 192.168.0.12:8801.")?;
                self.game.push(ToGame::Company { ask: Meet::Join { at: (*at).to_string() } });
                quiet
            }
            "leave" => {
                self.game.push(ToGame::Company { ask: Meet::Leave });
                quiet
            }
            "who" => {
                self.game.push(ToGame::Company { ask: Meet::Who });
                quiet
            }
            "ship" => {
                self.game.push(ToGame::ShipHome);
                quiet
            }
            "fov" => {
                let said = self.slider(first, "Field of view", (48.0, 88.0), |d| &mut d.kept.fov, "°")?;
                self.game.push(self.kept.settings());
                Ok(said)
            }
            "sway" => {
                let said = self.slider(first, "Camera movement", (0.0, 100.0), |d| &mut d.kept.sways, "%")?;
                self.game.push(self.kept.settings());
                Ok(said)
            }
            "sens" => {
                let said = self.slider(first, "Sensitivity", (0.3, 2.5), |d| &mut d.kept.sensitivity, "")?;
                self.game.push(self.kept.settings());
                Ok(said)
            }
            "volume" => self.slider(first, "Volume", (0.0, 100.0), |d| &mut d.kept.volume, "%"),
            "sound" => {
                let names = || SOUNDS.map(|(names, _)| names[0]).join(", ");
                use crate::messages::SoundView;
                use crate::world::sound_view::{HIGH, LOOK_AT, LOOK_FROM};
                let second = words.get(1).map(|w| w.to_lowercase());
                let view = match (first, second.as_deref()) {
                    (Some("see"), Some("off")) | (Some("off"), _) => Some((SoundView::Off, "Sound is only heard again.")),
                    (Some("see"), Some("rays")) => Some((SoundView::See { only: words.get(2).map(|w| w.to_lowercase()) }, "Now you see its rays, 40 times slowed. sound clap makes one.")),
                    (Some("see"), None) => Some((SoundView::Sight { slow: crate::world::by_ear::SLOW }, "You see with your ears, sound 10 times slowed. Walk, or say sound clap. sound off ends it.")),
                    (Some("see"), Some(n)) if let Ok(slow) = n.parse::<f32>() => Some((SoundView::Sight { slow }, "You see with your ears. Walk, or say sound clap. sound off ends it.")),
                    (Some("see"), Some(only)) => Some((SoundView::See { only: Some(only.to_string()) }, "Now you see its rays, 40 times slowed.")),
                    (Some("clap"), _) => Some((SoundView::Clap, "Clap.")),
                    (Some("beat"), Some("off")) => Some((SoundView::Beat { here: false }, "It claps no more.")),
                    (Some("beat"), _) => Some((SoundView::Beat { here: true }, "It goes on clapping here. Walk round a corner, through a door. sound beat off ends it.")),
                    (Some("ear"), Some("off")) => Some((SoundView::Ear { here: false }, "You listen with your own ears.")),
                    (Some("ear"), _) => Some((SoundView::Ear { here: true }, "It is heard from this spot now. sound ear off ends it.")),
                    _ => None,
                };
                if let Some((view, said)) = view {
                    self.game.push(ToGame::Sound(view));
                    return Ok(said.into());
                }
                if first == Some("room") {
                    known()?;
                    let at = bevy::math::Vec3::from(self.here.pos) + bevy::math::Vec3::Y * HIGH;
                    self.game.push(ToGame::Sound(SoundView::Room { at: at.to_array() }));
                    self.game.push(ToGame::Teleport { pos: (at + LOOK_FROM).to_array(), target: (at + LOOK_AT).to_array(), walk: false });
                    return Ok("Three walls: rock ahead, wood left, glass right. spawn leads home.".into());
                }
                let new = match first {
                    Some("new") => true,
                    Some("old") => false,
                    _ => return Err(format!("Say sound new or sound old, for all of them or for one: {}.", names())),
                };
                let which = words.get(1).map(|w| w.to_lowercase());
                let some: Vec<_> = SOUNDS.iter().filter(|(names, _)| which.as_deref().is_none_or(|w| w == "all" || names.contains(&w))).collect();
                if some.is_empty() {
                    return Err(format!("There is new and old of {}.", names()));
                }
                self.game.push(ToGame::Switch { names: some.iter().map(|s| s.1.into()).collect(), on: new });
                let how = if new { "new" } else { "old" };
                Ok(match some[..] {
                    [(names, _)] => format!("{}: the {how} sound.", names[0]),
                    _ => format!("All the {how} sounds: {}.", names()),
                })
            }
            "fps" => match first {
                Some("on") => {
                    self.kept.fps = true;
                    Ok(if self.kept.chart { "Frames a second are showing, top right." } else { "They show top right as soon as the map does: H." }.into())
                }
                Some("off") => {
                    self.kept.fps = false;
                    Ok("Frames a second are hidden.".into())
                }
                _ => {
                    self.does.push(Does::Fps);
                    quiet
                }
            },
            "depth" => {
                let on = match first {
                    Some("on") => true,
                    Some("off") => false,
                    _ => return Err("Say depth on, or depth off.".into()),
                };
                self.game.push(ToGame::DepthFirst { on });
                Ok(if on { "Only what is in front is painted." } else { "All is painted, as before." }.into())
            }
            "cores" => {
                let on = match first {
                    Some("on") => true,
                    Some("off") => false,
                    _ => return Err("Say cores on, or cores off.".into()),
                };
                self.game.push(ToGame::Switch { names: vec!["one_half".into()], on });
                Ok(if on { "On a processor in two halves, pictures are made on one of them." } else { "Pictures are made on all of the processor, as before." }.into())
            }
            "claude" => {
                self.does.push(Does::Claude(typed.join(" ")));
                quiet
            }
            "note" if typed.is_empty() => Err("Write something after it: note this step is too high".into()),
            "note" => {
                self.does.push(Does::Note(typed.join(" ")));
                quiet
            }
            "notes" => {
                self.does.push(Does::Open(Page::Notes));
                quiet
            }
            "board" => {
                self.does.push(Does::Open(Page::Board));
                quiet
            }
            "clear" => {
                self.does.push(Does::Clear);
                quiet
            }
            other => Err(format!("{other} is not ready on the desktop yet.")),
        }
    }

    fn time(&mut self, words: &[&str]) -> Said {
        let words = if words.first() == Some(&"set") { &words[1..] } else { words };
        match words.first().copied() {
            None => Ok(format!("It is {}.", clock_face(self.kept.hour))),
            Some("stop") => self.run("day stop"),
            Some("go") => self.run(&format!("day {}", self.kept.running)),
            _ => {
                let hour = read_hour(&words.concat(), self.kept.hour).ok_or("Try time noon, time 7:30, time 9pm or time +2.")?;
                self.does.push(Does::Hour(hour));
                Ok(format!("Turning to {}.", clock_face(hour)))
            }
        }
    }

    fn go(&mut self, words: &[&str]) -> Said {
        let mut words: Vec<&str> = words.iter().flat_map(|w| w.split(',')).filter(|w| !w.is_empty()).collect();
        let known = format!("I know these places: {}.", list(self.marks_here().chain(self.here.places.keys()), "none here"));
        if words.is_empty() {
            return Ok(known);
        }
        // Which way to face: a compass point, or degrees after a name.
        let mut face = None;
        if words.len() > 1 && self.spot(&words.join(" ")).is_none() {
            let (last, before) = (words[words.len() - 1], words[..words.len() - 1].join(" "));
            face = point(last).or_else(|| self.spot(&before).and(plain_number(last)));
            if face.is_some() {
                words.pop();
            }
        }
        let ahead = face.map(look_to);
        let name = words.join(" ");
        if let Some(spot) = self.spot(&name).cloned() {
            let target = ahead.map_or(spot.target, |ahead| add(spot.pos, ahead));
            self.game.push(ToGame::Teleport { pos: spot.pos, target, walk: !spot.flying });
            return Ok(format!("At {name}."));
        }
        if !(2..=3).contains(&words.len()) || words.iter().all(|w| w.starts_with(|c: char| c.is_ascii_lowercase())) {
            return Err(format!("{known} Or give x z, or x y z."));
        }
        let (pos, feet) = (self.here.pos, self.here.feet);
        let here = if words.len() == 2 { vec![pos[0], pos[2]] } else { vec![pos[0], feet, pos[2]] };
        let read = |(word, here): (&&str, f32)| match word.strip_prefix('~') {
            Some("") => Ok(here),
            Some(by) => number(by, "Each").map(|by| here + by),
            None => number(word, "Each"),
        };
        let to = words.iter().zip(here).map(read).collect::<Result<Vec<f32>, String>>()?;
        if let [x, z] = to[..] {
            // The game says where it found ground.
            self.game.push(ToGame::Stand { x, z, look: ahead });
            return Ok(String::new());
        }
        let eye = [to[0], to[1] + pos[1] - feet, to[2]];
        let onward = ahead.unwrap_or(add(self.here.target, pos.map(|v| -v)));
        self.game.push(ToGame::Teleport { pos: eye, target: add(eye, onward), walk: self.here.mode != "Free-Fly" });
        Ok(format!("At {:.1} {:.1} {:.1}.", to[0], to[1], to[2]))
    }

    /// What a command can be followed by.
    fn offers(&self, name: &str) -> Vec<String> {
        let some = |words: &[&str]| words.iter().map(|w| w.to_string()).collect();
        match name {
            "help" => COMMANDS.iter().map(|c| c.name.into()).collect(),
            "time" => HOURS.iter().map(|(n, _)| n.to_string()).chain(["stop".into(), "go".into()]).collect(),
            "day" => some(&["stop", "12", "48", "180", "real"]),
            "night" => some(&["1", "7", "10"]),
            "weather" => some(&["rain", "storm", "after", "fog", "clouds", "wind", "clear", "auto"]),
            "speed" => some(&["1", "2", "5"]),
            "face" => some(&["smile", "anger", "surprise", "fear", "sadness", "say", "rest"]),
            "pos" | "fps" | "depth" | "cores" => some(&["on", "off"]),
            "sound" => ["see", "clap", "beat", "ear", "room", "off"].iter().map(|w| w.to_string()).chain(["new", "old"].iter().flat_map(|how| std::iter::once(how.to_string()).chain(SOUNDS.iter().map(move |(names, _)| format!("{how} {}", names[0]))))).collect(),
            "tp" => self.marks_here().chain(self.here.places.keys()).cloned().collect(),
            "unmark" => self.marks_here().cloned().collect(),
            "travel" => self.areas.keys().cloned().collect(),
            "bring" => some(&self.here.things),
            _ => vec![],
        }
    }

    /// What the line could become: whole lines, best first.
    pub fn endings(&self, text: &str) -> Vec<String> {
        let text = text.trim_start();
        let (slash, text) = text.strip_prefix('/').map_or(("", text), |rest| ("/", rest));
        let Some((name, rest)) = text.split_once(char::is_whitespace) else {
            let start = text.to_lowercase();
            return COMMANDS.iter().filter(|c| c.name.starts_with(&start)).map(|c| format!("{slash}{}", c.name)).collect();
        };
        // Some names have more than one word.
        let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let offers = find(name).map(|c| self.offers(c.name)).unwrap_or_default();
        offers.into_iter().filter(|o| o.to_lowercase().starts_with(&rest)).map(|o| format!("{slash}{name} {o}")).collect()
    }
}

fn help(about: Option<&str>) -> Said {
    let Some(name) = about else {
        let wide = COMMANDS.iter().map(|c| how(c).chars().count()).max().unwrap_or(0) + 2;
        return Ok(COMMANDS.iter().map(|c| format!("{:wide$}{}", how(c), c.does)).collect::<Vec<_>>().join("\n"));
    };
    let c = find(name).ok_or_else(|| format!("There is no command called {name}."))?;
    let mut text = format!("{}\n  {}", how(c), c.does);
    if !c.more.is_empty() {
        text += &format!("\n  {}", c.more);
    }
    if !c.also.is_empty() {
        text += &format!("\n  also: {}", c.also.join(", "));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Held;

    struct World {
        here: Here,
        kept: Kept,
        marks: Marks,
        pace: f32,
        areas: BTreeMap<String, String>,
    }

    impl World {
        fn new() -> Self {
            let dock = Spot { pos: [-2.0, 2.8, -13.5], target: [0.0, 4.0, 6.0], flying: false };
            let here = Here {
                area: "cove".into(),
                pos: [1.0, 3.7, 2.0],
                target: [13.0, 3.7, 2.0],
                feet: 2.0,
                mode: "Walk",
                places: [("dock".into(), dock.clone()), ("light room".into(), dock)].into(),
                things: vec!["lantern", "glass float"],
                known: true,
                ..Default::default()
            };
            Self { here, kept: Kept::default(), marks: Marks::new(), pace: 1.0, areas: [("cove".into(), "Cove".into())].into() }
        }

        fn desk(&mut self) -> Desk<'_> {
            Desk { here: &self.here, kept: &mut self.kept, marks: &mut self.marks, pace: &mut self.pace, areas: &self.areas, game: vec![], does: vec![] }
        }

        fn ask(&mut self, text: &str) -> (Said, Vec<String>, Vec<Does>) {
            let mut desk = self.desk();
            let said = desk.run(text);
            (said, desk.game.iter().map(|m| format!("{m:?}")).collect(), desk.does)
        }
    }

    #[test]
    fn hours_as_people_say_them() {
        for (text, hour) in [("7", 7.0), ("7:30", 7.5), ("7pm", 19.0), ("12am", 0.0), ("12pm", 12.0), ("noon", 12.0), ("+2", 1.0), ("-1h", 22.0), ("24", 0.0), ("6.5", 6.5)] {
            assert_eq!(read_hour(text, 23.0), Some(hour), "{text}");
        }
        for text in ["25", "7:5", "7:75", "13pm", "soon", "", "-", "inf", "nan", ":30"] {
            assert_eq!(read_hour(text, 23.0), None, "{text}");
        }
    }

    #[test]
    fn every_command_in_the_list_is_known_to_run() {
        for command in &COMMANDS {
            let (said, ..) = World::new().ask(command.name);
            assert!(!said.is_err_and(|e| e.contains("not ready") || e.contains("no command")), "{}", command.name);
        }
        assert!(World::new().ask("dance").0.unwrap_err().contains("no command called dance"));
        assert_eq!(World::new().ask("help").0.unwrap().lines().count(), COMMANDS.len());
    }

    #[test]
    fn new_sounds_and_old_ones() {
        let mut world = World::new();
        assert_eq!(world.ask("sound old fire").1, [r#"Switch { names: ["nature_fire"], on: false }"#]);
        assert_eq!(world.ask("sound new waterfall").0.unwrap(), "waterfall: the new sound.");
        assert_eq!(world.ask("sound new").1[0].matches('"').count(), 2 * SOUNDS.len());
        assert_eq!(world.ask("sound see step").1, [r#"Sound(See { only: Some("step") })"#]);
        assert_eq!(world.ask("sound see").1, ["Sound(Sight { slow: 10.0 })"]);
        assert_eq!(world.ask("sound see 1").1, ["Sound(Sight { slow: 1.0 })"]);
        assert_eq!(world.ask("sound see rays").1, ["Sound(See { only: None })"]);
        assert_eq!(world.ask("sound off").1, ["Sound(Off)"]);
        assert_eq!(world.ask("sound room").1.len(), 2);
        assert!(world.ask("sound new dog").0.is_err() && world.ask("sound").0.is_err());
        assert!(world.desk().endings("sound old f").contains(&"sound old fire".to_string()));
    }

    #[test]
    fn going_places() {
        let mut world = World::new();
        let (said, sent, _) = world.ask("tp dock");
        assert_eq!(said.unwrap(), "At dock.");
        assert_eq!(sent, ["Teleport { pos: [-2.0, 2.8, -13.5], target: [0.0, 4.0, 6.0], walk: true }"]);
        for name in ["smithy", "falls"] {
            world.here.places.insert(name.into(), Spot { pos: [9.0; 3], target: [8.0; 3], flying: false });
        }
        assert!(world.ask("tp forge").0.is_ok() && world.ask("tp waterfall north").0.is_ok() && world.ask("tp laboratory").0.is_err());
        assert!(world.ask("/go light room north").1[0].contains("target: [10.0, 2.8, -13.5]"));
        assert_eq!(world.ask("tp ~ ~-10").1, ["Stand { x: 1.0, z: -8.0, look: None }"]);
        assert_eq!(world.ask("tp 5, 10, 5").1, ["Teleport { pos: [5.0, 11.7, 5.0], target: [17.0, 11.7, 5.0], walk: true }"]);
        for wrong in ["tp nowhere", "tp 1", "tp 1 2 3 4", "tp 1 x", "tp inf 2"] {
            let (said, sent, _) = world.ask(wrong);
            assert!(said.is_err() && sent.is_empty(), "{wrong}");
        }
        world.here.known = false;
        assert!(world.ask("tp dock").0.is_err());
    }

    #[test]
    fn marks_are_kept_and_forgotten() {
        let mut world = World::new();
        assert!(world.ask("mark dock").0.is_err() && world.ask("mark north").0.is_err() && world.ask("mark 1st").0.is_err());
        assert_eq!(world.ask("mark My Rock").2, [Does::KeepMarks]);
        assert_eq!(world.ask("tp my rock").0.unwrap(), "At my rock.");
        assert_eq!(world.desk().endings("tp m"), ["tp my rock"]);
        world.ask("unmark my rock").0.unwrap();
        assert!(world.ask("tp my rock").0.is_err());
    }

    #[test]
    fn marks_of_the_cove_are_there_on_the_island_and_the_other_way_round() {
        let mut world = World::new();
        world.ask("mark my rock").0.unwrap();
        world.here.held = Some(Held::new("cove", 60.0));
        world.here.area = "island".into();
        assert_eq!(world.ask("tp my rock").0.unwrap(), "At my rock.");
        world.ask("mark new step").0.unwrap();
        world.here.pos = [150.0, 9.0, 0.0];
        world.ask("mark hill").0.unwrap();
        // The same name again moves it, and does not leave a second one behind.
        world.ask("mark my rock").0.unwrap();
        assert_eq!(world.desk().marks_here().filter(|m| *m == "my rock").count(), 1);
        (world.here.held, world.here.area) = (None, "cove".into());
        assert!(world.ask("tp new step").0.is_ok() && world.ask("tp hill").0.is_err());
    }

    #[test]
    fn settings_have_ends() {
        let mut world = World::new();
        assert!(world.ask("fov 200").0.is_err() && world.ask("speed nan").0.is_err());
        world.ask("fov 70").0.unwrap();
        assert_eq!((world.kept.fov, world.ask("fov").0.unwrap()), (70.0, "Field of view is 70°.".into()));
        world.ask("time stop").0.unwrap();
        assert_eq!(world.kept.minutes, 0.0);
        // It goes on as fast as it went.
        world.ask("time go").0.unwrap();
        assert_eq!(world.kept.minutes, 48.0);
        assert_eq!(world.ask("night").0.unwrap(), "It is night 1.");
        assert_eq!(world.ask("night 10").1, ["Clock { hour: None, minutes: None, day: Some(9) }"]);
    }

    #[test]
    fn words_for_people_stay_as_typed() {
        let mut world = World::new();
        assert_eq!(world.ask("note This Step is high").2, [Does::Note("This Step is high".into())]);
        assert_eq!(world.ask("claude Hello").2, [Does::Claude("Hello".into())]);
        assert_eq!(world.ask("bring a glass").1, ["Bring { what: \"glass float\" }"]);
        assert_eq!(world.desk().endings("/no"), ["/note", "/notes"]);
    }
}
