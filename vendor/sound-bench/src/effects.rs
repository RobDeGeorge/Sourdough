//! What is done to the whole sound: tone, grit, flanger, echo, room, and the ceiling at the end.
use crate::bus::Bus;
use crate::dsp::{Line, Push, Smear, Svf, SvfSet, sine};
use crate::knobs::W;
use crate::layer::{BLOCK, Block};

const LINES: usize = 8;
/// Milliseconds, none a multiple of another.
const LONG: [f32; LINES] = [29.7, 37.1, 41.1, 43.7, 53.3, 59.9, 67.7, 73.1];
/// What goes into the room is smeared by these first (milliseconds, left and right), or a click comes back as so many clicks.
const SMEAR: [[f32; 5]; 2] = [[2.13, 3.59, 5.03, 8.31, 12.73], [2.41, 3.29, 5.51, 7.79, 13.37]];

pub struct Effects {
    bus: Bus,
    rate: f32,
    low: [Svf; 2],
    mid: [Svf; 2],
    high: [Svf; 2],
    cut: [Svf; 2],
    held: [f32; 2],
    count: f32,
    swirl: [Line; 2],
    turn: f32,
    near: [Line; 2],
    near_dull: [f32; 2],
    near_turn: f32,
    near_was: Option<[[f32; 6]; 2]>,
    under: [Svf; 2],
    under_out: [Svf; 2],
    echo: [Line; 2],
    dull: [f32; 2],
    late: f32,
    room: Vec<Line>,
    smear: [Vec<Smear>; 2],
    drift: f32,
    sway: [f32; LINES],
    push: [Push; 2],
    damp: [f32; LINES],
    size: f32,
    room_quiet: u32,
    ears: f32,
}

/// Near reflections: milliseconds and loudness, left and right. No two are alike, or it would only be an echo.
const NEAR: [[(f32, f32); 6]; 2] = [
    [(3.7, 0.62), (9.1, -0.55), (16.3, 0.48), (27.1, -0.4), (39.7, 0.31), (57.3, -0.24)],
    [(5.3, -0.6), (11.9, 0.56), (19.7, -0.45), (24.1, 0.41), (44.9, -0.3), (61.7, 0.23)],
];

fn boost(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

impl Effects {
    pub fn new(rate: f32) -> Self {
        Self {
            bus: Bus::new(rate),
            rate,
            low: Default::default(),
            mid: Default::default(),
            high: Default::default(),
            cut: Default::default(),
            held: [0.0; 2],
            count: 1.0,
            swirl: [Line::new((rate * 0.02) as usize), Line::new((rate * 0.02) as usize)],
            turn: 0.0,
            near: [Line::new((rate * 0.13) as usize), Line::new((rate * 0.13) as usize)],
            near_dull: [0.0; 2],
            near_turn: 0.0,
            near_was: None,
            under: Default::default(),
            under_out: Default::default(),
            echo: [Line::new((rate * 1.6) as usize), Line::new((rate * 1.6) as usize)],
            dull: [0.0; 2],
            late: 0.0,
            room: LONG.iter().map(|ms| Line::new((ms * 0.002 * rate) as usize + 64)).collect(),
            smear: SMEAR.map(|side| side.iter().map(|ms| Smear::new(ms * 0.001, 0.62, rate)).collect()),
            drift: 0.0,
            sway: [0.0; LINES],
            push: Default::default(),
            damp: [0.0; LINES],
            size: 0.0,
            room_quiet: 99_999,
            ears: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.bus.clear();
        (self.low, self.mid, self.high, self.cut) = Default::default();
        (self.held, self.dull, self.damp, self.ears, self.late, self.size, self.count, self.turn) = ([0.0; 2], [0.0; 2], [0.0; LINES], 0.0, 0.0, 0.0, 1.0, 0.0);
        self.swirl.iter_mut().chain(&mut self.echo).chain(&mut self.near).chain(&mut self.room).for_each(Line::clear);
        self.smear.iter_mut().flatten().for_each(Smear::clear);
        self.push.iter_mut().for_each(Push::clear);
        (self.near_dull, self.near_turn, self.near_was) = ([0.0; 2], 0.0, None);
        (self.under, self.under_out) = Default::default();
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
        if g(W::phaser_mix) > 0.001 {
            self.bus.phaser([W::phaser_mix, W::phaser_rate, W::phaser_depth, W::phaser_feedback, W::phaser_at].map(g), x);
        }
        if g(W::chorus_mix) > 0.001 {
            self.bus.chorus(g(W::chorus_mix), g(W::chorus_rate), g(W::chorus_depth), x);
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
        let weight = g(W::depth_weight);
        if weight > 0.001 {
            let (low, out) = (SvfSet::new(160.0, 0.6, rate), SvfSet::new(420.0, 0.6, rate));
            for ((side, a), b) in x.iter_mut().zip(&mut self.under).zip(&mut self.under_out) {
                for v in side {
                    // Bent, a low note gets overtones by which it is heard where it cannot be felt.
                    let deep = a.run(*v, &low).0;
                    *v += b.run((deep * 3.5).tanh() * 0.45 + deep * 0.5, &out).0 * weight;
                }
            }
        }
        let depth = g(W::depth_mix);
        let mut room = *send;
        if depth > 0.001 {
            self.near(depth, g(W::depth_size), g(W::depth_move), x, &mut room);
        }
        self.reverb(k, x, &room);
        let trim = [W::bands_low, W::bands_middle, W::bands_high].map(|w| boost(g(w)));
        if g(W::bands_mix) > 0.001 {
            self.bus.bands(g(W::bands_mix), g(W::bands_quick), trim, x);
        }

        let cut = SvfSet::new(g(W::out_low_cut), 0.707, rate);
        let (drive, squash, width) = (g(W::out_drive), g(W::out_squash), g(W::out_width));
        let level = boost(g(W::level));
        let (quick, slow) = (1.0 - (-1.0 / (0.004 * rate)).exp(), 1.0 - (-1.0 / (0.12 * rate)).exp());
        for ((side, low), push) in x.iter_mut().zip(&mut self.cut).zip(&mut self.push) {
            side.iter_mut().for_each(|x| *x = low.run(*x, &cut).2);
            if drive > 0.001 {
                push.block(side, drive);
            }
        }
        for i in 0..BLOCK {
            let [mut l, mut r] = [x[0][i], x[1][i]];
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

    fn near(&mut self, depth: f32, size: f32, moves: f32, x: &mut [Block; 2], room: &mut [Block; 2]) {
        let rate = self.rate;
        self.near_turn = (self.near_turn + 0.37 * BLOCK as f32 / rate).fract();
        let far = 0.35 + 1.5 * size;
        let turn = self.near_turn;
        let late: [[f32; 6]; 2] = std::array::from_fn(|s| std::array::from_fn(|n| {
            let sway = sine(turn * (1 + n % 3) as f32 + 0.17 * n as f32 + 0.5 * s as f32);
            (NEAR[s][n].0 * far * 0.001 + 0.000_9 * moves * (1.0 + sway)) * rate
        }));
        let was = self.near_was.replace(late).unwrap_or(late);
        let soft = 1.0 - (-std::f32::consts::TAU * (9000.0 - 5500.0 * size) / rate).exp();
        for i in 0..BLOCK {
            let t = i as f32 / BLOCK as f32;
            for s in 0..2 {
                self.near[s].push(x[s][i]);
            }
            for s in 0..2 {
                let mut sum = 0.0;
                for n in 0..6 {
                    // Every other one comes from across.
                    sum += self.near[(s + n) & 1].back(was[s][n] + (late[s][n] - was[s][n]) * t) * NEAR[s][n].1;
                }
                self.near_dull[s] += (sum - self.near_dull[s]) * soft;
                room[s][i] += x[s][i] * depth * 0.45;
                x[s][i] += self.near_dull[s] * depth;
            }
        }
    }

    fn reverb(&mut self, k: &[f32], x: &mut [Block; 2], send: &[Block; 2]) {
        let g = |w: W| k[w as usize];
        // A room that gives nothing back need not be worked out: `depth` sends to it always.
        let into = if g(W::room_level) > 1e-4 { send.iter().flatten().fold(0f32, |a, v| a.max(v.abs())) } else { 0.0 };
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
        // The walls breathe a little, each in its own time, so that no note is left ringing in them.
        self.drift = (self.drift + 0.61 * BLOCK as f32 / rate).fract();
        let sway: [f32; LINES] = std::array::from_fn(|n| 0.000_11 * rate * (1.0 + sine(self.drift + n as f32 * 0.125)));
        let was = self.sway;
        self.sway = sway;
        for i in 0..BLOCK {
            let t = i as f32 / BLOCK as f32;
            self.size += (want - self.size) * 0.000_2;
            let mut v: [f32; LINES] = std::array::from_fn(|n| self.room[n].back(LONG[n] * 0.001 * self.size * rate + was[n] + (sway[n] - was[n]) * t));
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
            let into = [0, 1].map(|s| self.smear[s].iter_mut().fold(send[s][i], |x, a| a.run(x)));
            for (n, line) in self.room.iter_mut().enumerate() {
                line.push(v[n] + into[n & 1] * 0.6);
            }
        }
    }
}

/// As it is up to 0.7, and never over 0.99.
#[inline]
pub fn ceiling(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 { x } else { x.signum() * (0.7 + 0.29 * ((a - 0.7) / 0.29).tanh()) }
}
