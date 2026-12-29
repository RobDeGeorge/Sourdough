//! Learned sound models. A pack holds measurements (how loud each noise band is over time, and the
//! paths of pure tones), never audio.
use crate::maker::{Carriers, NB};
use std::{collections::HashMap, fmt, io::Read, sync::Arc};

/// Why a pack could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    /// Not a sound pack, or damaged on the way.
    Damaged(&'static str),
    /// Made by a newer version of the packing tool.
    Version(u32),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Damaged(what) => write!(f, "damaged sound pack: {what}"),
            PackError::Version(v) => write!(f, "sound pack version {v} is not supported"),
        }
    }
}
impl std::error::Error for PackError {}

pub(crate) struct Tone {
    pub s: f64,
    pub e: f64,
    pub f: Vec<f32>,
    pub a: Vec<f32>,
    /// Starting phase, or below zero for a random one.
    pub ph: f64,
}

pub(crate) struct Mode {
    pub at: f64,
    pub f: f64,
    pub d: f64,
    pub a: f64,
    pub ph: f64,
}

pub(crate) struct Model {
    pub n: usize,
    pub g: f64,
    pub split: f64,
    /// Seconds per frame.
    pub hop: f64,
    /// Samples per rendering step.
    pub s: usize,
    pub dur: f64,
    /// `n * NB` levels, or empty.
    pub env: Vec<u8>,
    pub tones: Vec<Tone>,
    pub fine: Vec<Vec<f32>>,
    pub modes: Vec<Mode>,
    /// Where its parts begin and end. In a song also which note each is: the same number is the same note again.
    pub cut: Vec<[f64; 3]>,
}

pub(crate) type Set = Arc<[Model]>;

/// The models in memory. Cheap to clone; packs can be added while sounds are playing.
#[derive(Clone, Default)]
pub struct Bank {
    sets: HashMap<String, Set>,
}

const MAX_UNPACKED: u64 = 256 << 20;

struct Cursor<'a>(&'a [u8]);

type Res<T> = Result<T, PackError>;
const SHORT: PackError = PackError::Damaged("ends too early");

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        if n > self.0.len() {
            return Err(SHORT);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Res<usize> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]) as usize)
    }
    fn u32(&mut self) -> Res<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f64(&mut self) -> Res<f64> {
        let mut a = [0; 8];
        a.copy_from_slice(self.take(8)?);
        let v = f64::from_le_bytes(a);
        if v.is_finite() && v.abs() < 1e9 {
            Ok(v)
        } else {
            Err(PackError::Damaged("a number is out of range"))
        }
    }
}

impl Bank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a `.nspk` pack. Models shared with a pack already loaded are kept once.
    /// On an error the bank is left as it was.
    pub fn add(&mut self, pack: &[u8]) -> Result<(), PackError> {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(pack)
            .take(MAX_UNPACKED)
            .read_to_end(&mut raw)
            .map_err(|_| PackError::Damaged("could not be unpacked"))?;
        let mut c = Cursor(&raw);
        if c.take(4)? != b"NSPK" {
            return Err(PackError::Damaged("not a sound pack"));
        }
        let v = c.u32()?;
        if !(1..=2).contains(&v) {
            return Err(PackError::Version(v));
        }
        let level = Carriers::levels();
        let mut found = Vec::new();
        for _ in 0..c.u16()? {
            let len = c.u8()? as usize;
            let name = std::str::from_utf8(c.take(len)?).map_err(|_| PackError::Damaged("bad name"))?;
            let count = c.u16()?;
            if count == 0 {
                return Err(PackError::Damaged("an empty set"));
            }
            let models = (0..count).map(|_| model(&mut c, &level, v)).collect::<Res<Vec<_>>>()?;
            found.push((name.to_owned(), Set::from(models)));
        }
        for (k, s) in found {
            self.sets.entry(k).or_insert(s);
        }
        Ok(())
    }

    pub(crate) fn get(&self, name: &str) -> Option<Set> {
        self.sets.get(name).cloned()
    }
}

fn model(c: &mut Cursor, level: &[f32; 256], version: u32) -> Res<Model> {
    let bad = |w| Err(PackError::Damaged(w));
    let n = c.u32()? as usize;
    let (g, split, hop) = (c.f64()?, c.f64()?, c.f64()?);
    let every = c.u8()? as usize;
    let heads = (0..c.u16()?).map(|_| Ok((c.u32()?, c.u32()? as usize, c.f64()?))).collect::<Res<Vec<_>>>()?;
    let fines = (0..c.u8()?).map(|_| Ok(c.u32()? as usize)).collect::<Res<Vec<_>>>()?;
    let modes = (0..c.u16()?)
        .map(|_| Ok(Mode { at: c.f64()?, f: c.f64()?, d: c.f64()?, a: c.f64()?, ph: c.f64()? }))
        .collect::<Res<Vec<_>>>()?;
    let cut = (0..c.u16()?).map(|_| Ok([c.f64()?, c.f64()?, if version > 1 { c.f64()? } else { 0.0 }])).collect::<Res<Vec<_>>>()?;
    let len = c.u32()? as usize;
    let mut d = Cursor(c.take(len)?);
    if n == 0 || n > 1 << 20 || !(8.0..=4096.0).contains(&hop) || modes.iter().any(|m| m.d <= 0.0 || m.f <= 0.0) {
        return bad("a model has impossible measurements");
    }
    let mut env = Vec::new();
    if every > 0 {
        if fines.len() < 2 || fines.contains(&0) {
            return bad("a model has no fine detail");
        }
        let c = n.div_ceil(every);
        let src = d.take(c * NB)?;
        env = vec![0u8; n * NB];
        let mut q = vec![0u8; c + 1];
        for b in 0..NB {
            let mut v = 0u8;
            for i in 0..c {
                v = v.wrapping_add(src[b * c + i]);
                q[i] = v;
            }
            q[c] = q[c - 1];
            for i in 0..n {
                let j = i / every;
                let w = i as f64 / every as f64 - j as f64;
                let (a, z) = (q[j], q[j + 1]);
                // levels are in decibels, and 0 means silence, so silence is not blended
                env[i * NB + b] = if every == 1 {
                    a
                } else if a > 0 && z > 0 {
                    (a as f64 + (z as f64 - a as f64) * w + 0.5) as u8
                } else if w < 0.5 {
                    a
                } else {
                    z
                };
            }
        }
    }
    let mut tones = Vec::with_capacity(heads.len());
    for (s, m, ph) in heads {
        let raw = d.take(m.checked_mul(3).ok_or(SHORT)?)?;
        if m < 2 {
            return bad("a tone is too short");
        }
        let (mut v, mut w) = (0u16, 0u8);
        let (mut f, mut a) = (Vec::with_capacity(m), Vec::with_capacity(m));
        for i in 0..m {
            v = v.wrapping_add(u16::from_be_bytes([raw[i], raw[m + i]]));
            w = w.wrapping_add(raw[2 * m + i]);
            f.push((20.0 * 2f64.powf(v as f64 / 6000.0)) as f32);
            a.push((level[w as usize] as f64 * g) as f32);
        }
        tones.push(Tone { s: s as f64, e: s as f64 + m as f64 - 1.0, f, a, ph });
    }
    let fine = fines
        .into_iter()
        .map(|k| Ok(d.take(k)?.iter().map(|&x| 10f64.powf((x as f64 - 20.0) * 1.8 / 20.0) as f32).collect()))
        .collect::<Res<Vec<_>>>()?;
    Ok(Model { n, g, split, hop: hop / 44100.0, s: if hop < 64.0 { 32 } else { 64 }, dur: n as f64 * hop / 44100.0, env, tones, fine, modes, cut })
}
