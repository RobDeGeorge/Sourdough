//! Sounds made on the owner's sound bench (`vendor/sound-bench`): the anvil, the smith's bellows with the coals under
//! them, and the air round a blade. One node of `synth.rs`'s graph, as `nature.rs` is, behind the switch `sound_bench`.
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

/// One of its sounds: its file, what the game turns in it, how many at once, and how loud it goes into ours. That was set beside
/// those of before: `beside_those_of_before`.
struct Made {
    file: &'static str,
    turns: [&'static str; 2],
    voices: usize,
    level: f32,
}

const ANVIL: usize = 0;
const FORGE: usize = 1;
const BLADE: usize = 2;
const ALL: [Made; 3] = [
    Made { file: include_str!("../../vendor/sound-bench/sounds/anvil.json"), turns: ["heat", ""], voices: 4, level: 0.7 },
    // Its coals lie under it, so it is the whole forge.
    Made { file: include_str!("../../vendor/sound-bench/sounds/bellows.json"), turns: ["press", "draw"], voices: 2, level: 3.2 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/steel_whoosh.json"), turns: ["swing", "weight"], voices: 2, level: 0.45 },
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
    turns: [Number; 2],
    /// Goes up by one for each time it is struck.
    struck: AtomicU32,
    /// Whether one that lasts is to go on.
    goes: AtomicBool,
}

#[derive(Default)]
struct Wires {
    told: [Told; ALL.len()],
    /// How much rock is round about.
    hollow: Number,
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

struct Plays {
    pool: Pool,
    keys: [Key; ALL.len()],
    struck: [u32; ALL.len()],
    goes: [bool; ALL.len()],
    rock: Rock,
    wires: Arc<Wires>,
}

impl Plays {
    fn new(rate: f32, seed: u32, wires: Arc<Wires>) -> Result<Self, String> {
        let mut pool = Pool::new(rate, ALL.len(), MOST);
        let mut keys = Vec::new();
        for (n, made) in ALL.iter().enumerate() {
            let mut player = Player::with_voices(rate, seed.wrapping_add(n as u32 * 7919).max(1), made.voices);
            player.load(&Patch::read(made.file)?);
            keys.push(pool.add(player).map_err(|_| "no room in the pool")?);
        }
        let keys = keys.try_into().map_err(|_| "not all are there")?;
        Ok(Self { pool, keys, struck: Default::default(), goes: Default::default(), rock: Rock::new(rate), wires })
    }

    fn fill(&mut self, left: &mut [f32], right: &mut [f32]) {
        let wires = self.wires.clone();
        for (n, told) in wires.told.iter().enumerate() {
            let key = self.keys[n];
            // First whether, then how: whoever tells it says how first.
            let (struck, goes) = (told.struck.load(Acquire), told.goes.load(Acquire));
            self.pool.ears(key, told.ears[0].get(), told.ears[1].get());
            let Some(player) = self.pool.player(key) else { continue };
            for (name, to) in ALL[n].turns.iter().zip(&told.turns) {
                player.input(name, to.get());
            }
            if struck != self.struck[n] {
                self.struck[n] = struck;
                player.start(0.0, 1.0);
            }
            if goes != self.goes[n] {
                self.goes[n] = goes;
                if goes { player.start(0.0, 1.0) } else { player.stop() }
            }
        }
        self.pool.render(left, right);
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
        Ok(Self { wires, into, facing: [1.0, 0.0, 0.0], at: [(0.0, [0.0, -1.0, 0.0]); ALL.len()], blown: None, still: None, now: 0.0 })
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

    pub fn tick(&mut self, now: f64, hollow: f32) {
        self.now = now;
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

    #[test]
    fn what_is_no_number_breaks_nothing() {
        heard(0.5, |_, b| {
            b.faces([f32::NAN; 3]);
            b.forge(f32::NAN, [f32::NAN; 3]);
            b.happens("anvil", f32::INFINITY, AHEAD, f64::NAN);
            b.swing(f32::NAN, f32::NAN, f32::NAN);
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
        for (scene, weight, long, gain) in [("anvil", 0.0, 0.0, 0.58), ("forge", 0.0, 0.0, 0.8), ("bellows", 0.0, 0.0, 0.8), ("sword", 0.0, 0.26, 0.38), ("axe", 0.5, 0.36, 0.46), ("hammer", 1.0, 0.45, 0.57)] {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 9, RATE as f32), 11);
            s.nature(Takes { things: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            match scene {
                "anvil" => s.happens("anvil", 0.6, [0.4, -0.7, -1.2], (gain, way)),
                "forge" | "bellows" => s.hum("forge", gain, way),
                _ => {
                    s.at(1.0);
                    s.play("whoosh", gain, AHEAD);
                }
            }
            (0..200).for_each(|n| s.tick(n as f64 * 0.04));
            let all = s.ctx.start_rendering_sync();
            let from = if matches!(scene, "forge" | "bellows") { RATE * 3 } else { 0 };
            write(scene, "before", [&all.get_channel_data(0)[from..], &all.get_channel_data(1)[from..]]);

            let lasts = matches!(scene, "forge" | "bellows");
            let mut new = heard(9.0, |t, b| match scene {
                "anvil" if t == 0.0 => _ = b.happens("anvil", gain, way, 0.0),
                "forge" | "bellows" => {
                    b.forge(gain, way);
                    if scene == "bellows" && (t == 4.0 || t == 6.5) {
                        b.happens("bellows", 0.6, way, t as f64);
                    }
                }
                "sword" | "axe" | "hammer" => b.swing(if (1.0..1.0 + long).contains(&t) { ((t - 1.0) / long * std::f32::consts::PI).sin().powi(2) } else { 0.0 }, weight, 1.0),
                _ => {}
            });
            new.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
            let from = if lasts { RATE * 3 } else { 0 };
            write(scene, "bench ", [&new[0][from..], &new[1][from..]]);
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
        for (what, forge, blade, struck) in [("nothing", false, false, false), ("forge", true, false, false), ("blade", false, true, false), ("anvil", false, false, true), ("all", true, true, true)] {
            let mut took = Vec::new();
            for block in 0..RATE * 10 / 128 {
                let t = block as f64 * 128.0 / RATE as f64;
                bench.tick(t, 1.0);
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
