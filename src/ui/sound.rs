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
use crate::messages::{PERCHES, Perch, ToUi, Ways};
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
}

impl Default for Loudness {
    fn default() -> Self {
        Self { volume: 0.7, tuned: HashMap::new(), hushed: false }
    }
}

enum Say {
    Air(Air),
    Hum(&'static str, f32, [f32; 3]),
    Songs([Option<Perch>; PERCHES]),
    Splash(f32, [f32; 3]),
    Knock(Knock),
    Happens(&'static str, f32, [f32; 3], (f32, [f32; 3])),
    Ways(Option<Ways>),
    Engine(Engine),
    Play(&'static str, f32, [f32; 3]),
    Foot(Foot),
    Nature(Takes),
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

fn pass_on(player: Res<Player>, mut events: MessageReader<ToUi>, loudness: Res<Loudness>, switches: Res<Switches>, mut hushed: Local<bool>, mut natural: Local<Takes>) {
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
            ToUi::Foot { what, gain, way, speed, landed, wet } => say(Say::Foot(Foot { what, gain, way, speed, landed, wet })),
            ToUi::Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale } => {
                say(Say::Air(Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale }));
            }
            ToUi::Hum { what, gain, way } => say(Say::Hum(what, gain, way)),
            ToUi::Songs { birds } => say(Say::Songs(birds)),
            ToUi::Splash { strength, off } => say(Say::Splash(strength, off)),
            ToUi::Happens { what, loud, off, old } => say(Say::Happens(what, loud, off, old)),
            ToUi::Knock { stone, mass, force, off, old } => say(Say::Knock(Knock { stone, mass, force, off, old })),
            ToUi::Engine { power, burn, speed, near, way, inside, .. } => say(Say::Engine(Engine { power, burn, speed, near, way, inside })),
            _ => {}
        }
    }
}

/// All that was said in a shot of a film, by the second it was said, worked out into samples, left and right by turns:
/// `seconds` of them, `from` seconds after the first. Without a sound card, and as slowly as it likes.
pub fn record(said: Vec<(f64, ToUi)>, from: f64, seconds: f32) -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let long = from + seconds as f64;
    let mut s = Synth::new(web_audio_api::context::OfflineAudioContext::new(2, (long * RATE as f64).ceil() as usize, RATE), 4242);
    s.nature(Takes::asked(&Switches::default()));
    s.set_volume(1.0);
    let (mut t, mut next) = (0.0, 0);
    while t < long {
        s.tick(t);
        let until = t + 0.04;
        let now = next + said[next..].iter().take_while(|(at, _)| *at < until).count();
        for (at, event) in &said[next..now] {
            s.at(*at);
            if let ToUi::Ways(ways) = event {
                s.ways(ways.clone());
            }
        }
        for (at, event) in &said[next..now] {
            s.at(*at);
            match *event {
                ToUi::Sound { what, gain, way } => s.play(what, gain, way),
                ToUi::Foot { what, gain, way, speed, landed, wet } => s.step(Foot { what, gain, way, speed, landed, wet }),
                ToUi::Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale } => {
                    s.air(Air { facing, sea, sea_way, sea_wide, fall, fall_way, brook, brook_way, brook_wide, fire, fire_way, pan, wind, grass, crickets, indoors, rain, roof, wave_due, wave, gale });
                }
                ToUi::Hum { what, gain, way } => s.hum(what, gain, way),
                ToUi::Songs { birds } => s.songs(&birds),
                ToUi::Splash { strength, off } => s.splash(strength, off),
                ToUi::Happens { what, loud, off, old } => s.happens(what, loud, off, old),
                ToUi::Knock { stone, mass, force, off, old } => s.knock(Knock { stone, mass, force, off, old }),
                ToUi::Engine { power, burn, speed, near, way, inside, .. } => s.engine(Engine { power, burn, speed, near, way, inside }),
                _ => {}
            }
        }
        (t, next) = (until, now);
    }
    let sound = s.ctx.start_rendering_sync();
    let (left, right) = (sound.get_channel_data(0), sound.get_channel_data(1));
    left.iter().zip(right).skip((from * RATE as f64) as usize).flat_map(|(l, r)| [*l, *r]).collect()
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
    let (mut loudness, mut hush, mut natural) = (Loudness::default(), false, Takes::default());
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
                        Say::Knock(knock) => s.knock(knock),
                        Say::Happens(what, loud, off, old) => s.happens(what, loud, off, old),
                        Say::Ways(ways) => s.ways(ways),
                        Say::Engine(e) => s.engine(e),
                        Say::Play(what, gain, way) => s.play(what, gain, way),
                        Say::Loudness(l) => {
                            s.told = l.tuned;
                            s.set_volume(l.volume);
                        }
                        Say::Hush(h) => s.hush(h),
                        Say::Foot(foot) => s.step(foot),
                        Say::Nature(takes) => s.nature(takes),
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
