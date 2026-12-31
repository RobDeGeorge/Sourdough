//! What somebody on the island makes of whoever comes near them: a smile in greeting, raised brows before it when one rushes up or
//! is suddenly there, a start when something breaks beside them, unease when one stands too close for too long. Only what is felt; `faces.rs` shows it.

use bevy::math::Vec3;

use super::faces::FEELINGS;
use super::{Blow, By};

/// Nearer than this is too near, after a while.
const CLOSE: f32 = 0.85;
/// So long one may stand there.
const BEARS: f32 = 5.0;
/// Whoever comes at one so fast, and is so near, makes one raise the brows. One walks at 4.6 and runs at 8.4 (`Limbs`):
/// at 4.0 everybody who simply walked up to them gave them a start.
const RUSHES: f32 = 6.0;
const RUSH_AT: f32 = 3.2;
/// So much of a start whoever rushes up is worth: the brows go up a little, the lips hardly part.
const BROWS: f32 = 0.22;
/// Further than this between two pictures nobody walks: they were not there, and now are.
const LEAP: f32 = 3.0;

/// Weaker than this a blow close by only makes one look there.
pub const STARTS: f32 = 0.25;
/// So long after a start the next one is only a nuisance.
const JADED: f32 = 6.0;

/// How much of a start a blow gives somebody whose head is there, 0 to 1. 0: they do not even look.
pub fn start(blow: &Blow, head: Vec3) -> f32 {
    let reach = match blow.by {
        By::Blast => 70.0,
        By::Ship => 25.0,
        By::Shot => 14.0,
        // A quick cut with the sword is 9, a heavy one with the hammer five times that.
        _ => (3.0 + blow.push.length() * 0.12).min(9.0),
    };
    (1.0 - blow.at.distance(head) / reach).max(0.0)
}

/// The same for the ship: `off` from the head to her, so fast she goes. Whoever she comes down beside watches; only whoever she comes at takes fright.
pub fn swoop(off: Vec3, vel: Vec3) -> f32 {
    let far = off.length();
    if far > 35.0 || vel.length() < 1.5 {
        return 0.0;
    }
    let comes = -vel.dot(off.normalize_or_zero());
    if far < 14.0 && comes > 6.0 { (0.4 + (comes - 6.0) / 30.0).min(1.0) } else { STARTS * 0.5 }
}

pub fn feeling(name: &str) -> Option<usize> {
    FEELINGS.iter().position(|f| *f == name)
}

/// What is felt, and how much.
type Felt = Option<(usize, f32)>;

#[derive(Default)]
pub struct Mood {
    shows: Felt,
    /// How long this still lasts, and what comes after it.
    lasts: f32,
    then: Felt,
    /// Until when nobody is greeted again, and nothing gives a start.
    greeted: f32,
    startled: f32,
    /// How long somebody has stood too close.
    crowded: f32,
    /// How far off they were in the last picture, and how fast they come: smoothed, for a hand on a mouse is not smooth.
    was: Option<f32>,
    comes: f32,
    /// A blow or the ship gave them a start, so great and so grave; `step` makes something of it.
    jolted: Option<(f32, bool)>,
    /// For a moment after it nothing else startles.
    numb: f32,
    /// Whether what it shows now is heard as well: brows that go up are not.
    pub heard: bool,
}

impl Mood {
    /// `far`: how far off whoever comes is; `seen`: whether one has turned to them, and `anew`: just now. Hands back what is to be shown from now on, if that is something else.
    pub fn step(&mut self, far: f32, seen: bool, anew: bool, dt: f32) -> Option<Felt> {
        let before = self.shows;
        let was = self.was.replace(far).unwrap_or(far);
        let leapt = was - far > LEAP;
        if !leapt && dt > 0.0 {
            self.comes += ((was - far) / dt - self.comes) * (1.0 - (-12.0 * dt).exp());
        }
        (self.greeted, self.startled, self.numb) = (self.greeted - dt, self.startled - dt, self.numb - dt);
        // However long it was: whoever steps back is forgiven soon.
        self.crowded = if far < CLOSE { self.crowded + dt } else { (self.crowded.min(BEARS + 0.5) - 3.0 * dt).max(0.0) };
        self.lasts -= dt;
        if self.lasts <= 0.0 && self.shows.is_some() {
            let after = self.then.take();
            // The brows made no sound: the greeting after them does.
            self.heard = after.is_some();
            (self.shows, self.lasts) = (after, if after.is_some() { 2.2 } else { 0.0 });
        }
        if let Some((much, grave)) = self.jolted.take() {
            if grave {
                self.show(feeling("fear"), 0.45 + 0.4 * much, 2.6);
            } else if self.startled > 0.0 {
                // Again! That is no fun any more.
                self.show(feeling("anger"), 0.35, 2.0);
            } else {
                self.show(feeling("surprise"), 0.45 + 0.4 * much, 1.0);
            }
            (self.startled, self.greeted) = (JADED, self.greeted.max(JADED));
        } else if self.startled <= 0.0 && far < RUSH_AT && (leapt || self.comes > RUSHES) {
            // Oh, it is you. No more than that: at 0.85 the mouth stood wide open whenever somebody came running.
            self.show(feeling("surprise"), BROWS, 0.7);
            self.heard = false;
            self.then = feeling("smile").map(|f| (f, 0.45));
            (self.startled, self.greeted) = (12.0, 25.0);
        } else if self.crowded > BEARS {
            // For as long as it goes on.
            if self.shows.is_none() || self.lasts < 0.5 {
                self.show(feeling("anger"), 0.30, 1.0);
            }
        } else if seen && anew && self.greeted <= 0.0 && self.shows.is_none() {
            self.show(feeling("smile"), 0.55, 2.6);
            self.greeted = 25.0;
        }
        (self.shows != before).then_some(self.shows)
    }

    /// Shows this for so long, whatever was before.
    fn show(&mut self, which: Option<usize>, much: f32, long: f32) {
        self.heard = true;
        (self.shows, self.lasts, self.then) = (which.map(|w| (w, much)), long, None);
    }

    /// `grave`: one fears for oneself. Says whether it startles; twice at once it does not.
    pub fn jolt(&mut self, much: f32, grave: bool) -> bool {
        if much < STARTS || self.numb > 0.0 {
            return false;
        }
        self.numb = 1.2;
        self.jolted = Some((much, grave));
        true
    }

    /// Told to, in the console. Nothing else is shown meanwhile.
    pub fn told(&mut self, which: Option<usize>, much: f32) -> Felt {
        self.show(which, much, 12.0);
        (self.greeted, self.startled, self.crowded) = (25.0, 12.0, 0.0);
        self.shows
    }

    /// Whether they would rather look elsewhere: now and then, while somebody stands too close.
    pub fn averts(&self) -> bool {
        self.crowded > BEARS && self.crowded % 3.2 < 1.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Everything shown on the way, in order.
    fn shown(way: impl Fn(f32) -> f32, seconds: f32) -> Vec<Option<&'static str>> {
        let (mut mood, mut all, mut was) = (Mood::default(), vec![], false);
        for i in 0..(seconds / DT) as usize {
            let far = way(i as f32 * DT);
            let seen = far < 6.5;
            all.extend(mood.step(far, seen, seen && !was, DT).map(|f| f.map(|(w, _)| FEELINGS[w])));
            was = seen;
        }
        all
    }

    #[test]
    fn a_crash_beside_one_startles_the_next_annoys_and_the_ship_frightens() {
        let blow = |by, hard: f32, far: f32| start(&Blow { at: Vec3::X * far, push: Vec3::X * hard, wide: 0.2, by, on: None }, Vec3::ZERO);
        assert!(blow(By::Hammer, 44.0, 2.0) > 0.6 && blow(By::Sword, 9.0, 2.0) > STARTS && blow(By::Sword, 9.0, 5.0) == 0.0);
        assert!(blow(By::Blast, 60_000.0, 30.0) > 0.5 && blow(By::Shot, 9.0, 20.0) == 0.0);
        let mut mood = Mood::default();
        let after = |mood: &mut Mood, hit: Option<bool>, seconds: f32| {
            if let Some(grave) = hit {
                mood.jolt(0.8, grave);
            }
            let first = mood.step(3.0, false, false, DT).flatten().map(|f| FEELINGS[f.0]);
            (1..(seconds / DT) as usize).for_each(|_| _ = mood.step(3.0, false, false, DT));
            first
        };
        assert_eq!(after(&mut mood, Some(false), 1.5), Some("surprise"));
        assert_eq!(after(&mut mood, Some(false), 9.0), Some("anger"));
        assert_eq!(after(&mut mood, Some(false), 9.0), Some("surprise"), "long forgotten");
        assert_eq!(after(&mut mood, Some(true), 4.0), Some("fear"));
        assert!(mood.shows.is_none(), "and it passes");
        // Somebody is suddenly there: the brows go up a little, without a sound; then a greeting, and that is heard.
        let mut mood = Mood::default();
        mood.step(60.0, false, false, DT);
        assert!(mood.step(1.5, true, true, DT).flatten().is_some_and(|f| FEELINGS[f.0] == "surprise" && f.1 < 0.3) && !mood.heard);
        while mood.shows.is_some_and(|f| FEELINGS[f.0] == "surprise") {
            mood.step(1.5, true, false, DT);
        }
        assert!(mood.shows.is_some_and(|f| FEELINGS[f.0] == "smile") && mood.heard);
    }

    #[test]
    fn the_ship_is_watched_when_she_lands_and_feared_when_she_comes_at_one() {
        assert_eq!(swoop(Vec3::X * 8.0, Vec3::ZERO), 0.0, "she stands there");
        let lands = swoop(Vec3::new(8.0, 4.0, 0.0), Vec3::NEG_Y * 2.0);
        assert!(lands > 0.0 && lands < STARTS);
        assert!(swoop(Vec3::X * 12.0, Vec3::NEG_X * 20.0) > 0.7 && swoop(Vec3::X * 12.0, Vec3::X * 20.0) < STARTS);
        assert_eq!(swoop(Vec3::X * 60.0, Vec3::NEG_X * 40.0), 0.0);
    }

    #[test]
    fn who_walks_up_is_greeted_once() {
        assert_eq!(shown(|t| (9.0 - 1.4 * t).max(1.4), 20.0), [Some("smile"), None]);
        // As fast as one walks in the game, straight at them.
        let walk = crate::player::motion::Limbs::default().walk;
        assert_eq!(shown(|t| (20.0 - walk * t).max(1.4), 20.0), [Some("smile"), None]);
        // Going off and coming back at once is no reason to smile again.
        assert_eq!(shown(|t| 5.5 + 4.0 * (t * 0.35).cos(), 24.0).iter().filter(|s| **s == Some("smile")).count(), 1);
    }

    #[test]
    fn whoever_rushes_up_or_is_suddenly_there_is_noticed_and_then_greeted() {
        assert_eq!(shown(|t| (20.0 - 7.0 * t).max(1.2), 12.0)[1..], [Some("surprise"), Some("smile"), None]);
        assert_eq!(shown(|t| if t < 1.0 { 60.0 } else { 1.5 }, 12.0), [Some("surprise"), Some("smile"), None]);
        // Running past at some distance does not.
        assert!(!shown(|t| ((7.0 * (t - 3.0)).powi(2) + 25.0).sqrt(), 8.0).contains(&Some("surprise")));
    }

    #[test]
    fn who_stands_too_close_too_long_is_not_smiled_at_until_they_step_back() {
        let all = shown(|t| if t < 12.0 { (6.0 - 1.4 * t).max(0.6) } else { 2.0 }, 20.0);
        assert_eq!(all, [Some("smile"), None, Some("anger"), None]);
        // A minute too close, and they do not bear a grudge for longer than after a few seconds.
        let mut mood = Mood::default();
        (0..3600).for_each(|_| _ = mood.step(0.6, true, false, DT));
        assert!(mood.crowded > BEARS);
        (0..30).for_each(|_| _ = mood.step(2.0, true, false, DT));
        assert!(mood.crowded <= BEARS && !mood.averts());
    }

    #[test]
    fn a_standing_game_startles_nobody() {
        let mut mood = Mood::default();
        for _ in 0..100 {
            assert!(mood.step(2.0, false, false, 0.0).is_none());
        }
        assert!(!mood.comes.is_nan());
    }
}
