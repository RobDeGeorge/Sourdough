//! How much the ship can take. No world, no drawing: blows go in, and out comes how she is, what happens this tick, and how she flies
//! with it. Four stages lead up to the end, so that nobody is blown up without having been told; nobody dies of it either.

/// Metres a second below which a knock is only a knock.
pub const SOFT: f32 = 6.0;
/// Head on at the fastest she goes without the burner: two of those are her end, and one is not.
const HARD: f32 = 38.0;
/// Seconds from the last warning to the blast, and from the blast until she stands at home again.
pub const FUSE: f32 = 5.0;
pub const AWAY: f32 = 30.0;
/// Seconds at home that mend one stage.
pub const MENDS: f32 = 20.0;
/// So many knocks in one tick, or one after the other scraping along a wall, count as one.
const APART: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Whole,
    Scarred,
    /// One pod smokes and coughs, and she pulls to that side.
    Smoking,
    /// Flames, and no more burner.
    Burning,
    /// Get out.
    Lost,
    /// In pieces.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wreck {
    /// 1 as built, 0 the end.
    left: f32,
    /// The side that was hit worst: -1 left, 1 right.
    pub side: f32,
    fuse: f32,
    away: f32,
    mending: f32,
    since: f32,
    coughs: f32,
    /// The stage the others last heard of. Blows fall between two steps, so a step alone doesn't see the change.
    told: Stage,
}

/// What the ears get of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    /// Hit so hard, in metres a second.
    Hit(f32),
    Cough,
    /// Better or worse, she is now like this. `Lost` is when the alarm begins, `Gone` when it ends.
    Now(Stage),
    Blast,
}

/// What happens this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct News {
    /// She has come to another stage, better or worse.
    pub stage: Option<Stage>,
    /// The bad pod misses a beat.
    pub cough: bool,
    pub blast: bool,
    /// She stands at home, whole.
    pub back: bool,
}

impl Default for Wreck {
    fn default() -> Self {
        Self { left: 1.0, side: 1.0, fuse: FUSE, away: 0.0, mending: 0.0, since: APART, coughs: 3.0, told: Stage::Whole }
    }
}

impl Wreck {
    /// Seconds until she stands at home again; 0 unless she is in pieces.
    pub fn returns(&self) -> f32 {
        self.away
    }

    /// The stage the others know of.
    pub fn told(&self) -> Stage {
        self.told
    }

    pub fn stage(&self) -> Stage {
        match self.left {
            _ if self.away > 0.0 => Stage::Gone,
            l if l > 0.95 => Stage::Whole,
            l if l > 0.65 => Stage::Scarred,
            l if l > 0.35 => Stage::Smoking,
            l if l > 0.0 => Stage::Burning,
            _ => Stage::Lost,
        }
    }

    /// A blow, as fast as she would have to run into rock for it, on her left (-1) or her right. Did it leave a mark?
    pub fn take(&mut self, hard: f32, side: f32) -> bool {
        if !hard.is_finite() || hard < SOFT || self.away > 0.0 || self.since < APART {
            return false;
        }
        self.since = 0.0;
        self.mending = 0.0;
        let part = ((hard - SOFT) / (HARD - SOFT)).min(1.4);
        self.left = (self.left - 0.08 - 0.50 * part).max(0.0);
        if side != 0.0 {
            self.side = side.signum();
        }
        true
    }

    /// `home`: she stands cold by the smithy.
    pub fn step(&mut self, home: bool, dt: f32) -> News {
        let (was, told) = (self.stage(), self.told);
        let mut news = News::default();
        self.since += dt;
        match was {
            Stage::Gone => {
                self.away -= dt;
                if self.away <= 0.0 {
                    *self = Self::default();
                    news.back = true;
                }
            }
            Stage::Lost => {
                self.fuse -= dt;
                if self.fuse <= 0.0 {
                    self.away = AWAY;
                    news.blast = true;
                }
            }
            Stage::Whole => {}
            _ if home => {
                self.mending += dt;
                if self.mending >= MENDS {
                    self.mending = 0.0;
                    self.left = match was {
                        Stage::Burning => 0.65,
                        Stage::Smoking => 0.95,
                        _ => 1.0,
                    };
                }
            }
            _ => self.mending = 0.0,
        }
        if matches!(was, Stage::Smoking | Stage::Burning | Stage::Lost) {
            self.coughs -= dt;
            if self.coughs <= 0.0 {
                news.cough = true;
                // Never quite in time, and sooner the worse she is.
                self.coughs = (1.2 + 4.0 * self.left) * (0.7 + 0.6 * (self.left * 91.7 + self.since * 13.3).fract());
            }
        }
        let now = self.stage();
        news.stage = (now != told).then_some(now);
        self.told = now;
        news
    }

    /// May the burner be lit?
    pub fn burner(&self) -> bool {
        self.stage() < Stage::Burning
    }

    /// How well her lamps are fed, 0 to 1: they blink when she smokes, flicker when she burns, and at the end mostly fail.
    pub fn current(&self, seconds: f32) -> f32 {
        let (often, fails, low) = match self.stage() {
            Stage::Smoking => (9.0, 0.10, 0.35),
            Stage::Burning => (13.0, 0.38, 0.15),
            Stage::Lost => (11.0, 0.65, 0.04),
            _ => return 1.0,
        };
        // The same for every lamp of hers in the same moment, and different the next.
        let beat = (seconds.rem_euclid(600.0) * often) as u32;
        let chance = super::pseudo_rand(beat.wrapping_mul(31) + 7);
        if chance < fails { low + (1.0 - low) * 0.4 * chance / fails } else { 1.0 }
    }

    /// Radians her bow stands off where the pilot looks, towards the bad side.
    pub fn pull(&self) -> f32 {
        let much = match self.stage() {
            Stage::Smoking => 0.05,
            Stage::Burning => 0.10,
            Stage::Lost => 0.16,
            _ => 0.0,
        };
        -self.side * much
    }

    /// For the page of the makers: one stage worse, the end, or whole again.
    pub fn worse(&mut self) {
        self.left = match self.stage() {
            Stage::Whole => 0.80,
            Stage::Scarred => 0.50,
            Stage::Smoking => 0.20,
            _ => 0.0,
        };
    }

    pub fn end(&mut self) {
        if self.away <= 0.0 {
            (self.left, self.fuse) = (0.0, 0.0);
        }
    }

    /// In pieces, she comes home at the next step, by the same way as ever.
    pub fn mend(&mut self) {
        let away = if self.away > 0.0 { 1e-3 } else { 0.0 };
        *self = Self { away, told: self.told, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    fn wait(w: &mut Wreck, home: bool, seconds: f32) -> Vec<News> {
        (0..(seconds / DT).round() as usize).map(|_| w.step(home, DT)).filter(|n| *n != News::default()).collect()
    }

    #[test]
    fn soft_landings_and_scrapes_leave_nothing() {
        let mut w = Wreck::default();
        for hard in [0.0, 1.2, 5.9, f32::NAN, f32::INFINITY] {
            assert!(!w.take(hard, 1.0));
        }
        // Along a wall, tick after tick, is one knock.
        for _ in 0..20 {
            w.take(8.0, 1.0);
            w.step(false, DT);
        }
        assert_eq!(w.stage(), Stage::Scarred);
    }

    #[test]
    fn two_head_on_are_the_end_and_one_is_not() {
        let mut w = Wreck::default();
        assert!(w.take(HARD, -1.0));
        assert!((Stage::Smoking..=Stage::Burning).contains(&w.stage()), "{:?}", w.stage());
        assert!(w.pull() > 0.0, "to the left, where she was hit");
        wait(&mut w, false, 1.0);
        w.take(HARD, -1.0);
        assert_eq!(w.stage(), Stage::Lost);
        // Even with the burner on, the first is not the end.
        let mut w = Wreck::default();
        w.take(61.0, 1.0);
        assert!(w.stage() < Stage::Lost);
    }

    #[test]
    fn first_the_warning_then_the_blast_then_home_whole() {
        let mut w = Wreck::default();
        for expected in [Stage::Scarred, Stage::Smoking, Stage::Burning, Stage::Lost] {
            w.worse();
            assert_eq!(w.stage(), expected);
        }
        assert!(!w.burner());
        assert!(wait(&mut w, false, FUSE - 0.1).iter().all(|n| !n.blast));
        assert!(wait(&mut w, false, 0.2).iter().filter(|n| n.blast).count() == 1);
        assert!(!w.take(50.0, 1.0) && w.stage() == Stage::Gone && w.pull() == 0.0);
        assert!(wait(&mut w, false, AWAY - 0.5).is_empty());
        let news = wait(&mut w, false, 1.0);
        assert!(news.len() == 1 && news[0].back && news[0].stage == Some(Stage::Whole));
        assert_eq!(w.stage(), Stage::Whole);
    }

    #[test]
    fn her_lamps_fail_more_the_worse_she_is() {
        let dark = |w: &Wreck| (0..6000).filter(|i| w.current(*i as f32 / 60.0) < 0.9).count() as f32 / 6000.0;
        let mut w = Wreck::default();
        assert_eq!(dark(&w), 0.0);
        let mut was = 0.0;
        w.worse();
        assert_eq!(dark(&w), 0.0);
        for _ in 0..3 {
            w.worse();
            let now = dark(&w);
            assert!(now > was + 0.03 && now < 0.8, "{:?}: {now}", w.stage());
            was = now;
        }
        assert!((0..6000).all(|i| (0.0..=1.0).contains(&w.current(i as f32 / 60.0))));
    }

    #[test]
    fn every_stage_is_told_once_whatever_brought_it() {
        let stages = |news: Vec<News>| news.iter().filter_map(|n| n.stage).collect::<Vec<_>>();
        let mut w = Wreck::default();
        w.take(HARD, 1.0);
        let now = w.stage();
        assert_eq!(stages(wait(&mut w, false, 1.0)), [now]);
        w.take(HARD, 1.0);
        // The alarm hangs on this one.
        assert_eq!(stages(wait(&mut w, false, 1.0)), [Stage::Lost]);
        w.mend();
        assert_eq!(stages(wait(&mut w, false, 1.0)), [Stage::Whole]);
        w.end();
        assert_eq!(stages(wait(&mut w, false, 1.0)), [Stage::Gone]);
        // Called home out of her pieces.
        w.mend();
        let news = wait(&mut w, false, 1.0);
        assert!(news.len() == 1 && news[0].back && news[0].stage == Some(Stage::Whole), "{news:?}");
    }

    #[test]
    fn at_home_she_is_mended_a_stage_at_a_time() {
        let mut w = Wreck::default();
        (0..3).for_each(|_| w.worse());
        wait(&mut w, false, 60.0);
        assert_eq!(w.stage(), Stage::Burning);
        for expected in [Stage::Smoking, Stage::Scarred, Stage::Whole] {
            let news = wait(&mut w, true, MENDS + 0.1);
            assert_eq!(news.iter().filter_map(|n| n.stage).collect::<Vec<_>>(), [expected]);
        }
        // Flown off in between, it begins anew.
        w.worse();
        wait(&mut w, true, MENDS - 2.0);
        wait(&mut w, false, 1.0);
        wait(&mut w, true, 3.0);
        assert_eq!(w.stage(), Stage::Scarred);
    }

    #[test]
    fn she_coughs_now_and_then_and_never_when_whole() {
        let mut w = Wreck::default();
        assert!(wait(&mut w, false, 20.0).is_empty());
        (0..2).for_each(|_| w.worse());
        let coughs = wait(&mut w, false, 60.0).iter().filter(|n| n.cough).count();
        assert!((10..40).contains(&coughs), "{coughs}");
        // Blown up at a word, without the warning.
        w.end();
        assert!(w.step(false, DT).blast);
    }
}
