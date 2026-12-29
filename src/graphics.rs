//! What the picture may cost: every value in one place, which the world reads and the page "graphics"
//! in the menu shows. Another value is a field, a line in `values`, one in `at` and one in `CHOICES`.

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

    /// Sharpness, details, shadows; nothing for `Custom`, which is whatever was chosen.
    fn values(self) -> Option<[f32; 3]> {
        Some(match self {
            Self::Automatic => [0.0, 0.0, 0.0],
            Self::Low => [0.75, 1.0, 45.0],
            Self::Medium => [1.0, 1.0, 45.0],
            Self::High => [1.25, 2.0, 240.0],
            Self::Ultra => [1.5, 4.0, 400.0],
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
    /// Pictures a second at most; 0 is no limit, 1 as many as the screen shows. No part of a level.
    pub frames: f32,
    /// Whether each picture waits for the screen. No part of a level either.
    pub sync: bool,
}

/// With fewer pictures a second than this one sees that it does not keep up.
const SMOOTH: f32 = 55.0;

impl Default for Graphics {
    fn default() -> Self {
        Self { level: Level::Automatic, sharp: 0.0, far: 0.0, shadows: 0.0, frames: 0.0, sync: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Sharp,
    Far,
    Shadows,
    Frames,
    Sync,
}

pub struct Choice {
    pub what: What,
    pub name: &'static str,
    pub costs: &'static str,
    pub steps: &'static [(f32, &'static str)],
}

pub const CHOICES: [Choice; 5] = [
    Choice {
        what: What::Sharp,
        name: "Sharpness",
        costs: "Costs the most. Fine leaves and grass flicker less",
        steps: &[(0.0, "by itself"), (0.75, "75%, coarse"), (0.85, "85%, faster"), (1.0, "100%, as the screen"), (1.25, "125%"), (1.5, "150%"), (1.75, "175%"), (2.0, "200%")],
    },
    Choice {
        what: What::Far,
        name: "Details Seen From",
        costs: "Costs a good deal in the woods and on the hill",
        steps: &[(0.0, "by itself"), (1.0, "near by"), (1.5, "1.5 times as far"), (2.0, "2 times as far"), (2.5, "2.5 times as far"), (3.0, "3 times as far"), (4.0, "4 times as far")],
    },
    Choice {
        what: What::Shadows,
        name: "Shadows Reach",
        costs: "Costs some. Trees far off stand in their own shade",
        steps: &[(0.0, "by itself"), (45.0, "45 m"), (120.0, "120 m"), (240.0, "240 m"), (400.0, "400 m")],
    },
    Choice {
        what: What::Frames,
        name: "Frames a Second",
        costs: "Costs nothing. Fewer keep the computer cool and quiet",
        steps: &[(0.0, "no limit"), (1.0, "as the screen"), (60.0, "60 at most"), (120.0, "120 at most"), (144.0, "144 at most"), (240.0, "240 at most")],
    },
    Choice {
        what: What::Sync,
        name: "Wait for the Screen",
        costs: "Off, it answers a little quicker, but the picture can tear",
        steps: &[(1.0, "[x] on"), (0.0, "[ ] off")],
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
            What::Frames => &mut self.frames,
            What::Sync => {
                self.sync = to.map_or(self.sync, |to| to > 0.0);
                return f32::from(self.sync);
            }
        };
        *place = to.unwrap_or(*place);
        *place
    }

    pub fn get(mut self, what: What) -> f32 {
        self.at(what, None)
    }

    pub fn choose(&mut self, level: Level) {
        self.level = level;
        if let Some([sharp, far, shadows]) = level.values() {
            (self.sharp, self.far, self.shadows) = (sharp, far, shadows);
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
        g.step(&CHOICES[3], true);
        g.step(&CHOICES[4], true);
        assert_eq!((g.level, g.frames, g.sync), (Level::High, 1.0, false), "neither belongs to a level");
        g.step(&CHOICES[1], true);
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
