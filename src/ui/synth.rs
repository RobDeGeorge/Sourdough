//! Every sound in the world, made here from noise and a few tones: no files.
//! `web/sound.js`, block by block and with the same numbers, for the game outside the
//! browser. Change a sound there and change it here. What to play is said by
//! `src/world/hearing.rs`; `sound.rs` hands it on.
//!
//! Nothing here asks what time it is: `tick` says. So the very same sounds can be
//! written to a file faster than they are heard, to compare them with the browser's.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use crate::messages::Perch;

use super::bench::of_the_guns;
use crate::messages::{Click, Skims};
use super::below::{Deep, Water};
use super::nature::{FADES, Foot, GONE, HOLDS, Knock, Nature, Takes};
use web_audio_api::context::BaseAudioContext;
use web_audio_api::node::{AudioBufferSourceNode, AudioNode, AudioScheduledSourceNode, BiquadFilterNode, BiquadFilterType, DistanceModelType, GainNode, OscillatorNode, OscillatorType, PannerNode, PanningModelType};
use web_audio_api::worklet::{AudioWorkletNode, AudioWorkletNodeOptions};
use web_audio_api::{AudioBuffer, AudioParam};
use BiquadFilterType::{Bandpass, Highpass, Highshelf, Lowpass, Peaking};

type Way = [f32; 3];

/// What `ToUi::Air` says.
#[derive(Clone, Copy, Default)]
pub struct Air {
    pub facing: Way,
    pub sea: f32,
    pub sea_way: Way,
    pub sea_wide: f32,
    pub fall: f32,
    pub fall_way: Way,
    pub brook: f32,
    pub brook_way: Way,
    pub brook_wide: f32,
    pub fire: f32,
    pub fire_way: Way,
    /// The pan at the fire's edge, 0 to 1.
    pub pan: f32,
    pub wind: f32,
    pub grass: f32,
    pub crickets: f32,
    pub indoors: f32,
    /// How hard it rains round about, and on a roof close overhead.
    pub rain: f32,
    pub roof: f32,
    /// The next crest at the nearest shore: in how many seconds, and how big; and how rough the sea is.
    pub wave_due: f32,
    pub wave: f32,
    pub gale: f32,
}

/// What `ToUi::Engine` says.
#[derive(Clone, Copy, Default)]
pub struct Engine {
    pub power: f32,
    pub burn: f32,
    pub speed: f32,
    pub near: f32,
    pub way: Way,
    pub aboard: bool,
    pub inside: bool,
    pub boost: bool,
    /// So much louder the burner is than it came, one for twice.
    pub louder: f32,
    /// The same for her weight, what one hears below 200 Hz.
    pub deep: f32,
    /// How fast she rolls, -1 to 1.
    pub roll: f32,
    /// She dives.
    pub under: bool,
}

struct Dice(Cell<u32>);

impl Dice {
    fn roll(&self) -> f32 {
        let mut n = self.0.get();
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.0.set(n);
        n as f32 / u32::MAX as f32
    }

    fn rand(&self, a: f32, b: f32) -> f32 {
        a + self.roll() * (b - a)
    }
}

/// A steady sound whose loudness follows the player.
struct Bed {
    level: AudioParam,
    far: AudioParam,
    at: Vec<PannerNode>,
    now: f32,
}

/// A slow wander between two values, so nothing ever repeats exactly.
struct Wander {
    /// The hum it belongs to, or nothing if it stays for good.
    of: &'static str,
    what: AudioParam,
    low: f32,
    high: f32,
    period: f32,
    next: f64,
}

struct Cricket {
    dim: Rc<GainNode>,
    pitch: f32,
    pulse: f32,
    shy: f64,
    near: bool,
    next: f64,
}

struct Engines {
    body: AudioParam,
    dull: AudioParam,
    at: PannerNode,
    roar: AudioParam,
    rush: AudioParam,
    air: AudioParam,
    low: AudioParam,
    note: AudioParam,
    tones: Vec<(AudioParam, f32)>,
}

/// The surf's own parts, which the breakers move.
struct Surf {
    wash: AudioParam,
    bright: AudioParam,
    foam: AudioParam,
    next: f64,
}

/// A short puff of filtered noise.
#[derive(Clone, Copy)]
struct Puff {
    kind: BiquadFilterType,
    from: f32,
    till: f32,
    q: f32,
    length: f32,
    gain: f32,
    attack: f32,
    delay: f32,
}

fn puff(kind: BiquadFilterType, from: f32, till: f32, q: f32, length: f32, gain: f32) -> Puff {
    Puff { kind, from, till, q, length, gain, attack: 0.002, delay: 0.0 }
}

impl Puff {
    fn attack(self, attack: f32) -> Self {
        Self { attack, ..self }
    }

    fn delay(self, delay: f32) -> Self {
        Self { delay, ..self }
    }
}

/// What is left of the world's loudness under a menu.
const HUSHED: f32 = 0.35;

pub struct Synth<C: BaseAudioContext> {
    pub ctx: C,
    now: f64,
    dice: Dice,
    noise: AudioBuffer,
    pink: AudioBuffer,
    shiver: AudioBuffer,
    out: GainNode,
    /// What goes past the water over one's ears: `below.rs`.
    clear: GainNode,
    deep: Arc<Deep>,
    walls: BiquadFilterNode,
    beds: HashMap<&'static str, Bed>,
    surf: Option<Surf>,
    fire: Rc<GainNode>,
    /// The fire's wood, without the pan at its edge.
    logs: Rc<GainNode>,
    /// The owner's own engine, for the sounds that are switched to it.
    takes: Takes,
    pub(super) nature: Option<Nature>,
    /// Until when our rain, roof and wind go on beside the engine's: `HOLDS`.
    yields: [f64; 3],
    /// Those just switched off, and when they may go: `Nature::fades`.
    fading: Vec<(f64, Nature)>,
    /// Whether the sounds of the owner's bench are wanted.
    benched: bool,
    /// Beds that can be the engine's: all that ours is made of.
    parts: HashMap<&'static str, Rc<GainNode>>,
    pan: Option<AudioParam>,
    crack: f64,
    crickets: Vec<Cricket>,
    /// The last howl, for the hill to give back: its note against a middling one, how long, and how high it broke.
    howled: [f32; 3],
    wanders: Vec<Wander>,
    /// Loops that must end some time after the sound they shake.
    ending: Vec<(f64, AudioBufferSourceNode)>,
    engines: Option<Engines>,
    /// The hum that is being put together: what is made meanwhile is kept with its name, to be ended with it.
    building: &'static str,
    loops: Vec<(&'static str, AudioBufferSourceNode)>,
    tones: Vec<(&'static str, OscillatorNode)>,
    /// Since when a hum has been silent.
    silent: HashMap<&'static str, f64>,
    embers: Option<Rc<GainNode>>,
    /// How much rock is round the listener, 0 to 1: it answers every sound.
    hollow: f32,
    /// How much noise there is from rain, water and wind, 0 to 1.
    din: f32,
    /// When a foot last fell.
    step: f64,
    /// The same thing never sounds the same twice. While a sound is being put
    /// together, everything in it is this much higher and longer than written.
    pitch: f32,
    long: f32,
    volume: f32,
    hushed: bool,
    /// How many times the usual each sound is, and `all` of them.
    pub told: HashMap<String, f32>,
}

fn chain(nodes: &[&dyn AudioNode]) {
    for pair in nodes.windows(2) {
        pair[0].connect(pair[1]);
    }
}

/// How many times the usual a sound is wanted.
fn times(told: &HashMap<String, f32>, name: &str) -> f32 {
    let one = |n: &str| told.get(n).copied().unwrap_or(1.0);
    one(name) * one("all")
}

fn turned([x, y, z]: Way, by: f32) -> Way {
    let (sin, cos) = by.sin_cos();
    [x * cos - z * sin, y, x * sin + z * cos]
}

fn bearing(by: f32) -> Way {
    turned([1.0, 0.0, 0.0], by)
}

/// Cross-fade the ends, or the loop clicks.
fn close_the_loop(d: &mut [f32], n: usize) {
    let long = d.len();
    for i in 0..n {
        let k = i as f32 / n as f32;
        d[i] = d[i] * k + d[long - n + i] * (1.0 - k);
    }
}

/// What hums in one place, how loud it is close by, and whether the walls let it through as it is: that is so for what is
/// in the same room as whoever hears it.
pub const HUMS: [(&str, f32, bool); 6] = [("forge", 0.30, true), ("coals", 0.16, true), ("hull", 0.40, false), ("lab", 0.16, true), ("portal", 0.13, true),
    ("crystal", 0.17, true)];

/// How loud the pan is with one's nose in it: over the fire where the fire has least, from 3000 up.
const PAN: f32 = 1.8;

/// How loud rain is in the open, and on the roof over you.
const RAIN: f32 = 0.30;
const ROOF: f32 = 0.34;

/// Drops that strike, `many` a second for `long` seconds, played round and round. Each rings for a moment at a pitch of its
/// own between `pitch`, as long as `rings` says for the lowest; most are soft and a few hard, as big drops are rare.
fn drops(dice: &Dice, rate: f32, long: f32, many: f32, pitch: [f32; 2], rings: f32) -> Vec<f32> {
    let len = (rate * long) as usize;
    let mut out = vec![0.0f32; len];
    for _ in 0..(many * long) as usize {
        let at = (dice.rand(0.0, 1.0) * len as f32) as usize;
        let high = pitch[0] * (pitch[1] / pitch[0]).powf(dice.rand(0.0, 1.0));
        let loud = 0.05 + 0.35 * dice.rand(0.0, 1.0).powi(4) + 1.5 * dice.rand(0.0, 1.0).powi(24);
        let (dies, turn) = (rings * (pitch[0] / high).sqrt() * dice.rand(0.7, 1.4), std::f32::consts::TAU * high / rate);
        let mut rough = 0.0;
        for n in 0..((dies * 6.0 * rate) as usize).min(len) {
            let t = n as f32 / rate;
            // The blow itself is a tick of noise; what it strikes answers.
            rough += (dice.rand(-1.0, 1.0) - rough) * 0.5;
            let struck = (t / 0.0004).min(1.0) * (-t / dies).exp();
            out[(at + n) % len] += loud * struck * ((n as f32 * turn).sin() * 0.6 + rough * 0.9 * (-t / (dies * 0.35)).exp());
        }
    }
    out
}

/// Fat round a steak: a fine wet hiss that swells and sinks, a hundred bubbles a second that burst in it,
/// most of them tiny, and now and then one that spits. The end runs on into the beginning.
fn sputter(dice: &Dice, rate: f32, seconds: f32) -> Vec<f32> {
    let len = (rate * seconds) as usize;
    let turn = std::f32::consts::TAU / len as f32;
    let (slow, quick) = (dice.rand(0.0, 6.28), dice.rand(0.0, 6.28));
    // Whole turns in one round, so that it closes.
    let lively = |i: usize| 0.66 + 0.22 * (turn * 3.0 * i as f32 + slow).sin() + 0.12 * (turn * 11.0 * i as f32 + quick).sin();
    let (mut under, mut last) = (0.0f32, 0.0f32);
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let w = dice.rand(-1.0, 1.0);
            under += (w - under) * 0.38;
            last += (w - under - last) * 0.62;
            last * 0.05 * lively(i)
        })
        .collect();
    let mut burst = |at: usize, pitch: f32, fall: f32, loud: f32| {
        let (step, mut phase) = (std::f32::consts::TAU / rate, 0.0f32);
        for n in 0..(fall * 6.0 * rate) as usize {
            let t = n as f32 / rate;
            // A bubble's note climbs as it closes; noise in it keeps it from singing.
            phase += step * pitch * (1.0 + 0.25 * (t / fall).min(2.0)) * (1.0 + 0.35 * dice.rand(-1.0, 1.0));
            out[(at + n) % len] += phase.sin() * loud * (-t / fall).exp() * (t * 6000.0).min(1.0);
        }
    };
    for _ in 0..(seconds * 100.0) as usize {
        let at = (dice.roll() * (len - 1) as f32) as usize;
        burst(at, dice.rand(2600.0, 8200.0), dice.rand(0.0006, 0.0028), lively(at) * (0.03 + 0.34 * dice.roll().powi(5)));
    }
    for _ in 0..(seconds * 0.7) as usize {
        let at = (dice.roll() * (len - 1) as f32) as usize;
        burst(at, dice.rand(1300.0, 2300.0), dice.rand(0.003, 0.007), dice.rand(0.25, 0.6));
    }
    out
}

/// Water that talks: hundreds of little bubbles, each a tone that leaps up and dies within a
/// fiftieth of a second. Those that would run over the end begin again at the front, so it loops.
fn babble(dice: &Dice, rate: f32, seconds: f32, a_second: f32) -> Vec<f32> {
    let mut all = vec![0.0f32; (rate * seconds) as usize];
    // They come in flocks, as the water swells and lets go.
    let mut swell = 0.5f32;
    for _ in 0..(seconds * a_second) as usize {
        swell += (dice.roll() - swell) * 0.2;
        let f = 1250.0 * 2f32.powf(dice.rand(-1.0, 1.0) + dice.rand(-1.0, 1.0));
        let dies = dice.rand(0.6, 1.6) * 0.010 * (900.0 / f).sqrt();
        let (loud, rise) = ((0.05 + dice.roll().powi(5)) * (0.3 + swell), dice.rand(0.05, 0.5));
        let start = (dice.roll() * all.len() as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..(dies * 6.0 * rate) as usize {
            let t = i as f32 / rate / dies;
            phase = (phase + f * (1.0 + rise * t.min(3.0)) / rate).fract();
            let at = (start + i) % all.len();
            all[at] += loud * (t * 6.0).min(1.0) * (-t).exp() * (phase * std::f32::consts::TAU).sin();
        }
    }
    let most = all.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
    all.iter_mut().for_each(|v| *v /= most);
    all
}

impl<C: BaseAudioContext> Synth<C> {
    pub fn new(ctx: C, seed: u32) -> Self {
        let rate = ctx.sample_rate();
        let dice = Dice(Cell::new(seed.max(1)));
        let of = |seconds: f32| (rate * seconds) as usize;
        let noise: Vec<f32> = (0..of(3.0)).map(|_| dice.rand(-1.0, 1.0)).collect();
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        let mut pink: Vec<f32> = (0..of(9.0))
            .map(|_| {
                let w = dice.rand(-1.0, 1.0);
                a = 0.997 * a + 0.0555 * w;
                b = 0.963 * b + 0.0751 * w;
                c = 0.57 * c + 0.1538 * w;
                (a + b + c + w * 0.05) * 0.6
            })
            .collect();
        close_the_loop(&mut pink, 4000);
        // Slow noise, for trembling: nothing real holds perfectly still.
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let mut shiver: Vec<f32> = (0..of(7.0))
            .map(|_| {
                a += (dice.rand(-1.0, 1.0) - a) * 0.012;
                b += (a - b) * 0.012;
                b
            })
            .collect();
        let most = shiver.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
        shiver.iter_mut().for_each(|v| *v /= most);
        close_the_loop(&mut shiver, 6000);
        let buffer = |d: Vec<f32>| AudioBuffer::from(vec![d], rate);

        let out = ctx.create_gain();
        out.gain().set_value(0.0);
        let walls = ctx.create_biquad_filter();
        let clear = ctx.create_gain();
        clear.gain().set_value(0.0);
        let deep = Arc::new(Deep::default());
        let options = AudioWorkletNodeOptions { number_of_inputs: 1, number_of_outputs: 1, output_channel_count: vec![2], parameter_data: Default::default(), processor_options: deep.clone(), audio_node_options: Default::default() };
        let water = AudioWorkletNode::new::<Water>(&ctx, options);
        let limit = ctx.create_dynamics_compressor();
        limit.threshold().set_value(-14.0);
        limit.ratio().set_value(5.0);
        limit.set_channel_count(2);
        let fire = ctx.create_gain();
        let mut it = Self {
            now: ctx.current_time(),
            dice,
            noise: buffer(noise),
            pink: buffer(pink),
            shiver: buffer(shiver),
            out,
            clear,
            deep,
            walls,
            beds: HashMap::new(),
            surf: None,
            logs: Rc::new(ctx.create_gain()),
            takes: Takes::default(),
            nature: None,
            yields: [0.0; 3],
            fading: Default::default(),
            benched: false,
            parts: HashMap::new(),
            fire: Rc::new(fire),
            pan: None,
            crack: 0.0,
            crickets: Vec::new(),
            howled: [1.0; 3],
            wanders: Vec::new(),
            ending: Vec::new(),
            engines: None,
            building: "",
            loops: Vec::new(),
            tones: Vec::new(),
            silent: HashMap::new(),
            embers: None,
            hollow: 0.0,
            din: 0.0,
            step: -100.0,
            pitch: 1.0,
            long: 1.0,
            volume: 0.7,
            hushed: false,
            told: HashMap::new(),
            ctx,
        };
        // Below this, small speakers only rattle.
        let rumble = it.filter(Highpass, 48.0, 0.7);
        // The limiter needs a few thousandths of a second to wake up, and a crack of thunder is through by then. What is over 0.8 is bent
        // round so that nothing comes to 1, where the sound card would cut it off; all below stays as it is. The curve reaches from -2 to 2.
        let half = it.ctx.create_gain();
        half.gain().set_value(0.5);
        let mut ceiling = it.ctx.create_wave_shaper();
        ceiling.set_curve((0..=4096).map(|i| {
            let v = i as f32 / 1024.0 - 2.0;
            v.signum() * if v.abs() < 0.8 { v.abs() } else { 0.8 + 0.19 * ((v.abs() - 0.8) / 0.19).tanh() }
        }).collect());
        chain(&[&it.out, &water, &rumble, &limit, &half, &ceiling, &it.ctx.destination()]);
        it.clear.connect(&rumble);
        it.set_volume(0.7);
        // What comes from outside goes through the walls, when there are any.
        it.walls.set_type(Lowpass);
        it.walls.frequency().set_value(20000.0);
        it.walls.q().set_value(0.3);
        it.walls.connect(&it.out);
        it.steady();
        it
    }

    fn gain(&self, v: f32) -> GainNode {
        let g = self.ctx.create_gain();
        g.gain().set_value(v);
        g
    }

    fn filter(&self, kind: BiquadFilterType, frequency: f32, q: f32) -> BiquadFilterNode {
        let mut f = self.ctx.create_biquad_filter();
        f.set_type(kind);
        f.frequency().set_value(frequency);
        f.q().set_value(q);
        f
    }

    fn looped(&mut self, of: &AudioBuffer, rate: f32) -> AudioBufferSourceNode {
        let mut s = self.ctx.create_buffer_source();
        s.set_buffer(of.clone());
        s.set_loop(true);
        s.playback_rate().set_value(rate);
        s.start_at_with_offset(self.now, self.dice.roll() as f64 * of.duration());
        s
    }

    fn noise(&mut self, rate: f32) -> AudioBufferSourceNode {
        let of = self.noise.clone();
        self.looped(&of, rate)
    }

    fn pink(&mut self, rate: f32) -> AudioBufferSourceNode {
        let of = self.pink.clone();
        self.looped(&of, rate)
    }

    fn shiver(&mut self, rate: f32) -> AudioBufferSourceNode {
        let of = self.shiver.clone();
        self.looped(&of, rate)
    }

    fn tone(&self, kind: OscillatorType, frequency: f32) -> OscillatorNode {
        let mut o = self.ctx.create_oscillator();
        o.set_type(kind);
        o.frequency().set_value(frequency);
        o
    }

    /// Where a sound comes from: `way` points to it in the world, and the listener turns
    /// (`face`), so it stays put when you look round. How loud it is from here is the game's
    /// business, so distance does nothing. The browser has the ears of a measured head here;
    /// this is plain left and right, at a fifth of the work. Plain is too plain: what is at one
    /// side would be in one ear only, and thin. A head lets low notes round to both ears, so
    /// those go to both here, and a little of the rest. Set beside the browser's, sound by sound.
    fn place(&self, way: Way, to: &dyn AudioNode) -> (GainNode, PannerNode) {
        let mut p = self.ctx.create_panner();
        p.set_panning_model(PanningModelType::EqualPower);
        p.set_distance_model(DistanceModelType::Linear);
        p.set_rolloff_factor(0.0);
        p.set_position(way[0], way[1], way[2]);
        let into = self.gain(1.0);
        chain(&[&into, &self.gain(0.7), &p, to]);
        chain(&[&into, &self.gain(0.35), to]);
        chain(&[&into, &self.filter(Lowpass, 500.0, 0.5), &self.gain(0.65), to]);
        (into, p)
    }

    fn point(&self, p: &PannerNode, way: Way) {
        for (axis, v) in [p.position_x(), p.position_y(), p.position_z()].into_iter().zip(way) {
            axis.set_target_at_time(v, self.now, 0.05);
        }
    }

    /// What a sound goes through on its way out: whatever it is made of, today; a fine
    /// tremble; and the first echoes off the ground and whatever stands near.
    fn voice(&mut self, g: f32, way: Way) -> GainNode {
        self.pitch = 2f32.powf(self.dice.rand(-1.3, 1.3) / 12.0);
        self.long = self.dice.rand(0.86, 1.18);
        let into = self.gain(g * self.dice.rand(0.80, 1.15));
        let (at, q) = (2f32.powf(self.dice.rand(8.0, 12.0)), self.dice.rand(0.6, 1.6));
        let (body, dull) = (self.filter(Peaking, at, q), self.filter(Highshelf, 3000.0, 0.7));
        body.gain().set_value(self.dice.rand(-5.0, 5.0));
        dull.gain().set_value(self.dice.rand(-5.0, 1.5));
        let (tremble, deep) = (self.gain(1.0), self.gain(self.dice.rand(0.12, 0.34)));
        let rate = self.dice.rand(0.6, 1.8);
        let shake = self.shiver(rate);
        shake.connect(&deep);
        deep.connect(tremble.gain());
        chain(&[&into, &body, &dull, &tremble, &self.place(way, &self.out).0]);
        for _ in 0..2 {
            let (late, across) = (self.ctx.create_delay(0.1), self.ctx.create_stereo_panner());
            late.delay_time().set_value(self.dice.rand(0.007, 0.045));
            across.pan().set_value(self.dice.rand(-0.6, 0.6));
            let (soft, faint) = (self.dice.rand(1200.0, 3200.0), self.dice.rand(0.02, 0.07));
            chain(&[&tremble, &late, &self.filter(Lowpass, soft, 0.7), &self.gain(faint), &across, &self.out]);
        }
        self.ending.push((self.now + 6.0, shake));
        if self.hollow > 0.05 {
            // Rock gives it back, later and duller each time.
            let mut late = 0.0;
            for n in 0..4 {
                late += self.dice.rand(0.075, 0.150);
                let (wait, across) = (self.ctx.create_delay(1.0), self.ctx.create_stereo_panner());
                wait.delay_time().set_value(late);
                across.pan().set_value(self.dice.rand(-0.8, 0.8));
                let left = 0.26 * self.hollow * 0.62f32.powi(n);
                chain(&[&tremble, &wait, &self.filter(Lowpass, 2600.0 * 0.72f32.powi(n), 0.6), &self.gain(left), &across, &self.out]);
            }
        }
        into
    }

    fn wander(&mut self, what: &AudioParam, low: f32, high: f32, period: f32) {
        self.wanders.push(Wander { of: self.building, what: what.clone(), low, high, period, next: self.now });
    }

    /// The surf and the fire lie somewhere: two places, close together or far apart. The rest
    /// is all round.
    fn bed(&mut self, name: &'static str) -> GainNode {
        let (input, level, far) = (self.gain(1.0), self.gain(0.0), self.filter(Lowpass, 16000.0, 0.3));
        // Steady sounds breathe too, each at its own pace.
        let (breath, deep) = (self.gain(1.0), self.gain(0.16));
        let pace = self.dice.rand(0.10, 0.22);
        let slow = self.shiver(pace);
        slow.connect(&deep);
        self.keep(slow);
        deep.connect(breath.gain());
        chain(&[&input, &breath, &far, &level]);
        let mut at = Vec::new();
        let places: &[f32] = match name {
            "sea" => &[0.0, 0.019],
            "fire" => &[0.0],
            "fall" => &[0.0, 0.013],
            "brook" => &[0.0, 0.017],
            _ if HUMS.iter().any(|h| h.0 == name) => &[0.0],
            _ => &[],
        };
        for late in places {
            let to: &dyn AudioNode = if name == "fire" || HUMS.iter().any(|h| h.0 == name && h.2) { &self.out } else { &self.walls };
            let ((into, p), wait) = (self.place([0.0, 0.0, -1.0], to), self.ctx.create_delay(0.1));
            wait.delay_time().set_value(*late);
            chain(&[&level, &wait, &self.gain(if places.len() > 1 { 0.7 } else { 1.0 }), &into]);
            at.push(p);
        }
        if at.is_empty() {
            // The roof is on this side of the walls.
            level.connect(if name == "roof" { &self.out } else { &self.walls });
        }
        self.beds.insert(name, Bed { level: level.gain().clone(), far: far.frequency().clone(), at, now: 0.0 });
        input
    }

    /// A bed that can fall silent for the engine's: gives where ours goes in.
    fn shared(&mut self, name: &'static str) -> Rc<GainNode> {
        let (into, ours) = (self.bed(name), Rc::new(self.gain(1.0)));
        ours.connect(&into);
        self.parts.insert(name, ours.clone());
        ours
    }

    /// All that never stops.
    fn steady(&mut self) {
        // Surf: a low body, and waves that break and hiss away.
        let sea = self.shared("sea");
        chain(&[&self.pink(0.6), &self.filter(Highpass, 90.0, 0.7), &self.filter(Lowpass, 420.0, 0.7), &self.gain(0.5), &*sea]);
        let (wash, bright) = (self.gain(0.1), self.filter(Lowpass, 900.0, 0.7));
        chain(&[&self.pink(1.0), &self.filter(Highpass, 160.0, 0.7), &bright, &wash, &*sea]);
        // Foam: every breaker hisses, and the sand goes on drinking after it.
        let foam = self.gain(0.012);
        chain(&[&self.noise(0.9), &self.filter(Bandpass, 4600.0, 0.45), &foam, &*sea]);
        self.surf = Some(Surf { wash: wash.gain().clone(), bright: bright.frequency().clone(), foam: foam.gain().clone(), next: self.now });

        // Wind: two bands of air that slide about.
        let wind = self.bed("wind");
        let (low, high) = (self.filter(Bandpass, 240.0, 0.8), self.filter(Bandpass, 700.0, 2.5));
        chain(&[&self.pink(0.8), &low, &self.gain(0.9), &wind]);
        chain(&[&self.pink(1.1), &high, &self.gain(0.22), &wind]);
        self.wander(low.frequency(), 160.0, 340.0, 3.1);
        self.wander(high.frequency(), 480.0, 980.0, 2.3);
        let grass = self.bed("grass");
        chain(&[&self.noise(1.0), &self.filter(Bandpass, 5200.0, 0.6), &self.gain(0.05), &grass]);

        let field = self.bed("crickets");
        for _ in 0..7 {
            let (side, loud) = (self.dice.rand(0.0, 6.28), self.dice.rand(0.25, 1.0));
            let dim = self.gain(loud);
            chain(&[&dim, &self.place(bearing(side), &field).0]);
            let next = self.now + self.dice.rand(0.0, 3.0) as f64;
            self.crickets.push(Cricket { dim: Rc::new(dim), pitch: self.dice.rand(4100.0, 5600.0), pulse: self.dice.rand(0.030, 0.042), shy: self.dice.rand(0.5, 4.0) as f64, near: loud > 0.7, next });
        }
        // Behind them the ones too many and too far to count: a high soft pulse.
        for (f, beat, side) in [(6900.0, 3.4, 0.6), (7900.0, 3.05, 3.5)] {
            let (v, depth, mut pulse) = (self.gain(0.016), self.gain(0.013), self.tone(OscillatorType::Sine, beat));
            pulse.start_at(self.now);
            pulse.connect(&depth);
            depth.connect(v.gain());
            chain(&[&self.noise(1.0), &self.filter(Bandpass, f, 7.0), &v, &self.place(bearing(side), &field).0]);
            self.wander(pulse.frequency(), beat * 0.96, beat * 1.04, 4.0);
        }

        // Fire: a soft roar and wood that cracks when it feels like it.
        self.fire = Rc::new(self.bed("fire"));
        self.logs.connect(&*self.fire);
        self.parts.insert("fire", self.logs.clone());
        let roar = self.gain(0.5);
        chain(&[&self.pink(0.7), &self.filter(Highpass, 110.0, 0.7), &self.filter(Lowpass, 420.0, 0.7), &roar, &*self.logs]);
        self.wander(roar.gain(), 0.3, 0.7, 0.5);
        chain(&[&self.noise(1.0), &self.filter(Bandpass, 3200.0, 0.4), &self.gain(0.022), &*self.logs]);
    }

    /// Fresh water, for whoever comes near some: most places have none, and there it costs nothing.
    /// Set beside recordings of a dozen falls and seven streams, from low to high.
    fn start_waters(&mut self) {
        let talk = AudioBuffer::from(vec![babble(&self.dice, self.ctx.sample_rate(), 11.0, 170.0)], self.ctx.sample_rate());
        // A fall: one steady roar without a note in it, and dull blows where it strikes the pool.
        let fall = self.shared("fall");
        chain(&[&self.pink(1.0), &self.filter(Highpass, 520.0, 0.7), &self.gain(0.62), &*fall]);
        chain(&[&self.noise(0.95), &self.filter(Highpass, 1000.0, 0.5), &self.filter(Lowpass, 3600.0, 0.3), &self.gain(0.28), &*fall]);
        let blows = self.looped(&talk, 0.34);
        chain(&[&blows, &self.filter(Lowpass, 700.0, 0.7), &self.gain(0.24), &*fall]);
        // A stream: a soft rush, and two voices over it that never meet at the same place again.
        let brook = self.shared("brook");
        let rush = self.filter(Highpass, 560.0, 0.7);
        chain(&[&self.pink(1.1), &rush, &self.gain(0.34), &*brook]);
        chain(&[&self.noise(0.9), &self.filter(Bandpass, 4200.0, 0.4), &self.gain(0.08), &*brook]);
        for (pace, loud) in [(1.0, 0.8), (0.713, 0.7)] {
            let voice = self.looped(&talk, pace);
            chain(&[&voice, &self.gain(loud), &*brook]);
        }
    }

    /// Rain, from the first time that it falls. Made of its drops: the many far ones run together into a soft rush,
    /// the near ones are single. On a roof every drop knocks, and no two as hard.
    fn start_rain(&mut self) {
        let rate = self.ctx.sample_rate();
        let close = AudioBuffer::from(vec![drops(&self.dice, rate, 7.0, 260.0, [900.0, 5200.0], 0.004)], rate);
        let knocks = AudioBuffer::from(vec![drops(&self.dice, rate, 9.0, 170.0, [190.0, 980.0], 0.011)], rate);
        let rain = self.bed("rain");
        chain(&[&self.pink(1.0), &self.filter(Highpass, 420.0, 0.5), &self.filter(Lowpass, 7000.0, 0.3), &self.gain(0.34), &rain]);
        chain(&[&self.noise(0.93), &self.filter(Bandpass, 3400.0, 0.3), &self.gain(0.05), &rain]);
        // At two paces, so that it is long before the same moment comes again.
        for (pace, loud) in [(1.0, 0.60), (0.77, 0.50)] {
            chain(&[&self.looped(&close, pace), &self.gain(loud), &rain]);
        }
        let roof = self.bed("roof");
        for (pace, loud) in [(1.0, 0.75), (0.71, 0.70), (1.31, 0.40)] {
            chain(&[&self.looped(&knocks, pace), &self.gain(loud), &roof]);
        }
        chain(&[&self.pink(0.6), &self.filter(Bandpass, 330.0, 0.5), &self.gain(0.16), &roof]);
    }

    /// A steak in its fat, for whoever comes near the pan. It lies at the fire, so it is heard from there.
    /// Worked out once and played round and round: a patch at a time as it went, it cost as much as all the rest.
    fn start_pan(&mut self) {
        let rate = self.ctx.sample_rate();
        let fat = AudioBuffer::from(vec![sputter(&self.dice, rate, 13.0)], rate);
        let loud = self.gain(0.0);
        // Twice, at two paces, so that it is long before the same moment comes again.
        for pace in [1.0, 0.83] {
            chain(&[&self.looped(&fat, pace), &loud]);
        }
        loud.connect(&*self.fire);
        self.pan = Some(loud.gain().clone());
    }

    /// Something that goes on by itself, kept if it is a hum's.
    fn keep(&mut self, it: AudioBufferSourceNode) {
        if !self.building.is_empty() {
            self.loops.push((self.building, it));
        }
    }

    /// Noise through one filter into a hum. Gives its filter and its loudness.
    fn blow(&mut self, pink: bool, rate: f32, kind: BiquadFilterType, at: f32, q: f32, loud: f32, to: &GainNode) -> (AudioParam, AudioParam) {
        let (from, f, v) = (if pink { self.pink(rate) } else { self.noise(rate) }, self.filter(kind, at, q), self.gain(loud));
        chain(&[&from, &f, &v, to]);
        self.keep(from);
        (f.frequency().clone(), v.gain().clone())
    }

    fn drone(&mut self, at: f32, loud: f32, to: &GainNode) -> AudioParam {
        let (mut o, v) = (self.tone(OscillatorType::Sine, at), self.gain(loud));
        chain(&[&o, &v, to]);
        o.start_at(self.now);
        self.tones.push((self.building, o));
        v.gain().clone()
    }

    /// The lasting sound of one place. It is made when somebody comes near, and taken apart again when they have gone:
    /// what is silent costs as much as what is heard.
    pub fn hum(&mut self, what: &str, gain: f32, way: Way) {
        if what == "hollow" {
            self.hollow = gain;
            return;
        }
        // A portal, as the bench has it (`sound_guns`); without the bench, as ever.
        if what == "gate" {
            // Taken over by the bench, the old hum ends: it may have begun before the bench was there.
            let taken = self.nature.as_mut().is_some_and(|n| n.bench_gate(gain, way, times(&self.told, "portal")));
            return self.hum("portal", if taken { 0.0 } else { gain }, way);
        }
        let Some(&(name, level, _)) = HUMS.iter().find(|h| h.0 == what) else { return };
        let mut gain = gain;
        if name == "forge" && self.nature.as_mut().is_some_and(|n| n.bench_forge(gain, way, times(&self.told, name))) {
            gain = 0.0;
        }
        if let Some(nature) = self.nature.as_mut().filter(|_| name == "hull") {
            nature.hull(if self.takes.water { gain * times(&self.told, name) } else { 0.0 }, way);
            if self.takes.water {
                gain = 0.0;
            }
        }
        if let Some(nature) = self.nature.as_mut().filter(|_| matches!(name, "forge" | "coals")) {
            nature.coals(name == "forge", if self.takes.things { gain * times(&self.told, name) } else { 0.0 }, way);
            if self.takes.things {
                gain = 0.0;
            }
        }
        if !self.beds.contains_key(name) {
            if gain < 0.004 {
                return;
            }
            self.building = name;
            self.start_hum(name);
            self.building = "";
        }
        self.set_bed(name, gain * level, Some((way, 0.0)));
        self.beds[name].far.set_target_at_time(700.0 + 15000.0 * gain.clamp(0.0, 1.0).sqrt(), self.now, 0.3);
        if gain >= 0.004 {
            self.silent.remove(name);
        } else {
            self.silent.entry(name).or_insert(self.now);
        }
    }

    fn start_hum(&mut self, name: &'static str) {
        let to = self.bed(name);
        match name {
            // Coals under a draught: a deep soft roar and the air that is drawn through them.
            "forge" => {
                self.blow(true, 0.6, Lowpass, 230.0, 0.7, 0.9, &to);
                let (f, v) = self.blow(true, 0.9, Bandpass, 520.0, 0.8, 0.5, &to);
                self.wander(&f, 380.0, 760.0, 2.2);
                self.wander(&v, 0.25, 0.7, 1.3);
                self.blow(false, 1.0, Bandpass, 2600.0, 0.5, 0.012, &to);
                self.embers = Some(Rc::new(to));
            }
            // The same, small and shut in behind a grate.
            "coals" => {
                let (_, v) = self.blow(true, 0.7, Bandpass, 310.0, 1.1, 1.0, &to);
                self.wander(&v, 0.6, 1.2, 0.9);
                self.blow(false, 0.8, Bandpass, 1900.0, 0.7, 0.010, &to);
            }
            // Small water that slaps under the planks, comes and goes.
            "hull" => {
                let rate = self.ctx.sample_rate();
                let laps = AudioBuffer::from(vec![babble(&self.dice, rate, 9.0, 36.0)], rate);
                for (pace, low, high) in [(0.42, 0.15, 0.95), (0.29, 0.1, 0.8)] {
                    let (lap, v) = (self.looped(&laps, pace), self.gain(low));
                    chain(&[&lap, &self.filter(Lowpass, 1500.0, 0.6), &v, &to]);
                    self.keep(lap);
                    self.wander(v.gain(), low, high, 1.1);
                }
                let (_, v) = self.blow(true, 0.8, Bandpass, 420.0, 0.6, 0.2, &to);
                self.wander(&v, 0.05, 0.45, 1.6);
            }
            // Mains, the second a hair off so that it beats slowly, and air in the ducts.
            "lab" => {
                // Measured in the game: louder than a barrel that breaks, and on good speakers a drone. So a third of that.
                for (f, g) in [(60.0, 0.08), (120.0, 0.07), (120.35, 0.04), (180.2, 0.02), (240.5, 0.012)] {
                    self.drone(f, g, &to);
                }
                self.blow(true, 0.9, Bandpass, 480.0, 0.5, 0.22, &to);
            }
            // The great crystal (note 130): two deep notes a hair apart, so that it turns over slowly, their fifth and octave, a
            // fifth over the mains of the hall so that they agree; and high above, thin as a rim of glass one strokes, notes
            // that come and go each by itself. Those are heard only close by: `hum` takes the top off what is further away.
            "crystal" => {
                for (f, g) in [(90.0, 0.34), (90.23, 0.24), (134.9, 0.13), (180.1, 0.10), (270.4, 0.05)] {
                    self.drone(f, g, &to);
                }
                for (f, low, high, slow) in [(1080.6, 0.020, 0.080, 2.6), (1621.3, 0.012, 0.050, 3.7), (2432.0, 0.004, 0.028, 3.1)] {
                    let v = self.drone(f, low, &to);
                    self.wander(&v, low, high, slow);
                }
            }
            // Three low notes that never quite agree, and a thin shimmer that wanders over them.
            "portal" => {
                for (f, g) in [(92.0, 0.24), (92.7, 0.20), (138.6, 0.16), (277.9, 0.04)] {
                    self.drone(f, g, &to);
                }
                let (f, v) = self.blow(false, 1.0, Bandpass, 1500.0, 9.0, 0.10, &to);
                self.wander(&f, 1050.0, 2300.0, 1.7);
                self.wander(&v, 0.03, 0.16, 0.9);
            }
            _ => {}
        }
    }

    fn end_hum(&mut self, name: &'static str) {
        let now = self.now;
        self.silent.remove(name);
        self.beds.remove(name);
        self.wanders.retain(|w| w.of != name);
        self.loops.retain_mut(|(of, it)| {
            if *of == name {
                it.stop_at(now);
            }
            *of != name
        });
        self.tones.retain_mut(|(of, it)| {
            if *of == name {
                it.stop_at(now);
            }
            *of != name
        });
        if name == "forge" {
            self.embers = None;
        }
    }

    /// What time it is, for what is asked next.
    pub fn at(&mut self, now: f64) {
        self.now = now;
    }

    /// Whatever is due by `now`, in seconds of the context. Call it some ten times a second or more.
    pub fn tick(&mut self, now: f64) {
        self.now = now;
        if let Some(nature) = &mut self.nature {
            nature.tick(now);
        }
        for i in 0..self.wanders.len() {
            if now >= self.wanders[i].next {
                let (to, wait) = (self.dice.rand(self.wanders[i].low, self.wanders[i].high), self.dice.rand(0.6, 1.4));
                let w = &mut self.wanders[i];
                w.what.set_target_at_time(to, now, w.period as f64 * 0.4);
                w.next = now + (w.period * wait) as f64;
            }
        }
        if let Some(surf) = &mut self.surf
            && now >= surf.next
        {
            let (big, rise) = (self.dice.rand(0.5, 1.0), self.dice.rand(1.3, 2.1) as f64);
            surf.wash.set_target_at_time(0.75 * big, now, rise * 0.45);
            surf.bright.set_target_at_time(1500.0 + 2200.0 * big, now, rise * 0.5);
            surf.foam.set_target_at_time(0.13 * big, now + rise * 0.35, rise * 0.3);
            surf.foam.set_target_at_time(0.012, now + rise * 1.5, 1.9);
            surf.wash.set_target_at_time(0.10, now + rise, 1.5);
            surf.bright.set_target_at_time(700.0, now + rise, 1.1);
            surf.next = now + self.dice.rand(5.6, 9.2) as f64; // about as often as the swash on the sand
        }
        if now >= self.crack {
            if !(self.takes.fire && self.nature.is_some()) && self.beds["fire"].now > 0.01 {
                let loud = self.dice.roll().powi(3);
                let (from, length) = (self.dice.rand(900.0, 3800.0), self.dice.rand(0.006, 0.03) + loud * 0.03);
                let logs = self.logs.clone();
                self.burst(&logs, puff(Bandpass, from, from, 1.6, length, 0.35 + loud * 1.6));
            }
            self.crack = now + if self.dice.roll() < 0.3 { self.dice.rand(0.02, 0.08) } else { self.dice.rand(0.12, 0.9) } as f64;
        }
        if let Some(embers) = self.embers.clone()
            && self.dice.roll() < 0.035
        {
            // Coal cracks seldom, small and dry.
            let from = self.dice.rand(1400.0, 4200.0);
            let (length, loud) = (self.dice.rand(0.004, 0.014), self.dice.rand(0.15, 0.9));
            self.burst(&embers, puff(Bandpass, from, from * 0.8, 1.8, length, loud));
        }
        let over: Vec<&'static str> = self.silent.iter().filter(|(_, since)| now - **since > 4.0).map(|(name, _)| *name).collect();
        over.into_iter().for_each(|name| self.end_hum(name));
        for i in 0..self.crickets.len() {
            if now >= self.crickets[i].next {
                self.sing(i);
                self.crickets[i].next = now + if self.dice.roll() < 0.08 { self.dice.rand(2.0, 6.0) } else { self.dice.rand(0.38, 0.62) } as f64;
            }
        }
        self.ending.retain_mut(|(when, shake)| {
            let over = now >= *when;
            if over {
                shake.stop();
            }
            !over
        });
    }

    /// One cricket: short trills of a high thin tone, then a rest. They fall quiet when
    /// something moves near them, and start again one by one.
    fn sing(&mut self, i: usize) {
        let c = &self.crickets[i];
        if self.beds["crickets"].now <= 0.01 || c.near && self.now - self.step < c.shy {
            return;
        }
        let (pitch, pulse, dim) = (c.pitch, c.pulse as f64, c.dim.clone());
        let mut o = self.tone(OscillatorType::Sine, pitch * self.dice.rand(0.985, 1.015));
        let v = self.gain(0.0);
        let mut t = self.now + 0.02;
        o.start_at(t);
        for _ in 0..self.dice.rand(3.0, 5.0).round() as u32 {
            v.gain().set_value_at_time(0.0, t).linear_ramp_to_value_at_time(0.05, t + pulse * 0.35).linear_ramp_to_value_at_time(0.0, t + pulse * 0.8);
            t += pulse;
        }
        chain(&[&o, &v, &*dim]);
        o.stop_at(t);
    }

    fn times(&self, name: &str) -> f32 {
        times(&self.told, name)
    }

    /// Which sounds are the engine's from now on; the others are ours again.
    pub fn nature(&mut self, takes: Takes) {
        if takes == self.takes {
            return;
        }
        let was = std::mem::replace(&mut self.takes, takes);
        self.hosts();
        // Making it took a while: ours counts from here.
        self.now = self.now.max(self.ctx.current_time());
        for (until, new) in self.yields.iter_mut().zip([takes.rain && !was.rain, takes.roof && !was.roof, takes.wind && !was.wind]) {
            if new {
                *until = self.now + HOLDS;
            }
        }
        self.steadies();
    }

    /// Begins the engine when anything of it is wanted, and lets it go when nothing is.
    fn hosts(&mut self) {
        let wanted = self.takes.any() || self.benched;
        if wanted != self.nature.is_some() {
            if let Some(old) = self.nature.take() {
                old.fades(self.now);
                self.fading.push((self.now + GONE, old));
            }
            if wanted {
                let seed = self.seed();
                self.nature = Nature::new(&self.ctx, [&self.out, &self.clear], seed, self.now).inspect_err(|e| bevy::log::error!("the sound engine: {e}; ours goes on")).ok();
            }
        }
        if let Some(nature) = &mut self.nature {
            nature.benched(self.benched);
        }
    }

    /// Whether the bench's sounds take the place of ours and the engine's.
    pub fn benched(&mut self, on: bool) {
        if on != self.benched {
            self.benched = on;
            self.hosts();
            // Making it took a while.
            self.now = self.now.max(self.ctx.current_time());
        }
    }

    fn has_bench(&self) -> bool {
        self.nature.as_ref().is_some_and(|n| n.has_bench())
    }

    /// A switch by one's own ear. Without the bench, as ever.
    pub fn switched(&mut self, what: &str, on: bool) {
        let much = times(&self.told, what);
        if !self.nature.as_mut().is_some_and(|n| n.bench_struck(what, 1.0 - f32::from(on), much)) && what != "lantern_wheel" {
            self.play("knock_light", 0.13, [0.0, -1.0, 0.0]);
        }
    }

    /// Only from the bench, too.
    pub fn heart(&mut self, loud: f32) {
        let much = loud * times(&self.told, "heart");
        self.nature.as_mut().map(|n| n.bench_struck("heart", 0.0, much));
    }

    /// The menu, only from the bench. The world is made softer under it, and these are not.
    pub fn click(&mut self, kind: Click) {
        // In rain and surf one speaks up: at one and the same loudness they were drowned there or hard in a quiet place (note 124).
        let much = times(&self.told, "menu") * if self.hushed { 1.0 / HUSHED } else { 1.0 } * (1.0 + 1.6 * self.din);
        let now = self.now;
        if let Some(nature) = &mut self.nature {
            nature.bench_click(kind, much, now);
        }
    }

    pub fn swing(&mut self, fast: f32, weight: f32) {
        if let Some(nature) = &mut self.nature {
            nature.bench_swing(fast, weight, times(&self.told, "whoosh"));
        }
    }

    fn seed(&self) -> u32 {
        (self.dice.roll() * 1e9) as u32
    }

    /// Our fire, fall, brook and sea fall silent for the engine's, or are heard again.
    fn steadies(&mut self) {
        let t = self.takes;
        let there = self.nature.is_some();
        for (name, its) in [("fire", t.fire), ("fall", t.fall), ("brook", t.brook), ("sea", t.sea)] {
            // Fresh water has no bed before one comes near some.
            let Some(ours) = self.parts.get(name) else { continue };
            let (goal, from) = if its && there { (0.0, self.now + HOLDS) } else { (1.0, self.now) };
            ours.gain().cancel_scheduled_values(self.now).set_target_at_time(goal, from, FADES);
        }
    }

    pub fn step(&mut self, foot: Foot) {
        let times = self.times("steps");
        if foot.gain >= 0.004 && self.takes.steps && self.nature.as_mut().is_some_and(|n| n.step(foot, times)) {
            self.step = self.now;
            return;
        }
        // Without the engine a step is one sound.
        if foot.part.first() {
            self.play(foot.what, foot.gain, foot.way);
        }
    }

    /// What was worked out beforehand, both ears, goes into the same mix.
    #[cfg(test)]
    pub fn also(&mut self, sides: Vec<Vec<f32>>) {
        let mut s = self.ctx.create_buffer_source();
        s.set_buffer(AudioBuffer::from(sides, self.ctx.sample_rate()));
        s.connect(&self.out);
        s.start_at(0.0);
    }

    /// The same at a time to come, in a sound that is written to a file.
    #[cfg(test)]
    pub fn step_at(&mut self, foot: Foot, when: f64) {
        match &mut self.nature {
            Some(n) => _ = n.step_in(foot, 1.0, when),
            None => {
                self.now = when;
                self.play(foot.what, foot.gain, foot.way);
            }
        }
    }

    fn set_bed(&mut self, name: &'static str, level: f32, way: Option<(Way, f32)>) {
        let level = level * self.times(name);
        let now = self.now;
        let Some(bed) = self.beds.get_mut(name) else { return };
        bed.now = level;
        bed.level.set_target_at_time(level, now, 0.18);
        let Some((way, wide)) = way else { return };
        let bed = &self.beds[name];
        for (i, p) in bed.at.iter().enumerate() {
            self.point(p, turned(way, if i > 0 { wide } else { -wide }));
        }
    }

    pub fn air(&mut self, mut a: Air) {
        let din = a.rain.max(a.roof).max(a.fall).max(1.4 * a.sea * super::nature::calmer(if a.gale.is_finite() { a.gale.clamp(0.0, 1.0) } else { 0.0 })).max(0.6 * a.wind);
        self.din = if din.is_finite() { din.clamp(0.0, 1.0) } else { 0.0 };
        self.fading.retain(|(until, _)| *until > self.now);
        if let Some(nature) = &mut self.nature {
            let its = self.takes;
            nature.still = self.now - self.step;
            nature.air(&a, its, self.hollow, self.now, |name| times(&self.told, name));
            for ((its, much), until) in [(its.rain, &mut a.rain), (its.roof, &mut a.roof), (its.wind, &mut a.wind)].into_iter().zip(self.yields) {
                // What is no number would stop ours for good.
                if its && (self.now >= until || !much.is_finite()) {
                    *much = 0.0;
                }
            }
        }
        let ear = self.ctx.listener();
        for (axis, v) in [ear.forward_x(), ear.forward_y(), ear.forward_z()].into_iter().zip(a.facing) {
            axis.set_target_at_time(v, self.now, 0.03);
        }
        // In a house the walls keep most of the outside out, and all its brightness.
        if self.takes.crickets && self.nature.is_some() {
            a.crickets = 0.0;
        }
        let i = a.indoors;
        self.walls.frequency().set_target_at_time(20000.0 * (480.0f32 / 20000.0).powf(i), self.now, 0.2);
        let (sea, wind, grass, crickets) = (a.sea * (1.0 - 0.35 * i), a.wind * (1.0 - 0.45 * i), a.grass * (1.0 - i), a.crickets * (1.0 - 0.8 * i));
        self.set_bed("sea", 0.035 + 0.55 * sea, Some((a.sea_way, 0.25 + 1.1 * a.sea_wide)));
        if a.fall.max(a.brook) > 0.004 && !self.beds.contains_key("fall") {
            self.start_waters();
            self.steadies();
        }
        self.set_bed("fall", a.fall * (1.0 - 0.4 * i) * 0.9, Some((a.fall_way, 0.12 + 0.6 * a.fall)));
        self.set_bed("brook", a.brook * (1.0 - 0.7 * i) * 0.45, Some((a.brook_way, 0.15 + 1.1 * a.brook_wide)));
        for (name, loud) in [("fall", a.fall), ("brook", a.brook)] {
            if let Some(bed) = self.beds.get(name) {
                bed.far.set_target_at_time(1100.0 + 15000.0 * loud.sqrt(), self.now, 0.3);
            }
        }
        self.set_bed("crickets", crickets * 0.42, None);
        if a.rain.max(a.roof) > 0.004 && !self.beds.contains_key("rain") {
            self.start_rain();
        }
        // It begins as single drops and a whisper; through walls it is only a murmur.
        self.set_bed("rain", (0.10 + 0.90 * a.rain).min(a.rain * 8.0) * (1.0 - 0.60 * i) * RAIN, None);
        // In a room there are boards, slates and air between: a soft drumming, no more. Under canvas or an open shed one hears each drop.
        self.set_bed("roof", a.roof.powf(1.3) * (1.0 - 0.55 * i) * ROOF, None);
        if let Some(bed) = self.beds.get("roof") {
            bed.far.set_target_at_time(9000.0 * (420.0f32 / 9000.0).powf(i), self.now, 0.3);
        }
        if let Some(bed) = self.beds.get("rain") {
            bed.far.set_target_at_time(1200.0 + 14000.0 * a.rain.sqrt(), self.now, 0.4);
        }
        self.set_bed("fire", a.fire * 0.55, Some((a.fire_way, 0.0)));
        if a.pan > 0.004 && self.pan.is_none() {
            self.start_pan();
        }
        if let Some(pan) = &self.pan {
            pan.set_target_at_time(a.pan * PAN, self.now, 0.3);
        }
        self.set_bed("wind", wind.min(1.0) * 0.16, None);
        self.set_bed("grass", grass * wind * 0.2, None);
        // Far off, only the low part arrives.
        self.beds["sea"].far.set_target_at_time(700.0 + 13000.0 * sea, self.now, 0.3);
        self.beds["fire"].far.set_target_at_time(900.0 + 14000.0 * a.fire, self.now, 0.3);
    }

    /// The ship's engines: air dragged through vanes, a low beat under it, and a thin note on
    /// top that climbs as they do.
    fn start_engines(&mut self) -> Engines {
        let (body, dull, (into, at)) = (self.gain(0.0), self.filter(Lowpass, 900.0, 0.4), self.place([0.0, 0.0, -1.0], &self.out));
        chain(&[&body, &dull, &into]);
        let (roar, rush) = (self.filter(Bandpass, 180.0, 0.6), self.filter(Bandpass, 900.0, 0.5));
        let (air, low, note) = (self.gain(0.0), self.gain(0.0), self.gain(0.0));
        chain(&[&self.pink(0.7), &roar, &low, &body]);
        chain(&[&self.noise(0.8), &rush, &air, &body]);
        // Two pods, never quite in step.
        let tones = [(1.0, OscillatorType::Triangle, 1.0), (1.012, OscillatorType::Triangle, 1.0), (2.02, OscillatorType::Sine, 0.25)]
            .map(|(by, kind, g)| {
                let mut o = self.tone(kind, 440.0);
                chain(&[&o, &self.gain(g), &note]);
                o.start_at(self.now);
                (o.frequency().clone(), by)
            })
            .to_vec();
        let (uneven, deep) = (self.gain(1.0), self.gain(0.14));
        self.shiver(0.9).connect(&deep);
        deep.connect(uneven.gain());
        chain(&[&note, &uneven, &body]);
        Engines { body: body.gain().clone(), dull: dull.frequency().clone(), at, roar: roar.frequency().clone(), rush: rush.frequency().clone(), air: air.gain().clone(), low: low.gain().clone(), note: note.gain().clone(), tones }
    }

    /// The Skimmer, only from the bench.
    pub fn skims(&mut self, skims: &Skims) {
        let much = times(&self.told, "skimmer");
        if let Some(nature) = &mut self.nature {
            nature.bench_skims(skims, much);
        }
    }

    pub fn engine(&mut self, e: Engine) {
        let benched = self.has_bench();
        if let Some(nature) = &mut self.nature {
            nature.bench_ship(&e, times(&self.told, "engine"));
        }
        if self.engines.is_none() {
            if e.power <= 0.0 || benched {
                return;
            }
            self.engines = Some(self.start_engines());
        }
        let loud = if benched { 0.0 } else { (e.power * 4.0).min(1.0) * (0.62 + 0.45 * e.burn) * e.near * 0.5 * self.times("engine") };
        let Some(it) = &self.engines else { return };
        let (power, fast) = (e.power, (e.speed / 38.0).min(1.0));
        let set = |what: &AudioParam, v: f32| {
            what.set_target_at_time(v, self.now, 0.12);
        };
        set(&it.body, loud);
        set(&it.low, 0.35 + 0.3 * power + 0.45 * e.burn);
        set(&it.air, 0.02 + 0.05 * power * power + 0.12 * fast * fast + 0.13 * e.burn);
        set(&it.note, 0.030 * (0.4 + power));
        set(&it.roar, 90.0 + 210.0 * power);
        set(&it.rush, 500.0 + 1500.0 * power + 700.0 * fast);
        for (o, by) in &it.tones {
            set(o, (62.0 + 118.0 * power + 16.0 * fast) * by);
        }
        // Under the hood only the low part gets in; far off, the same.
        set(&it.dull, if e.inside { 620.0 + 500.0 * fast } else { 500.0 + 7000.0 * e.near });
        self.point(&it.at, e.way);
    }

    fn burst(&mut self, to: &GainNode, p: Puff) {
        let t = self.now + (p.delay * self.long) as f64;
        let bent = self.pitch * self.dice.rand(0.97, 1.03);
        let (from, till) = (p.from * bent, p.till * bent);
        let (length, attack) = ((p.length * self.long * self.dice.rand(0.92, 1.08)) as f64, p.attack as f64);
        let mut s = self.ctx.create_buffer_source();
        s.set_buffer(self.noise.clone());
        s.playback_rate().set_value(self.dice.rand(0.85, 1.15));
        let (f, v) = (self.filter(p.kind, from, p.q), self.gain(0.0));
        f.frequency().set_value_at_time(from, t).exponential_ramp_to_value_at_time(till.max(30.0), t + length);
        v.gain().set_value_at_time(0.0, t).linear_ramp_to_value_at_time(p.gain, t + attack).exponential_ramp_to_value_at_time(0.0001, t + attack + length);
        chain(&[&s, &f, &v, to]);
        s.start_at_with_offset(t, self.dice.roll() as f64 * 2.5);
        s.stop_at(t + attack + length + 0.02);
    }

    /// A struck thing ringing for a moment.
    fn ring(&mut self, to: &GainNode, from: f32, till: f32, length: f32, gain: f32, delay: f32) {
        let t = self.now + (delay * self.long) as f64;
        let bent = self.pitch * self.dice.rand(0.985, 1.015);
        let length = (length * self.long * self.dice.rand(0.9, 1.1)) as f64;
        let (mut o, v) = (self.tone(OscillatorType::Sine, from * bent), self.gain(0.0));
        // Struck things buzz a little: the note itself is not quite steady.
        let (rate, cents) = (self.dice.rand(1.5, 4.0), self.gain(self.dice.rand(8.0, 30.0)));
        let mut buzz = self.shiver(rate);
        buzz.connect(&cents);
        cents.connect(o.detune());
        buzz.stop_at(t + length + 0.02);
        o.frequency().set_value_at_time(from * bent, t).exponential_ramp_to_value_at_time(till * bent, t + length);
        v.gain().set_value_at_time(0.0, t).linear_ramp_to_value_at_time(gain, t + 0.003).exponential_ramp_to_value_at_time(0.0001, t + length);
        chain(&[&o, &v, to]);
        o.start_at(t);
        o.stop_at(t + length + 0.02);
    }

    /// A throat: a buzzy tone that leaps up at once and slides down slowly, brightest two or
    /// three times above its own note. Shaped after a herring gull (XC707075).
    fn cry(&mut self, to: &GainNode, f: f32, long: f32, g: f32, delay: f32) {
        let t = self.now + delay as f64;
        let f = f * self.pitch.sqrt() * self.dice.rand(0.985, 1.015);
        let end = t + long as f64;
        let (mut o, mut shake) = (self.tone(OscillatorType::Sawtooth, f * 0.72), self.tone(OscillatorType::Sine, self.dice.rand(26.0, 38.0)));
        let (depth, v) = (self.gain(f * 0.012), self.gain(0.0));
        let (low, beak, top) = (self.filter(Highpass, f * 1.2, 0.5), self.filter(Peaking, f * 2.3, 1.2), self.filter(Peaking, f * 3.4, 1.5));
        beak.gain().set_value(13.0);
        top.gain().set_value(8.0);
        o.frequency()
            .set_value_at_time(f * 0.72, t)
            .exponential_ramp_to_value_at_time(f * 1.12, t + 0.035)
            .exponential_ramp_to_value_at_time(f * 0.95, t + long as f64 * 0.35)
            .exponential_ramp_to_value_at_time(f * 0.80, end);
        shake.connect(&depth);
        depth.connect(o.frequency());
        // It cracks and wavers like any voice.
        let (rate, cents) = (self.dice.rand(2.0, 5.0), self.gain(self.dice.rand(25.0, 70.0)));
        let mut waver = self.shiver(rate);
        waver.connect(&cents);
        cents.connect(o.detune());
        waver.stop_at(end + 0.02);
        v.gain().set_value_at_time(0.0, t).linear_ramp_to_value_at_time(g, t + 0.03).linear_ramp_to_value_at_time(g * 0.7, t + long as f64 * 0.75).exponential_ramp_to_value_at_time(0.0001, end);
        chain(&[&o, &low, &beak, &top, &self.filter(Lowpass, 7000.0, 0.7), &v, to]);
        // Breath in it: no throat is a clean note.
        self.burst(to, puff(Bandpass, f * 2.4, f * 1.8, 1.2, long, g * 0.35).attack(0.02).delay(delay));
        for o in [&mut o, &mut shake] {
            o.start_at(t);
            o.stop_at(end + 0.02);
        }
    }

    /// The werewolf's howl. Beside a wolf's (Wolf_howls.ogg, Wikimedia Commons, public domain): the voice breaks upward at once,
    /// then stays on one note for seconds, sinking a little, and is nearly a pure tone, the next ones 20 dB and more under it.
    /// His is a third lower and longer, sags at the end like a man's, and has more throat in it close by.
    fn howl(&mut self, to: &GainNode, loud: f32, back: bool) {
        if !back {
            self.howled = [self.dice.rand(0.92, 1.08), self.dice.rand(4.3, 5.4), self.dice.rand(1.30, 1.48)];
        }
        let [pitch, long, high] = self.howled;
        let f = 262.0 * pitch;
        // Share of the whole, and the note there.
        let line = [(0.0, 0.62), (0.05, 0.86), (0.10, high), (0.17, high * 0.97), (0.215, 1.05), (0.45, 1.0), (0.70, 0.965), (0.86, 0.90), (1.0, 0.60)];
        let swell = [(0.0, 0.0), (0.05, 0.35), (0.11, 0.9), (0.24, 0.8), (0.5, 1.0), (0.72, 0.8), (0.88, 0.35), (1.0, 0.0)];
        let (rate, cents) = (self.dice.rand(1.6, 2.6), self.gain(130.0));
        let mut waver = self.shiver(rate);
        waver.connect(&cents);
        // Off a hill it comes from many places, each a little later: the first is not even the loudest.
        let from: &[(f32, f32)] = if back { &[(0.0, 0.45), (0.23, 0.55), (0.57, 0.30)] } else { &[(0.0, 1.0)] };
        for &(late, share) in from {
            let t = self.now + late as f64;
            let end = t + long as f64;
            let v = self.gain(0.0);
            for (at, g) in swell {
                v.gain().linear_ramp_to_value_at_time(0.42 * g * share, t + (at * long) as f64);
            }
            chain(&[&v, &self.filter(Lowpass, if back { 520.0 } else { 700.0 + 2600.0 * loud.min(1.0) }, 0.6), to]);
            for (k, g) in [(1.0, 1.0), (2.0, 0.24), (3.0, 0.15), (4.0, 0.06)].into_iter().take(if back { 2 } else { 4 }) {
                let (mut o, much) = (self.tone(OscillatorType::Sine, f * line[0].1 * k), self.gain(g));
                o.frequency().set_value_at_time(f * line[0].1 * k, t);
                for pair in line.windows(2) {
                    // A throat turns no corners.
                    for n in 1..=4 {
                        let s = n as f32 / 4.0;
                        let (at, by) = (pair[0].0 + (pair[1].0 - pair[0].0) * s, pair[0].1 + (pair[1].1 - pair[0].1) * s * s * (3.0 - 2.0 * s));
                        o.frequency().linear_ramp_to_value_at_time(f * by * k, t + (at * long) as f64);
                    }
                }
                cents.connect(o.detune());
                chain(&[&o, &much, &v]);
                o.start_at(t);
                o.stop_at(end + 0.02);
            }
        }
        waver.stop_at(self.now + long as f64 + 0.7);
        if !back {
            // Breath that goes along, and the last of it.
            self.long = 1.0;
            self.burst(to, puff(Bandpass, f * 2.2, f * 1.7, 1.4, long * 0.8, 0.06).attack(0.5));
        }
    }

    /// A throat that rattles: a low note whose every other beat is weaker, heard through a chest and an open mouth.
    fn growl(&mut self, to: &GainNode) {
        let (t, long, f) = (self.now, self.dice.rand(1.5, 2.4) as f64, self.dice.rand(50.0, 62.0));
        let end = t + long;
        let (v, uneven, half) = (self.gain(0.0), self.gain(0.62), self.gain(0.38));
        v.gain().linear_ramp_to_value_at_time(0.55, t + 0.35).linear_ramp_to_value_at_time(0.9, t + long * 0.6).exponential_ramp_to_value_at_time(0.0001, end);
        let (rate, cents) = (self.dice.rand(3.0, 5.0), self.gain(170.0));
        let mut waver = self.shiver(rate);
        waver.connect(&cents);
        let beat = self.tone(OscillatorType::Square, f * 0.5);
        beat.connect(&half);
        half.connect(uneven.gain());
        for (at, q, g) in [(150.0, 1.2, 0.20), (410.0, 2.6, 0.62), (880.0, 3.2, 0.50), (1700.0, 2.5, 0.22)] {
            chain(&[&uneven, &self.filter(Bandpass, at, q), &self.gain(g), &v]);
        }
        chain(&[&v, to]);
        let mut all = vec![beat];
        for by in [1.0, 1.017] {
            let o = self.tone(OscillatorType::Sawtooth, f * by);
            o.frequency().set_value_at_time(f * by, t).linear_ramp_to_value_at_time(f * by * 1.16, t + long * 0.55).linear_ramp_to_value_at_time(f * by * 0.86, end);
            chain(&[&o, &self.gain(0.5), &uneven]);
            all.push(o);
        }
        for mut o in all {
            cents.connect(o.detune());
            o.start_at(t);
            o.stop_at(end + 0.02);
        }
        waver.stop_at(end + 0.02);
        self.long = 1.0;
        self.burst(to, puff(Bandpass, 700.0, 460.0, 0.9, long as f32 * 0.7, 0.16).attack(0.4));
    }

    fn bubbles(&mut self, to: &GainNode, count: u32, loud: f32) {
        for _ in 0..count {
            let f = self.dice.rand(320.0, 900.0);
            let (till, length, gain, delay) = (f * self.dice.rand(1.4, 2.1), self.dice.rand(0.03, 0.08), loud * self.dice.rand(0.3, 1.0), self.dice.rand(0.05, 0.4));
            self.ring(to, f, till, length, gain, delay);
        }
    }

    /// The songbirds round about. Ours never had any.
    pub fn songs(&mut self, birds: &[Option<Perch>]) {
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.songs) {
            nature.songs(birds, times(&self.told, "birds"));
        }
    }

    /// Something falls into water, so far off.
    pub fn ways(&mut self, ways: Option<crate::messages::Ways>) {
        if let Some(nature) = &mut self.nature {
            let echo = times(&self.told, "echo").clamp(0.0, 4.0);
            nature.ways(ways.map(|mut w| {
                w.room.level = w.room.level.map(|l| l * echo);
                w
            }));
        }
    }

    /// The ears go under water, or come up again.
    pub fn under(&mut self, deep: f32, pull: Option<f32>, swims: bool) {
        self.deep.set(deep);
        if let Some(nature) = &mut self.nature {
            nature.under(deep, pull, swims, times(&self.told, "under_water"));
        }
    }

    pub fn knock(&mut self, knock: Knock) {
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.things) {
            return nature.knock(knock, times(&self.told, knock.old.0));
        }
        self.play(knock.old.0, knock.old.1, knock.old.2);
    }

    pub fn shard(&mut self, shard: &crate::rings::Shard) {
        let (times, now) = (times(&self.told, "shards"), self.now);
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.things) {
            nature.shard(shard, times, now);
        }
    }

    /// A loose thing is struck, dragged or rolls.
    pub fn touch(&mut self, touch: &crate::rings::Touch) {
        let (times, now) = (times(&self.told, "things"), self.now);
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.things) {
            return nature.touch(touch, times, now);
        }
        if touch.blow > 0.0 {
            let far = touch.off.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.01);
            self.play(if touch.size > 0.25 { "knock_heavy" } else { "knock_light" }, touch.blow / (1.0 + far / 7.0), touch.off.map(|v| v / far));
        }
    }

    pub fn happens(&mut self, what: &str, loud: f32, off: Way, old: (f32, Way)) {
        if self.nature.as_mut().is_some_and(|n| n.bench_happens(what, loud * times(&self.told, what), off, self.now)) {
            return;
        }
        if of_the_guns(what) {
            return self.play(what, old.0, old.1);
        }
        // Air is no thing that is knocked on: the engine would ring metal for it.
        if matches!(what, "hiss" | "whoosh") {
            return self.play(what, old.0, old.1);
        }
        let takes = if what == "drip" { self.takes.water } else { self.takes.things };
        if let Some(nature) = self.nature.as_mut().filter(|_| takes) {
            return nature.happens(what, loud, off, times(&self.told, what));
        }
        self.play(what, old.0, old.1);
    }

    pub fn utters(&mut self, who: usize, says: crate::voice::Says, much: f32, seed: u32, off: Way) {
        let times = times(&self.told, "voice");
        if let Some(nature) = &mut self.nature {
            nature.utters(who, says, much, seed, off, times);
        }
    }

    /// Lightning struck there, this moment.
    pub fn thunder(&mut self, seed: u32, top: Way, foot: Way) {
        let (times, now) = (times(&self.told, "thunder"), self.now);
        if let Some(nature) = &mut self.nature {
            nature.thunder(seed, top, foot, times, now);
        }
    }

    /// Without the bench a tree is only knocked over: `Knock` says that.
    pub fn tree(&mut self, what: &str, turns: [f32; 3], off: Way) {
        let (times, now) = (times(&self.told, what), self.now);
        if let Some(nature) = &mut self.nature {
            nature.bench_tree(what, turns, off, times, now);
        }
    }

    pub fn splash(&mut self, strength: f32, off: Way) {
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.water) {
            return nature.splash(strength, off, times(&self.told, "splash"));
        }
        let far = off.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way = if far > 1e-4 { off.map(|v| v / far) } else { [0.0, -1.0, 0.0] };
        self.play("splash", strength.min(2.0) / (1.0 + (far / 9.0).powi(2)), way);
    }

    pub fn play(&mut self, what: &str, gain: f32, way: Way) {
        if gain < 0.004 || !SOUNDS.contains(&what) {
            return;
        }
        // The bench's sword is heard by how it moves: `swing`.
        if what == "whoosh" && self.has_bench() {
            return;
        }
        if what == "gull" && self.takes.gull && self.nature.as_mut().is_some_and(|n| n.gull(gain, way, times(&self.told, what))) {
            return;
        }
        if let Some(nature) = self.nature.as_mut().filter(|_| self.takes.water && matches!(what, "drip" | "oar")) {
            return nature.wet(what, gain, way, times(&self.told, what));
        }
        let foot = what.starts_with("step_") || what.starts_with("slide_");
        if foot {
            self.step = self.now;
        }
        let g = gain * self.times(if foot { "steps" } else { what });
        let to = self.voice(g * 0.38, way);
        self.make(what, &to, g.min(1.5));
        (self.pitch, self.long) = (1.0, 1.0);
    }

    fn make(&mut self, what: &str, to: &GainNode, loud: f32) {
        macro_rules! r {
            ($a:expr, $b:expr) => {
                self.dice.rand($a, $b)
            };
        }
        macro_rules! burst {
            ($p:expr) => {{
                let p = $p;
                self.burst(to, p)
            }};
        }
        match what {
            // A heel, then the toe a moment later: one thud is not a foot.
            "step_sand" => {
                let toe = r!(0.09, 0.13);
                burst!(puff(Bandpass, r!(900.0, 1400.0), 500.0, 0.7, 0.08, r!(0.35, 0.5)).attack(0.015));
                burst!(puff(Bandpass, r!(1700.0, 2500.0), 1100.0, 0.6, 0.12, r!(0.2, 0.34)).attack(0.035).delay(toe));
            }
            "step_grass" => {
                burst!(puff(Bandpass, r!(2400.0, 3400.0), 1500.0, 0.5, 0.09, r!(0.12, 0.2)).attack(0.03));
                burst!(puff(Bandpass, r!(2800.0, 4200.0), 1900.0, 0.5, 0.13, r!(0.14, 0.24)).attack(0.04).delay(r!(0.08, 0.12)));
                burst!(puff(Lowpass, 260.0, 110.0, 0.7, 0.08, 0.45));
            }
            "step_dirt" => {
                burst!(puff(Lowpass, r!(380.0, 520.0), 130.0, 0.7, 0.09, 0.7));
                let f = r!(1700.0, 2600.0);
                burst!(puff(Bandpass, f, f, 0.8, 0.07, r!(0.12, 0.22)).attack(0.012).delay(r!(0.08, 0.12)));
            }
            "step_stone" => {
                burst!(puff(Bandpass, r!(1500.0, 2100.0), 700.0, 1.2, 0.045, 0.55));
                burst!(puff(Lowpass, 330.0, 120.0, 0.7, 0.06, 0.5));
                burst!(puff(Bandpass, r!(2200.0, 3200.0), 1500.0, 0.9, 0.05, r!(0.12, 0.22)).attack(0.01).delay(r!(0.08, 0.12)));
            }
            "step_wood" => {
                let f = r!(92.0, 124.0);
                self.ring(to, f, f * 0.82, 0.14, 0.55, 0.0);
                self.ring(to, f * 2.7, f * 2.4, 0.06, 0.14, 0.0);
                burst!(puff(Lowpass, r!(700.0, 1100.0), 220.0, 0.7, 0.05, 0.35));
                // A board complains.
                if self.dice.roll() < 0.09 {
                    let (from, till) = (r!(380.0, 520.0), r!(300.0, 620.0));
                    self.ring(to, from, till, 0.22, 0.018, 0.0);
                }
            }
            // A piece of a slide: swells and dies so slowly that the next one is there before it has gone.
            "slide_sand" | "slide_grass" | "slide_dirt" => {
                burst!(puff(Bandpass, r!(1500.0, 2100.0), r!(1100.0, 1500.0), 0.5, 0.46, r!(0.13, 0.17)).attack(0.18));
                burst!(puff(Lowpass, r!(300.0, 420.0), 220.0, 0.7, 0.42, 0.13).attack(0.16));
            }
            "slide_stone" | "slide_wood" => {
                burst!(puff(Bandpass, r!(900.0, 1300.0), r!(750.0, 1000.0), 0.8, 0.46, r!(0.15, 0.19)).attack(0.18));
                burst!(puff(Bandpass, r!(2600.0, 3400.0), 2300.0, 0.9, 0.40, r!(0.03, 0.06)).attack(0.16));
            }
            // A piece of a ride along a cable: a wheel on a wire, the higher the faster one goes (`loud`). The next piece begins before it ends.
            "wire" => {
                let high = 0.7 + 0.6 * loud;
                burst!(puff(Bandpass, r!(1900.0, 2100.0) * high, r!(1850.0, 2050.0) * high, 3.0, 0.34, r!(0.20, 0.25)).attack(0.14));
                burst!(puff(Bandpass, r!(420.0, 470.0) * high, 430.0 * high, 2.0, 0.34, r!(0.22, 0.27)).attack(0.14));
            }
            "step_water" => {
                burst!(puff(Bandpass, r!(700.0, 1100.0), 1900.0, 0.8, 0.24, 0.45).attack(0.03));
                self.bubbles(to, 3, 0.10);
            }
            "splash" => {
                burst!(puff(Bandpass, 1500.0, 600.0, 0.5, 0.25 + 0.35 * loud, 0.9).attack(0.008));
                burst!(puff(Highpass, 3500.0, 3500.0, 0.7, 0.5 * loud + 0.1, 0.16).attack(0.05).delay(0.05));
                self.ring(to, 190.0, 70.0, 0.16, 0.4 * loud, 0.0);
                self.bubbles(to, 4 + (loud * 5.0).round() as u32, 0.16);
            }
            "flare" => {
                burst!(puff(Lowpass, 300.0, 1100.0, 0.7, 1.4, 0.8).attack(0.18));
                for _ in 0..9 {
                    let f = r!(1800.0, 4200.0);
                    burst!(puff(Bandpass, f, f, 2.0, r!(0.01, 0.04), r!(0.2, 0.7)).delay(r!(0.05, 1.6)));
                }
            }
            "hiss" => {
                burst!(puff(Highpass, 2600.0, 5200.0, 0.7, 0.7, 0.35).attack(0.01));
                self.bubbles(to, 4, 0.08);
            }
            "catch" => burst!(puff(Bandpass, 500.0, 1400.0, 0.6, 0.35, 0.35).attack(0.09)),
            // Leather and wood working in the lock.
            "oar" => {
                let f = r!(240.0, 330.0);
                self.ring(to, f, f * 1.22, 0.16, 0.05, 0.0);
                burst!(puff(Bandpass, f * 3.0, f * 3.8, 6.0, 0.18, 0.16).attack(0.05));
                self.ring(to, 118.0, 96.0, 0.09, 0.28, 0.02);
            }
            // One long call that breaks upward, or the laughing run down.
            "gull" => {
                let (laugh, pitch) = (self.dice.roll() < 0.45, r!(0.92, 1.1));
                let calls = if laugh { r!(4.0, 7.0) } else { r!(1.0, 3.0) }.round();
                let mut when = 0.0;
                for i in 0..calls as u32 {
                    let i = i as f32;
                    let long = if laugh { r!(0.16, 0.22) } else { r!(0.38, 0.6) };
                    let f = pitch * if laugh { 1420.0 - i * 40.0 } else { 1330.0 };
                    self.cry(to, f, long, if laugh { 0.10 } else { 0.13 } * (1.0 - i / (calls * 1.6)), when);
                    when += long + if laugh { r!(0.05, 0.09) } else { r!(0.25, 0.5) };
                }
            }
            "rung" => {
                let f = r!(520.0, 760.0);
                self.ring(to, f, f, 0.09, 0.16, 0.0);
                burst!(puff(Lowpass, 700.0, 180.0, 0.7, 0.05, 0.45));
            }
            // Rollers in a dry rail, then the stop.
            "hood" => {
                burst!(puff(Bandpass, 700.0, 1500.0, 1.1, 0.75, 0.35).attack(0.12));
                burst!(puff(Bandpass, 2600.0, 3100.0, 5.0, 0.6, 0.06).attack(0.2));
                self.ring(to, 150.0, 120.0, 0.14, 0.5, 0.8);
            }
            "legs" => {
                burst!(puff(Bandpass, 380.0, 620.0, 3.0, 0.95, 0.28).attack(0.1));
                self.ring(to, 130.0, 104.0, 0.16, 0.5, 0.95);
            }
            "touchdown" => {
                self.ring(to, 74.0, 52.0, 0.32, 0.8, 0.0);
                burst!(puff(Lowpass, 480.0, 110.0, 0.7, 0.22, 0.7 * loud + 0.2));
                burst!(puff(Bandpass, 1900.0, 900.0, 0.8, 0.4, 0.12).attack(0.05).delay(0.05));
            }
            // A blade through the air: it rises to where it is fastest and falls again. Whoever swings something heavy says so by `loud`.
            "whoosh" => {
                let f = 1150.0 - 650.0 * loud;
                burst!(puff(Bandpass, f * 0.6, f * 1.7, 1.3, 0.12, 1.5).attack(0.07));
                burst!(puff(Bandpass, f * 1.6, f * 0.5, 1.1, 0.18, 1.2).attack(0.04).delay(0.08));
            }
            // Straw round a post: a dull blow, and stalks that break after it.
            "straw" => {
                self.ring(to, 105.0, 70.0, 0.11, 0.4, 0.0);
                burst!(puff(Lowpass, 620.0, 150.0, 0.7, 0.09, 0.8));
                for i in 0..7 {
                    let (f, g, d) = (r!(1900.0, 4800.0), r!(0.25, 0.8), 0.012 + i as f32 * 0.022 + r!(0.0, 0.02));
                    burst!(puff(Bandpass, f, f * 0.7, 2.2, 0.03, g).delay(d));
                }
            }
            // An old hinge: it catches and lets go, ever slower towards the end, and the wood round it hums.
            "creak" => {
                let (mut t, mut gap, f) = (0.0, r!(0.020, 0.028), r!(420.0, 560.0));
                while t < 0.85 {
                    let bow = (t / 0.85 * std::f32::consts::PI).sin().max(0.05);
                    let f = f * (1.0 + 0.3 * bow) * r!(0.93, 1.07);
                    self.ring(to, f, f * 0.94, 0.03, 0.26 * bow, t);
                    self.ring(to, f * 2.7, f * 2.6, 0.018, 0.10 * bow, t);
                    burst!(puff(Bandpass, f * 3.1, f * 2.4, 4.0, 0.014, 0.6 * bow).delay(t));
                    t += gap * r!(0.65, 1.5);
                    gap *= 1.02;
                }
            }
            // The leaf meets its frame, and the latch falls in.
            "door_shut" => {
                self.ring(to, 92.0, 66.0, 0.16, 0.5, 0.0);
                burst!(puff(Lowpass, 700.0, 140.0, 0.7, 0.08, 0.8));
                burst!(puff(Bandpass, 2300.0, 1700.0, 3.0, 0.02, 0.9).delay(0.05));
            }
            // A dolphin comes up: out in a burst, and a short breath in.
            "blow" => {
                burst!(puff(Bandpass, 1050.0, 420.0, 0.9, 0.30, 1.1).attack(0.015));
                burst!(puff(Bandpass, 2900.0, 1900.0, 0.8, 0.2, 0.22).attack(0.01));
                burst!(puff(Bandpass, 800.0, 1500.0, 1.6, 0.18, 0.45).attack(0.09).delay(0.36));
            }
            // The seal, through wet nostrils: they flutter.
            "snort" => {
                for i in 0..6 {
                    let d = i as f32 * r!(0.035, 0.045);
                    burst!(puff(Bandpass, r!(480.0, 760.0), 330.0, 1.4, 0.05, 1.3 - 0.17 * i as f32).attack(0.008).delay(d));
                }
                burst!(puff(Bandpass, 1300.0, 700.0, 0.8, 0.3, 0.5).attack(0.03));
            }
            // The anvil: a short dull blow, and steel that rings on, high and clean.
            "anvil" => {
                let f = r!(1010.0, 1090.0);
                for (by, g, long) in [(1.0, 0.42, 1.5), (1.006, 0.25, 1.2), (2.31, 0.30, 1.0), (3.74, 0.16, 0.6), (5.42, 0.08, 0.35)] {
                    self.ring(to, f * by, f * by * 0.998, long * (0.6 + 0.4 * loud), g, 0.0);
                }
                self.ring(to, 210.0, 150.0, 0.08, 0.6, 0.0);
                burst!(puff(Bandpass, 3800.0, 2200.0, 0.8, 0.02, 0.7));
            }
            // A boat's timbers take the strain: a low groan in small jerks.
            "timber" => {
                let (mut t, mut gap, f) = (0.0, r!(0.050, 0.075), r!(150.0, 235.0));
                let whole = r!(0.6, 1.3);
                while t < whole {
                    let bow = (t / whole * std::f32::consts::PI).sin().max(0.05);
                    let f = f * (1.0 + 0.22 * bow) * r!(0.95, 1.05);
                    self.ring(to, f, f * 0.95, 0.06, 0.38 * bow, t);
                    burst!(puff(Bandpass, f * 5.0, f * 4.0, 3.0, 0.02, 0.35 * bow).delay(t));
                    t += gap * r!(0.6, 1.6);
                    gap *= 1.015;
                }
            }
            // A loose rope that slaps the mast, twice or three times.
            "rig" => {
                let mut t = 0.0;
                for i in 0..if r!(0.0, 1.0) < 0.5 { 2 } else { 3 } {
                    let (f, g) = (r!(520.0, 610.0), 0.5 / (1.0 + i as f32 * 0.6));
                    self.ring(to, f, f * 0.96, 0.07, g * 0.6, t);
                    burst!(puff(Bandpass, 1700.0, 900.0, 1.4, 0.025, g).delay(t));
                    t += r!(0.16, 0.34);
                }
            }
            // A robot turns its head: a dry joint, and the weight that comes to rest.
            "joint" => {
                for i in 0..9 {
                    let (t, f) = (i as f32 * 0.045 + r!(0.0, 0.012), r!(640.0, 820.0));
                    self.ring(to, f, f * 0.93, 0.03, 0.10, t);
                    burst!(puff(Bandpass, 2300.0, 1700.0, 3.0, 0.012, 0.25).delay(t));
                }
                self.ring(to, 178.0, 160.0, 0.12, 0.35, 0.46);
            }
            "clang" => {
                let f = r!(170.0, 230.0);
                for (by, g, long) in [(1.0, 0.5, 0.7), (2.41, 0.3, 0.5), (3.87, 0.18, 0.34), (5.9, 0.1, 0.2)] {
                    self.ring(to, f * by, f * by * 0.985, long * (0.5 + 0.5 * loud), g, 0.0);
                }
                burst!(puff(Lowpass, 1500.0, 260.0, 0.7, 0.09, 0.7));
            }
            // The laser rifle (note 57): a crack, a note that falls away at once, and the tube humming down after it.
            "laser" => {
                burst!(puff(Highpass, 5200.0, 1500.0, 0.8, 0.05, 0.55));
                self.ring(to, 2400.0, 210.0, 0.16, 0.45, 0.0);
                self.ring(to, 1203.0, 104.0, 0.24, 0.35, 0.0);
                self.ring(to, 62.0, 48.0, 0.30, 0.55, 0.0);
                self.ring(to, 311.0, 180.0, 0.70, 0.10, 0.06);
            }
            // The portal gun (note 56): a soft round shot, the blue one rising and the orange one falling.
            "portal_blue" | "portal_orange" => {
                let (f, by) = if what == "portal_blue" { (190.0, 2.6) } else { (420.0, 0.42) };
                self.ring(to, f, f * by, 0.20, 0.55, 0.0);
                self.ring(to, f * 2.01, f * 2.01 * by, 0.13, 0.22, 0.0);
                burst!(puff(Lowpass, 1400.0, 180.0, 0.8, 0.10, 0.45));
                burst!(puff(Bandpass, 3200.0, 900.0, 0.9, 0.22, 0.10).attack(0.01));
            }
            // It tears open, and hums for a moment.
            "portal_open" => {
                burst!(puff(Bandpass, 500.0, 2600.0, 0.9, 0.30, 0.35).attack(0.02));
                self.ring(to, 98.0, 131.0, 0.85, 0.45, 0.03);
                self.ring(to, 196.5, 261.0, 0.60, 0.20, 0.05);
                self.ring(to, 392.0, 526.0, 0.35, 0.08, 0.06);
            }
            // It does not hold here.
            "portal_no" => {
                burst!(puff(Highpass, 2600.0, 5200.0, 0.8, 0.14, 0.20));
                self.ring(to, 330.0, 150.0, 0.16, 0.30, 0.0);
            }
            "portal_through" => {
                burst!(puff(Bandpass, 1700.0, 260.0, 0.8, 0.32, 0.40).attack(0.03));
                self.ring(to, 160.0, 74.0, 0.32, 0.35, 0.0);
            }
            // The air step (#482): a soft push, and over it a glassy tone that swells rather than being struck.
            "air_step" => {
                burst!(puff(Lowpass, 620.0, 140.0, 0.7, 0.13, 0.55).attack(0.012));
                burst!(puff(Bandpass, 2350.0, 2900.0, 14.0, 0.26, 0.30).attack(0.035));
                self.ring(to, 92.0, 61.0, 0.16, 0.45, 0.0);
                self.ring(to, 880.0, 886.0, 0.34, 0.10, 0.015);
                self.ring(to, 1322.0, 1327.0, 0.26, 0.055, 0.03);
            }
            "knock_heavy" => {
                let f = r!(105.0, 135.0);
                self.ring(to, f, f * 0.9, 0.26, 0.8, 0.0);
                self.ring(to, f * 2.32, f * 2.32, 0.14, 0.32, 0.0);
                self.ring(to, f * 4.1, f * 4.1, 0.06, 0.15, 0.0);
                burst!(puff(Lowpass, 900.0, 200.0, 0.7, 0.05, 0.5));
            }
            "knock_light" => {
                let f = r!(310.0, 430.0);
                self.ring(to, f, f, 0.11, 0.4, 0.0);
                self.ring(to, f * 2.6, f * 2.6, 0.05, 0.2, 0.0);
                burst!(puff(Lowpass, 1800.0, 500.0, 0.7, 0.03, 0.35));
            }
            // A drop into deep water in a cave: the bubble it takes down sings, rising; the rock gives it back, duller each time.
            "drip" => {
                let f = r!(620.0, 1050.0);
                self.ring(to, f, f * 1.9, 0.055, 0.30, 0.0);
                self.ring(to, f * 2.7, f * 2.9, 0.012, 0.10, 0.0);
                let mut late = 0.0;
                for (n, gap) in [0.093, 0.071, 0.118, 0.104, 0.151, 0.139].into_iter().enumerate() {
                    late += gap;
                    let left = 0.55f32.powi(n as i32 + 1);
                    self.ring(to, f * 0.98, f * (1.8 - 0.12 * n as f32), 0.05 + 0.022 * n as f32, 0.30 * left, late);
                }
            }
            "knock_stone" => {
                let f = r!(1700.0, 2600.0);
                self.ring(to, f, f, 0.035, 0.25, 0.0);
                self.ring(to, f * 1.63, f * 1.63, 0.022, 0.15, 0.0);
                burst!(puff(Bandpass, 1400.0, 1400.0, 1.0, 0.03, 0.5));
            }
            "howl" => self.howl(to, loud, false),
            "howl_back" => self.howl(to, loud, true),
            "growl" => self.growl(to),
            // Through a long wet snout: in, a catch, and out, with a little of the throat in it.
            "wolf_breath" => {
                burst!(puff(Bandpass, 760.0, 1350.0, 1.5, 0.42, 0.50).attack(0.22));
                burst!(puff(Bandpass, 900.0, 430.0, 1.1, 0.75, 0.75).attack(0.12).delay(0.66));
                burst!(puff(Lowpass, 260.0, 170.0, 0.8, 0.7, 0.5).attack(0.15).delay(0.68));
                for i in 0..9 {
                    burst!(puff(Bandpass, r!(300.0, 420.0), 260.0, 2.5, 0.022, r!(0.10, 0.35)).delay(0.72 + i as f32 * 0.055 + r!(0.0, 0.02)));
                }
            }
            // Weight first; then the litter gives, needle by needle, and the claws come down through it.
            "wolf_step" => {
                let f = r!(58.0, 72.0);
                self.ring(to, f, f * 0.68, 0.15, 0.20, 0.0);
                burst!(puff(Lowpass, r!(300.0, 420.0), 110.0, 0.7, 0.11, 0.55).attack(0.012));
                burst!(puff(Bandpass, r!(2300.0, 3100.0), 1500.0, 0.5, 0.16, 0.30).attack(0.05).delay(0.02));
                for _ in 0..8 {
                    let (f, g, d) = (r!(2200.0, 5200.0), r!(0.15, 0.80), r!(0.0, 0.20));
                    burst!(puff(Bandpass, f, f * 0.75, 2.4, 0.012, g).delay(d));
                }
                for i in 0..4 {
                    let f = r!(1500.0, 2300.0);
                    burst!(puff(Bandpass, f, f * 0.8, 3.5, 0.010, r!(0.6, 1.3)).delay(0.035 + i as f32 * 0.013 + r!(0.0, 0.006)));
                }
            }
            // Out of a leap: one hand, the other, then the hind feet nearly at once with all his weight; it drives the breath out of
            // him, the claws tear the turf, and what they threw up comes down again bit by bit.
            "wolf_lands" => {
                for (d, w) in [(0.0, 0.55), (r!(0.030, 0.048), 0.5), (r!(0.105, 0.125), 1.0), (r!(0.135, 0.160), 0.9)] {
                    let f = r!(44.0, 56.0) + 14.0 * (1.0 - w);
                    self.ring(to, f, f * 0.62, 0.17 + 0.10 * w, 0.42 * w, d);
                    burst!(puff(Lowpass, r!(420.0, 560.0), 120.0, 0.7, 0.10 + 0.08 * w, 0.95 * w).attack(0.006).delay(d));
                    burst!(puff(Bandpass, r!(1500.0, 2200.0), 900.0, 0.6, 0.09, 0.40 * w).attack(0.02).delay(d + 0.01));
                }
                burst!(puff(Bandpass, 560.0, 270.0, 1.2, 0.26, 0.55).attack(0.03).delay(0.15));
                for i in 0..6 {
                    let f = r!(1500.0, 2400.0);
                    burst!(puff(Bandpass, f, f * 0.7, 3.0, 0.014, r!(0.7, 1.4)).delay(0.11 + i as f32 * 0.016 + r!(0.0, 0.008)));
                }
                for i in 0..13 {
                    let f = r!(500.0, 1500.0);
                    burst!(puff(Bandpass, f, f * 0.6, 1.8, r!(0.012, 0.030), r!(0.5, 1.8) * (1.0 - i as f32 / 17.0)).delay(0.30 + i as f32 * 0.036 + r!(0.0, 0.05)));
                }
            }
            // Dead wood as thick as a thumb: it cracks, gives, and the fibres go after it.
            "branch" => {
                let (mut t, f) = (0.0, r!(620.0, 880.0));
                for g in [0.45, 1.5, 0.7] {
                    burst!(puff(Bandpass, r!(1500.0, 2400.0), 900.0, 0.8, 0.022, g).attack(0.001).delay(t));
                    self.ring(to, f * r!(0.95, 1.05), f * 0.8, 0.045, 0.30 * g, t);
                    t += r!(0.030, 0.085);
                }
                self.ring(to, 150.0, 105.0, 0.07, 0.12, 0.04);
                for _ in 0..6 {
                    let f = r!(1800.0, 4200.0);
                    burst!(puff(Bandpass, f, f * 0.7, 2.2, 0.010, r!(0.08, 0.35)).delay(t + r!(0.0, 0.25)));
                }
            }
            _ => {}
        }
    }

    /// Hearing is not linear: square it, so the slider feels even.
    /// As loud from the first moment as it is after a while: for what a test wants to hear at once.
    #[cfg(test)]
    pub fn up_at_once(&mut self) {
        let full = self.volume * self.volume;
        for out in [&self.out, &self.clear] {
            out.gain().cancel_scheduled_values(0.0).set_value_at_time(full, 0.0);
        }
        if let Some(n) = &self.nature {
            n.up_at_once();
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        let hushed = if self.hushed { HUSHED } else { 1.0 };
        for out in [&self.out, &self.clear] {
            out.gain().set_target_at_time(volume * volume * hushed, self.now, 0.25);
        }
    }

    /// Quieter while a menu is open.
    pub fn hush(&mut self, on: bool) {
        self.hushed = on;
        self.set_volume(self.volume);
    }
}

/// Everything `play` knows.
pub const SOUNDS: [&str; 51] = [
    "howl", "howl_back", "growl", "wolf_breath", "wolf_step", "wolf_lands", "branch",
    "anvil", "timber", "rig", "joint",
    "whoosh", "straw", "creak", "door_shut", "blow", "snort",
    "slide_sand", "slide_grass", "slide_dirt", "slide_stone", "slide_wood",
    "step_sand", "step_grass", "step_dirt", "step_stone", "step_wood", "step_water", "splash", "flare", "hiss", "catch", "oar", "gull", "rung", "wire", "hood", "legs", "touchdown", "clang", "laser", "portal_blue", "portal_orange", "portal_open", "portal_no", "portal_through", "air_step", "knock_heavy", "knock_light", "knock_stone", "drip",
];


#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use web_audio_api::context::OfflineAudioContext;
    use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletProcessor};

    /// Writes down when it was last worked out. It goes when nothing before it is left.
    struct Last(Arc<AtomicU64>);

    impl AudioWorkletProcessor for Last {
        type ProcessorOptions = Arc<AtomicU64>;

        fn constructor(last: Self::ProcessorOptions) -> Self {
            Self(last)
        }

        fn process<'a, 'b>(&mut self, _: &'b [&'a [&'a [f32]]], _: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, now: &'b AudioWorkletGlobalScope) -> bool {
            self.0.store(now.current_frame, Relaxed);
            false
        }
    }

    /// On 27 December every step left some filters running for good, and after two hundred the
    /// sound broke up: the owner heard it.
    #[test]
    fn a_sound_that_is_over_is_let_go() {
        const RATE: f32 = 48000.0;
        const LONG: f64 = 24.0;
        let mut s = Synth::new(OfflineAudioContext::new(2, (RATE as f64 * LONG) as usize, RATE), 4242);
        let mut played = Vec::new();
        for round in 0..4 {
            for (i, what) in SOUNDS.into_iter().enumerate() {
                let when = (round * SOUNDS.len() + i) as f64 * 0.1;
                let last = Arc::new(AtomicU64::new(0));
                let options = AudioWorkletNodeOptions { processor_options: last.clone(), ..Default::default() };
                let probe = AudioWorkletNode::new::<Last>(&s.ctx, options);
                s.out = s.gain(1.0);
                chain(&[&s.out, &probe, &s.ctx.destination()]);
                s.at(when);
                // Half of them in the cave, where the rock answers.
                s.hum("hollow", (round % 2) as f32, [0.0, 1.0, 0.0]);
                s.play(what, 1.0, [1.0, 0.0, 0.0]);
                played.push((what, when, last));
            }
        }
        s.out = s.gain(1.0); // the last one's too has no handle left
        let _ = s.ctx.start_rendering_sync();
        let left: Vec<_> = played
            .iter()
            .map(|(what, when, last)| (*what, last.load(Relaxed) as f64 / RATE as f64 - when))
            .filter(|(_, long)| !(0.01..12.0).contains(long))
            .collect();
        assert!(left.is_empty(), "{} of {} never end, or never began: {left:?}", left.len(), played.len());
    }
    /// Note 130: the great crystal hums deep, over the hall's own hum close by and under it from 3 m on, with glass over it only close by, and nothing
    /// is heard of it from across the hall.
    #[test]
    fn the_crystal_hums_deep_and_glassy_close_by() {
        const RATE: f32 = 48000.0;
        // How loud from 2 s on, and of that what is over 900 Hz, in dB.
        let heard = |what: &'static str, gain: f32| {
            let mut s = Synth::new(OfflineAudioContext::new(2, (RATE * 12.0) as usize, RATE), 4242);
            s.set_volume(1.0);
            for n in 0..240 {
                s.tick(n as f64 * 0.05);
                s.hum(what, gain, [0.0, 0.0, -1.0]);
            }
            let made = s.ctx.start_rendering_sync();
            let all = &made.get_channel_data(0)[(RATE * 2.0) as usize..];
            let (mut top, mut low) = (0.0f32, [0.0f32; 3]);
            for x in all {
                let mut x = *x;
                for l in &mut low {
                    *l += (x - *l) * (1.0 - (-std::f32::consts::TAU * 900.0 / RATE).exp());
                    x -= *l;
                }
                top += x * x;
            }
            let db = |sum: f32| 10.0 * (sum / all.len() as f32 + 1e-14).log10();
            [db(all.iter().map(|x| x * x).sum()), db(top)]
        };
        // As `hum_heard` has it with a reach of 1.2 m, at 1, 3 and 6 m.
        let [near, off, far] = [0.59, 0.138, 0.010].map(|g| heard("crystal", g));
        let hall = heard("lab", 1.0);
        println!("crystal at 1 m {near:.1?}, 3 m {off:.1?}, 6 m {far:.1?}; the hall {hall:.1?} dB, whole and over 900 Hz");
        // The hall's mains are 10 dB quieter since 31 December, the crystal is what it was. In the game its deep notes lay 8 dB under them
        // with one's nose at it, where this said 2: so what is 8 over here is a little over there. It must not carry: at 3 m the hall is louder.
        assert!(near[0] > hall[0] - 1.0 && near[0] < hall[0] + 9.0, "too loud or lost beside the hall's hum");
        assert!(off[0] < hall[0] - 2.0, "from 3 m on it lies under the hall");
        assert!((15.0..40.0).contains(&(near[0] - near[1])), "deep, with a little glass");
        assert!(far[0] < near[0] - 25.0, "it stays by its foot");
    }

    /// Note 121: whatever sounds, ours or the engine's, a bed or a blow, goes through the water over one's ears. Whoever joins something
    /// to the graph anew and leads it past the water fails here.
    #[test]
    fn nothing_from_above_gets_past_the_water() {
        use super::super::bench::GUNS;
        const RATE: f32 = 48000.0;
        let ahead = [0.0, 0.0, -1.0];
        let all = Takes { rain: true, roof: true, wind: true, fire: true, steps: true, fall: true, brook: true, sea: true, crickets: true, gull: true, songs: true, water: true, things: true };
        let storm = Air { facing: ahead, sea: 0.5, sea_way: [1.0, 0.0, 0.0], fall: 0.4, fall_way: ahead, brook: 0.4, brook_way: ahead, wind: 0.8, grass: 0.8, crickets: 0.6, rain: 0.8, roof: 0.5, fire: 0.8, fire_way: ahead, pan: 0.5, wave_due: f32::INFINITY, ..Default::default() };
        let still = Air { facing: ahead, wave_due: f32::INFINITY, ..Default::default() };
        let foot = Foot { what: "step_stone", gain: 0.9, way: [0.1, -1.0, 0.0], speed: 5.0, landed: true, wet: 0.0, part: Default::default() };
        type Act<'a> = (String, Takes, bool, Box<dyn Fn(&mut Synth<OfflineAudioContext>) + 'a>);
        let mut kinds: Vec<Act> = vec![
            ("our beds".into(), Takes::default(), false, Box::new(|s| s.air(storm))),
            ("the engine's beds".into(), all, false, Box::new(|s| s.air(storm))),
            ("steps, knocks, splashes".into(), all, false, Box::new(|s| {
                s.step(foot);
                s.knock(Knock { stone: true, mass: 4.0, force: 1.0, off: ahead, old: ("knock_stone", 1.0, ahead) });
                s.splash(2.0, ahead);
                s.happens("door_shut", 1.0, ahead, (1.0, ahead));
                s.play("gull", 1.0, ahead);
            })),
            ("a blade".into(), all, true, Box::new(|s| s.swing(0.9, 0.0))),
            ("the lamp in one's hand".into(), all, true, Box::new(|s| s.switched("lamp_click", true))),
            ("the ship".into(), all, true, Box::new(|s| s.engine(Engine { power: 0.9, speed: 30.0, near: 1.0, way: ahead, ..Default::default() }))),
        ];
        for (what, ..) in HUMS {
            kinds.push((format!("hum {what}"), Takes::default(), false, Box::new(move |s| s.hum(what, 1.0, ahead))));
        }
        kinds.push(("all of `play`".into(), Takes::default(), false, Box::new(|s| {
            for (i, what) in SOUNDS.into_iter().enumerate() {
                s.at(i as f64 * 0.03);
                s.play(what, 1.0, ahead);
            }
        })));
        for part in GUNS.chunks(8) {
            kinds.push((format!("{} and seven more", part[0].0), all, true, Box::new(|s| part.iter().for_each(|g| s.happens(g.0, 1.0, ahead, (1.0, ahead))))));
        }
        for (name, takes, bench, act) in kinds {
            let [above, below] = [0.0, 1.0].map(|deep| {
                let mut s = Synth::new(OfflineAudioContext::new(2, (RATE * 2.0) as usize, RATE), 4242);
                s.nature(takes);
                s.benched(bench);
                s.at(0.0);
                s.air(still);
                s.up_at_once();
                s.deep.set(deep);
                act(&mut s);
                s.tick(0.0);
                let all = s.ctx.start_rendering_sync();
                // Above 1000 Hz, by three plain poles, each taking what is slower.
                let k = 1.0 - (-std::f32::consts::TAU * 1000.0 / RATE).exp();
                let mut slow = [0.0f32; 4];
                let d = &all.get_channel_data(0)[RATE as usize / 5..];
                let sum: f32 = d.iter().map(|v| slow.iter_mut().fold(*v, |x, s| { *s += (x - *s) * k; x - *s })).map(|v| v * v).sum();
                10.0 * (sum / d.len() as f32).max(1e-14).log10()
            });
            println!("{name:28} above {above:6.1} below {below:6.1}: {:.1} dB less", above - below);
            // The faintest are lost in what is always there; then they need not lose as much.
            assert!(above > -95.0, "{name} is not to be heard at all: {above}");
            assert!(above - below > 25.0 || below < -94.0, "{name}: {above} above the water and {below} under it");
        }
    }

    /// The werewolf out of a leap: far heavier than a step of his, deeper, and it is not over at once.
    #[test]
    fn the_werewolf_lands_heavily() {
        const RATE: f32 = 48000.0;
        let heard = |what: &'static str| {
            let mut s = Synth::new(OfflineAudioContext::new(2, (RATE * 2.0) as usize, RATE), 4242);
            s.set_volume(1.0);
            s.at(0.6);
            s.play(what, 1.0, [0.0, 0.0, -1.0]);
            let made = s.ctx.start_rendering_sync();
            let x = &made.get_channel_data(0)[(RATE * 0.6) as usize..];
            let db = |a: f32, b: f32| 10.0 * (x[(a * RATE) as usize..(b * RATE) as usize].iter().map(|v| v * v).sum::<f32>() / ((b - a) * RATE) + 1e-14).log10();
            ([db(0.0, 0.1), db(0.1, 0.3), db(0.3, 0.8), db(1.2, 1.4)], x.iter().fold(0f32, |a, v| a.max(v.abs())))
        };
        let ((step, top), (lands, most)) = (heard("wolf_step"), heard("wolf_lands"));
        println!("a step {step:.1?} dB peak {top:.2}; out of a leap {lands:.1?} dB peak {most:.2}: 0 to 0.1 s, to 0.3, to 0.8, after 1.2");
        assert!(lands[1] > step[0] + 3.0, "the hind feet carry his weight");
        assert!(lands[2] > lands[1] - 32.0 && lands[2] < lands[1] - 6.0, "earth patters after it");
        assert!(lands[3] < lands[1] - 45.0 && most < 1.0);
    }

    /// Whoever walks from place to place all evening must not take all their sounds along.
    #[test]
    fn a_place_one_has_left_is_let_go() {
        const RATE: f32 = 48000.0;
        let mut s = Synth::new(OfflineAudioContext::new(2, (RATE * 24.0) as usize, RATE), 4242);
        let mut left = Vec::new();
        for (what, _, _) in HUMS {
            let last = Arc::new(AtomicU64::new(0));
            let options = AudioWorkletNodeOptions { processor_options: last.clone(), ..Default::default() };
            let probe = AudioWorkletNode::new::<Last>(&s.ctx, options);
            (s.out, s.walls) = (s.gain(1.0), s.filter(Lowpass, 20000.0, 0.3));
            chain(&[&s.out, &probe, &s.ctx.destination()]);
            s.walls.connect(&probe);
            // There for two seconds, then gone. All begin at nought: they are taken apart by their own clock.
            for n in 0..200 {
                s.tick(n as f64 * 0.05);
                s.hum(what, if n < 40 { 1.0 } else { 0.0 }, [0.7, 0.0, 0.7]);
            }
            assert!(s.loops.is_empty() && s.tones.is_empty() && !s.beds.contains_key(what) && s.wanders.iter().all(|w| w.of != what), "{what} is still kept");
            left.push((what, last));
        }
        (s.out, s.walls) = (s.gain(1.0), s.filter(Lowpass, 20000.0, 0.3));
        let _ = s.ctx.start_rendering_sync();
        let left: Vec<_> = left.iter().map(|(what, last)| (*what, last.load(Relaxed) as f64 / RATE as f64)).filter(|(_, till)| !(5.0..9.0).contains(till)).collect();
        assert!(left.is_empty(), "never end, or never began: {left:?}");
    }
}
