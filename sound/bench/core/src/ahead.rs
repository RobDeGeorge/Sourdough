//! A song worked out ahead by a thread that may take its time, so that the audio thread only copies.
use crate::song::Band;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

const STEP: usize = 480;

struct Shared {
    /// Left and right by turns, as the bits of floats: one side writes, the other reads, and nobody waits.
    ring: Box<[AtomicU32]>,
    /// Moments written and read since the beginning.
    wrote: AtomicUsize,
    read: AtomicUsize,
    over: AtomicBool,
}

/// For a thread of low priority: `fill` now and then, more often than what lies ahead lasts.
pub struct Ahead {
    band: Band,
    with: Arc<Shared>,
}

/// For the audio thread: never waits, never asks for memory.
pub struct Copied {
    with: Arc<Shared>,
    level: [f32; 2],
    glide: f32,
    rate: f32,
    begun: bool,
    last: [f32; 2],
    missed: usize,
}

impl Band {
    /// Splits it into who works it out and who copies it, with so many seconds between them (384 kB each at 48 kHz).
    /// ```no_run
    /// # fn f(band: sound_bench::Band) {
    /// let (mut ahead, mut song) = band.ahead(4.0);
    /// ahead.fill();                                                  // some of it before it starts
    /// std::thread::spawn(move || while ahead.fill() { std::thread::sleep(std::time::Duration::from_millis(200)) });
    /// // In the audio callback:
    /// let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    /// song.level(0.5, 2.0);
    /// song.render(&mut left, &mut right);
    /// # }
    /// ```
    pub fn ahead(self, seconds: f64) -> (Ahead, Copied) {
        let rate = self.rate() as f32;
        let room = (seconds.clamp(0.1, 600.0) * self.rate()).ceil() as usize + STEP;
        let ring = (0..room.next_multiple_of(STEP) * 2).map(|_| AtomicU32::new(0)).collect();
        let with = Arc::new(Shared { ring, wrote: AtomicUsize::new(0), read: AtomicUsize::new(0), over: AtomicBool::new(false) });
        (Ahead { band: self, with: with.clone() }, Copied { with, level: [1.0; 2], glide: 1.0, rate, begun: false, last: [0.0; 2], missed: 0 })
    }
}

impl Ahead {
    /// Works out as much as there is room for. False when nothing more will come: the song is over, or nobody listens any more.
    pub fn fill(&mut self) -> bool {
        let room = self.with.ring.len() / 2;
        let (mut l, mut r) = ([0.0; STEP], [0.0; STEP]);
        loop {
            if Arc::strong_count(&self.with) < 2 {
                return false;
            }
            if self.band.over() {
                self.with.over.store(true, Release);
                return false;
            }
            let wrote = self.with.wrote.load(Relaxed);
            if wrote - self.with.read.load(Acquire) + STEP > room {
                return true;
            }
            self.band.render(&mut l, &mut r);
            let from = wrote % room * 2;
            for (two, (l, r)) in self.with.ring[from..from + STEP * 2].chunks_exact(2).zip(l.iter().zip(&r)) {
                two[0].store(l.to_bits(), Relaxed);
                two[1].store(r.to_bits(), Relaxed);
            }
            self.with.wrote.store(wrote + STEP, Release);
        }
    }

    /// What it plays: an input turned here is heard only after what already lies ahead.
    pub fn band(&mut self) -> &mut Band {
        &mut self.band
    }
}

impl Copied {
    /// How loud, reached in so many seconds; before the first sample 0 seconds is at once. This is heard at once, whatever lies ahead.
    pub fn level(&mut self, to: f32, seconds: f32) {
        if to.is_finite() && seconds.is_finite() {
            self.level[1] = to.clamp(0.0, 4.0);
            if seconds <= 0.0 && !self.begun {
                self.level[0] = self.level[1];
            }
            self.glide = (self.level[1] - self.level[0]).abs() / (seconds * self.rate).max(1.0);
        }
    }

    /// Whether all of it has been played.
    pub fn over(&self) -> bool {
        self.with.over.load(Acquire) && self.with.read.load(Relaxed) == self.with.wrote.load(Acquire)
    }

    /// How many samples were not there in time.
    pub fn missed(&self) -> usize {
        self.missed
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.begun = true;
        let room = self.with.ring.len() / 2;
        // In this order: if it is over, all of it has been written.
        let over = self.with.over.load(Acquire);
        let (mut read, wrote) = (self.with.read.load(Relaxed), self.with.wrote.load(Acquire));
        for (l, r) in left.iter_mut().zip(right) {
            if read != wrote {
                let at = read % room * 2;
                self.last = [0, 1].map(|s| f32::from_bits(self.with.ring[at + s].load(Relaxed)));
                read += 1;
            } else {
                // Too late: it dies away instead of breaking off.
                self.last = self.last.map(|x| if x.abs() < 1e-5 { 0.0 } else { x * 0.995 });
                self.missed += !over as usize;
            }
            self.level[0] += (self.level[1] - self.level[0]).clamp(-self.glide, self.glide);
            (*l, *r) = (self.last[0] * self.level[0], self.last[1] * self.level[0]);
        }
        self.with.read.store(read, Release);
    }
}
