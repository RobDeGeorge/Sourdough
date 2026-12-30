//! What somebody on the island makes of whoever comes near them: a smile in greeting, a start when one rushes up or is suddenly
//! there, unease when one stands too close for too long. Only what is felt; `faces.rs` shows it.

use super::faces::FEELINGS;

/// Nearer than this is too near, after a while.
const CLOSE: f32 = 0.85;
/// So long one may stand there.
const BEARS: f32 = 5.0;
/// Whoever comes at one so fast, and is so near, gives one a start.
const RUSHES: f32 = 4.0;
const RUSH_AT: f32 = 3.2;
/// Further than this between two pictures nobody walks: they were not there, and now are.
const LEAP: f32 = 3.0;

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
        (self.greeted, self.startled) = (self.greeted - dt, self.startled - dt);
        // However long it was: whoever steps back is forgiven soon.
        self.crowded = if far < CLOSE { self.crowded + dt } else { (self.crowded.min(BEARS + 0.5) - 3.0 * dt).max(0.0) };
        self.lasts -= dt;
        if self.lasts <= 0.0 && self.shows.is_some() {
            let after = self.then.take();
            (self.shows, self.lasts) = (after, if after.is_some() { 2.2 } else { 0.0 });
        }
        if self.startled <= 0.0 && far < RUSH_AT && (leapt || self.comes > RUSHES) {
            // A start, and then relief: it is only you.
            self.show(feeling("surprise"), 0.85, 1.1);
            self.then = feeling("smile").map(|f| (f, 0.35));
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
        (self.shows, self.lasts, self.then) = (which.map(|w| (w, much)), long, None);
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
    fn who_walks_up_is_greeted_once() {
        assert_eq!(shown(|t| (9.0 - 1.4 * t).max(1.4), 20.0), [Some("smile"), None]);
        // Going off and coming back at once is no reason to smile again.
        assert_eq!(shown(|t| 5.5 + 4.0 * (t * 0.35).cos(), 24.0).iter().filter(|s| **s == Some("smile")).count(), 1);
    }

    #[test]
    fn who_rushes_up_or_is_suddenly_there_gives_a_start_and_then_relief() {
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
