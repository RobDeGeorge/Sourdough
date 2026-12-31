//! The islanders' voices without words (`src/voice.rs`) as guests of the sound engine: heard from where they stand, with the same echoes as all else.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use nature_sound::{Control, Guest, Place, SoundId};

use crate::voice::{MARA, OLD_MAN, SAILOR, Says, Score, Throat, Voice};

/// In the order in which `Uttered` counts them.
const WHO: [Throat; 3] = [MARA, SAILOR, OLD_MAN];
/// Metres at which it is half as loud.
const REACH: f32 = 5.0;
const LEVEL: f32 = 0.55;

#[derive(Default)]
struct Told {
    says: AtomicU32,
    much: AtomicU32,
    seed: AtomicU32,
    /// Goes up with each; told last.
    times: AtomicU32,
}

struct Speaks {
    voice: Voice,
    told: Arc<Told>,
    times: u32,
}

impl Speaks {
    fn listens(&mut self) {
        let times = self.told.times.load(Acquire);
        if times != self.times {
            self.times = times;
            let says = [Says::Greets, Says::Starts, Says::Grumbles, Says::Fears][self.told.says.load(Relaxed) as usize % 4];
            self.voice.say(Score::new(says, f32::from_bits(self.told.much.load(Relaxed)), self.told.seed.load(Relaxed)));
        }
    }
}

impl Guest for Speaks {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.listens();
        for (l, r) in left.iter_mut().zip(right) {
            let v = self.voice.next();
            (*l, *r) = (*l + v, *r + v);
        }
    }

    fn quiet(&self) -> bool {
        !self.voice.sounds() && self.times == self.told.times.load(Relaxed)
    }

    /// Too far off, or too much else: they said it all the same.
    fn skipped(&mut self, samples: usize) {
        self.listens();
        self.voice.passes(samples as u32);
    }

    fn costs(&self) -> f32 {
        0.8
    }

    fn matters(&self) -> f32 {
        5.0
    }
}

pub struct Voices([(SoundId, Arc<Told>); 3]);

impl Voices {
    pub fn new(engine: &mut Control, rate: f32) -> Option<Self> {
        let mut all = vec![];
        for (n, who) in WHO.into_iter().enumerate() {
            let told = Arc::new(Told::default());
            let one = Speaks { voice: Voice::new(rate, who, 71 + n as u32), told: told.clone(), times: 0 };
            match engine.guest(Box::new(one), Place::at([0.0, 0.0, -1.0]).volume(0.0)) {
                Ok(id) => all.push((id, told)),
                Err(_) => {
                    all.into_iter().for_each(|(id, _)| engine.stop(id));
                    return None;
                }
            }
        }
        all.try_into().ok().map(Self)
    }

    pub fn say(&self, engine: &mut Control, who: usize, says: Says, much: f32, seed: u32, off: [f32; 3], times: f32, indoors: f32) {
        let Some((id, told)) = self.0.get(who) else { return };
        if !(much.is_finite() && times.is_finite() && off.iter().all(|v| v.is_finite())) {
            return;
        }
        engine.place(*id, Place::at(off).reach(REACH).size(0.1).volume(super::nature::loud(LEVEL * times.max(0.0))).blocked(0.7 * indoors));
        engine.update();
        told.says.store(says as u32, Relaxed);
        told.much.store(much.to_bits(), Relaxed);
        told.seed.store(seed, Relaxed);
        told.times.fetch_add(1, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_heard_from_where_they_stand() {
        let config = nature_sound::Config { sample_rate: 48000, seed: 5, air: 0.0, ..Default::default() };
        let (mut engine, mut mixer) = nature_sound::engine(config, nature_sound::Bank::new());
        engine.listener(nature_sound::Listener { forward: [0.0, 0.0, -1.0], ..Default::default() });
        let voices = Voices::new(&mut engine, 48000.0).unwrap();
        for who in 0..3 {
            voices.say(&mut engine, who, Says::Grumbles, 0.7, 4, [3.0, 0.0, 0.0], 1.0, 0.0);
            let mut both = vec![0.0f32; 48000 * 2];
            for part in both.chunks_mut(960) {
                engine.update();
                mixer.render(part);
            }
            let of = |c: usize| both.iter().skip(c).step_by(2).map(|v| v * v).sum::<f32>();
            println!("{who}: left {:.4}, right {:.4}", of(0), of(1));
            assert!(of(1) > of(0) * 1.2 && of(1) > 1e-3, "{who} stands on the right");
            // Until it is over.
            for _ in 0..200 {
                engine.update();
                mixer.render(&mut [0.0; 960]);
            }
        }
    }
}
