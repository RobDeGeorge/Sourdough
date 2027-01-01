//! The sound of the game outside the browser. `synth.rs` makes it; this passes on what the
//! game says, from a thread of its own, so the world never waits for a sound card. No card,
//! one that is busy, or one pulled out while playing: the game goes on without a sound, and
//! looks for one again every few seconds.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use web_audio_api::context::{AudioContext, AudioContextLatencyCategory, AudioContextOptions, BaseAudioContext};

use super::nature::{Foot, Knock, Takes};
use super::synth::{Air, Engine, Synth};
use crate::messages::{Click, PERCHES, Perch, Skims, ToUi, Ways};
use crate::switches::Switches;

/// How loud everything is. Whoever draws the settings writes here.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Loudness {
    /// 0..1, as on the slider.
    pub volume: f32,
    /// How many times the usual each sound is: `sea`, `steps`, `gull`, or `all`.
    pub tuned: HashMap<String, f32>,
    /// Softer, while a menu lies over the world.
    pub hushed: bool,
    /// Whether the menu is heard.
    pub menu: bool,
}

impl Default for Loudness {
    fn default() -> Self {
        Self { volume: 0.7, tuned: HashMap::new(), hushed: false, menu: true }
    }
}

enum Say {
    Air(Air),
    Hum(&'static str, f32, [f32; 3]),
    Songs([Option<Perch>; PERCHES]),
    Splash(f32, [f32; 3]),
    Under(f32, Option<f32>, bool),
    Knock(Knock),
    Touch(crate::rings::Touch),
    Shard(crate::rings::Shard),
    Happens(&'static str, f32, [f32; 3], (f32, [f32; 3])),
    Tree(&'static str, [f32; 3], [f32; 3]),
    Utters(usize, crate::voice::Says, f32, u32, [f32; 3]),
    Ways(Option<Ways>),
    Engine(Engine),
    Skims(Skims),
    Play(&'static str, f32, [f32; 3]),
    Foot(Foot),
    Nature(Takes),
    Bench(bool),
    Swing(f32, f32),
    Switched(&'static str, bool),
    Heart(f32),
    Click(Click),
    Thunder(u32, [f32; 3], [f32; 3]),
    Loudness(Loudness),
    Hush(bool),
}

#[derive(Resource)]
struct Player(std::sync::Mutex<Sender<Say>>);

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Loudness>();
        let (tell, told) = channel();
        match std::thread::Builder::new().name("sound".into()).spawn(move || keep_playing(told)) {
            Ok(_) => {
                app.insert_resource(Player(tell.into())).add_systems(Last, pass_on);
            }
            Err(e) => warn!("no sound: {e}"),
        }
    }
}

fn pass_on(player: Res<Player>, mut events: MessageReader<ToUi>, loudness: Res<Loudness>, switches: Res<Switches>, mut hushed: Local<bool>, mut natural: Local<Takes>, mut benched: Local<bool>) {
    let Ok(tell) = player.0.lock() else { return };
    // The thread can only be gone if it broke; the world does without it then.
    let say = |it| drop(tell.send(it));
    if loudness.is_changed() {
        say(Say::Loudness(loudness.clone()));
    }
    if loudness.hushed != *hushed {
        *hushed = loudness.hushed;
        say(Say::Hush(loudness.hushed));
    }
    let takes = Takes::asked(&switches);
    if takes != *natural {
        *natural = takes;
        say(Say::Nature(*natural));
    }
    if switches.on("sound_bench") != *benched {
        *benched = !*benched;
        say(Say::Bench(*benched));
    }
    // The ways first: what sounds in this very picture asks for them.
    let events: Vec<_> = events.read().collect();
    for event in &events {
        if let ToUi::Ways(ways) = event {
            say(Say::Ways(ways.clone()));
        }
    }
    for event in events {
        match *event {
            ToUi::Sound { what, gain, way } => say(Say::Play(what, gain, way)),
            ToUi::Foot { what, gain, way, speed, landed, wet, part } => say(Say::Foot(Foot { what, gain, way, speed, landed, wet, part })),
            ToUi::Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale } => {
                say(Say::Air(Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale }));
            }
            ToUi::Hum { what, gain, way } => say(Say::Hum(what, gain, way)),
            ToUi::Songs { birds } => say(Say::Songs(birds)),
            ToUi::Splash { strength, off } => say(Say::Splash(strength, off)),
            ToUi::Under { deep, pull, swims } => say(Say::Under(deep, pull, swims)),
            ToUi::Utters { who, says, much, seed, off } => say(Say::Utters(who, says, much, seed, off)),
            ToUi::Thunder { seed, top, foot } => say(Say::Thunder(seed, top, foot)),
            ToUi::Tree { what, turns, off } => say(Say::Tree(what, turns, off)),
            ToUi::Happens { what, loud, off, old } => say(Say::Happens(what, loud, off, old)),
            ToUi::Knock { stone, mass, force, off, old } => say(Say::Knock(Knock { stone, mass, force, off, old })),
            ToUi::Shard(shard) => say(Say::Shard(shard)),
            ToUi::Touch(touch) => say(Say::Touch(touch)),
            ToUi::Heart { loud } => say(Say::Heart(loud)),
            ToUi::Switched { what, on } => say(Say::Switched(what, on)),
            ToUi::Click(kind) if loudness.menu => say(Say::Click(kind)),
            ToUi::Swing { fast, weight } => say(Say::Swing(fast, weight)),
            ToUi::Skims(skims) => say(Say::Skims(skims)),
            ToUi::Engine { power, burn, speed, near, way, aboard, inside, boost, louder, deep, roll, under, .. } => say(Say::Engine(Engine { power, burn, speed, near, way, aboard, inside, boost, louder, deep, roll, under })),
            _ => {}
        }
    }
}

const TICK: Duration = Duration::from_millis(40);
const LOOK_AGAIN: Duration = Duration::from_secs(5);
/// How long a card may keep a time of its own. One that was pulled out stands still, or takes
/// whatever it is given at once and races.
const TRIAL: f64 = 2.0;
/// A card asks for more some thirty times a second. Quiet for longer than this, and it is told
/// nothing: the library waits for ever for one that no longer listens.
const DEAF: Duration = Duration::from_millis(150);

/// Whether a card keeps time.
struct Clock {
    last: f64,
    moved: Instant,
    from: (f64, Instant),
}

impl Clock {
    fn new() -> Self {
        Self { last: 0.0, moved: Instant::now(), from: (0.0, Instant::now()) }
    }

    /// Whether the card, whose clock says `now`, still listens.
    fn listens(&mut self, now: f64) -> bool {
        if now != self.last {
            (self.last, self.moved) = (now, Instant::now());
        }
        self.moved.elapsed() < DEAF
    }

    fn is_wrong(&mut self, now: f64) -> bool {
        let real = self.from.1.elapsed().as_secs_f64();
        if real < TRIAL {
            return false;
        }
        let pace = (now - self.from.0) / real;
        self.from = (now, Instant::now());
        !(0.3..3.0).contains(&pace)
    }
}

/// `MINDTIDE_SOUND_LOAD=1`: every second into the log how much of its time the sound takes, and how often it came too late.
/// For trials only.
fn watch_load(card: &AudioContext) {
    if std::env::var_os("MINDTIDE_SOUND_LOAD").is_none() {
        return;
    }
    let load = card.render_capacity();
    load.set_onupdate(|e| info!("sound load: mean {:.2}, most {:.2}, late {:.2}", e.average_load, e.peak_load, e.underrun_ratio));
    load.start(Default::default());
}

/// Out of the way of the pictures: a sound card may be late by 30 ms without anybody noticing.
fn open_card() -> Result<Synth<AudioContext>, String> {
    let options = AudioContextOptions { latency_hint: AudioContextLatencyCategory::Custom(0.03), ..Default::default() };
    // The library breaks on some cards instead of saying no.
    std::panic::catch_unwind(|| AudioContext::try_new(options).map_err(|e| e.to_string()))
        .unwrap_or_else(|_| Err("the sound library broke".into()))
        .map(|card| Synth::new(card, std::time::UNIX_EPOCH.elapsed().map_or(1, |t| t.subsec_nanos())))
}

fn keep_playing(told: Receiver<Say>) {
    let (mut synth, mut look, mut last_error) = (None::<Synth<AudioContext>>, Instant::now(), String::new());
    let (mut loudness, mut hush, mut natural, mut benched) = (Loudness::default(), false, Takes::default(), false);
    let mut clock = Clock::new();
    let mut next = Instant::now();
    loop {
        if synth.is_none() && Instant::now() >= look {
            match open_card() {
                Ok(mut s) => {
                    info!("sound: {} Hz, {:.0} ms behind", s.ctx.sample_rate(), s.ctx.base_latency() * 1000.0);
                    watch_load(&s.ctx);
                    s.told = loudness.tuned.clone();
                    s.hush(hush);
                    s.nature(natural);
                    s.benched(benched);
                    s.set_volume(loudness.volume);
                    clock = Clock::new();
                    last_error.clear();
                    synth = Some(s);
                }
                Err(e) => {
                    // Once, not every five seconds.
                    if e != last_error {
                        warn!("no sound for now: {e}");
                        last_error = e;
                    }
                    look = Instant::now() + LOOK_AGAIN;
                }
            }
        }
        match told.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(it) => {
                match &it {
                    Say::Loudness(l) => loudness = l.clone(),
                    Say::Hush(h) => hush = *h,
                    Say::Nature(takes) => natural = *takes,
                    Say::Bench(on) => benched = *on,
                    _ => {}
                }
                if let Some(s) = &mut synth
                    && clock.listens(s.ctx.current_time())
                {
                    s.at(s.ctx.current_time());
                    match it {
                        Say::Air(a) => s.air(a),
                        Say::Hum(what, gain, way) => s.hum(what, gain, way),
                        Say::Songs(birds) => s.songs(&birds),
                        Say::Splash(strength, off) => s.splash(strength, off),
                        Say::Under(deep, pull, swims) => s.under(deep, pull, swims),
                        Say::Knock(knock) => s.knock(knock),
                        Say::Shard(shard) => s.shard(&shard),
                        Say::Touch(touch) => s.touch(&touch),
                        Say::Utters(who, says, much, seed, off) => s.utters(who, says, much, seed, off),
                        Say::Thunder(seed, top, foot) => s.thunder(seed, top, foot),
                        Say::Tree(what, turns, off) => s.tree(what, turns, off),
                        Say::Happens(what, loud, off, old) => s.happens(what, loud, off, old),
                        Say::Ways(ways) => s.ways(ways),
                        Say::Engine(e) => s.engine(e),
                        Say::Skims(skims) => s.skims(&skims),
                        Say::Play(what, gain, way) => s.play(what, gain, way),
                        Say::Loudness(l) => {
                            s.told = l.tuned;
                            s.set_volume(l.volume);
                        }
                        Say::Hush(h) => s.hush(h),
                        Say::Foot(foot) => s.step(foot),
                        Say::Nature(takes) => s.nature(takes),
                        Say::Bench(on) => s.benched(on),
                        Say::Heart(loud) => s.heart(loud),
                        Say::Switched(what, on) => s.switched(what, on),
                        Say::Click(kind) => s.click(kind),
                        Say::Swing(fast, weight) => s.swing(fast, weight),
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The game has ended.
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if Instant::now() < next {
            continue;
        }
        next = Instant::now() + TICK;
        let Some(s) = &mut synth else { continue };
        let now = s.ctx.current_time();
        if clock.listens(now) {
            s.tick(now);
        }
        if clock.is_wrong(now) {
            warn!("the sound card is gone; looking for one");
            synth = None;
            look = Instant::now() + LOOK_AGAIN;
        }
    }
}
