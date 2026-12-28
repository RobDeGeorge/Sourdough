//! Rain, wind, fire and footsteps from the owner's own sound engine (`vendor/nature-sound`), inside the sound we have:
//! its mixer is one node of `synth.rs`'s graph, so there is one stream to the card, and the volume, the hush and the limit
//! hold for it too. Behind the switch `nature_sound`; without it, ours are heard as before.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use nature_sound::{Bank, Config, Control, Fire, Listener, Mixer, Motion, Place, Rain, RainOn, Sound, SoundId, Space, Step, Surface, Wind, engine, packs};
use web_audio_api::context::BaseAudioContext;
use web_audio_api::node::{AudioNode, GainNode};
use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletNode, AudioWorkletNodeOptions, AudioWorkletProcessor};

use super::synth::Air;

/// How much louder than it gives them its sounds go into ours. Its volumes end at 1; so `sound.rain 2` has room above.
const LOUDER: f32 = 4.0;

/// A foot that comes down: `ToUi::Foot`.
#[derive(Clone, Copy)]
pub struct Foot {
    pub what: &'static str,
    pub gain: f32,
    pub way: [f32; 3],
    /// Metres a second.
    pub speed: f32,
    pub landed: bool,
    pub wet: f32,
}

/// The engine's own side, on the sound card's thread. It never waits and never asks for memory.
struct Player {
    mixer: Mixer,
    wanted: Arc<AtomicBool>,
}

impl AudioWorkletProcessor for Player {
    type ProcessorOptions = (Mixer, Arc<AtomicBool>);

    fn constructor((mixer, wanted): Self::ProcessorOptions) -> Self {
        Self { mixer, wanted }
    }

    fn process<'a, 'b>(&mut self, _: &'b [&'a [&'a [f32]]], to: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, _: &'b AudioWorkletGlobalScope) -> bool {
        if let [left, right] = &mut *to[0] {
            let mut both = [0.0f32; 256];
            for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
                let both = &mut both[..l.len() * 2];
                self.mixer.render(both);
                for (pair, (l, r)) in both.chunks_exact(2).zip(l.iter_mut().zip(r)) {
                    (*l, *r) = (pair[0], pair[1]);
                }
            }
        }
        self.wanted.load(Relaxed)
    }
}

pub struct Nature {
    control: Control,
    into: GainNode,
    wanted: Arc<AtomicBool>,
    rain: Option<SoundId>,
    roof: Option<SoundId>,
    wind: Option<SoundId>,
    fire: Option<SoundId>,
    feet: Option<SoundId>,
    space: Space,
}

impl Drop for Nature {
    fn drop(&mut self) {
        self.wanted.store(false, Relaxed);
        self.into.disconnect();
    }
}

fn start(rate: u32, seed: u32) -> Result<(Control, Mixer), nature_sound::PackError> {
    let mut bank = Bank::new();
    for pack in [packs::RAIN, packs::WIND, packs::FIRE, packs::FOOTSTEPS] {
        bank.add(pack)?;
    }
    // Its own faint air is off: we have the sea and the wind.
    Ok(engine(Config { sample_rate: rate, seed, max_active: 12, max_sounds: 32, air: 0.0, ..Config::default() }, bank))
}

/// It squares its volumes; we count in loudness.
fn loud(level: f32) -> f32 {
    (level / LOUDER).clamp(0.0, 1.0).sqrt()
}

impl Nature {
    /// Takes a tenth of a second or so.
    pub fn new(ctx: &impl BaseAudioContext, to: &dyn AudioNode, seed: u32) -> Result<Self, String> {
        let (control, mixer) = start(ctx.sample_rate() as u32, seed).map_err(|e| format!("{e:?}"))?;
        let wanted = Arc::new(AtomicBool::new(true));
        let options = AudioWorkletNodeOptions { number_of_inputs: 0, number_of_outputs: 1, output_channel_count: vec![2], parameter_data: Default::default(), processor_options: (mixer, wanted.clone()), audio_node_options: Default::default() };
        let node = AudioWorkletNode::new::<Player>(ctx, options);
        let into = ctx.create_gain();
        into.gain().set_value(LOUDER);
        node.connect(&into);
        into.connect(to);
        Ok(Self { control, into, wanted, rain: None, roof: None, wind: None, fire: None, feet: None, space: Space::OpenAir })
    }

    /// `hollow` is how much rock is round the listener; `times` how many times the usual a sound is wanted.
    pub fn air(&mut self, a: &Air, hollow: f32, times: impl Fn(&str) -> f32) {
        let i = a.indoors.clamp(0.0, 1.0);
        self.control.listener(Listener { forward: a.facing, ..Listener::default() });
        let space = if hollow > 0.4 { Space::Cave } else if i > 0.5 { Space::Room } else { Space::OpenAir };
        if space != self.space {
            self.space = space;
            self.control.space(space);
        }
        let everywhere = |level: f32, blocked: f32| Place::everywhere().volume(loud(level)).blocked(blocked);
        // It begins as single drops.
        let rain = Rain { intensity: a.rain, drips: 0.5 * (1.0 - a.rain), on: RainOn::Ground };
        go_on(&mut self.control, &mut self.rain, Sound::Rain(rain), everywhere(RAIN * (a.rain * 8.0).min(1.0) * times("rain"), 0.8 * i), a.rain);
        // In a room there are boards, slates and air between; under canvas nothing.
        let roof = Rain { intensity: a.roof, drips: 0.3, on: RainOn::Roof };
        go_on(&mut self.control, &mut self.roof, Sound::Rain(roof), everywhere(ROOF * (a.roof * 4.0).min(1.0) * times("roof"), 0.6 * i), a.roof);
        let blows = a.wind.clamp(0.0, 1.0);
        // How hard it blows is loud enough by itself.
        let wind = Wind { strength: blows, gusts: 0.6, whistle: 0.10 * blows, leaves: 0.35 * a.grass };
        go_on(&mut self.control, &mut self.wind, Sound::Wind(wind), everywhere(WIND * (blows * 8.0).min(1.0) * times("wind"), 0.8 * i), blows);
        // How far off it is, is already in how loud: so it lies on a ring round the listener.
        let near = Place::at(a.fire_way.map(|v| v * 2.0)).reach(200.0).volume(loud(FIRE * a.fire * times("fire")));
        go_on(&mut self.control, &mut self.fire, Sound::Fire(Fire { size: 0.6, crackle: 0.3 }), near, a.fire);
    }

    /// Whether it knows this step. Slides are still ours.
    pub fn step(&mut self, foot: Foot, times: f32) -> bool {
        self.step_in(foot, times, 0.012)
    }

    /// `lead` seconds from now: the engine needs a hundredth to begin.
    pub(super) fn step_in(&mut self, foot: Foot, times: f32, lead: f64) -> bool {
        let wet = foot.wet.clamp(0.0, 1.0);
        let (surface, wet) = match foot.what {
            "step_sand" => (Surface::Sand, wet * 0.4),
            "step_grass" => (Surface::Grass, wet * 0.4),
            "step_dirt" if wet > 0.6 => (Surface::Mud, 0.1),
            "step_dirt" => (Surface::Gravel, wet * 0.3),
            "step_stone" => (Surface::Pavement, wet * 0.4),
            "step_wood" => (Surface::Wood, wet * 0.3),
            "step_water" => (Surface::Water, 1.0),
            _ => return false,
        };
        let place = Place::at(foot.way.map(|v| v * 1.6)).reach(200.0).volume(loud(STEPS * times));
        if self.feet.is_none() {
            self.feet = self.control.play(Sound::Feet, place).ok();
        }
        let Some(feet) = self.feet else { return false };
        self.control.place(feet, place);
        // Before the step: both wait for `update`, and the step itself does not.
        let _ = self.control.update();
        let step = Step {
            surface,
            wet,
            force: if foot.landed { 1.0 } else { (0.38 + foot.speed * 0.045).min(0.9) },
            pace: (88.0 + foot.speed * 12.0).clamp(50.0, 175.0),
            motion: if foot.landed { Motion::Land } else { Motion::Walk },
            cloth: 0.25,
            gear: 0.0,
            ..Step::default()
        };
        self.control.step_in(feet, step, lead);
        true
    }

    /// Sends what was asked. Some ten times a second or more.
    pub fn tick(&mut self) {
        let _ = self.control.update();
    }
}

/// How loud each is, set beside ours (`side_by_side` below).
const RAIN: f32 = 0.26;
const ROOF: f32 = 0.30;
const WIND: f32 = 0.13;
const FIRE: f32 = 1.6;
const STEPS: f32 = 0.13;

/// Begun the first time that there is any of it; after that it only falls silent, and costs nothing then.
fn go_on(control: &mut Control, id: &mut Option<SoundId>, sound: Sound, place: Place, much: f32) {
    match *id {
        Some(id) => {
            control.set(id, sound);
            control.place(id, place);
        }
        None if much > 0.004 => *id = control.play(sound, place).ok(),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::synth::Synth;
    use super::*;
    use std::time::Instant;
    use web_audio_api::context::OfflineAudioContext;

    const RATE: usize = 48000;

    fn storm() -> Air {
        Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], sea: 0.3, wind: 0.8, grass: 0.8, rain: 1.0, roof: 0.6, fire: 0.8, fire_way: [0.6, -0.4, -0.7], ..Default::default() }
    }

    fn feet(what: &'static str) -> Foot {
        Foot { what, gain: 0.55, way: [0.1, -1.0, 0.0], speed: 3.2, landed: false, wet: 0.0 }
    }

    /// The whole graph with everything at once, in our own node: is it heard, and is it always in time?
    #[test]
    fn it_sounds_through_our_graph() {
        let ctx = OfflineAudioContext::new(2, RATE * 4, RATE as f32);
        let mut s = Synth::new(ctx, 7);
        s.nature(true);
        s.at(0.0);
        s.air(Air { sea: 0.0, crickets: 0.0, ..storm() });
        s.tick(0.0);
        let all = s.ctx.start_rendering_sync();
        for side in 0..2 {
            let d = &all.get_channel_data(side)[RATE * 2..];
            let mean = (d.iter().map(|v| v * v).sum::<f32>() / d.len() as f32).sqrt();
            assert!(d.iter().all(|v| v.is_finite()) && mean > 0.005, "ear {side}: {mean}");
        }
    }

    /// Looking straight down, no wind, numbers that are none: never a broken sound.
    #[test]
    fn odd_numbers_do_not_break_it() {
        let ctx = OfflineAudioContext::new(2, RATE, RATE as f32);
        let mut s = Synth::new(ctx, 7);
        s.nature(true);
        s.at(0.0);
        s.air(Air { facing: [0.0, -1.0, 0.0], wind: f32::NAN, rain: 3.0, fire: 1.0, ..Default::default() });
        s.step(Foot { wet: f32::NAN, speed: 1e9, ..feet("step_dirt") });
        s.tick(0.0);
        assert!(s.ctx.start_rendering_sync().get_channel_data(0).iter().all(|v| v.is_finite()));
    }

    /// Both, one after the other, for ears and for setting the loudness: `SIDE_BY_SIDE=<folder> cargo test side_by_side -- --ignored`.
    /// Raw stereo f32 at 48000: `<scene>-ours.f32`, `<scene>-engine.f32`.
    #[test]
    #[ignore]
    fn side_by_side() {
        let folder = std::env::var("SIDE_BY_SIDE").unwrap();
        let quiet = Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], fire_way: [0.3, -0.4, -0.86], ..Default::default() };
        let beds = [
            ("rain-open", Air { rain: 1.0, ..quiet }),
            ("rain-light", Air { rain: 0.3, ..quiet }),
            ("rain-tent", Air { rain: 0.5, roof: 1.0, ..quiet }),
            ("rain-house", Air { rain: 0.4, roof: 0.6, indoors: 1.0, ..quiet }),
            ("wind-calm", Air { wind: 0.25, grass: 0.8, ..quiet }),
            ("wind-strong", Air { wind: 0.9, grass: 0.8, ..quiet }),
            ("fire", Air { fire: 0.8, ..quiet }),
        ];
        let write = |name: &str, s: Synth<OfflineAudioContext>| {
            let mut ctx = s.ctx;
            let all = ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            // The first second is only fading in.
            let bytes: Vec<u8> = l.iter().zip(r).skip(RATE).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes).collect();
            std::fs::write(format!("{folder}/{name}.f32"), bytes).unwrap();
        };
        for engine in [false, true] {
            let whose = if engine { "engine" } else { "ours" };
            let new = |long: f64| {
                let mut s = Synth::new(OfflineAudioContext::new(2, (RATE as f64 * long) as usize, RATE as f32), 11);
                s.nature(engine);
                s.at(0.0);
                s
            };
            for (name, air) in beds {
                let mut s = new(9.0);
                s.air(air);
                // Our fire's cracks are thrown one by one.
                for n in 0..220 {
                    s.tick(n as f64 * 0.04);
                }
                write(&format!("{name}-{whose}"), s);
            }
            for (name, what, speed, wet) in [
                ("sand", "step_sand", 1.6, 0.0), ("grass", "step_grass", 1.6, 0.0), ("grass-wet", "step_grass", 1.6, 1.0), ("dirt", "step_dirt", 1.6, 0.0), ("dirt-wet", "step_dirt", 1.6, 1.0),
                ("stone", "step_stone", 1.6, 0.0), ("stone-wet", "step_stone", 1.6, 1.0), ("wood", "step_wood", 1.6, 0.0), ("water", "step_water", 1.6, 1.0), ("grass-run", "step_grass", 6.0, 0.0),
            ] {
                let mut s = new(3.6);
                s.air(quiet);
                let apart = if speed > 5.0 { 0.33 } else { 0.55 };
                for n in 0..(1.9 / apart) as usize {
                    let when = 1.05 + n as f64 * apart;
                    let foot = Foot { what, gain: 0.35 + speed * 0.06, way: [if n % 2 == 0 { 0.15 } else { -0.15 }, -1.0, 0.0], speed, landed: false, wet };
                    s.step_at(foot, when);
                }
                s.at(0.0);
                s.tick(0.0);
                write(&format!("step-{name}-{whose}"), s);
            }
        }
    }

    /// `cargo test --release its_price -- --ignored --nocapture`: what a block of 128 costs, of the 2.67 ms there are.
    #[test]
    #[ignore]
    fn its_price() {
        let began = Instant::now();
        let (control, mut mixer) = start(RATE as u32, 1).unwrap();
        println!("made in {:.0} ms", began.elapsed().as_secs_f64() * 1e3);
        let ctx = OfflineAudioContext::new(2, 128, RATE as f32);
        let mut n = Nature { control, into: ctx.create_gain(), wanted: Default::default(), rain: None, roof: None, wind: None, fire: None, feet: None, space: Space::OpenAir };
        let mut took = Vec::new();
        let mut out = [0.0f32; 256];
        for block in 0..RATE * 20 / 128 {
            if block % 19 == 0 {
                n.air(&storm(), if block > 3000 { 1.0 } else { 0.0 }, |_| 1.0);
                n.tick();
            }
            if block % 130 == 0 {
                n.step(Foot { wet: 1.0, ..feet("step_dirt") }, 1.0);
            }
            let from = Instant::now();
            mixer.render(&mut out);
            took.push(from.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        let at = |k: f64| took[((took.len() - 1) as f64 * k) as usize];
        println!("a block of 2.67 ms: mean {:.3}, half {:.3}, 99 of 100 {:.3}, 999 of 1000 {:.3}, worst {:.3} ms", took.iter().sum::<f64>() / took.len() as f64, at(0.5), at(0.99), at(0.999), at(1.0));
    }
}
