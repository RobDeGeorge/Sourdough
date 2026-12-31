//! What has been made ahead and is not on the graphics card yet lies in the game's own memory. Here is how much of it may.
//!
//! Without an end to it the grass alone held three gigabytes in fast flight on kora, more on a faster machine, until there
//! was none left (30 December). So: past half of `CEILING` what waits goes away, to the graphics card if one flies towards
//! it, else for good; and nothing is begun that might not find room. A fast flyer sees it a moment later instead.

use bevy::mesh::Mesh;
use std::time::Instant;

const MB: usize = 1 << 20;
/// Bytes of one sort of thing, grass or trees, that may wait.
pub(super) const CEILING: usize = 300 * MB;
/// What one that is being made is taken to need until `SURE` are done: more than a square of the thickest meadow, which has
/// 47 MB. Then the largest so far, and never less than a square at the usual thickness, for they may all lie on the beach.
const FIRST_GUESS: usize = 56 * MB;
const USUAL: usize = 26 * MB;
const SURE: usize = 8;
/// Seconds from one line in the journal to the next.
const TOLD_EVERY: f32 = 10.0;

/// How much of one sort waits, and how much more is on its way.
#[derive(Default)]
pub(super) struct Waiting {
    pub held: usize,
    pub coming: usize,
    done: usize,
    largest: usize,
    most: usize,
    told: Option<Instant>,
}

impl Waiting {
    /// One is done.
    pub fn came(&mut self, bytes: usize) {
        self.done += 1;
        self.largest = self.largest.max(bytes);
    }

    /// Counted anew.
    pub fn count(&mut self, held: usize, coming: usize) {
        (self.held, self.coming) = (held, coming);
        self.most = self.most.max(held);
    }

    /// Whether another may be begun: there is room for it beside all that waits or is on its way. One alone always may,
    /// however large, or it would wait for ever.
    pub fn room(&self) -> bool {
        let each = self.largest.max(if self.done < SURE { FIRST_GUESS } else { USUAL });
        self.coming == 0 && !self.crowded() || self.held + (self.coming + 1) * each <= CEILING
    }

    /// Whether some of it has to go.
    pub fn crowded(&self) -> bool {
        self.held > CEILING / 2
    }

    pub fn tell(&mut self, what: &str) {
        if self.told.is_none_or(|t| t.elapsed().as_secs_f32() > TOLD_EVERY) {
            if self.told.is_some() && self.most > 0 {
                bevy::log::info!("waiting {what}: {} MB, at most {} MB since the last line, {} on the way, the largest {} MB", self.held / MB, self.most / MB, self.coming, self.largest / MB);
            }
            (self.told, self.most) = (Some(Instant::now()), self.held);
        }
    }
}

/// What becomes of something that waits and that nobody can see yet, once it is crowded.
#[derive(PartialEq, Debug, Clone, Copy)]
pub(super) enum Goes {
    /// Made anew, should one come back.
    ForGood,
    ToTheCard,
}

/// `now` and `soon`: how far it is, and how far it will be. What one flies away from is not worth its room on the card.
pub(super) fn goes(now: f32, soon: f32) -> Goes {
    if soon > now + 1.0 { Goes::ForGood } else { Goes::ToTheCard }
}

/// Bytes of a mesh as it waits.
pub(super) fn bytes(mesh: &Mesh) -> usize {
    mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::{IVec2, Vec2};
    use std::collections::HashMap;

    /// A minute straight on at 220 km/h over squares of 32 m, with sixteen threads and the longest view. A square's long
    /// blades are wanted from 121 m, its turf, nearly all of its bytes, from 96, and none beyond 119: the numbers of `plant` at `Further(2.5)`.
    fn fly(ends: bool, size: usize) -> (usize, usize, f32) {
        #[derive(Default)]
        struct Field { done_at: Option<f32>, left: usize, long: bool, gone: bool, finished: bool }
        let (mut fields, mut waiting) = (HashMap::<IVec2, Field>::new(), Waiting::default());
        let (step, threads) = (1.0 / 60.0, 16);
        let (mut most, mut stood, mut late) = (0, 0, 0.0f32);
        let mut free = vec![0.0f32; threads];
        for frame in 0..3600 {
            let time = frame as f32 * step;
            let at = Vec2::new(time * 61.0, 0.0);
            let ahead = at + Vec2::new(64.0, 0.0);
            let far = |s: &IVec2, from: Vec2| (from - (s.as_vec2() + 0.5) * 32.0).length();
            let first = |s: &IVec2| far(s, at).min(far(s, ahead));
            fields.retain(|s, _| first(s) < 119.0 * 1.3);
            for f in fields.values_mut() {
                if f.done_at.is_some_and(|t| t <= time) {
                    (f.done_at, f.left) = (None, size);
                    waiting.came(size);
                }
            }
            let here = (at / 32.0).floor().as_ivec2();
            let mut near: Vec<IVec2> = (-7..=7).flat_map(|x| (-7..=7).map(move |y| here + IVec2::new(x, y))).filter(|s| first(s) < 119.0).collect();
            near.sort_by(|a, b| first(a).total_cmp(&first(b)));
            let coming = fields.values().filter(|f| f.done_at.is_some()).count();
            waiting.count(fields.values().map(|f| f.left).sum(), coming);
            most = most.max(waiting.held);
            let mut portion = 160_000 * 28;
            if ends && waiting.crowded() {
                let turned = fields.iter().filter(|(s, f)| f.left > 0 && first(s) > 96.0 && goes(far(s, at), far(s, ahead)) == Goes::ForGood).max_by(|a, b| first(a.0).total_cmp(&first(b.0))).map(|(s, _)| *s);
                if let Some(f) = turned.and_then(|s| fields.get_mut(&s)) {
                    waiting.held -= std::mem::take(&mut f.left);
                    f.gone = true;
                }
            }
            for s in &near {
                let f = fields.entry(*s).or_default();
                if f.gone && first(s) < 96.0 {
                    *f = Field::default();
                }
                if f.done_at.is_none() && f.left == 0 && !f.finished && !f.gone && waiting.coming < 6 * threads && (!ends || waiting.room()) {
                    let hand = free.iter_mut().min_by(|a, b| a.total_cmp(b)).unwrap();
                    *hand = hand.max(time) + 0.25;
                    f.done_at = Some(*hand);
                    waiting.coming += 1;
                }
                f.long |= f.left > 0;
                if f.left > 0 && (first(s) < 96.0 || ends && waiting.crowded()) {
                    let part = f.left.min(portion);
                    portion -= part;
                    waiting.held -= part;
                    f.left -= part;
                    if f.left == 0 {
                        (f.finished, stood) = (true, stood + 1);
                    }
                }
                if time > 5.0 && !f.long && !f.gone {
                    late = late.max(119.0 - first(s));
                }
            }
        }
        (most, stood, late)
    }

    #[test]
    fn a_minute_of_fast_flight_never_fills_the_memory() {
        let (thickest, ..) = fly(true, 47 * MB);
        assert!(thickest <= CEILING, "{} MB of the thickest waited", thickest / MB);
        let (most, stood, late) = fly(true, 26 * MB);
        assert!(most <= CEILING, "{} MB waited", most / MB);
        assert!(stood > 500, "only {stood} squares ever stood");
        let (before, _, late_before) = fly(false, 26 * MB);
        println!("at most {} MB, {stood} squares, blades late by {late:.0} m; without an end {} MB and {late_before:.0} m", most / MB, before / MB);
        assert!(before > 2 * CEILING, "this flight proves nothing: without an end {} MB", before / MB);
    }

    #[test]
    fn something_can_always_be_begun_once_nothing_waits() {
        let mut waiting = Waiting::default();
        waiting.came(CEILING * 2);
        assert!(waiting.room(), "larger than the ceiling, but alone");
        waiting.count(0, 1);
        assert!(!waiting.room());
        assert!(Waiting { held: CEILING / 2, ..Default::default() }.room(), "at the point where it is not crowded yet, one more fits");
        assert_eq!((goes(120.0, 60.0), goes(120.0, 180.0), goes(120.0, 120.0)), (Goes::ToTheCard, Goes::ForGood, Goes::ToTheCard));
    }
}
