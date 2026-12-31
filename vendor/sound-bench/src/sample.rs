//! Recorded takes: a drum struck once, a string plucked. They lie in the sound's own file, so whoever plays the sound has them.
use std::sync::OnceLock;

/// Seconds of all takes of one sound together, a stereo one counted twice: a whole song fits in.
pub const LONGEST: f32 = 600.0;
pub const TAKES: usize = 64;
const TAPS: usize = 16;
const PARTS: usize = 256;

#[derive(Clone, Debug)]
pub struct Take {
    pub rate: f32,
    /// At how many semitones from the sound's own note this take sounds as it was recorded.
    pub note: f32,
    pub wide: bool,
    /// Left and right by turns if it is wide.
    pub data: Vec<i16>,
    /// Goes round between these two, in frames, for as long as it is held.
    pub round: Option<(f64, f64)>,
    /// Beats a minute of what is on it: then it goes as fast as the song it is in.
    pub bpm: Option<f32>,
    /// Where something strikes in it, in frames. Only for one that may be made longer or shorter.
    pub strikes: Vec<u32>,
}

/// Reading between the samples: a sinc in a window, for every 256th of the way.
fn sinc() -> &'static [[f32; TAPS]; PARTS + 1] {
    static MADE: OnceLock<Box<[[f32; TAPS]; PARTS + 1]>> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut t = Box::new([[0.0; TAPS]; PARTS + 1]);
        for (p, row) in t.iter_mut().enumerate() {
            let part = p as f64 / PARTS as f64;
            let mut sum = 0.0;
            for (i, v) in row.iter_mut().enumerate() {
                let x = i as f64 - (TAPS / 2 - 1) as f64 - part;
                let near = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
                let w = (x / (TAPS / 2) as f64).clamp(-1.0, 1.0);
                *v = (near * (0.42 + 0.5 * (std::f64::consts::PI * w).cos() + 0.08 * (std::f64::consts::TAU * w).cos())) as f32;
                sum += *v;
            }
            row.iter_mut().for_each(|v| *v /= sum);
        }
        t
    })
}

/// Asks for memory once, so not while it plays.
pub fn make() {
    sinc();
}

impl Take {
    pub fn frames(&self) -> usize {
        self.data.len() / if self.wide { 2 } else { 1 }
    }

    fn read(&self, at: f64) -> [f32; 2] {
        let (whole, part) = (at.floor(), (at - at.floor()) as f32 * PARTS as f32);
        let (p, between) = (part as usize, part.fract());
        let t = sinc();
        let (a, b) = (&t[p.min(PARTS)], &t[(p + 1).min(PARTS)]);
        let first = whole as isize - (TAPS as isize / 2 - 1);
        let (frames, wide) = (self.frames() as isize, self.wide as usize);
        let mut out = [0.0; 2];
        for i in 0..TAPS {
            let n = first + i as isize;
            if n < 0 || n >= frames {
                continue;
            }
            let by = a[i] + (b[i] - a[i]) * between;
            let n = n as usize * (1 + wide);
            out[0] += self.data[n] as f32 * by;
            out[1] += self.data[n + wide] as f32 * by;
        }
        out.map(|x| x / 32768.0)
    }

    /// What is heard at a place, and nothing once it is over.
    pub fn at(&self, at: f64) -> [f32; 2] {
        let Some((from, to)) = self.round else { return self.read(at) };
        let fade = (0.03 * self.rate as f64).min(from).min((to - from) * 0.5).max(1.0);
        if at < to - fade {
            return self.read(at);
        }
        // Over the last of the round the beginning of the next one comes in.
        let t = ((at - (to - fade)) / fade).clamp(0.0, 1.0) as f32;
        let (a, b) = (self.read(at), self.read(at - (to - from)));
        std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
    }

    pub fn over(&self, at: f64) -> bool {
        self.round.is_none() && at >= self.frames() as f64
    }

    pub fn onward(&self, at: f64, step: f64) -> f64 {
        let next = at + step;
        match self.round {
            Some((from, to)) if next >= to => from + (next - to) % (to - from),
            _ => next,
        }
    }
}

/// The take recorded nearest to a note; of several, each in its turn, for no two strokes are the same.
pub fn choose(takes: &[Take], semitones: f32, turn: usize) -> usize {
    let far = |t: &Take| (t.note - semitones).abs();
    let Some(near) = takes.iter().map(far).min_by(f32::total_cmp) else { return 0 };
    let same = |t: &&(usize, &Take)| far(t.1) < near + 0.01;
    let many = takes.iter().enumerate().filter(|t| same(&t)).count().max(1);
    takes.iter().enumerate().filter(|t| same(&t)).nth(turn % many).map_or(0, |t| t.0)
}

/// Base64 as everybody writes it, into 16-bit numbers, the low byte first.
pub fn decode(text: &str) -> Option<Vec<i16>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6 | v as u32) & 0xff_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
    }
    (bytes.len() % 2 == 0).then(|| bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}
