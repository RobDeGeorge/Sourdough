//! Sounds made on the owner's sound bench (`vendor/sound-bench`): the anvil, the smith's bellows with the coals under
//! them, the air round a blade, and the ship's engines. One node of `synth.rs`'s graph, as `nature.rs` is, behind the switch `sound_bench`.
//!
//! All are loaded when it is switched on, on the thread that tells the sound card's thread what to play. That one is told by plain numbers
//! that lie between the two: nobody waits, nothing is sent and nothing asks for memory there.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use sound_bench::{Key, Patch, Player, Pool};
use web_audio_api::context::BaseAudioContext;
use web_audio_api::node::{AudioNode, GainNode};
use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletNode, AudioWorkletNodeOptions, AudioWorkletProcessor};

use super::nature::FADES;
use super::synth::Engine;

/// One of its sounds: its file, what the game turns in it, how many at once, and how loud it goes into ours. That was set beside
/// those of before: `beside_those_of_before`.
struct Made {
    file: &'static str,
    turns: [&'static str; 3],
    voices: usize,
    level: f32,
    /// The ship is by herself, behind her hood; and she has a leaner sound for whoever is not aboard.
    ship: bool,
    lean: bool,
}

const ANVIL: usize = 0;
const FORGE: usize = 1;
const BLADE: usize = 2;
/// Her engines for whoever flies her, and for all others.
const ABOARD: usize = 3;
const ASHORE: usize = 4;
const DRIVE: &str = include_str!("../../vendor/sound-bench/sounds/aether_drive.json");
const ALL: [Made; 5] = [
    Made { file: include_str!("../../vendor/sound-bench/sounds/anvil.json"), turns: ["heat", "", ""], voices: 4, level: 0.7, ship: false, lean: false },
    // Its coals lie under it, so it is the whole forge.
    Made { file: include_str!("../../vendor/sound-bench/sounds/bellows.json"), turns: ["press", "draw", ""], voices: 2, level: 3.2, ship: false, lean: false },
    Made { file: include_str!("../../vendor/sound-bench/sounds/steel_whoosh.json"), turns: ["swing", "weight", ""], voices: 2, level: 0.45, ship: false, lean: false },
    Made { file: DRIVE, turns: ["power", "wonder", "boost"], voices: 2, level: 0.33, ship: true, lean: false },
    Made { file: DRIVE, turns: ["power", "wonder", ""], voices: 2, level: 0.33, ship: true, lean: true },
];
/// So many are worked out at once at most; the quietest gives way.
const MOST: usize = 4;

/// The rock's answer: seconds later, and to which side. As `Synth::voice` does it.
const ANSWERS: [(f32, f32); 4] = [(0.11, -0.5), (0.23, 0.6), (0.34, -0.2), (0.46, 0.4)];

#[derive(Default)]
struct Number(AtomicU32);

impl Number {
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

/// What one sound is told.
#[derive(Default)]
struct Told {
    ears: [Number; 2],
    turns: [Number; 3],
    /// Goes up by one for each time it is struck.
    struck: AtomicU32,
    /// Whether one that lasts is to go on.
    goes: AtomicBool,
    /// It goes on for another that ends: without its beginning.
    joins: AtomicBool,
}

#[derive(Default)]
struct Wires {
    told: [Told; ALL.len()],
    /// How much rock is round about.
    hollow: Number,
    /// Above so many hertz the ship's hood, or the way from her, keeps it.
    dull: Number,
    wanted: AtomicBool,
}

/// What the rock gives back, on the sound card's thread.
struct Rock {
    kept: Vec<f32>,
    at: usize,
    dull: [f32; ANSWERS.len()],
    late: [usize; ANSWERS.len()],
    loud: f32,
}

impl Rock {
    fn new(rate: f32) -> Self {
        let late = ANSWERS.map(|(s, _)| (s * rate) as usize);
        Self { kept: vec![0.0; late[ANSWERS.len() - 1] + 1], at: 0, dull: [0.0; ANSWERS.len()], late, loud: 0.0 }
    }

    fn answer(&mut self, left: &mut [f32], right: &mut [f32], hollow: f32) {
        let want = if hollow > 0.05 { hollow.min(1.0) } else { 0.0 };
        for (l, r) in left.iter_mut().zip(right) {
            self.kept[self.at] = 0.5 * (*l + *r);
            self.loud += (want - self.loud) * 0.0005;
            if self.loud > 1e-3 {
                for (n, (late, (_, side))) in self.late.iter().zip(ANSWERS).enumerate() {
                    let was = self.kept[(self.at + self.kept.len() - late) % self.kept.len()];
                    // Later and duller each time.
                    let k = 0.29 * 0.72f32.powi(n as i32);
                    self.dull[n] += (was - self.dull[n]) * k;
                    let back = self.dull[n] * 0.26 * 0.62f32.powi(n as i32) * self.loud;
                    *l += back * (1.0 - side);
                    *r += back * (1.0 + side);
                }
            }
            self.at = (self.at + 1) % self.kept.len();
        }
    }
}

/// What the hood and the air between leave of the ship.
struct Hood {
    rate: f32,
    at: f32,
    kept: [[f32; 2]; 2],
}

impl Hood {
    fn dulls(&mut self, sides: [&mut [f32]; 2], from: f32) {
        let want = if from.is_finite() { from.clamp(200.0, 16000.0) } else { 16000.0 };
        self.at += (want - self.at) * 0.03;
        let k = 1.0 - (-std::f32::consts::TAU * self.at / self.rate).exp();
        for (side, kept) in sides.into_iter().zip(&mut self.kept) {
            for x in side {
                kept[0] += (*x - kept[0]) * k;
                kept[1] += (kept[0] - kept[1]) * k;
                *x = kept[1];
            }
        }
    }
}

struct Plays {
    pool: Pool,
    ship: Pool,
    hood: Hood,
    keys: [Key; ALL.len()],
    struck: [u32; ALL.len()],
    goes: [bool; ALL.len()],
    rock: Rock,
    wires: Arc<Wires>,
}

impl Plays {
    fn new(rate: f32, seed: u32, wires: Arc<Wires>) -> Result<Self, String> {
        let (mut pool, mut ship) = (Pool::new(rate, ALL.len(), MOST), Pool::new(rate, 2, 2));
        let mut keys = Vec::new();
        for (n, made) in ALL.iter().enumerate() {
            let mut player = Player::with_voices(rate, seed.wrapping_add(n as u32 * 7919).max(1), made.voices);
            let patch = Patch::read(made.file)?;
            player.load(&if made.lean { patch.outside() } else { patch });
            keys.push(if made.ship { &mut ship } else { &mut pool }.add(player).map_err(|_| "no room in the pool")?);
        }
        let keys = keys.try_into().map_err(|_| "not all are there")?;
        Ok(Self { pool, ship, hood: Hood { rate, at: 16000.0, kept: [[0.0; 2]; 2] }, keys, struck: Default::default(), goes: Default::default(), rock: Rock::new(rate), wires })
    }

    fn fill(&mut self, left: &mut [f32], right: &mut [f32]) {
        let wires = self.wires.clone();
        for (n, told) in wires.told.iter().enumerate() {
            let key = self.keys[n];
            // First whether, then how: whoever tells it says how first.
            let (struck, goes) = (told.struck.load(Acquire), told.goes.load(Acquire));
            let pool = if ALL[n].ship { &mut self.ship } else { &mut self.pool };
            pool.ears(key, told.ears[0].get(), told.ears[1].get());
            let Some(player) = pool.player(key) else { continue };
            for (name, to) in ALL[n].turns.iter().zip(&told.turns) {
                player.input(name, to.get());
            }
            if struck != self.struck[n] {
                self.struck[n] = struck;
                player.start(0.0, 1.0);
            }
            if goes != self.goes[n] {
                self.goes[n] = goes;
                match goes {
                    true if told.joins.load(Relaxed) => player.join(0.0, 1.0),
                    true => player.start(0.0, 1.0),
                    false => player.stop(),
                }
            }
        }
        // By small pieces, so that nothing has to be asked for.
        for (left, right) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
            let (mut l, mut r) = ([0.0; 128], [0.0; 128]);
            let (l, r) = (&mut l[..left.len()], &mut r[..left.len()]);
            self.ship.render(l, r);
            self.hood.dulls([&mut *l, &mut *r], wires.dull.get());
            self.pool.render(left, right);
            left.iter_mut().zip(l).for_each(|(to, v)| *to += *v);
            right.iter_mut().zip(r).for_each(|(to, v)| *to += *v);
        }
        self.rock.answer(left, right, wires.hollow.get());
    }
}

impl AudioWorkletProcessor for Plays {
    type ProcessorOptions = Plays;

    fn constructor(made: Plays) -> Self {
        made
    }

    fn process<'a, 'b>(&mut self, _: &'b [&'a [&'a [f32]]], to: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, _: &'b AudioWorkletGlobalScope) -> bool {
        if let [left, right] = &mut *to[0] {
            self.fill(left, right);
        }
        self.wires.wanted.load(Relaxed)
    }
}

/// How the bellows go after a blow so many seconds ago: shut, a breath, and open again by their own weight. Then nothing more.
fn breath(since: f32) -> Option<[f32; 2]> {
    match since {
        s if s < 0.5 => Some([1.0 - 0.5 * s, 0.0]),
        s if s < 0.7 => Some([0.0; 2]),
        s if s < 1.7 => Some([0.0, 0.75 * (std::f32::consts::PI * (s - 0.7)).sin()]),
        _ => None,
    }
}

pub struct Bench {
    wires: Arc<Wires>,
    into: GainNode,
    facing: [f32; 3],
    /// How loud each is and where, to be put to the ears anew when one turns round.
    at: [(f32, [f32; 3]); ALL.len()],
    /// When the bellows were struck, and how hard.
    blown: Option<(f64, f32)>,
    /// Since when the blade has been still.
    still: Option<f64>,
    /// The ship as she was told of last, and how far one is aboard: her two sounds change places softly.
    ship: Engine,
    boarded: f32,
    now: f64,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.wires.wanted.store(false, Relaxed);
        self.into.disconnect();
    }
}

impl Bench {
    /// Loads all its sounds: not for the sound card's thread, nor for the one of the pictures.
    pub fn new(ctx: &impl BaseAudioContext, to: &dyn AudioNode, seed: u32) -> Result<Self, String> {
        let wires = Arc::new(Wires { wanted: AtomicBool::new(true), ..Default::default() });
        let plays = Plays::new(ctx.sample_rate(), seed, wires.clone())?;
        let options = AudioWorkletNodeOptions { number_of_inputs: 0, number_of_outputs: 1, output_channel_count: vec![2], parameter_data: Default::default(), processor_options: plays, audio_node_options: Default::default() };
        let node = AudioWorkletNode::new::<Plays>(ctx, options);
        let into = ctx.create_gain();
        node.connect(&into);
        into.connect(to);
        Ok(Self { wires, into, facing: [1.0, 0.0, 0.0], at: [(0.0, [0.0, -1.0, 0.0]); ALL.len()], blown: None, still: None, ship: Engine::default(), boarded: 0.0, now: 0.0 })
    }

    pub fn fades(&self, now: f64) {
        self.into.gain().set_target_at_time(0.0, now, FADES);
    }

    /// Both ears hear it, the nearer one more: a head is no wall.
    fn ears(&self, n: usize) {
        let (loud, way) = self.at[n];
        let [x, _, z] = self.facing;
        let long = (x * x + z * z).sqrt();
        let side = if long > 1e-3 { ((way[2] * x - way[0] * z) / long).clamp(-1.0, 1.0) } else { 0.0 };
        for (ear, by) in self.wires.told[n].ears.iter().zip([-0.7, 0.7]) {
            ear.set(loud * ALL[n].level * (1.0 + by * side).sqrt());
        }
    }

    fn place(&mut self, n: usize, loud: f32, way: [f32; 3]) {
        if loud.is_finite() && way.iter().all(|v| v.is_finite()) {
            self.at[n] = (loud.max(0.0), way);
            self.ears(n);
        }
    }

    pub fn faces(&mut self, facing: [f32; 3]) {
        if facing.iter().all(|v| v.is_finite()) {
            self.facing = facing;
            (0..ALL.len()).for_each(|n| self.ears(n));
        }
    }

    /// The coals, for as long as `loud` is over nothing.
    pub fn forge(&mut self, loud: f32, way: [f32; 3]) {
        self.place(FORGE, loud, way);
        self.wires.told[FORGE].goes.store(loud > 0.004, Release);
    }

    /// Whether it knows what happened there.
    pub fn happens(&mut self, what: &str, loud: f32, way: [f32; 3], now: f64) -> bool {
        match what {
            "anvil" => {
                self.place(ANVIL, loud, way);
                self.wires.told[ANVIL].struck.fetch_add(1, Release);
            }
            // It is heard from the forge, which goes on already.
            "bellows" => self.blown = Some((now, (loud * 1.6).clamp(0.5, 1.0))),
            _ => return false,
        }
        true
    }

    pub fn swing(&mut self, fast: f32, weight: f32, times: f32) {
        let told = &self.wires.told[BLADE];
        told.turns[0].set(fast);
        if fast > 0.0 {
            told.turns[1].set(weight);
            // Before one's own face.
            self.place(BLADE, times, [0.0; 3]);
            self.still = None;
            self.wires.told[BLADE].goes.store(true, Release);
        } else {
            self.still.get_or_insert(self.now);
        }
    }

    /// Her engines: ten times a second, and at once when the burner is asked for.
    pub fn ship(&mut self, e: &Engine, times: f32) {
        let loud = if e.near.is_finite() { e.near * times } else { 0.0 };
        let runs = e.power > 0.01;
        if runs && self.ship.power <= 0.01 {
            // She starts: whoever is in her or beside her hears one of them only.
            self.boarded = e.aboard as u8 as f32;
        }
        self.ship = Engine { near: loud, ..*e };
        let fast = (e.speed / 38.0).min(1.0);
        for n in [ABOARD, ASHORE] {
            let told = &self.wires.told[n];
            told.turns[0].set(e.power);
            told.turns[1].set(fast);
            told.turns[2].set(e.boost as u8 as f32);
        }
        self.wires.dull.set(match (e.inside, e.boost) {
            // Under the hood only the lower part gets in, and more of it when she is pushed.
            (true, false) => 1500.0 + 1500.0 * fast,
            (true, true) => 5000.0,
            (false, _) => 500.0 + 12000.0 * e.near,
        });
        self.boards();
    }

    fn boards(&mut self) {
        let e = self.ship;
        let runs = e.power > 0.01;
        // Within her there is no side.
        let way = if e.inside { [0.0; 3] } else { e.way };
        for (n, much) in [(ABOARD, self.boarded), (ASHORE, 1.0 - self.boarded)] {
            self.place(n, e.near * much.sqrt(), way);
            let told = &self.wires.told[n];
            // One that is there already hands on to the other.
            told.joins.store(much < 1.0, Relaxed);
            told.goes.store(runs && much > 0.0, Release);
        }
    }

    pub fn tick(&mut self, now: f64, hollow: f32) {
        let passed = (now - self.now).clamp(0.0, 0.1) as f32;
        self.now = now;
        let aboard = self.ship.aboard as u8 as f32;
        if self.boarded != aboard {
            self.boarded += (aboard - self.boarded).clamp(-passed, passed);
            self.boards();
        }
        self.wires.hollow.set(if hollow.is_finite() { hollow } else { 0.0 });
        if let Some((from, hard)) = self.blown {
            let now = breath((now - from).max(0.0) as f32);
            for (to, v) in self.wires.told[FORGE].turns.iter().zip(now.unwrap_or_default()) {
                to.set(v * hard);
            }
            if now.is_none() {
                self.blown = None;
            }
        }
        // What is silent costs as much as what is heard.
        if self.still.is_some_and(|since| now - since > 1.0) {
            self.still = None;
            self.wires.told[BLADE].goes.store(false, Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::nature::Takes;
    use super::super::synth::{Air, Synth};
    use super::*;
    use std::time::Instant;
    use web_audio_api::context::OfflineAudioContext;

    const RATE: usize = 48000;
    const AHEAD: [f32; 3] = [0.0, 0.0, -1.0];

    /// A sound of its own, without the graph: what is told at the start of each hundredth of a second, and what comes out.
    fn heard(seconds: f32, mut tell: impl FnMut(f32, &mut Bench)) -> [Vec<f32>; 2] {
        let ctx = OfflineAudioContext::new(2, 128, RATE as f32);
        let mut bench = Bench::new(&ctx, &ctx.destination(), 5).unwrap();
        bench.faces(AHEAD);
        let mut plays = Plays::new(RATE as f32, 5, bench.wires.clone()).unwrap();
        let mut out = [Vec::new(), Vec::new()];
        for n in 0..(seconds * 100.0) as usize {
            let t = n as f32 / 100.0;
            tell(t, &mut bench);
            bench.tick(t as f64, bench.wires.hollow.get());
            let (mut l, mut r) = ([0.0; RATE / 100], [0.0; RATE / 100]);
            plays.fill(&mut l, &mut r);
            out[0].extend(l);
            out[1].extend(r);
        }
        assert!(out.iter().flatten().all(|v| v.is_finite()));
        out
    }

    fn level(d: &[f32]) -> f32 {
        10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len().max(1) as f32).max(1e-12).log10()
    }

    #[test]
    fn the_anvil_rings_once_and_from_its_side() {
        let [l, r] = heard(3.0, |t, b| {
            if t == 0.5 {
                assert!(b.happens("anvil", 0.6, [1.0, 0.0, 0.0], 0.5));
            }
        });
        let at = RATE / 2;
        assert!(level(&r[..at]) < -110.0, "silent before");
        assert!(level(&r[at..at + RATE / 5]) > -45.0, "heard: {}", level(&r[at..at + RATE / 5]));
        // Whoever looks north, -z, has the east, +x, at the right hand.
        assert!(level(&r[at..]) > level(&l[at..]) + 3.0);
        assert!(level(&r[RATE * 5 / 2..]) < level(&r[at..at + RATE / 5]) - 25.0, "it dies away");
    }

    #[test]
    fn the_coals_glow_the_bellows_blow_and_all_ends_when_one_goes() {
        let [l, _] = heard(9.0, |t, b| {
            b.forge(if t < 6.0 { 0.8 } else { 0.0 }, AHEAD);
            if t == 3.0 {
                b.happens("bellows", 0.6, AHEAD, 3.0);
            }
        });
        let of = |a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        assert!(of(2.0, 3.0) > -70.0, "the coals: {}", of(2.0, 3.0));
        assert!(of(3.1, 3.5) > of(2.0, 3.0) + 4.0, "the blow: {} over {}", of(3.1, 3.5), of(2.0, 3.0));
        assert!(of(8.5, 9.0) < -100.0, "gone: {}", of(8.5, 9.0));
    }

    #[test]
    fn a_blade_is_heard_only_while_it_moves_and_faster_is_louder() {
        let of = |fastest: f32| {
            let [l, _] = heard(2.0, |t, b| b.swing(if t < 0.3 { fastest * (t / 0.3 * std::f32::consts::PI).sin() } else { 0.0 }, 0.0, 1.0));
            let (moves, still) = (level(&l[..RATE * 3 / 10]), level(&l[RATE..]));
            assert!(still < -75.0 && level(&l[RATE * 19 / 10..]) < -100.0, "still, it is silent: {still}");
            moves
        };
        let (slow, fast) = (of(0.3), of(1.0));
        assert!(fast > slow + 6.0 && fast > -50.0, "{slow} {fast}");
    }

    fn flies(power: f32, aboard: bool, boost: bool) -> Engine {
        Engine { power, near: 1.0, way: AHEAD, aboard, inside: aboard, boost, ..Default::default() }
    }

    #[test]
    fn she_is_heard_and_pushed_and_falls_silent() {
        let fly = |pushed: bool| heard(12.0, |t, b| b.ship(&flies(if t < 6.0 { 0.6 } else { 0.0 }, true, pushed && (3.0..5.0).contains(&t)), 1.0));
        let ([calm, _], [push, _]) = (fly(false), fly(true));
        let of = |l: &[f32], a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        assert!(of(&calm, 2.0, 3.0) > -45.0, "her chord: {}", of(&calm, 2.0, 3.0));
        assert!(of(&push, 3.2, 4.0) > of(&calm, 3.2, 4.0) + 2.0, "the push: {} over {}", of(&push, 3.2, 4.0), of(&calm, 3.2, 4.0));
        assert!(of(&calm, 11.0, 12.0) < -80.0, "gone: {}", of(&calm, 11.0, 12.0));
    }

    #[test]
    fn boarding_leaves_no_hole_and_no_bang() {
        let [l, r] = heard(9.0, |t, b| b.ship(&Engine { inside: false, ..flies(0.5, (3.0..6.0).contains(&t), false) }, 1.0));
        let tenths: Vec<f32> = l.chunks(RATE / 5).map(level).collect();
        let usual = tenths[12..15].iter().sum::<f32>() / 3.0;
        assert!(tenths[15..45].iter().all(|d| (usual - 9.0..usual + 9.0).contains(d)), "{usual}: {tenths:.0?}");
        // No step from one sample to the next that the sound itself does not have.
        let step = |d: &[f32]| d.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step(&r[RATE * 29 / 10..RATE * 7]) < 3.0 * step(&r[RATE * 2..RATE * 29 / 10]));
    }

    #[test]
    fn what_is_no_number_breaks_nothing() {
        heard(0.5, |_, b| {
            b.faces([f32::NAN; 3]);
            b.forge(f32::NAN, [f32::NAN; 3]);
            b.happens("anvil", f32::INFINITY, AHEAD, f64::NAN);
            b.swing(f32::NAN, f32::NAN, f32::NAN);
            b.ship(&Engine { power: 0.5, burn: f32::NAN, speed: f32::NAN, near: f32::NAN, way: [f32::NAN; 3], ..Default::default() }, f32::NAN);
            b.wires.hollow.set(f32::NAN);
        });
    }

    #[test]
    fn rock_answers_four_times_and_the_open_never() {
        for hollow in [0.0, 1.0] {
            let mut rock = Rock::new(RATE as f32);
            rock.loud = hollow;
            let (mut l, mut r) = (vec![0.0; RATE], vec![0.0; RATE]);
            (l[0], r[0]) = (1.0, 1.0);
            rock.answer(&mut l, &mut r, hollow);
            let answers = ANSWERS.iter().filter(|(s, _)| l[(s * RATE as f32) as usize] > 0.001).count();
            assert_eq!(answers, if hollow > 0.0 { 4 } else { 0 });
            assert!(l[1..RATE / 10].iter().all(|v| *v == 0.0) && l[RATE * 6 / 10..].iter().all(|v| v.abs() < 1e-6));
        }
    }

    /// It never comes in the way of the others: switched on and off while all goes on.
    #[test]
    fn it_comes_and_goes_through_our_graph() {
        let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 2, RATE as f32), 7);
        s.at(0.0);
        s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
        for on in [true, false, true] {
            s.benched(on);
            s.hum("forge", 0.8, AHEAD);
            s.happens("anvil", 0.6, [0.4, -0.7, -1.2], (0.6, AHEAD));
            s.swing(0.8, 0.5);
            s.tick(0.0);
        }
        let all = s.ctx.start_rendering_sync();
        let d = all.get_channel_data(0);
        assert!(d.iter().all(|v| v.is_finite()) && level(&d[RATE / 2..]) > -60.0, "{}", level(d));
    }

    /// `SIDE_BY_SIDE=<folder> cargo test beside_those_of_before -- --ignored --nocapture`: raw stereo f32 at 48000, and how loud each is.
    /// Those of before go through the whole graph; the bench's come from its player, with the graph's volume but not its limit.
    #[test]
    #[ignore]
    fn beside_those_of_before() {
        let folder = std::env::var("SIDE_BY_SIDE");
        let write = |scene: &str, whose: &str, [l, r]: [&[f32]; 2]| {
            let loudest = l.chunks(RATE / 20).map(level).fold(-120.0, f32::max);
            println!("{scene:8} {whose} mean {:6.1} loudest 50 ms {loudest:6.1} peak {:5.2}", level(l), l.iter().fold(0f32, |a, x| a.max(x.abs())));
            if let Ok(folder) = &folder {
                let bytes: Vec<u8> = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes).collect();
                std::fs::write(format!("{folder}/{scene}-{}.f32", whose.trim()), bytes).unwrap();
            }
        };
        let way = [0.28, -0.48, -0.83];
        for (scene, weight, long, gain) in [("anvil", 0.0, 0.0, 0.58), ("forge", 0.0, 0.0, 0.8), ("bellows", 0.0, 0.0, 0.8), ("sword", 0.0, 0.26, 0.38), ("axe", 0.5, 0.36, 0.46), ("hammer", 1.0, 0.45, 0.57), ("ship-in", 0.0, 0.0, 0.6), ("ship-out", 0.0, 0.0, 0.6), ("ship-far", 0.0, 0.0, 0.6)] {
            let flight = Engine { power: gain, speed: 15.0, near: if scene == "ship-far" { 0.2 } else { 1.0 }, way: AHEAD, aboard: scene == "ship-in", inside: scene == "ship-in", ..Default::default() };
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 9, RATE as f32), 11);
            s.nature(Takes { things: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            match scene {
                "anvil" => s.happens("anvil", 0.6, [0.4, -0.7, -1.2], (gain, way)),
                "forge" | "bellows" => s.hum("forge", gain, way),
                _ if scene.starts_with("ship") => s.engine(flight),
                _ => {
                    s.at(1.0);
                    s.play("whoosh", gain, AHEAD);
                }
            }
            (0..200).for_each(|n| s.tick(n as f64 * 0.04));
            let all = s.ctx.start_rendering_sync();
            let from = if matches!(scene, "forge" | "bellows") || scene.starts_with("ship") { RATE * 3 } else { 0 };
            write(scene, "before", [&all.get_channel_data(0)[from..], &all.get_channel_data(1)[from..]]);

            let lasts = matches!(scene, "forge" | "bellows") || scene.starts_with("ship");
            let mut new = heard(9.0, |t, b| match scene {
                "anvil" if t == 0.0 => _ = b.happens("anvil", gain, way, 0.0),
                "forge" | "bellows" => {
                    b.forge(gain, way);
                    if scene == "bellows" && (t == 4.0 || t == 6.5) {
                        b.happens("bellows", 0.6, way, t as f64);
                    }
                }
                _ if scene.starts_with("ship") => b.ship(&flight, 1.0),
                "sword" | "axe" | "hammer" => b.swing(if (1.0..1.0 + long).contains(&t) { ((t - 1.0) / long * std::f32::consts::PI).sin().powi(2) } else { 0.0 }, weight, 1.0),
                _ => {}
            });
            new.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
            let from = if lasts { RATE * 3 } else { 0 };
            write(scene, "bench ", [&new[0][from..], &new[1][from..]]);
        }
    }

    /// Twenty seconds at the smithy and twenty in the ship, for ears: `cargo test twenty_seconds -- --ignored`, into `target/ears`. As the
    /// game makes them: its own blows with their own speed, its own nodes, volume and limit, the sea and the wind round about.
    #[test]
    #[ignore]
    fn twenty_seconds() {
        use crate::world::swing::{AXE, HAMMER, Heft, SWORD, Swing, Told};
        std::fs::create_dir_all("target/ears").unwrap();
        // When, with what, how long it is held down, and what it strikes.
        let blows: [(f32, &Heft, f32, f32, f32, &str); 9] = [
            (1.5, &SWORD, 0.05, 0.0, 35.0, "anvil"), (3.0, &SWORD, 0.05, 0.0, 35.0, "anvil"), (4.6, &HAMMER, 0.05, 1.0, 17.0, "anvil"),
            (7.5, &HAMMER, 0.05, 1.0, 17.0, "bellows"), (11.0, &SWORD, 0.05, 0.0, 35.0, ""), (12.0, &SWORD, 0.05, 0.0, 35.0, ""), (13.4, &SWORD, 0.45, 0.0, 35.0, ""),
            (15.4, &AXE, 0.05, 0.5, 18.0, ""), (17.2, &HAMMER, 0.85, 1.0, 17.0, ""),
        ];
        let (mut swing, mut tip, mut struck) = (Swing::default(), None::<bevy::math::Vec3>, [false; 9]);
        let smithy = heard(20.0, |t, b| {
            // From four steps off the forge, up to it.
            let far = (4.0 - t).max(1.6);
            b.forge(0.8 / (1.0 + (far / 3.0).powi(2)), [0.5, -0.3, -0.8]);
            let (n, blow) = blows.iter().enumerate().rfind(|(_, b)| t >= b.0 - 0.005).unwrap_or((0, &blows[0]));
            let (at, heft, held, weight, fastest, what) = *blow;
            let since = t - at;
            swing.step(heft, Told { pressed: since.abs() < 0.006, held: (0.0..held).contains(&since), block: false }, 0.01);
            if !what.is_empty() && !struck[n] && swing.stretched(heft) {
                struck[n] = true;
                let loud = (0.6 * heft.hard).min(1.0) / (1.0 + (1.4f32 / 9.0).powi(2));
                b.happens(what, loud, [0.28, -0.48, -0.83], t as f64);
                swing.stop();
            }
            let now = swing.pose().along(heft.long * 0.95);
            let fast = tip.replace(now).map_or(0.0, |was| was.distance(now) / 0.01 / fastest).min(1.0);
            b.swing(if fast < 0.03 { 0.0 } else { fast }, weight, 1.0);
        });
        assert!(struck[..4].iter().all(|s| *s), "all four blows landed: {struck:?}");
        // She wakes, takes off, is pushed at nine and at fourteen, and sinks to rest.
        let ship = heard(20.0, |t, b| {
            let boost = (9.0..11.0).contains(&t) || (14.0..15.0).contains(&t);
            let power = if t < 1.0 { 0.0 } else if t < 17.0 { ((t - 1.0) / 5.0).min(1.0) * 0.6 + if boost { 0.3 } else { 0.0 } + 0.1 } else { 0.7 * (1.0 - (t - 17.0) / 2.0).max(0.0) };
            b.ship(&Engine { speed: ((t - 3.0) * 3.0).clamp(0.0, 30.0), ..flies(power, true, boost) }, 1.0);
        });
        for (name, sound, sea) in [("smithy", smithy, 0.12), ("ship", ship, 0.05)] {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 20, RATE as f32), 11);
            s.nature(Takes { sea: true, wind: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, sea, sea_way: [1.0, 0.0, 0.0], wind: 0.25, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            s.also(sound.to_vec());
            let all = s.ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            println!("{name}: mean {:.1} dB, highest {:.2}", level(l), l.iter().chain(r).fold(0f32, |a, x| a.max(x.abs())));
            let bytes: Vec<u8> = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut file = Vec::new();
            for part in [&b"RIFF"[..], &(36 + bytes.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &(RATE as u32).to_le_bytes(), &(RATE as u32 * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(bytes.len() as u32).to_le_bytes(), &bytes] {
                file.extend_from_slice(part);
            }
            std::fs::write(format!("target/ears/{name}.wav"), file).unwrap();
        }
    }

    /// `cargo test --release what_it_costs -- --ignored --nocapture`: of the 2.67 ms there are for a block of 128.
    #[test]
    #[ignore]
    fn what_it_costs() {
        let ctx = OfflineAudioContext::new(2, 128, RATE as f32);
        let began = Instant::now();
        let mut bench = Bench::new(&ctx, &ctx.destination(), 5).unwrap();
        println!("made in {:.0} ms", began.elapsed().as_secs_f64() * 1e3);
        let mut plays = Plays::new(RATE as f32, 5, bench.wires.clone()).unwrap();
        for (what, forge, blade, struck) in [("nothing", false, false, false), ("forge", true, false, false), ("blade", false, true, false), ("anvil", false, false, true), ("all", true, true, true), ("ship", false, false, false), ("ashore", false, false, false)] {
            let mut took = Vec::new();
            for block in 0..RATE * 10 / 128 {
                let t = block as f64 * 128.0 / RATE as f64;
                bench.tick(t, 1.0);
                bench.ship(&flies(if matches!(what, "ship" | "ashore") { 0.7 } else { 0.0 }, what == "ship", t % 4.0 > 2.0), 1.0);
                bench.forge(if forge { 0.8 } else { 0.0 }, AHEAD);
                bench.swing(if blade { 0.7 } else { 0.0 }, 0.0, 1.0);
                if struck && block % 200 == 0 {
                    bench.happens("anvil", 0.6, AHEAD, t);
                }
                let (mut l, mut r) = ([0.0; 128], [0.0; 128]);
                let from = Instant::now();
                plays.fill(&mut l, &mut r);
                took.push(from.elapsed().as_secs_f64() * 1e3);
            }
            took.sort_by(f64::total_cmp);
            let mean = took.iter().sum::<f64>() / took.len() as f64;
            println!("{what:8} mean {mean:.4} ms, {:.2} % of a core; 99 of 100 {:.4}, worst {:.4}", mean / 2.667 * 100.0, took[took.len() * 99 / 100], took[took.len() - 1]);
        }
    }
}
