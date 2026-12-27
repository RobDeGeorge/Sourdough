//! The sound of the game outside the browser. `synth.rs` makes it; this passes on what the
//! game says, from a thread of its own, so the world never waits for a sound card. No card,
//! one that is busy, or one pulled out while playing: the game goes on without a sound, and
//! looks for one again every few seconds.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use web_audio_api::context::{AudioContext, AudioContextLatencyCategory, AudioContextOptions, BaseAudioContext};

use super::synth::{Air, Engine, Synth};
use crate::messages::ToUi;
use crate::state::PanelOpen;

/// How loud everything is. Whoever draws the settings writes here.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Loudness {
    /// 0..1, as on the slider.
    pub volume: f32,
    /// How many times the usual each sound is: `sea`, `steps`, `gull`, or `all`.
    pub tuned: HashMap<String, f32>,
}

impl Default for Loudness {
    fn default() -> Self {
        Self { volume: 0.7, tuned: HashMap::new() }
    }
}

enum Say {
    Air(Air),
    Engine(Engine),
    Play(&'static str, f32, [f32; 3]),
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

fn pass_on(player: Res<Player>, mut events: MessageReader<ToUi>, loudness: Res<Loudness>, panel: Res<PanelOpen>, mut hushed: Local<bool>) {
    let Ok(tell) = player.0.lock() else { return };
    // The thread can only be gone if it broke; the world does without it then.
    let say = |it| drop(tell.send(it));
    if loudness.is_changed() {
        say(Say::Loudness(loudness.clone()));
    }
    if panel.0 != *hushed {
        *hushed = panel.0;
        say(Say::Hush(panel.0));
    }
    for event in events.read() {
        match *event {
            ToUi::Sound { what, gain, way } => say(Say::Play(what, gain, way)),
            ToUi::Air { facing, sea, sea_way, sea_wide, fire, fire_way, wind, grass, crickets, indoors } => {
                say(Say::Air(Air { facing, sea, sea_way, sea_wide, fire, fire_way, wind, grass, crickets, indoors }));
            }
            ToUi::Engine { power, speed, near, way, inside, .. } => say(Say::Engine(Engine { power, speed, near, way, inside })),
            _ => {}
        }
    }
}

const TICK: Duration = Duration::from_millis(40);
const LOOK_AGAIN: Duration = Duration::from_secs(5);
/// A card that has not taken a sample for this long is gone.
const STUCK: Duration = Duration::from_secs(3);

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
    let (mut loudness, mut hush) = (Loudness::default(), false);
    let mut clock = (0.0, Instant::now());
    let mut next = Instant::now();
    loop {
        if synth.is_none() && Instant::now() >= look {
            match open_card() {
                Ok(mut s) => {
                    info!("sound: {} Hz, {:.0} ms behind", s.ctx.sample_rate(), s.ctx.base_latency() * 1000.0);
                    s.told = loudness.tuned.clone();
                    s.hush(hush);
                    s.set_volume(loudness.volume);
                    clock = (0.0, Instant::now());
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
                    _ => {}
                }
                if let Some(s) = &mut synth {
                    s.at(s.ctx.current_time());
                    match it {
                        Say::Air(a) => s.air(a),
                        Say::Engine(e) => s.engine(e),
                        Say::Play(what, gain, way) => s.play(what, gain, way),
                        Say::Loudness(l) => {
                            s.told = l.tuned;
                            s.set_volume(l.volume);
                        }
                        Say::Hush(h) => s.hush(h),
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
        s.tick(now);
        if now != clock.0 {
            clock = (now, Instant::now());
        } else if clock.1.elapsed() > STUCK {
            warn!("the sound card has stopped; looking for one");
            // Closing one that is gone may wait for ever, so that is left to a thread of its own.
            if let Some(gone) = synth.take() {
                let card = gone.ctx;
                let _ = std::thread::Builder::new().spawn(move || drop(card));
            }
            look = Instant::now();
        }
    }
}
