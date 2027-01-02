//! Numbers somebody moves while playing: what differs from how it was built, what it was before, what was asked for from outside and
//! what whoever builds the world has been told. How one moves (`player/movement.rs`) and how the ships go (`world/ships.rs`) are each
//! such a set; the pages for them are in `ui/desktop/movement.rs` and `ui/desktop/ships.rs`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::marker::PhantomData;

/// Name of a number, and what it is set to.
pub type Set = BTreeMap<String, f32>;

/// One number as its page has it.
pub struct Line {
    pub part: usize,
    pub name: &'static str,
    /// In plain words, and a sentence more.
    pub title: &'static str,
    pub what: &'static str,
    pub unit: &'static str,
    pub step: f32,
    /// More of what the title says is less of the number: the bar runs the other way.
    pub turned: bool,
}

pub const fn line(part: usize, name: &'static str, title: &'static str, unit: &'static str, step: f32, what: &'static str) -> Line {
    Line { part, name, title, what, unit, step, turned: false }
}

pub const fn turned(line: Line) -> Line {
    Line { turned: true, ..line }
}

/// Which numbers there are.
pub trait Numbers: Clone + Debug + PartialEq + Default + Send + Sync + 'static {
    /// The least and the most of one; nothing if there is no such number.
    fn limits(name: &str) -> Option<(f32, f32)>;
    /// How it was built, as long as no file has said otherwise.
    fn usual(name: &str) -> Option<f32>;
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, bound = "")]
pub struct Tries<N: Numbers> {
    /// What differs from how it was built. Nothing in it: as built.
    pub moved: Set,
    /// The other one of the two that are compared.
    pub before: Set,
    /// What was last asked for from outside. Only what is new there counts, or it would undo what the player has done since.
    pub outside: Set,
    /// What whoever builds the world was last told, so that a game left right after a change tells it the next time.
    pub told: Set,
    /// As a file has it, where there is one.
    #[serde(skip)]
    pub built: Set,
    /// When something was last moved, in seconds.
    #[serde(skip)]
    last: Option<f32>,
    #[serde(skip)]
    of: PhantomData<N>,
}

impl<N: Numbers> Tries<N> {
    pub fn get(&self, name: &str) -> f32 {
        self.moved.get(name).copied().unwrap_or_else(|| self.as_built(name))
    }

    pub fn as_built(&self, name: &str) -> f32 {
        self.built.get(name).copied().or_else(|| N::usual(name)).unwrap_or(0.0)
    }

    /// Moved by somebody at the page. A while after the last time it is a new try: what was until then is kept to compare with.
    pub fn put(&mut self, name: &str, to: f32, now: f32) {
        const NEW_TRY: f32 = 30.0;
        if self.last.is_none_or(|last| now - last > NEW_TRY) {
            self.before = self.moved.clone();
        }
        self.last = Some(now);
        self.set(name, to);
    }

    /// Within its limits; what comes out as built is no longer moved.
    fn set(&mut self, name: &str, to: f32) {
        let Some((least, most)) = N::limits(name).filter(|_| to.is_finite()) else { return };
        let to = to.clamp(least, most);
        if (to - self.as_built(name)).abs() < 1e-4 {
            self.moved.remove(name);
        } else {
            self.moved.insert(name.into(), to);
        }
    }

    /// A whole set at once; what was is the other one.
    pub fn take(&mut self, set: &Set) {
        let was = std::mem::take(&mut self.moved);
        for (name, to) in set {
            self.set(name, *to);
        }
        if self.moved != was {
            self.before = was;
        }
        self.last = None;
    }

    /// From one of the two to the other.
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.moved, &mut self.before);
        self.last = None;
    }

    /// Asked for from outside. True if that changed anything here.
    pub fn told(&mut self, outside: &Set) -> bool {
        let old = std::mem::replace(&mut self.outside, outside.clone());
        let in_step = self.told == self.moved;
        let fresh: Vec<(String, Option<f32>)> = outside
            .iter()
            .filter(|(name, to)| old.get(*name) != Some(to))
            .map(|(name, to)| (name.clone(), Some(*to)))
            // Taken back there: as built again, unless the player has moved it since.
            .chain(old.iter().filter(|(name, to)| !outside.contains_key(*name) && self.moved.get(*name) == Some(to)).map(|(name, _)| (name.clone(), None)))
            .collect();
        let was = self.moved.clone();
        for (name, to) in fresh {
            match to {
                Some(to) => self.set(&name, to),
                None => _ = self.moved.remove(&name),
            }
        }
        if self.moved == was {
            return false;
        }
        // Whoever asked for it there need not be told of it.
        if in_step {
            self.told = self.moved.clone();
        }
        (self.before, self.last) = (was, None);
        true
    }

    /// Whoever wrote the file: only what there is, within its limits.
    pub fn sane(mut self) -> Self {
        for set in [&mut self.moved, &mut self.before, &mut self.outside, &mut self.told] {
            set.retain(|name, to| {
                let Some((least, most)) = N::limits(name).filter(|_| to.is_finite()) else { return false };
                *to = to.clamp(least, most);
                true
            });
        }
        self
    }
}
