//! The numbers of `assets/recipes/moves.json`, moved while one plays: what the player has set lies over the file, in the middle of a
//! run. The page for it is `ui/desktop/movement.rs`; the limits are those of the recipe. Switch `movement_page`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use super::moves::MovesRecipe;
use crate::area::CurrentArea;
use crate::recipes::{self, Recipe};
use crate::switches::Switches;

/// Name in the file, and what it is set to.
pub type Set = BTreeMap<String, f32>;

/// The parts of the page; the first holds what matters most.
pub const PARTS: [&str; 7] = ["Most Important", "Run", "Jump", "Slide", "Wall", "Ledges", "Ladder, Rope and Zip Line"];

/// One number as the page has it.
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

const fn line(part: usize, name: &'static str, title: &'static str, unit: &'static str, step: f32, what: &'static str) -> Line {
    Line { part, name, title, what, unit, step, turned: false }
}

const fn turned(line: Line) -> Line {
    Line { turned: true, ..line }
}

pub static LINES: [Line; 50] = [
    line(0, "run", "How Fast You Run", "m/s", 0.1, "Running, with Shift held."),
    line(0, "jump", "How High You Jump", "m/s", 0.1, "How fast you leave the ground. On the line stands how high that takes you and for how long."),
    line(0, "gravity", "How Hard You Are Pulled", "m/s²", 0.25, "More makes every jump lower, shorter and heavier. Less floats."),
    turned(line(0, "slide_drag", "How Long a Slide Lasts", "m/s²", 0.1, "To the right is longer. The number is the speed a slide loses each second on the level. On the line stands how far and how long one goes from a full run.")),
    line(0, "slide_push", "How Hard a Slide Starts", "m/s", 0.1, "The speed you get on top as the slide begins."),
    line(0, "steers", "Steering in the Air", "m/s²", 0.5, "How quickly you can change your way while you are off the ground."),
    line(1, "walk", "Walking", "m/s", 0.1, "How fast you go without Shift."),
    line(1, "crouched", "Crouching", "m/s", 0.1, "How fast you go crouched."),
    line(1, "grips", "Starting and Stopping", "m/s²", 1.0, "On the ground. Less feels like ice, more is at once."),
    line(1, "fades", "Extra Speed Goes", "m/s²", 0.25, "How fast you lose what is over your running speed once you are back on your feet. Less keeps it longer."),
    line(1, "most", "Top Speed", "m/s", 0.5, "No slide, jump or wall on the level takes you past this."),
    line(2, "second", "Second Jump", "m/s", 0.1, "How fast the jump in the air takes you up."),
    line(2, "turns", "Turning in the Air", "rad/s", 0.1, "How far a runner can turn their way in the air in one second. 3.1 is half a round."),
    line(2, "hangs", "Floating at the Top", "", 0.05, "How much of the pull is left at the top of a jump. 1 is no different, 0.5 floats."),
    line(2, "hangs_under", "How Long the Top Is", "m/s", 0.1, "The top begins when you go up slower than this. It does nothing while Floating at the Top is 1."),
    line(2, "late", "Jump After the Edge", "s", 0.01, "So long after running off an edge Space still jumps."),
    line(2, "early", "Jump Before Landing", "s", 0.01, "So long before you land Space already counts."),
    line(2, "head_rounds", "Heads Slip Past Edges", "m", 0.02, "How far beside an edge your head still slips past it instead of stopping you."),
    line(3, "slide_from", "A Slide Starts From", "m/s", 0.1, "How fast you must be to slide and not only crouch."),
    line(3, "slide_to", "A Slide Ends Below", "m/s", 0.1, "Slower than this you get up, or crouch. Higher makes slides shorter."),
    line(3, "slide_push_to", "The Start Takes You Up To", "m/s", 0.1, "The push at the start of a slide stops here. It never slows you down."),
    line(3, "slide_rest", "Until the Next Full Push", "s", 0.1, "So long after a slide the next one has its whole push again."),
    line(3, "slide_most", "Fastest Slide Downhill", "m/s", 0.5, "How fast a slope can make you."),
    line(3, "slide_eases", "How Much Slopes Help", "", 0.1, "How much less a slide loses downhill. 0 is the same as on the level."),
    line(3, "slide_steer", "Steering a Slide", "rad/s", 0.1, "How far you can turn a slide in one second."),
    line(4, "wall_from", "A Wall Run Starts From", "m/s", 0.1, "How fast you must be to run along a wall."),
    line(4, "wall_speed", "Speed Along a Wall", "m/s", 0.1, "You are brought up to this. Whoever is faster stays faster."),
    line(4, "wall_time", "How Long a Wall Run Lasts", "s", 0.1, "After that you slip off."),
    line(4, "wall_fall", "Sinking Along a Wall", "m/s²", 0.1, "How quickly you slip down while you run along it."),
    line(4, "wall_off", "Jump Off a Wall, Away", "m/s", 0.1, "How hard you push off to the side."),
    line(4, "wall_up", "Jump Off a Wall, Up", "m/s", 0.1, "How hard you push off upwards."),
    line(5, "low", "Lowest Edge to Climb", "m", 0.05, "Lower than this is only a step."),
    line(5, "reach", "Highest Edge You Reach", "m", 0.05, "Above your feet, without a jump."),
    line(5, "vault", "Straight Over, Up To", "m", 0.05, "Up to this height Space takes you over or up from the ground."),
    line(5, "ahead", "How Far Ahead It Counts", "m", 0.05, "How near the edge has to be."),
    line(5, "thin", "Thin Enough to Go Over", "m", 0.05, "Something longer than this you climb on to."),
    line(5, "climb", "Time to Climb Up", "s", 0.01, "From standing or walking."),
    line(5, "climb_more", "More for Each Metre", "s", 0.01, "On top of that, for every metre of height."),
    line(5, "climb_keeps", "Speed Left on Top", "", 0.05, "1 keeps all of it, 0 stops you."),
    line(5, "climb_quick", "Time to Climb at a Run", "s", 0.01, "The same when you come running."),
    line(5, "climb_quick_keeps", "Speed Left at a Run", "", 0.05, "1 keeps all of it, 0 stops you."),
    line(5, "catch", "Time to Catch a High Edge", "s", 0.01, "An edge so high that you would hang from it, at a run."),
    line(5, "catch_keeps", "Speed Left After Catching", "", 0.05, "1 keeps all of it, 0 stops you."),
    line(5, "hands", "How Low You Hang", "m", 0.05, "From the edge down to your feet."),
    line(5, "sidles", "Sideways While Hanging", "m/s", 0.1, "How fast you go along the edge by your hands."),
    line(5, "pulls", "Time to Pull Up", "s", 0.05, "From hanging to standing on top."),
    line(6, "ladder", "Up a Ladder", "m/s", 0.1, "With Shift half as much again."),
    line(6, "rope", "Up a Rope", "m/s", 0.1, "With Shift half as much again."),
    line(6, "zip_least", "Zip Line", "m/s", 0.5, "How fast you ride where it is level."),
    line(6, "zip_drag", "Zip Line Slows", "m/s²", 0.1, "What you lose each second of a faster start."),
];

/// The least and the most of every number, by its name. The recipe has them without names: one is spoilt, and whose place is empty then it was.
pub static LIMITS: LazyLock<BTreeMap<String, (f32, f32)>> = LazyLock::new(|| {
    (0..MovesRecipe::default().bounds().len())
        .filter_map(|i| {
            let mut spoilt = MovesRecipe::default();
            let (least, most) = {
                let (number, least, most) = spoilt.bounds().swap_remove(i);
                *number = f32::NAN;
                (least, most)
            };
            let Value::Object(all) = serde_json::to_value(&spoilt).ok()? else { return None };
            all.into_iter().find(|(_, v)| v.is_null()).map(|(name, _)| (name, (least, most)))
        })
        .collect()
});

/// Every number of a recipe by its name.
pub fn numbers(of: &MovesRecipe) -> Set {
    let all = serde_json::to_value(of).unwrap_or_default();
    all.as_object().into_iter().flatten().filter_map(|(name, v)| Some((name.clone(), v.as_f64()? as f32))).collect()
}

/// What the player has set. Kept from one game to the next by the page.
#[derive(Resource, Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Movement {
    /// What differs from the file. Nothing in it: as built.
    pub moved: Set,
    /// The other one of the two that are compared.
    pub before: Set,
    /// What was last asked for from outside. Only what is new there counts, or it would undo what the player has done since.
    pub outside: Set,
    /// What whoever builds the world was last told, so that a game left right after a change tells it the next time.
    pub told: Set,
    /// Shift only counts while it is held; else a tap on it is enough to run on. And what of that was told.
    pub holds: bool,
    pub told_holds: bool,
    /// As the file has it; known as soon as there is a world.
    #[serde(skip)]
    usual: Option<MovesRecipe>,
    /// The same by name: the page asks for them all the time.
    #[serde(skip)]
    built: Set,
    /// When something was last moved, in seconds.
    #[serde(skip)]
    last: Option<f32>,
}

impl Movement {
    pub fn usual(&self) -> MovesRecipe {
        self.usual.clone().unwrap_or_default()
    }

    /// What counts now.
    pub fn now(&self) -> MovesRecipe {
        if self.moved.is_empty() {
            return self.usual();
        }
        let mut all = serde_json::to_value(self.usual()).unwrap_or_default();
        for (name, to) in &self.moved {
            all[name] = (*to).into();
        }
        recipes::read(&all).0
    }

    pub fn get(&self, name: &str) -> f32 {
        self.moved.get(name).copied().unwrap_or_else(|| self.as_built(name))
    }

    pub fn as_built(&self, name: &str) -> f32 {
        static BUILT: LazyLock<Set> = LazyLock::new(|| numbers(&MovesRecipe::default()));
        self.built.get(name).or_else(|| BUILT.get(name)).copied().unwrap_or(0.0)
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

    /// Within its limits and on its steps; what comes out as built is no longer moved.
    fn set(&mut self, name: &str, to: f32) {
        let Some((least, most)) = LIMITS.get(name).copied().filter(|_| to.is_finite()) else { return };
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
            set.retain(|name, to| LIMITS.contains_key(name) && to.is_finite());
            for (name, to) in set.iter_mut() {
                let (least, most) = LIMITS[name];
                *to = to.clamp(least, most);
            }
        }
        self
    }
}

/// How high a jump goes, in metres, and how long it is in the air, on the level.
pub fn leap(r: &MovesRecipe) -> (f32, f32) {
    let slow = r.jump.min(r.hangs_under);
    let soft = r.gravity * r.hangs;
    ((r.jump * r.jump - slow * slow) / (2.0 * r.gravity) + slow * slow / (2.0 * soft), 2.0 * ((r.jump - slow) / r.gravity + slow / soft))
}

/// How far a slide from a full run goes on the level, in metres, and how long it takes.
pub fn slide(r: &MovesRecipe) -> (f32, f32) {
    let from = (r.run + r.slide_push).min(r.slide_push_to.max(r.run));
    if r.run < r.slide_from || from <= r.slide_to {
        return (0.0, 0.0);
    }
    ((from * from - r.slide_to * r.slide_to) / (2.0 * r.slide_drag), (from - r.slide_to) / r.slide_drag)
}

pub struct MovementPlugin;

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Movement>().add_systems(PreUpdate, apply.run_if(resource_exists::<CurrentArea>));
        // `MINDTIDE_MOVES=slide_drag=8,jump=7`: a walk with other numbers, to see that they reach the body.
        #[cfg(feature = "autotest")]
        if let Ok(asked) = std::env::var("MINDTIDE_MOVES") {
            let set = asked.split(',').map(|one| one.split_once('=').and_then(|(name, v)| Some((name.to_string(), v.parse().ok()?))).expect("MINDTIDE_MOVES=name=number,…")).collect();
            app.world_mut().resource_mut::<Movement>().take(&set);
        }
    }
}

/// Into the numbers of the area, where everything that moves reads them. Nothing to do in any other picture.
fn apply(mut area: ResMut<CurrentArea>, mut movement: ResMut<Movement>, switches: Res<Switches>) {
    let fresh = area.is_added();
    if fresh {
        movement.usual = Some(area.recipes.moves.clone());
        movement.built = numbers(&area.recipes.moves);
    } else if !movement.is_changed() && !switches.is_changed() {
        return;
    }
    let to = if switches.on("movement_page") { movement.now() } else { movement.usual() };
    if area.recipes.moves != to {
        // Nobody has to look at the hour anew for this.
        area.bypass_change_detection().recipes.moves = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(of: &[(&str, f32)]) -> Set {
        of.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    #[test]
    fn every_number_is_on_the_page_once_and_within_its_limits() {
        let all = numbers(&recipes::from_file::<MovesRecipe>());
        assert_eq!(LIMITS.keys().collect::<Vec<_>>(), all.keys().collect::<Vec<_>>());
        for (name, now) in &all {
            let on: Vec<&Line> = LINES.iter().filter(|l| l.name == name).collect();
            assert_eq!(on.len(), 1, "{name}");
            let (least, most) = LIMITS[name];
            assert!(least < most && (least..=most).contains(now) && on[0].step > 0.0 && on[0].step < (most - least) / 4.0, "{name}: {now}");
        }
        assert_eq!(LINES.len(), all.len());
        assert!((0..PARTS.len()).all(|p| LINES.iter().any(|l| l.part == p)));
        assert!(LINES.is_sorted_by_key(|l| l.part));
        // Longer ones do not stay on their line.
        assert!(LINES.iter().all(|l| l.title.len() <= 25), "{:?}", LINES.iter().map(|l| l.title).filter(|t| t.len() > 25).collect::<Vec<_>>());
    }

    #[test]
    fn each_one_moved_counts_and_goes_back() {
        let mut m = Movement::default();
        for l in &LINES {
            let (least, most) = LIMITS[l.name];
            for to in [least, most] {
                m.put(l.name, to, 0.0);
                assert_eq!(numbers(&m.now())[l.name], to, "{}", l.name);
            }
            m.put(l.name, 1e9, 0.0);
            assert_eq!(m.get(l.name), most);
            m.put(l.name, m.as_built(l.name), 0.0);
        }
        assert!(m.moved.is_empty() && m.now() == MovesRecipe::default());
        m.put("no such thing", 1.0, 0.0);
        m.put("run", f32::NAN, 0.0);
        assert!(m.moved.is_empty());
    }

    #[test]
    fn two_tries_are_compared_with_one_click() {
        let mut m = Movement::default();
        m.put("slide_drag", 5.0, 100.0);
        m.put("slide_drag", 5.5, 101.0);
        m.put("jump", 6.0, 110.0);
        assert!(m.before.is_empty());
        let first = m.moved.clone();
        // Played for a while, then another try.
        m.put("jump", 5.0, 300.0);
        assert_eq!(m.before, first);
        m.swap();
        assert_eq!((m.get("jump"), m.get("slide_drag")), (6.0, 5.5));
        m.swap();
        assert_eq!(m.get("jump"), 5.0);
        m.take(&Set::new());
        assert!(m.moved.is_empty() && m.before["jump"] == 5.0);
    }

    #[test]
    fn from_outside_only_what_is_new_there_counts() {
        let mut m = Movement::default();
        assert!(m.told(&set(&[("slide_drag", 5.0)])));
        m.put("slide_drag", 4.0, 0.0);
        // The same once more, as after every start, and something else changed there.
        assert!(!m.told(&set(&[("slide_drag", 5.0)])));
        assert!(m.told(&set(&[("slide_drag", 5.0), ("jump", 99.0)])));
        assert_eq!((m.get("slide_drag"), m.get("jump")), (4.0, LIMITS["jump"].1));
        // Taken back there, but what the player has set since stays.
        m.told(&Set::new());
        assert_eq!(m.get("slide_drag"), 4.0);
    }

    #[test]
    fn what_was_asked_from_outside_is_not_told_back() {
        let mut m = Movement::default();
        m.told(&set(&[("slide_drag", 5.0)]));
        assert_eq!(m.told, m.moved);
        // But what the player has done is, whatever else is asked for meanwhile.
        m.put("jump", 6.0, 0.0);
        m.told(&set(&[("slide_drag", 4.0)]));
        assert_ne!(m.told, m.moved);
    }

    #[test]
    fn a_file_with_nonsense_in_it_is_mended() {
        let m: Movement = serde_json::from_str(r#"{"moved": {"jump": 900, "jmup": 3}, "other": 1}"#).unwrap();
        assert_eq!(m.sane().moved, set(&[("jump", LIMITS["jump"].1)]));
    }

    #[test]
    fn a_jump_and_a_slide_are_as_long_as_the_page_says() {
        let r = MovesRecipe::default();
        let (high, long) = leap(&r);
        assert!((high - 1.006).abs() < 0.01 && (long - 0.745).abs() < 0.01, "{high} {long}");
        let soft = MovesRecipe { hangs: 0.5, ..r.clone() };
        assert!(leap(&soft).0 > high && leap(&soft).1 > long);
        let (far, secs) = slide(&r);
        assert!((far - 14.6).abs() < 0.1 && (secs - 2.18).abs() < 0.02, "{far} {secs}");
        assert!(slide(&MovesRecipe { slide_drag: 5.0, ..r.clone() }).0 < far);
        assert_eq!(slide(&MovesRecipe { run: 5.0, ..r }), (0.0, 0.0));
    }
}
