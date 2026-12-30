//! What is done to the whole sound: tone, grit, flanger, echo, room, and the ceiling at the end.
use crate::dsp::{Line, Svf, SvfSet, push, sine};
use crate::knobs::W;
use crate::layer::{BLOCK, Block};

const LINES: usize = 8;
/// Milliseconds, none a multiple of another.
const LONG: [f32; LINES] = [29.7, 37.1, 41.1, 43.7, 53.3, 59.9, 67.7, 73.1];

pub struct Effects {
    rate: f32,
    low: [Svf; 2],
    mid: [Svf; 2],
    high: [Svf; 2],
    cut: [Svf; 2],
    held: [f32; 2],
    count: f32,
    swirl: [Line; 2],
    turn: f32,
    echo: [Line; 2],
    dull: [f32; 2],
    late: f32,
    room: Vec<Line>,
    damp: [f32; LINES],
    size: f32,
    room_quiet: u32,
    ears: f32,
}

fn boost(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

impl Effects {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            low: Default::default(),
            mid: Default::default(),
            high: Default::default(),
            cut: Default::default(),
            held: [0.0; 2],
            count: 1.0,
            swirl: [Line::new((rate * 0.02) as usize), Line::new((rate * 0.02) as usize)],
            turn: 0.0,
            echo: [Line::new((rate * 1.6) as usize), Line::new((rate * 1.6) as usize)],
            dull: [0.0; 2],
            late: 0.0,
            room: LONG.iter().map(|ms| Line::new((ms * 0.002 * rate) as usize + 8)).collect(),
            damp: [0.0; LINES],
            size: 0.0,
            room_quiet: 99_999,
            ears: 0.0,
        }
    }

    pub fn clear(&mut self) {
        (self.low, self.mid, self.high, self.cut) = Default::default();
        (self.held, self.dull, self.damp, self.ears, self.late, self.size, self.count, self.turn) = ([0.0; 2], [0.0; 2], [0.0; LINES], 0.0, 0.0, 0.0, 1.0, 0.0);
        self.swirl.iter_mut().chain(&mut self.echo).chain(&mut self.room).for_each(Line::clear);
        self.room_quiet = 99_999;
    }

    pub fn run(&mut self, k: &[f32], x: &mut [Block; 2], send: &[Block; 2]) {
        let g = |w: W| k[w as usize];
        let rate = self.rate;
        let bits = g(W::crush_bits);
        let every = g(W::crush_rate);
        if bits < 15.9 || every < 47_000.0 {
            let steps = 2f32.powf(bits - 1.0);
            for i in 0..BLOCK {
                self.count += every / rate;
                if self.count >= 1.0 || every >= 47_000.0 {
                    self.count -= self.count.floor();
                    self.held = [0, 1].map(|s| if bits < 15.9 { (x[s][i] * steps).round() / steps } else { x[s][i] });
                }
                (x[0][i], x[1][i]) = (self.held[0], self.held[1]);
            }
        }
        for (gain, at, q, kind) in [(g(W::eq_low), 200.0, 0.6, 0), (g(W::eq_mid), g(W::eq_mid_at), 0.9, 1), (g(W::eq_high), 4000.0, 0.6, 2)] {
            if gain.abs() < 0.05 {
                continue;
            }
            let (set, by) = (SvfSet::new(at, q, rate), boost(gain) - 1.0);
            let filters = [&mut self.low, &mut self.mid, &mut self.high][kind].iter_mut();
            for (side, f) in x.iter_mut().zip(filters) {
                for v in side {
                    let (low, band, high) = f.run(*v, &set);
                    *v += [low, band, high][kind] * by;
                }
            }
        }
        let mix = g(W::swirl_mix);
        if mix > 0.001 {
            let step = g(W::swirl_rate) / rate;
            for i in 0..BLOCK {
                self.turn = (self.turn + step).fract();
                for (s, line) in self.swirl.iter_mut().enumerate() {
                    let way = 0.5 + 0.5 * sine(self.turn + 0.25 * s as f32);
                    let late = line.back((0.0004 + 0.0085 * g(W::swirl_depth) * way * way) * rate);
                    line.push((x[s][i] + late * g(W::swirl_feedback)).clamp(-4.0, 4.0));
                    x[s][i] = (x[s][i] + late * mix) * (1.0 - 0.3 * mix);
                }
            }
        }
        let mix = g(W::echo_mix);
        if mix > 0.001 {
            let want = g(W::echo_time) * rate;
            let soft = 1.0 - (-std::f32::consts::TAU * g(W::echo_tone) / rate).exp();
            if self.late == 0.0 {
                self.late = want;
            }
            for i in 0..BLOCK {
                self.late += (want - self.late) * 0.000_3;
                let back = [0, 1].map(|s| self.echo[s].back(self.late));
                for s in 0..2 {
                    // From side to side.
                    self.dull[s] += (back[1 - s] - self.dull[s]) * soft;
                    let into = if s == 0 { x[0][i] } else { x[1][i] * 0.6 };
                    self.echo[s].push(into + self.dull[s] * g(W::echo_feedback));
                }
                x[0][i] += back[0] * mix;
                x[1][i] += back[1] * mix;
            }
        }
        self.reverb(k, x, send);

        let cut = SvfSet::new(g(W::out_low_cut), 0.707, rate);
        let (drive, squash, width) = (g(W::out_drive), g(W::out_squash), g(W::out_width));
        let level = boost(g(W::level));
        let (quick, slow) = (1.0 - (-1.0 / (0.004 * rate)).exp(), 1.0 - (-1.0 / (0.12 * rate)).exp());
        for i in 0..BLOCK {
            let [mut l, mut r] = [0, 1].map(|s| push(self.cut[s].run(x[s][i], &cut).2, drive));
            if squash > 0.001 {
                let now = l.abs().max(r.abs());
                self.ears += (now - self.ears) * if now > self.ears { quick } else { slow };
                // Over the line every decibel becomes a fraction of one, and all of it is brought up again.
                let line = boost(-30.0 * squash);
                let by = if self.ears > line { (self.ears / line).powf(-0.8 * squash) } else { 1.0 } * boost(17.0 * squash * squash);
                l *= by;
                r *= by;
            }
            let (middle, side) = ((l + r) * 0.5, (l - r) * 0.5 * width);
            x[0][i] = ceiling((middle + side) * level);
            x[1][i] = ceiling((middle - side) * level);
        }
    }

    fn reverb(&mut self, k: &[f32], x: &mut [Block; 2], send: &[Block; 2]) {
        let g = |w: W| k[w as usize];
        let into = send.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
        self.room_quiet = if into > 1e-6 { 0 } else { self.room_quiet + 1 };
        // Nothing went in for as long as it rings: nothing to work out.
        if self.room_quiet as f32 * BLOCK as f32 > (g(W::room_decay) * 1.8 + 0.2) * self.rate {
            return;
        }
        let want = 0.12 + 1.6 * g(W::room_size);
        if self.size == 0.0 {
            self.size = want;
        }
        let rate = self.rate;
        let keep: [f32; LINES] = std::array::from_fn(|i| (-6.9078 * LONG[i] * 0.001 * self.size / g(W::room_decay)).exp());
        let soft = 1.0 - 0.93 * g(W::room_damp).sqrt();
        let loud = g(W::room_level);
        for i in 0..BLOCK {
            self.size += (want - self.size) * 0.000_2;
            let mut v: [f32; LINES] = std::array::from_fn(|n| self.room[n].back(LONG[n] * 0.001 * self.size * rate));
            for n in 0..LINES {
                self.damp[n] += (v[n] - self.damp[n]) * soft;
                v[n] = self.damp[n] * keep[n];
            }
            x[0][i] += (v[0] - v[2] + v[4] - v[6]) * loud;
            x[1][i] += (v[1] - v[3] + v[5] - v[7]) * loud;
            // Every line feeds every other, and none gains by it.
            for half in [1, 2, 4] {
                for n in 0..LINES {
                    if n & half == 0 {
                        (v[n], v[n | half]) = ((v[n] + v[n | half]) * 0.707_106_8, (v[n] - v[n | half]) * 0.707_106_8);
                    }
                }
            }
            for (n, line) in self.room.iter_mut().enumerate() {
                line.push(v[n] + send[n & 1][i] * 0.6);
            }
        }
    }
}

/// As it is up to 0.7, and never over 0.99.
#[inline]
fn ceiling(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 { x } else { x.signum() * (0.7 + 0.29 * ((a - 0.7) / 0.29).tanh()) }
}
