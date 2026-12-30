//! The 24 engines of Mutable Instruments Plaits as a source for a layer: see THIRD-PARTY.md. They have their own way of being
//! struck; how loud they are over time is still this layer's own shape.
use crate::knobs::L;
use crate::layer::BLOCK;
use mi_plaits_dsp::voice::{Modulations, Patch, Voice};

/// Samples the engines work out at a time.
const STEP: usize = 16;

/// As they are called here, in the order of the hardware.
pub const NAMES: &[&str] = &[
    "analog filter", "phase bend", "dx7 a", "dx7 b", "dx7 c", "terrain", "string machine", "chiptune", "analog pair", "wavefold", "two-op fm", "formant grains",
    "harmonics", "wavetable", "chords", "speech", "swarm", "filtered noise", "particles", "string", "modal", "bass drum", "snare drum", "hi-hat",
];

pub struct Engines {
    voice: Voice<'static>,
    patch: Patch,
    how: Modulations,
}

/// These sound when struck; the others go on by themselves.
fn struck(engine: usize) -> bool {
    matches!(engine, 2..=4 | 19..)
}

impl Engines {
    pub fn new(rate: f32) -> Box<Self> {
        let mut it = Box::new(Self { voice: Voice::new(STEP, rate), patch: Patch::default(), how: Modulations::default() });
        it.voice.init();
        it
    }

    fn turn(&mut self, k: &[f32]) {
        let g = |l: L| k[l as usize];
        self.patch.engine = (g(L::engine) as usize).min(NAMES.len() - 1);
        (self.patch.harmonics, self.patch.timbre, self.patch.morph) = (g(L::harmonics), g(L::timbre), g(L::morph));
        self.how.trigger_patched = struck(self.patch.engine);
    }

    pub fn start(&mut self, k: &[f32]) {
        self.turn(k);
        self.patch.note = midi(k[L::pitch as usize]);
        let (mut a, mut b) = ([0.0; STEP], [0.0; STEP]);
        // It lets a trigger wait for eight steps. The dx7 engines must see the last note let go before they are emptied, or their
        // envelopes go on from where they were and every strike is fainter than the one before.
        if matches!(self.patch.engine, 2..=4) {
            self.how.trigger = 0.0;
            for _ in 0..9 {
                self.voice.render(&self.patch, &self.how, &mut a, &mut b);
            }
        }
        self.voice.reload_resources();
        // Those steps pass here, so that it sounds at once, and what was left of the last note goes.
        for n in 0..16 {
            self.how.trigger = (n >= 9) as u8 as f32;
            self.voice.render(&self.patch, &self.how, &mut a, &mut b);
        }
    }

    pub fn run(&mut self, k: &[f32], note: f32, held: bool, spread: f32, left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        self.turn(k);
        self.patch.note = midi(note);
        self.how.trigger = held as u8 as f32;
        for (l, r) in left.chunks_exact_mut(STEP).zip(right.chunks_exact_mut(STEP)) {
            self.voice.render(&self.patch, &self.how, l, r);
            for (l, r) in l.iter_mut().zip(r) {
                // Its second way out is another colour of the same sound: that is what makes it wide.
                (*l, *r) = (l.clamp(-1.5, 1.5), r.clamp(-1.5, 1.5));
                *r = *l + (*r - *l) * spread;
            }
        }
    }
}

fn midi(hz: f32) -> f32 {
    (69.0 + 12.0 * (hz / 440.0).log2()).clamp(-20.0, 120.0)
}
