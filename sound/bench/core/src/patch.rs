//! A sound as it lies in a file, and how it is read. A mistake in a file is said, never guessed round.
use crate::knobs::{COUNT, INPUTS, LAYERS, SOURCES, find, knob};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const ROUTES: usize = 24;
/// Strips of the spectrum in a print.
pub const BANDS: usize = 32;
pub const FRAMES: usize = 256;
/// How many whole sounds may lie on top of one.
pub const STACK: usize = 4;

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
    stack: Vec<RawStacked>,
}

impl Default for Patch {
    fn default() -> Self {
        Self { name: "New sound".into(), inputs: Vec::new(), knobs: std::array::from_fn(|i| knob(i).def), routes: Vec::new(), prints: Default::default(), stack: Vec::new() }
    }
}

impl Patch {
    pub fn read(text: &str) -> Result<Self, String> {
        Self::made(serde_json::from_str(text).map_err(|e| format!("not a sound: {e}"))?, true)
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
        if !raw.stack.is_empty() && !whole {
            return Err(format!("\"{}\" lies on another sound, so nothing can lie on it", it.name));
        }
        if raw.stack.len() > STACK {
            return Err(format!("at most {STACK} sounds on top of one, not {}", raw.stack.len()));
        }
        for s in raw.stack {
            for (what, v, least, most) in [("level", s.level, -60.0, 12.0), ("pitch", s.pitch, -48.0, 48.0), ("delay", s.delay, 0.0, 10.0)] {
                if !(least..=most).contains(&v) {
                    return Err(format!("the {what} of \"{}\" on top is {v}, not between {least} and {most}", s.sound.name));
                }
            }
            it.stack.push(Stacked { level: s.level, pitch: s.pitch, delay: s.delay, on: !s.off, sound: Self::made(s.sound, false)? });
        }
        Ok(it)
    }
}
