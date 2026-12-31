//! A sound as it lies in a file, and how it is read. A mistake in a file is said, never guessed round.
use crate::knobs::{COUNT, INPUTS, L, LAYERS, SOURCES, find, knob, of};
use crate::sample::{LONGEST, TAKES, Take, decode};
use crate::stretch::strikes;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const ROUTES: usize = 32;
/// Steps in a drawn wobble, and how many points it is drawn with at most.
pub const DRAWN: usize = 128;
const POINTS: usize = 32;
/// Strips of the spectrum in a print.
pub const BANDS: usize = 32;
pub const FRAMES: usize = 256;
/// How many whole sounds may lie on top of one.
pub const STACK: usize = 8;

/// The middle of each strip, in Hz: 50 to 16000, evenly by ear.
pub fn bands() -> [f32; BANDS] {
    std::array::from_fn(|i| 50.0 * 320f32.powf(i as f32 / (BANDS - 1) as f32))
}

/// Something that the game may turn while it plays, 0 to 1: `power`, `charge`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub name: String,
    /// Where it stands until told otherwise.
    #[serde(default)]
    pub at: f32,
    #[serde(default)]
    pub about: String,
}

/// `by` is a share of the knob's whole turn: 0.5 moves it by half.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Route {
    /// Inputs first, then `SOURCES`.
    pub from: usize,
    pub to: usize,
    pub by: f32,
}

/// How loud each of 32 strips of a recording was, moment by moment. Measurements: the recording cannot be had back from them.
#[derive(Clone, Debug, Default)]
pub struct Print {
    /// Seconds from one moment to the next.
    pub hop: f32,
    /// `BANDS` levels a moment, 0 to 1 and more.
    pub levels: Vec<f32>,
}

/// Another whole sound, with its own layers and effects, played together with this one.
#[derive(Clone, Debug)]
pub struct Stacked {
    /// In decibels.
    pub level: f32,
    /// In semitones.
    pub pitch: f32,
    /// How many seconds later it begins.
    pub delay: f32,
    /// Comes again about so many seconds apart for as long as the sound under it goes on; 0 is only once.
    pub every: f32,
    /// How much chance there is in when and how loud, 0 to 1.
    pub loose: f32,
    /// How far to the left or right it may turn up, 0 to 1.
    pub roam: f32,
    /// Not at the start, but each time this input is switched on (goes over a half); what goes on by itself lasts as long as it is.
    pub when: Option<usize>,
    pub on: bool,
    pub sound: Patch,
}

#[derive(Clone, Debug)]
pub struct Patch {
    pub name: String,
    pub inputs: Vec<Input>,
    pub knobs: [f32; COUNT],
    pub routes: Vec<Route>,
    pub prints: [Print; LAYERS],
    /// What the layers of the kind `sample` play. Shared by all who play this sound.
    pub samples: [Arc<Vec<Take>>; LAYERS],
    /// The wobbles as they were drawn, -1 to 1.
    pub curves: [[f32; DRAWN + 1]; 3],
    pub stack: Vec<Stacked>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Value {
    Number(f64),
    Word(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoute {
    from: String,
    to: String,
    by: f32,
}

/// Two letters a level, `BANDS` of them a moment: `00` is silence, else decibels in halves from -120.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPrint {
    hop: f32,
    rows: Vec<String>,
    #[serde(default, rename = "from")]
    _from: String,
}

/// `data` is 16-bit sound in base64. Whose it is, and by what right it is here, has to be said.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTake {
    rate: f32,
    #[serde(default)]
    note: f32,
    #[serde(default)]
    stereo: bool,
    /// In seconds.
    #[serde(default)]
    round: Option<[f32; 2]>,
    /// Beats a minute of what is on it.
    #[serde(default)]
    bpm: Option<f32>,
    from: String,
    licence: String,
    data: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStacked {
    /// The file it was taken from, for whoever wants to take it again.
    #[serde(default, rename = "from")]
    _from: String,
    #[serde(default)]
    level: f32,
    #[serde(default)]
    pitch: f32,
    #[serde(default)]
    delay: f32,
    #[serde(default)]
    every: f32,
    #[serde(default)]
    loose: f32,
    #[serde(default)]
    roam: f32,
    #[serde(default)]
    when: Option<String>,
    #[serde(default)]
    off: bool,
    sound: Raw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    #[serde(default, rename = "about")]
    _about: String,
    #[serde(default, rename = "tags")]
    _tags: Vec<String>,
    #[serde(default)]
    inputs: Vec<Input>,
    #[serde(default)]
    knobs: BTreeMap<String, Value>,
    #[serde(default)]
    routes: Vec<RawRoute>,
    #[serde(default)]
    prints: BTreeMap<String, RawPrint>,
    #[serde(default)]
    samples: BTreeMap<String, Vec<RawTake>>,
    #[serde(default)]
    curves: BTreeMap<String, Vec<[f32; 2]>>,
    #[serde(default)]
    stack: Vec<RawStacked>,
}

fn curve(points: &[[f32; 2]], smooth: bool) -> [f32; DRAWN + 1] {
    std::array::from_fn(|i| {
        let x = i as f32 / DRAWN as f32;
        let after = points.iter().position(|p| p[0] > x).unwrap_or(points.len());
        if after == 0 {
            return points[0][1];
        }
        let [x0, y0] = points[after - 1];
        let Some([x1, y1]) = points.get(after) else { return y0 };
        let t = (x - x0) / (x1 - x0).max(1e-6);
        y0 + (y1 - y0) * if smooth { t * t * (3.0 - 2.0 * t) } else { t }
    })
}

impl Default for Patch {
    fn default() -> Self {
        Self { name: "New sound".into(), inputs: Vec::new(), knobs: std::array::from_fn(|i| knob(i).def), routes: Vec::new(), prints: Default::default(), samples: Default::default(), curves: std::array::from_fn(|_| curve(&[[0.0, -1.0], [0.5, 1.0], [1.0, -1.0]], false)), stack: Vec::new() }
    }
}

impl Patch {
    pub fn read(text: &str) -> Result<Self, String> {
        Self::made(serde_json::from_str(text).map_err(|e| format!("not a sound: {e}"))?, true)
    }

    /// The cheaper setting: at most so many voices a layer, in what lies on top too. Nearly as loud as before, a little less lush.
    pub fn lean(mut self, voices: u8) -> Self {
        for n in 0..LAYERS {
            let k = &mut self.knobs[of(n, L::voices)];
            *k = k.min(voices.max(1) as f32);
        }
        self.stack = self.stack.into_iter().map(|s| Stacked { sound: s.sound.lean(voices), ..s }).collect();
        self
    }

    /// For a ship heard from outside: three voices a layer, and nothing on top, so its ignition is not heard.
    pub fn outside(mut self) -> Self {
        self.stack.clear();
        self.lean(3)
    }

    /// Whether this layer may play its takes longer or shorter than they are.
    pub(crate) fn stretches(&self, layer: usize) -> bool {
        let knob = of(layer, L::stretch);
        self.knobs[knob] != 1.0 || self.routes.iter().any(|r| r.to == knob) || self.samples[layer].iter().any(|t| t.bpm.is_some())
    }

    fn made(raw: Raw, whole: bool) -> Result<Self, String> {
        let mut it = Self { name: raw.name, ..Self::default() };
        if raw.inputs.len() > INPUTS {
            return Err(format!("at most {INPUTS} inputs, not {}", raw.inputs.len()));
        }
        for (i, input) in raw.inputs.iter().enumerate() {
            if input.name.trim().is_empty() || SOURCES.contains(&input.name.as_str()) || raw.inputs[..i].iter().any(|o| o.name == input.name) {
                return Err(format!("an input cannot be called \"{}\": it is empty, taken or there twice", input.name));
            }
            if !(0.0..=1.0).contains(&input.at) {
                return Err(format!("input {} stands at {}, not between 0 and 1", input.name, input.at));
            }
        }
        it.inputs.clone_from(&raw.inputs);
        for (id, value) in &raw.knobs {
            let i = find(id).ok_or_else(|| format!("there is no knob \"{id}\""))?;
            let k = knob(i);
            it.knobs[i] = match value {
                Value::Word(w) => k.choices.iter().position(|c| c == w).ok_or_else(|| format!("{id} cannot be \"{w}\"; it is one of {:?}", k.choices))? as f32,
                Value::Number(v) if *v >= k.min as f64 - 1e-6 && *v <= k.max as f64 * (1.0 + 1e-6) + 1e-6 => (*v as f32).clamp(k.min, k.max),
                Value::Number(v) => return Err(format!("{id} is {v}, not between {} and {}", k.min, k.max)),
            };
            if k.steps() {
                it.knobs[i] = it.knobs[i].round();
            }
        }
        if raw.routes.len() > ROUTES {
            return Err(format!("at most {ROUTES} routes, not {}", raw.routes.len()));
        }
        for r in &raw.routes {
            let from = raw.inputs.iter().position(|i| i.name == r.from).or_else(|| SOURCES.iter().position(|s| *s == r.from).map(|s| s + INPUTS));
            let from = from.ok_or_else(|| format!("a route comes from \"{}\", which is neither an input of this sound nor one of {SOURCES:?}", r.from))?;
            let to = find(&r.to).ok_or_else(|| format!("a route goes to \"{}\", and there is no such knob", r.to))?;
            if knob(to).steps() {
                return Err(format!("{} goes in steps, so a route cannot move it", r.to));
            }
            if !(-1.0..=1.0).contains(&r.by) {
                return Err(format!("the route to {} moves it by {}, not between -1 and 1", r.to, r.by));
            }
            it.routes.push(Route { from, to, by: r.by });
        }
        for (n, p) in &raw.prints {
            let layer = n.parse::<usize>().ok().filter(|n| (1..=LAYERS).contains(n)).ok_or_else(|| format!("a print for layer \"{n}\""))? - 1;
            if !(0.001..=1.0).contains(&p.hop) || p.rows.is_empty() || p.rows.len() > FRAMES {
                return Err(format!("the print of layer {n} has {} moments {} s apart; at most {FRAMES}, 0.001 to 1 s apart", p.rows.len(), p.hop));
            }
            let mut levels = Vec::with_capacity(p.rows.len() * BANDS);
            for row in &p.rows {
                if row.len() != BANDS * 2 || !row.is_ascii() {
                    return Err(format!("a row in the print of layer {n} is not {} letters long", BANDS * 2));
                }
                for b in 0..BANDS {
                    let v = u8::from_str_radix(&row[b * 2..b * 2 + 2], 16).map_err(|_| format!("a row in the print of layer {n} is no hex"))?;
                    levels.push(if v == 0 { 0.0 } else { 10f32.powf((v as f32 * 0.5 - 120.0) / 20.0) });
                }
            }
            it.prints[layer] = Print { hop: p.hop, levels };
        }
        let mut long = 0.0;
        for (n, takes) in &raw.samples {
            let layer = n.parse::<usize>().ok().filter(|n| (1..=LAYERS).contains(n)).ok_or_else(|| format!("takes for layer \"{n}\""))? - 1;
            if takes.is_empty() || takes.len() > TAKES {
                return Err(format!("layer {n} has {} takes; 1 to {TAKES} go in", takes.len()));
            }
            let mut read = Vec::with_capacity(takes.len());
            for t in takes {
                if t.from.trim().is_empty() || t.licence.trim().is_empty() {
                    return Err(format!("a take of layer {n} does not say where it is from and under which licence"));
                }
                if !(8000.0..=96_000.0).contains(&t.rate) || !(-96.0..=96.0).contains(&t.note) {
                    return Err(format!("the take \"{}\" has the rate {} (8000 to 96000) and the note {} (-96 to 96)", t.from, t.rate, t.note));
                }
                let data = decode(&t.data).filter(|d| !d.is_empty() && (!t.stereo || d.len() % 2 == 0)).ok_or_else(|| format!("the take \"{}\" cannot be read", t.from))?;
                long += data.len() as f32 / t.rate;
                if t.bpm.is_some_and(|b| !(20.0..=400.0).contains(&b)) {
                    return Err(format!("the take \"{}\" has {} beats a minute, not 20 to 400", t.from, t.bpm.unwrap_or(0.0)));
                }
                let mut take = Take { rate: t.rate, note: t.note, wide: t.stereo, data, round: None, bpm: t.bpm, strikes: Vec::new() };
                if t.round.is_none() && (t.bpm.is_some() || it.stretches(layer)) {
                    take.strikes = strikes(&take);
                }
                if let Some([from, to]) = t.round {
                    let end = take.frames() as f32 / t.rate;
                    if !(from >= 0.0 && to >= from + 0.01 && to <= end + 0.001) {
                        return Err(format!("the take \"{}\" goes round from {from} to {to} s, and is {end} s long", t.from));
                    }
                    take.round = Some(((from * t.rate) as f64, ((to * t.rate) as f64).min(take.frames() as f64)));
                }
                read.push(take);
            }
            it.samples[layer] = Arc::new(read);
        }
        if long > LONGEST {
            return Err(format!("its takes are {long:.0} s long together; at most {LONGEST} s go in"));
        }
        for (id, points) in &raw.curves {
            let n = ["lfo1", "lfo2", "lfo3"].iter().position(|l| l == id).ok_or_else(|| format!("there is a curve for \"{id}\", which cannot be drawn"))?;
            let sane = points.iter().all(|[x, y]| (0.0..=1.0).contains(x) && (-1.0..=1.0).contains(y)) && points.windows(2).all(|p| p[0][0] <= p[1][0]);
            if points.len() < 2 || points.len() > POINTS || !sane {
                return Err(format!("the curve of {id} needs 2 to {POINTS} points [when, how high], from left to right, 0 to 1 and -1 to 1"));
            }
            it.curves[n] = curve(points, it.knobs[find(&format!("{id}.shape")).unwrap_or(0)] as u32 == 7);
        }
        if !raw.stack.is_empty() && !whole {
            return Err(format!("\"{}\" lies on another sound, so nothing can lie on it", it.name));
        }
        if raw.stack.len() > STACK {
            return Err(format!("at most {STACK} sounds on top of one, not {}", raw.stack.len()));
        }
        for s in raw.stack {
            for (what, v, least, most) in [("level", s.level, -60.0, 12.0), ("pitch", s.pitch, -48.0, 48.0), ("delay", s.delay, 0.0, 10.0), ("every", s.every, 0.0, 120.0), ("loose", s.loose, 0.0, 1.0), ("roam", s.roam, 0.0, 1.0)] {
                if !(least..=most).contains(&v) {
                    return Err(format!("the {what} of \"{}\" on top is {v}, not between {least} and {most}", s.sound.name));
                }
            }
            let when = match &s.when {
                Some(w) => Some(raw.inputs.iter().position(|i| i.name == *w).ok_or_else(|| format!("\"{}\" on top waits for the input \"{w}\", and there is none", s.sound.name))?),
                None => None,
            };
            if when.is_some() && s.every > 0.0 {
                return Err(format!("\"{}\" on top either waits for an input or comes again by itself, not both", s.sound.name));
            }
            it.stack.push(Stacked { when, level: s.level, pitch: s.pitch, delay: s.delay, every: s.every, loose: s.loose, roam: s.roam, on: !s.off, sound: Self::made(s.sound, false)? });
        }
        Ok(it)
    }
}
