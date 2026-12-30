//! What the picture may cost: every value in one place, which the world reads and the page "graphics"
//! in the menu shows. Another value is a field, a line in `values`, one in `at` and one in `CHOICES`.
//!
//! The world reads `Res<Graphics>`: `smoothing()`, `shadow_quality()`, `plants()`, `water()`. As long as a line of
//! `CHOICES` is not `ready` the page leaves it out and these say what has always been, whatever the save says; who
//! fills one sets `ready` in the same commit. The middle one is the world as it was before there was a choice.
//! For pictures and measuring, `MINDTIDE_SMOOTHING="over time"`, `MINDTIDE_SHADOW_QUALITY=low`, `MINDTIDE_PLANTS=thin`
//! and `MINDTIDE_WATER=full` set one of them, over whatever `MINDTIDE_LEVEL` says.

use bevy::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

/// All of it at once. `Automatic` measures and chooses by itself, see `finer.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Low,
    Medium,
    High,
    Ultra,
    Custom,
    /// Also for a word that an older game does not know.
    #[default]
    #[serde(other)]
    Automatic,
}

impl Level {
    pub const ALL: [Self; 6] = [Self::Automatic, Self::Low, Self::Medium, Self::High, Self::Ultra, Self::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Ultra => "Ultra",
            Self::Custom => "Custom",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Automatic => "Measures how fast this computer is, and takes what it can do",
            Self::Low => "For a slow computer",
            Self::Medium => "Runs well on most",
            Self::High => "For a fast graphics card",
            Self::Ultra => "All there is. Only for the fastest",
            Self::Custom => "As chosen below",
        }
    }

    /// The next one down, for a computer that cannot keep up with this one.
    fn easier(self) -> Option<Self> {
        match self {
            Self::Ultra => Some(Self::High),
            Self::High => Some(Self::Medium),
            Self::Medium => Some(Self::Low),
            _ => None,
        }
    }

    /// Sharpness, details, shadows; then smoothing, shadow quality, plants and water; nothing for `Custom`, which is whatever was chosen.
    fn values(self) -> Option<[f32; 7]> {
        Some(match self {
            Self::Automatic => [0.0; 7],
            Self::Low => [0.75, 1.0, 45.0, 2.0, 1.0, 1.0, 1.0],
            Self::Medium => [1.0, 1.0, 45.0, 2.0, 2.0, 2.0, 2.0],
            Self::High => [1.25, 2.0, 240.0, 3.0, 3.0, 3.0, 3.0],
            Self::Ultra => [1.5, 4.0, 400.0, 3.0, 3.0, 3.0, 3.0],
            Self::Custom => return None,
        })
    }
}

/// 0 is "by itself" wherever there is such a thing.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub level: Level,
    /// So many times as many points each way as the window has.
    pub sharp: f32,
    /// So many times as far as usual details are seen.
    pub far: f32,
    /// How far off things throw shadows, in metres.
    pub shadows: f32,
    /// These four go in three steps, 1 to 3.
    pub smooth: f32,
    pub shade: f32,
    pub plants: f32,
    pub water: f32,
    /// Pictures a second at most; 0 is no limit, 1 as many as the screen shows. No part of a level.
    pub frames: f32,
    /// Whether each picture waits for the screen. No part of a level either.
    pub sync: bool,
}

/// With fewer pictures a second than this one sees that it does not keep up.
const SMOOTH: f32 = 55.0;

impl Default for Graphics {
    fn default() -> Self {
        Self { level: Level::Automatic, sharp: 0.0, far: 0.0, shadows: 0.0, smooth: 0.0, shade: 0.0, plants: 0.0, water: 0.0, frames: 0.0, sync: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Sharp,
    Far,
    Shadows,
    Smooth,
    Shade,
    Plants,
    Water,
    Frames,
    Sync,
}

/// How the steps in edges are smoothed away.
#[allow(dead_code)] // until the lines are filled
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Smoothing {
    Off,
    /// Within one picture: FXAA.
    Simple,
    /// With the pictures before.
    OverTime,
}

#[allow(dead_code)] // until the lines are filled
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Much {
    Less,
    Usual,
    More,
}

pub struct Choice {
    pub what: What,
    pub name: &'static str,
    pub costs: &'static str,
    pub steps: &'static [(f32, &'static str)],
    /// Whether it does anything yet; until then the page leaves it out.
    pub ready: bool,
}

pub const CHOICES: [Choice; 9] = [
    Choice {
        what: What::Sharp,
        name: "Sharpness",
        costs: "Costs the most. Fine leaves and grass flicker less",
        steps: &[(0.0, "by itself"), (0.75, "75%, coarse"), (0.85, "85%, faster"), (1.0, "100%, as the screen"), (1.25, "125%"), (1.5, "150%"), (1.75, "175%"), (2.0, "200%")],
        ready: true,
    },
    Choice {
        what: What::Smooth,
        name: "Smoothing",
        costs: "Smooths the steps in edges. Over time also calms leaves and grass",
        steps: &[(0.0, "by itself"), (1.0, "off"), (2.0, "simple"), (3.0, "over time")],
        ready: false,
    },
    Choice {
        what: What::Far,
        name: "Details Seen From",
        costs: "Costs a good deal in the woods and on the hill",
        steps: &[(0.0, "by itself"), (1.0, "near by"), (1.5, "1.5 times as far"), (2.0, "2 times as far"), (2.5, "2.5 times as far"), (3.0, "3 times as far"), (4.0, "4 times as far")],
        ready: true,
    },
    Choice {
        what: What::Shadows,
        name: "Shadows Reach",
        costs: "Costs some. Trees far off stand in their own shade",
        steps: &[(0.0, "by itself"), (45.0, "45 m"), (120.0, "120 m"), (240.0, "240 m"), (400.0, "400 m")],
        ready: true,
    },
    Choice {
        what: What::Shade,
        name: "Shadow Quality",
        costs: "Costs some, most of all at night where many lamps burn",
        steps: &[(0.0, "by itself"), (1.0, "low"), (2.0, "medium"), (3.0, "high")],
        ready: false,
    },
    Choice {
        what: What::Plants,
        name: "Grass and Plants",
        costs: "Costs a good deal in the meadow and on the beach",
        steps: &[(0.0, "by itself"), (1.0, "thin"), (2.0, "normal"), (3.0, "thick")],
        ready: true,
    },
    Choice {
        what: What::Water,
        name: "Water",
        costs: "Costs most at the stream and the shore",
        steps: &[(0.0, "by itself"), (1.0, "simple"), (2.0, "normal"), (3.0, "full")],
        ready: false,
    },
    Choice {
        what: What::Frames,
        name: "Frames a Second",
        costs: "Costs nothing. Fewer keep the computer cool and quiet",
        steps: &[(0.0, "no limit"), (1.0, "as the screen"), (60.0, "60 at most"), (120.0, "120 at most"), (144.0, "144 at most"), (240.0, "240 at most")],
        ready: true,
    },
    Choice {
        what: What::Sync,
        name: "Wait for the Screen",
        costs: "Off, it answers a little quicker, but the picture can tear",
        steps: &[(1.0, "[x] on"), (0.0, "[ ] off")],
        ready: true,
    },
];

impl Graphics {
    /// What the page says of the level. By what was measured, for a name says little: an older fast card
    /// draws "High" on a small screen and not on a large one.
    pub fn about(self, pace: f32) -> String {
        match self.level.easier() {
            Some(easier) if pace > 1.0 && pace < SMOOTH => {
                format!("{:.0} pictures a second here: {} would run smoother", pace, easier.name())
            }
            _ => self.level.about().into(),
        }
    }

    #[cfg(test)]
    pub fn of(level: Level) -> Self {
        let mut new = Self::default();
        new.choose(level);
        new
    }

    pub fn at(&mut self, what: What, to: Option<f32>) -> f32 {
        let place = match what {
            What::Sharp => &mut self.sharp,
            What::Far => &mut self.far,
            What::Shadows => &mut self.shadows,
            What::Smooth => &mut self.smooth,
            What::Shade => &mut self.shade,
            What::Plants => &mut self.plants,
            What::Water => &mut self.water,
            What::Frames => &mut self.frames,
            What::Sync => {
                self.sync = to.map_or(self.sync, |to| to > 0.0);
                return f32::from(self.sync);
            }
        };
        *place = to.unwrap_or(*place);
        *place
    }

    /// A step by the word that stands on the page.
    pub fn name(&mut self, what: What, word: &str) {
        match step_named(what, word) {
            Some(step) => _ = self.at(what, Some(step)),
            None => warn!("there is no step \"{word}\" on that line of the page graphics"),
        }
    }

    pub fn get(mut self, what: What) -> f32 {
        self.at(what, None)
    }

    /// What the world is to do about one in three steps. "By itself" is as usual, and so is all that is not ready.
    #[allow(dead_code)] // until its line is filled
    fn much(self, what: What) -> Much {
        let ready = CHOICES.iter().any(|c| c.what == what && c.ready);
        match self.get(what) {
            1.0 if ready => Much::Less,
            3.0 if ready => Much::More,
            _ => Much::Usual,
        }
    }

    #[allow(dead_code)] // until its line is filled
    pub fn smoothing(self) -> Smoothing {
        match self.much(What::Smooth) {
            Much::Less => Smoothing::Off,
            Much::Usual => Smoothing::Simple,
            Much::More => Smoothing::OverTime,
        }
    }

    #[allow(dead_code)] // until its line is filled
    pub fn shadow_quality(self) -> Much {
        self.much(What::Shade)
    }

    #[allow(dead_code)] // until its line is filled
    pub fn plants(self) -> Much {
        self.much(What::Plants)
    }

    #[allow(dead_code)] // until its line is filled
    pub fn water(self) -> Much {
        self.much(What::Water)
    }

    pub fn choose(&mut self, level: Level) {
        self.level = level;
        if let Some([sharp, far, shadows, smooth, shade, plants, water]) = level.values() {
            (self.sharp, self.far, self.shadows) = (sharp, far, shadows);
            (self.smooth, self.shade, self.plants, self.water) = (smooth, shade, plants, water);
        }
    }

    /// The next level, round and round.
    pub fn turn(&mut self, on: bool) {
        self.choose(next(&Level::ALL, |l| *l == self.level, on));
    }

    /// The next step of one of them.
    pub fn step(&mut self, choice: &Choice, on: bool) {
        let now = self.get(choice.what);
        self.set(choice, next(choice.steps, |s| s.0 == now, on).0);
    }

    /// This one of its steps.
    pub fn put(&mut self, choice: &Choice, step: usize) {
        if let Some(step) = choice.steps.get(step) {
            self.set(choice, step.0);
        }
    }

    /// What belongs to a level is then no longer that level.
    fn set(&mut self, choice: &Choice, to: f32) {
        self.at(choice.what, Some(to));
        if !matches!(choice.what, What::Frames | What::Sync) {
            self.level = Level::Custom;
        }
    }

    pub fn words(self, choice: &Choice) -> String {
        let now = self.get(choice.what);
        choice.steps.iter().find(|s| s.0 == now).map_or_else(|| format!("{now}"), |s| s.1.to_string())
    }

    /// Nothing the game could not live with, whoever wrote the file; and a level is what it is today.
    pub fn within(mut self) -> Self {
        for choice in &CHOICES {
            let now = self.get(choice.what);
            let near = choice.steps.iter().map(|s| s.0).min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs())).unwrap_or(0.0);
            self.at(choice.what, Some(near));
        }
        self.choose(self.level);
        self
    }

    /// Pictures a second at most, on a screen that shows so many.
    pub fn limit(self, screen: f32) -> Option<f32> {
        match self.frames {
            f if f <= 0.0 => None,
            f if f <= 1.0 => Some(screen),
            f => Some(f),
        }
    }
}

/// `MINDTIDE_LEVEL=low` (or medium, high, ultra) for pictures and for measuring, where the player's settings are left alone.
pub fn asked() -> Option<Graphics> {
    named(&std::env::var("MINDTIDE_LEVEL").ok()?)
}

/// Where the world begins, before the player's settings are there or where they are left alone: the level that was
/// asked for from outside, and single lines over it.
pub fn at_first() -> Graphics {
    let mut graphics = asked().unwrap_or_default();
    for (name, what) in [("MINDTIDE_SMOOTHING", What::Smooth), ("MINDTIDE_SHADOW_QUALITY", What::Shade), ("MINDTIDE_PLANTS", What::Plants), ("MINDTIDE_WATER", What::Water)] {
        if let Ok(word) = std::env::var(name) {
            graphics.name(what, &word);
        }
    }
    graphics
}

fn step_named(what: What, word: &str) -> Option<f32> {
    let choice = CHOICES.iter().find(|c| c.what == what)?;
    choice.steps.iter().find(|s| s.1.eq_ignore_ascii_case(word)).map(|s| s.0)
}

fn named(word: &str) -> Option<Graphics> {
    let level = Level::ALL.into_iter().find(|l| l.name().eq_ignore_ascii_case(word)).filter(|l| l.values().is_some_and(|v| v[0] > 0.0))?;
    let mut graphics = Graphics::default();
    graphics.choose(level);
    Some(graphics)
}

fn next<T: Copy>(all: &[T], here: impl Fn(&T) -> bool, on: bool) -> T {
    let at = all.iter().position(here).unwrap_or(0);
    all[(at + if on { 1 } else { all.len() - 1 }) % all.len()]
}

/// A value that makes no sense costs only itself, not all that was kept.
pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Graphics, D::Error> {
    let said = serde_json::Value::deserialize(from)?;
    let mut all = serde_json::to_value(Graphics::default()).unwrap_or_default();
    if let (Some(all), Some(said)) = (all.as_object_mut(), said.as_object()) {
        for (name, value) in said {
            if let Some(old) = all.get_mut(name).filter(|old| std::mem::discriminant(*old) == std::mem::discriminant(value)) {
                *old = value.clone();
            }
        }
    }
    Ok(serde_json::from_value::<Graphics>(all).unwrap_or_default().within())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(what: What) -> &'static Choice {
        CHOICES.iter().find(|c| c.what == what).unwrap()
    }

    const NEW: [What; 4] = [What::Smooth, What::Shade, What::Plants, What::Water];

    #[test]
    fn medium_and_by_itself_are_the_world_as_it_was() {
        for g in [Graphics::default(), Graphics::of(Level::Medium)] {
            assert_eq!(g.smoothing(), Smoothing::Simple);
            assert_eq!((g.shadow_quality(), g.plants(), g.water()), (Much::Usual, Much::Usual, Much::Usual));
        }
    }

    #[test]
    fn a_line_that_is_not_ready_changes_nothing() {
        for what in NEW {
            for (step, much) in [(1.0, Much::Less), (2.0, Much::Usual), (3.0, Much::More)] {
                let mut g = Graphics::default();
                g.at(what, Some(step));
                assert_eq!(g.much(what), if line(what).ready { much } else { Much::Usual }, "{what:?}");
            }
        }
    }

    #[test]
    fn an_old_save_is_still_read() {
        let old = |text: &str| read(&mut serde_json::Deserializer::from_str(text)).unwrap();
        let own = old(r#"{"level":"custom","sharp":1.25,"far":3.0,"shadows":120.0,"frames":60.0,"sync":false}"#);
        assert_eq!(own, Graphics { level: Level::Custom, sharp: 1.25, far: 3.0, shadows: 120.0, frames: 60.0, sync: false, ..default() });
        assert_eq!(old(r#"{"level":"high","sharp":1.25,"far":2.0,"shadows":240.0}"#), Graphics::of(Level::High));
        // One from today comes back as it was, and nonsense costs only itself.
        let mut new = own;
        NEW.into_iter().zip([3.0, 1.0, 1.0, 3.0]).for_each(|(what, step)| new.set(line(what), step));
        assert_eq!(old(&serde_json::to_string(&new).unwrap()), new);
        assert_eq!(old(r#"{"level":"custom","water":"wet","plants":7.0}"#), Graphics { level: Level::Custom, plants: 3.0, ..default() });
    }

    #[test]
    fn a_step_is_asked_for_by_name() {
        assert_eq!((step_named(What::Smooth, "Over Time"), step_named(What::Plants, "thin"), step_named(What::Water, "deep")), (Some(3.0), Some(1.0), None));
    }

    #[test]
    fn it_names_an_easier_level_only_when_this_one_is_too_much() {
        let high = Graphics::of(Level::High);
        assert!(high.about(41.0).contains("Medium"));
        assert_eq!(high.about(60.0), Level::High.about());
        assert_eq!(high.about(0.0), Level::High.about(), "nothing measured yet");
        assert_eq!(Graphics::of(Level::Low).about(20.0), Level::Low.about(), "there is nothing easier");
        assert!(Graphics { frames: 1.0, ..high }.about(41.0).contains("Medium"), "as many as the screen shows");
    }

    #[test]
    fn every_level_stands_on_the_steps_that_can_be_chosen() {
        for level in Level::ALL {
            let g = Graphics::of(level);
            assert_eq!(g.within(), g, "{level:?}");
            for choice in &CHOICES {
                assert!(choice.steps.iter().any(|s| s.0 == g.get(choice.what)), "{level:?} {}", choice.name);
            }
        }
    }

    #[test]
    fn one_changed_by_hand_makes_it_custom_and_a_level_takes_all_back() {
        let mut g = Graphics::of(Level::High);
        g.step(line(What::Frames), true);
        g.step(line(What::Sync), true);
        assert_eq!((g.level, g.frames, g.sync), (Level::High, 1.0, false), "neither belongs to a level");
        g.step(line(What::Far), true);
        assert_eq!((g.level, g.far, g.sharp), (Level::Custom, 2.5, 1.25));
        g.choose(Level::Medium);
        assert_eq!((g.far, g.frames, g.sync), (1.0, 1.0, false));
        g.turn(false);
        assert_eq!(g.level, Level::Low);
        for choice in &CHOICES {
            let mut round = g;
            choice.steps.iter().for_each(|_| round.step(choice, true));
            assert_eq!(round.get(choice.what), g.get(choice.what), "{} comes round", choice.name);
        }
    }

    #[test]
    fn a_level_is_asked_for_by_name() {
        assert_eq!((named("low"), named("Ultra")), (Some(Graphics::of(Level::Low)), Some(Graphics::of(Level::Ultra))));
        assert_eq!((named("automatic"), named("custom"), named("best")), (None, None, None));
    }

    #[test]
    fn the_limit() {
        let g = |frames| Graphics { frames, ..default() };
        assert_eq!((g(0.0).limit(240.0), g(1.0).limit(240.0), g(60.0).limit(240.0)), (None, Some(240.0), Some(60.0)));
    }
}
