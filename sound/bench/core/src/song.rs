//! Songs: notes for sounds of the bench, and how they are mixed. It does what `web/song.js` does, so a song is the same in both.
use crate::knobs::{W, find};
use crate::layer::BLOCK;
use crate::patch::Patch;
use crate::player::Player;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
pub struct Song {
    pub name: String,
    #[serde(default)]
    pub about: String,
    bpm: f64,
    bars: f64,
    push: Option<f64>,
    /// `[bar, how loud]`, from left to right.
    ride: Option<Vec<[f64; 2]>>,
    /// The lows and the highs of the whole, dB.
    polish: Option<[f64; 2]>,
    /// Made to go round: played again and again, its end runs into its beginning.
    #[serde(default)]
    round: bool,
    /// What the game turns while it plays: tracks come and go by it.
    #[serde(default)]
    moods: Vec<Mood>,
    tracks: Vec<Track>,
}

#[derive(Clone, Debug, Deserialize)]
struct Track {
    sound: String,
    #[serde(default)]
    level: f64,
    /// How far it gives way to what ducks.
    #[serde(default)]
    under: f64,
    ducks: Option<Ducks>,
    /// By the name of a mood: where in it this track is silent, and where it is all there. The first may be the higher: then it goes as the mood comes.
    #[serde(default)]
    moods: BTreeMap<String, [f64; 2]>,
    /// `[step, semitones, loudness, steps it lasts, knobs]`, the last two if need be. A step is a sixteenth.
    notes: Vec<Vec<Value>>,
}

#[derive(Clone, Debug, Deserialize)]
struct Mood {
    name: String,
    /// Where it stands at first, 0 to 1.
    #[serde(default)]
    at: f64,
    /// Seconds from 0 to 1; 2 if not said.
    rise: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
struct Ducks {
    from: Option<f64>,
    by: Option<f64>,
    long: f64,
}

impl Song {
    pub fn read(text: &str) -> Result<Self, String> {
        let it: Self = serde_json::from_str(text).map_err(|e| format!("not a song: {e}"))?;
        if !(20.0..=400.0).contains(&it.bpm) || !(1.0..=400.0).contains(&it.bars) {
            return Err("bpm (20 to 400) and bars (1 to 400) are needed".into());
        }
        if it.tracks.is_empty() {
            return Err("it has no tracks".into());
        }
        if it.push.is_some_and(|p| !(0.0..=8.0).contains(&p)) || it.ride.iter().flatten().any(|p| !(0.0..=4.0).contains(&p[1])) {
            return Err("push goes from 0 to 8, how loud the ride is from 0 to 4".into());
        }
        if it.polish.iter().flatten().any(|v| !(-12.0..=12.0).contains(v)) {
            return Err("polish is [lows, highs], each -12 to 12 dB".into());
        }
        if it.ride.as_ref().is_some_and(|r| r.is_empty() || r.windows(2).any(|p| p[0][0] >= p[1][0])) {
            return Err("the ride needs points from left to right".into());
        }
        if it.moods.len() > 4 || it.moods.iter().enumerate().any(|(i, m)| m.name.is_empty() || it.moods[..i].iter().any(|o| o.name == m.name) || !(0.0..=1.0).contains(&m.at) || m.rise.is_some_and(|r| !(0.05..=60.0).contains(&r))) {
            return Err("at most 4 moods, each with a name of its own, at 0 to 1, rise 0.05 to 60".into());
        }
        for t in &it.tracks {
            if let Some((name, _)) = t.moods.iter().find(|(name, p)| !it.moods.iter().any(|m| m.name == **name) || p[0] == p[1] || p.iter().any(|v| !(0.0..=1.0).contains(v))) {
                return Err(format!("\"{}\" follows the mood \"{name}\": it has to be one of the song's, with two different places from 0 to 1", t.sound));
            }
            let within = |i: usize, n: &[Value], least: f64, most: f64| n.get(i).is_none_or(|v| v.as_f64().is_some_and(|v| (least..=most).contains(&v)));
            let fine = |n: &Vec<Value>| {
                (3..=5).contains(&n.len()) && within(0, n, 0.0, 6400.0) && within(1, n, -96.0, 96.0) && within(2, n, 0.0, 2.0)
                    && within(3, n, 0.001, 6400.0) && n.get(4).is_none_or(Value::is_object)
            };
            if let Some(n) = t.notes.iter().find(|n| !fine(n)) {
                return Err(format!("a note of \"{}\" is not [step 0 to 6400, semitones -96 to 96, loudness 0 to 2, steps it lasts over 0, {{knobs}}]: {}", t.sound, Value::from(n.clone())));
            }
            for (what, v, least, most) in [("level", Some(t.level), -60.0, 24.0), ("under", Some(t.under), 0.0, 1.0), ("ducks.long", t.ducks.as_ref().map(|d| d.long), 0.001, 10.0),
                ("ducks.by", t.ducks.as_ref().and_then(|d| d.by), 0.0, 1.0), ("ducks.from", t.ducks.as_ref().and_then(|d| d.from), 0.0, 2.0)] {
                if v.is_some_and(|v| !(least..=most).contains(&v)) {
                    return Err(format!("{what} of \"{}\" is {}, not {least} to {most}", t.sound, v.unwrap_or(0.0)));
                }
            }
        }
        Ok(it)
    }

    /// The sounds it needs, by the names of their files.
    pub fn sounds(&self) -> impl Iterator<Item = &str> {
        self.tracks.iter().map(|t| t.sound.as_str())
    }

    /// What can be turned while it plays: `Band::mood`.
    pub fn moods(&self) -> impl Iterator<Item = &str> {
        self.moods.iter().map(|m| m.name.as_str())
    }
}

enum Does {
    Stops,
    Turns(usize, f32),
    /// How high, how loud, and whether it is over within a second.
    Starts(f32, f32, bool),
}

/// A mood as it plays: its name, where it is, where it is going, and how far it gets in a block.
struct Feels {
    name: String,
    now: f32,
    to: f32,
    by: f32,
}

/// How much there is of what follows these moods.
fn there(follows: &[(usize, f32, f32)], moods: &[Feels], at: fn(&Feels) -> f32) -> f32 {
    follows.iter().map(|(i, from, to)| (((at(&moods[*i]) - from) / (to - from)).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin()).product()
}

struct Part {
    player: Player,
    todo: Vec<(f64, Does)>,
    next: usize,
    gain: f32,
    under: f32,
    /// The moods it follows: which, where it is silent, where it is all there. And how much of it there is now.
    follows: Vec<(usize, f32, f32)>,
    there: f32,
    /// Whether a note is being held, of a sound that goes on.
    held: bool,
    loops: bool,
    /// The knobs that notes turn, and where the sound itself has them.
    own: Vec<(usize, f32)>,
}

/// Plays a song.
/// ```no_run
/// # let read = |f: &str| std::fs::read_to_string(f).unwrap();
/// use sound_bench::{Band, Patch, Song};
/// let song = Song::read(&read("songs/still_water.json")).unwrap();
/// // Beside the audio thread: this asks for memory.
/// let mut band = Band::new(48000.0, &song, |file| Patch::read(&read(&format!("sounds/{file}.json"))).ok()).unwrap();
/// band.again(true);
/// band.level(0.5, 3.0);                                 // glides there in 3 s
/// let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
/// band.render(&mut left, &mut right);                   // in the audio callback: never asks for memory
/// ```
pub struct Band {
    rate: f64,
    parts: Vec<Part>,
    /// What the others make room for: when, how much, how long, and whose it is.
    hits: Vec<([f64; 3], usize)>,
    moods: Vec<Feels>,
    round: bool,
    first: usize,
    ride: Vec<[f64; 2]>,
    push: f64,
    /// How much more of the lows and of the highs, and what each side has been under both edges.
    polish: Option<[f64; 2]>,
    low: [[f64; 2]; 2],
    /// Samples in a bar, and in all.
    bar: f64,
    all: usize,
    at: usize,
    env: f64,
    again: bool,
    level: [f32; 2],
    glide: f32,
    begun: bool,
    out: [[f32; BLOCK]; 2],
    used: usize,
}

/// Seconds after which a hit is forgotten, in which it holds before it lets go, and in which the song fades at its end.
const DUCK: f64 = 0.6;
const HOLDS: f64 = 0.03;
const FADE: f64 = 2.2;
/// Under the first are the lows of the polish, over the second its highs, Hz.
const EDGES: [f64; 2] = [150.0, 3000.0];

impl Band {
    /// `find_sound` gives the sound of a file, or nothing if there is none.
    pub fn new(rate: f32, song: &Song, mut find_sound: impl FnMut(&str) -> Option<Patch>) -> Result<Self, String> {
        let step = 60.0 / song.bpm / 4.0;
        let hz = rate as f64;
        let moods: Vec<Feels> = song.moods.iter().map(|m| Feels { name: m.name.clone(), now: m.at as f32, to: m.at as f32, by: (BLOCK as f64 / hz / m.rise.unwrap_or(2.0)) as f32 }).collect();
        let mut parts = Vec::with_capacity(song.tracks.len());
        let mut hits = Vec::new();
        for (nth, t) in song.tracks.iter().enumerate() {
            let patch = find_sound(&t.sound).ok_or_else(|| format!("there is no sound \"{}\"", t.sound))?;
            let loops = patch.knobs[W::loops as usize] > 0.5;
            let mut todo = Vec::new();
            // Knobs that notes turn stay turned, so the last hold counts.
            let mut hold = patch.knobs[W::hold as usize] as f64;
            for n in &t.notes {
                let g = |i: usize| n.get(i).and_then(Value::as_f64);
                let (at, semitones, loud) = (g(0).unwrap_or(0.0), g(1).unwrap_or(0.0) as f32, g(2).unwrap_or(0.0) as f32);
                if let Some(knobs) = n.get(4).and_then(Value::as_object) {
                    for (id, v) in knobs {
                        let knob = find(id).ok_or_else(|| format!("a note of \"{}\" turns \"{id}\", and there is no such knob", t.sound))?;
                        let v = v.as_f64().ok_or_else(|| format!("a note of \"{}\" turns {id} to what is no number", t.sound))?;
                        todo.push((at * step, Does::Turns(knob, v as f32)));
                    }
                }
                hold = n.get(4).and_then(|k| k.get("hold")).and_then(Value::as_f64).unwrap_or(hold);
                todo.push((at * step, Does::Starts(semitones, loud, !loops && hold <= 1.0)));
                if loops {
                    todo.push(((at + g(3).unwrap_or(1.0)) * step, Does::Stops));
                }
                if let Some(d) = t.ducks.as_ref().filter(|d| g(2).unwrap_or(0.0) >= d.from.unwrap_or(0.0)) {
                    hits.push(([at * step, d.by.or(g(2)).unwrap_or(0.0), d.long], nth));
                }
            }
            // At the same moment the old note stops before the new one starts.
            // Even if the sum of its steps came out a hair later, or it would silence the new one.
            let key = |a: &(f64, Does)| if matches!(a.1, Does::Stops) { a.0 - 1e-6 } else { a.0 };
            todo.sort_by(|a, b| key(a).total_cmp(&key(b)).then((!matches!(a.1, Does::Stops)).cmp(&!matches!(b.1, Does::Stops))));
            let mut own: Vec<(usize, f32)> = todo.iter().filter_map(|(_, d)| if let Does::Turns(knob, _) = d { Some((*knob, patch.knobs[*knob])) } else { None }).collect();
            own.sort_by_key(|o| o.0);
            own.dedup_by_key(|o| o.0);
            let mut player = Player::new(rate, 11);
            player.load(&patch);
            player.tempo(song.bpm as f32);
            let follows: Vec<_> = t.moods.iter().filter_map(|(name, p)| Some((song.moods.iter().position(|m| m.name == *name)?, p[0] as f32, p[1] as f32))).collect();
            parts.push(Part { player, todo, next: 0, gain: 10f64.powf(t.level / 20.0) as f32, under: t.under as f32, there: there(&follows, &moods, |m| m.now), follows, held: false, loops, own });
        }
        hits.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        let bar = step * 16.0 * hz;
        Ok(Self {
            rate: hz,
            parts,
            hits,
            moods,
            round: song.round,
            first: 0,
            ride: song.ride.clone().unwrap_or_else(|| vec![[0.0, 1.0]]),
            push: song.push.unwrap_or(1.0),
            polish: song.polish.map(|p| p.map(|v| 10f64.powf(v / 20.0) - 1.0)),
            low: [[0.0; 2]; 2],
            bar,
            all: (song.bars * bar).round() as usize,
            at: 0,
            env: 0.0,
            again: false,
            level: [1.0; 2],
            glide: 1.0,
            begun: false,
            out: [[0.0; BLOCK]; 2],
            used: BLOCK,
        })
    }

    /// Whether it begins anew each time it has ended.
    pub fn again(&mut self, on: bool) {
        self.again = on;
    }

    /// How loud, reached in so many seconds. Before the first sample 0 seconds is at once: `level(0.0, 0.0)`, then `level(1.0, 3.0)`, and it comes in softly.
    pub fn level(&mut self, to: f32, seconds: f32) {
        if to.is_finite() && seconds.is_finite() {
            self.level[1] = to.clamp(0.0, 4.0);
            let blocks = (seconds as f64 * self.rate / BLOCK as f64).max(1.0) as f32;
            if seconds <= 0.0 && !self.begun {
                self.level[0] = self.level[1];
            }
            self.glide = (self.level[1] - self.level[0]).abs() / blocks;
        }
    }

    /// Turns an input of every sound in it that has one of that name. False if none has.
    pub fn input(&mut self, name: &str, value: f32) -> bool {
        self.parts.iter_mut().fold(false, |any, p| p.player.input(name, value) | any)
    }

    /// Turns a mood of the song, 0 to 1: it glides there as fast as the song says, and tracks come and go by it, always in time. Before the
    /// first sample it is there at once. False if the song has no such mood.
    pub fn mood(&mut self, name: &str, value: f32) -> bool {
        let Some(m) = self.moods.iter_mut().find(|m| m.name == name) else { return false };
        if value.is_finite() {
            m.to = value.clamp(0.0, 1.0);
            if !self.begun {
                m.now = m.to;
                self.parts.iter_mut().for_each(|p| p.there = there(&p.follows, &self.moods, |m| m.now));
            }
        }
        true
    }

    pub(crate) fn rate(&self) -> f64 {
        self.rate
    }

    /// How long it is, and where it stands, in seconds.
    pub fn seconds(&self) -> f64 {
        self.all as f64 / self.rate
    }
    pub fn at(&self) -> f64 {
        self.at.min(self.all) as f64 / self.rate
    }

    pub fn over(&self) -> bool {
        self.at >= self.all && !self.again
    }

    /// From the beginning, at once.
    pub fn rewind(&mut self) {
        for p in &mut self.parts {
            p.player.cut();
            (p.next, p.held) = (0, false);
            p.own.iter().for_each(|(knob, value)| p.player.turn(*knob, *value));
        }
        (self.at, self.first, self.env, self.used) = (0, 0, 0.0, BLOCK);
        self.low = [[0.0; 2]; 2];
    }

    /// From its end to its beginning without a seam: what rings, rings on.
    fn goes_round(&mut self) {
        for p in &mut self.parts {
            if p.held {
                p.player.stop();
            }
            (p.next, p.held) = (0, false);
            p.own.iter().for_each(|(knob, value)| p.player.turn(*knob, *value));
        }
        (self.at, self.first) = (0, 0);
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.used >= BLOCK {
                self.block();
                self.used = 0;
            }
            (*l, *r) = (self.out[0][self.used], self.out[1][self.used]);
            self.used += 1;
        }
    }

    fn rides(&self, bar: f64) -> f64 {
        match self.ride.iter().position(|p| p[0] > bar) {
            None => self.ride[self.ride.len() - 1][1],
            Some(0) => self.ride[0][1],
            Some(i) => {
                let ([a, x], [c, y]) = (self.ride[i - 1], self.ride[i]);
                x + (y - x) * (bar - a) / (c - a)
            }
        }
    }

    fn block(&mut self) {
        self.begun = true;
        self.out = [[0.0; BLOCK]; 2];
        if self.at >= self.all {
            if !self.again {
                return;
            }
            if self.round { self.goes_round() } else { self.rewind() }
        }
        for m in &mut self.moods {
            m.now += (m.to - m.now).clamp(-m.by, m.by);
        }
        let mut duck = [0.0f32; BLOCK];
        while self.first < self.hits.len() && (self.hits[self.first].0[0] + DUCK) * self.rate < self.at as f64 {
            self.first += 1;
        }
        for ([when, much, long], whose) in &self.hits[self.first..] {
            let begins = (when * self.rate).round();
            if begins >= (self.at + BLOCK) as f64 {
                break;
            }
            // What is not heard moves nothing aside.
            let much = much * self.parts[*whose].there as f64;
            for (i, d) in duck.iter_mut().enumerate() {
                let since = ((self.at + i) as f64 - begins) / self.rate;
                if (0.0..DUCK).contains(&since) {
                    *d = d.max((much * (-(since - HOLDS).max(0.0) / long).exp()) as f32);
                }
            }
        }
        for p in &mut self.parts {
            let (was, now) = (p.there, there(&p.follows, &self.moods, |m| m.now));
            p.there = now;
            // Not heard, and not about to be: its short notes are not worked out at all. A long one is, or it would be missing when the mood comes.
            let away = was == 0.0 && now == 0.0 && there(&p.follows, &self.moods, |m| m.to) == 0.0;
            while let Some((_, does)) = p.todo.get(p.next).filter(|t| t.0 * self.rate < (self.at + BLOCK / 2) as f64) {
                match *does {
                    Does::Stops => {
                        p.player.stop();
                        p.held = false;
                    }
                    Does::Turns(knob, value) => p.player.turn(knob, value),
                    Does::Starts(_, _, true) if away => {}
                    Does::Starts(semitones, loud, _) => {
                        p.player.start(semitones, loud);
                        p.held = p.loops;
                    }
                }
                p.next += 1;
            }
            if !p.player.sounds() {
                continue;
            }
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            p.player.render(&mut l, &mut r);
            for i in 0..BLOCK {
                let g = p.gain * (1.0 - p.under * duck[i]) * (was + (now - was) * i as f32 / BLOCK as f32);
                self.out[0][i] += l[i] * g;
                self.out[1][i] += r[i] * g;
            }
        }
        if let Some(more) = self.polish {
            let slow = EDGES.map(|f| 1.0 - (-std::f64::consts::TAU * f / self.rate).exp());
            for (out, low) in self.out.iter_mut().zip(&mut self.low) {
                for x in out {
                    let v = *x as f64;
                    low[0] += (v - low[0]) * slow[0];
                    low[1] += (v - low[1]) * slow[1];
                    *x = (v + more[0] * low[0] + more[1] * (v - low[1])) as f32;
                }
            }
        }
        // The end of it: glue, a soft ceiling, a fade.
        let ride = self.rides(self.at as f64 / self.bar);
        let (from, to) = (self.level[0], self.level[1]);
        let next = from + (to - from).clamp(-self.glide, self.glide);
        self.level[0] = next;
        for i in 0..BLOCK {
            let at = self.at + i;
            let [l, r] = [0, 1].map(|s| self.out[s][i] as f64 * ride);
            let now = l.abs().max(r.abs());
            self.env += (now - self.env) * if now > self.env { 0.004 } else { 0.00012 };
            let ends = if self.round && self.again { 1.0 } else { (self.all.saturating_sub(at) as f64 / (self.rate * FADE)).min(1.0) };
            let g = self.push * if self.env > 0.35 { (self.env / 0.35).powf(-0.4) } else { 1.0 } * ends;
            let level = (from + (next - from) * i as f32 / BLOCK as f32) as f64;
            for (s, x) in [l, r].into_iter().enumerate() {
                self.out[s][i] = ((x * g).tanh() * 0.93 * level) as f32;
            }
        }
        self.at += BLOCK;
    }
}
