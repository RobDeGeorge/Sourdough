//! How a head and two ears change a sound, depending on where it comes from.
//!
//! Six filters per ear follow a smooth map over the sphere. The map was fitted to measurements of a dummy
//! head: Bill Gardner and Keith Martin, "HRTF Measurements of a KEMAR Dummy-Head Microphone", MIT Media Lab,
//! 1994. `tools/fit_ears.py` makes it.
use crate::dsp::BLOCK;
use std::f64::consts::PI;

/// The first value of an ear is its overall level in dB, the others are the levels of the filters.
pub(crate) const BANDS: usize = 7;
pub(crate) type Tone = [f64; BANDS];

const FREQ: [f64; 6] = [606.0, 1126.0, 3774.0, 6715.0, 8820.0, 10321.0];
const Q: [f64; 6] = [std::f64::consts::FRAC_1_SQRT_2, 0.6, 0.6, 2.58, 2.13, 2.56];
/// Degree of the spherical harmonics.
const DEGREE: usize = 5;
#[rustfmt::skip]
#[allow(clippy::excessive_precision, clippy::approx_constant)]
const MAP: [[f64; (DEGREE + 1) * (DEGREE + 1)]; BANDS] = [
    [-0.7782, -0.782, 0.8336, -2.315, 0.02508, -0.0208, -0.8315, 0.2423, 0.1313, 0.01954, -0.03778, 0.171, -0.2827, -0.05136, -0.01734, -0.006465, 0.0001948, -0.006122,
     0.01495, -0.1349, 0.8109, 0.09989, 0.03938, -0.003078, -0.002779, -5.98e-05, -0.000217, 0.001062, 0.00648, -0.01063, 0.1178, -0.05606, -8.535e-05, 0.002475, -0.0001713, -0.0003625],
    [-5.738, -2.074, -1.745, -11.44, -0.151, 0.1658, -2.149, 0.5109, -1.238, 0.1205, 0.1089, -0.1452, 1.759, -1.271, 0.3735, -0.07204, -0.01001, -0.0115,
     0.1556, -0.6163, 3.68, 0.7448, -0.09173, 0.01913, 0.004863, -0.0008701, 0.00117, 0.008697, 0.004196, 0.03268, 0.9985, -0.183, 0.06789, -0.001845, 0.00239, 0.0001939],
    [3.929, 2.413, 0.2065, 5.913, -0.07689, 0.4355, 1.302, 0.06972, 1.053, -0.1131, 0.05277, -0.3668, -1.1, 0.4308, -0.1745, 0.1329, 0.005302, 0.01868,
     -0.1123, 0.6939, -2.87, -0.6111, -0.0251, -0.00989, 0.00927, 0.0007162, -0.0002955, -0.006436, -0.02573, 0.02363, -1.016, 0.1195, -0.05455, -0.001701, -0.001299, 0.001025],
    [3.482, 0.3691, 0.6708, 4.983, 0.4883, -0.7671, 3.188, -0.1033, -0.2033, -0.15, -0.1508, 0.3237, -0.5862, 0.5085, -0.1034, 0.03597, 0.009457, 0.02534,
     -0.119, 0.5739, -4.551, -0.4906, 0.03065, 0.005499, -0.006027, 0.0005163, -0.000502, -0.005348, 0.006814, -0.1118, -1.63, 0.1227, -0.05064, -0.006943, -0.001601, 2.984e-05],
    [-1.794, 1.526, 5.534, -1.103, 0.3605, -0.6053, 0.06187, 1.569, 0.5829, -0.08576, 0.2853, -0.6883, -1.567, 0.9462, -0.2936, -0.009647, -0.0001027, -0.0141,
     -0.2658, 1.107, -1.958, -0.8897, -0.02495, 0.001429, 0.01411, 0.001145, 0.0006419, 0.006089, 0.01757, -0.03512, -3.373, 0.0622, 0.0448, 0.01244, -0.001432, 0.0004189],
    [1.054, -0.0572, 0.5478, 0.9214, 0.4246, 1.02, 9.505, -0.04464, 0.9258, 0.03535, -0.4914, -0.3748, -0.8863, -0.4146, 0.03401, 0.01979, -0.00892, -0.01549,
     0.3089, -1.045, -10.14, 0.8265, -0.2802, 0.01165, 0.002814, 0.0008177, -0.0001701, -0.01811, -0.1439, 0.7198, 0.6309, -0.4655, -0.08718, -0.02002, 0.003302, 0.001026],
    [-1.365, 3.512, 1.568, -0.2806, 0.5311, -1.627, -2.262, 0.7529, 0.4729, -0.0207, 0.2456, 0.9874, 3.395, 0.5119, -0.2989, -0.02281, 0.006897, 0.01581,
     -0.3297, 1.593, 6.812, -1.24, 0.2668, 0.01338, -0.0006497, 0.0005376, 0.0019, -0.005519, 0.1648, -0.881, -4.468, 0.4803, -0.01565, 0.01142, 0.000801, -0.0001185],
];

/// What an ear does to sound from this direction, compared with sound from everywhere at once.
/// The direction is a unit vector: x towards this ear, y ahead, z up.
pub(crate) fn tone([x, y, z]: [f64; 3]) -> Tone {
    let mut out = [0.0; BANDS];
    // (x + iy)^m, and the starting value of the Legendre recurrence
    let (mut re, mut im, mut start) = (1.0, 0.0, 1.0);
    for m in 0..=DEGREE {
        let (mut p0, mut p1) = (0.0, start);
        for l in m..=DEGREE {
            let i = l * l + l;
            for (o, row) in out.iter_mut().zip(&MAP) {
                *o += p1 * if m == 0 { row[i] } else { row[i + m] * re + row[i - m] * im };
            }
            let p2 = (z * (2 * l + 1) as f64 * p1 - (l + m) as f64 * p0) / (l - m + 1) as f64;
            (p0, p1) = (p1, p2);
        }
        (re, im) = (re * x - im * y, re * y + im * x);
        start *= -((2 * m + 1) as f64);
    }
    out
}

/// Seconds by which sound reaches the far ear later. `x` is how far to the side it is, -1..1.
pub(crate) fn lag(x: f64) -> f64 {
    let x = x.clamp(-1.0, 1.0);
    0.0003 * (x.asin() + x)
}

/// The filters of both ears for one sound.
#[derive(Clone, Default)]
pub(crate) struct Ears {
    state: [[[f64; 2]; 2]; 6],
}

impl Ears {
    pub fn run(&mut self, tones: &[Tone; 2], sr: f64, x: &mut [[f64; 2]; BLOCK]) {
        for (b, s) in self.state.iter_mut().enumerate() {
            let gain = [tones[0][b + 1], tones[1][b + 1]];
            if gain.iter().all(|g| g.abs() < 0.01) {
                continue;
            }
            let t = (PI * FREQ[b].min(sr * 0.45) / sr).tan();
            // the state-variable form stays calm while its gain moves
            let c = gain.map(|g| {
                let a = 10f64.powf(g / 40.0);
                let (g, k, mix) = if b == 0 {
                    let k = 1.0 / Q[b];
                    (t * a.sqrt(), k, [a * a, k * (1.0 - a) * a, 1.0 - a * a])
                } else {
                    let k = 1.0 / (Q[b] * a);
                    (t, k, [1.0, k * (a * a - 1.0), 0.0])
                };
                let a1 = 1.0 / (1.0 + g * (g + k));
                [a1, g * a1, g * g * a1, mix[0], mix[1], mix[2]]
            });
            let [mut s1, mut s2] = *s;
            for v in x.iter_mut() {
                let (mut n1, mut n2) = ([0.0; 2], [0.0; 2]);
                for e in 0..2 {
                    let [a1, a2, a3, m0, m1, m2] = c[e];
                    let v3 = v[e] - s2[e];
                    let v1 = a1 * s1[e] + a2 * v3;
                    let v2 = s2[e] + a2 * s1[e] + a3 * v3;
                    n1[e] = 2.0 * v1 - s1[e];
                    n2[e] = 2.0 * v2 - s2[e];
                    v[e] = m0 * v[e] + m1 * v1 + m2 * v2;
                }
                (s1, s2) = (n1, n2);
            }
            *s = [s1, s2];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level in dB of a tone after the filters.
    fn level(t: &Tone, f: f64) -> f64 {
        let (mut ears, mut e, mut n) = (Ears::default(), 0.0, 0);
        for b in 0..200 {
            let mut x = std::array::from_fn(|i| [(2.0 * PI * f * (b * BLOCK + i) as f64 / 48000.0).sin(); 2]);
            ears.run(&[*t, *t], 48000.0, &mut x);
            if b >= 40 {
                e += x.iter().map(|v| v[0] * v[0]).sum::<f64>();
                n += BLOCK;
            }
        }
        10.0 * (2.0 * e / n as f64).log10() + t[0]
    }

    #[test]
    fn the_map_is_read_as_it_was_fitted() {
        // worked out separately by the program that made the map
        for (at, want) in [
            ([0.61898, -0.7751, 0.1268], [1.003, 3.143, -0.614, -4.408, -7.497, -4.325, -4.758]),
            ([-0.74958, -0.59759, -0.28463], [-2.001, -12.993, 4.562, 5.925, -4.929, -2.315, 7.468]),
            ([0.99215, 0.06741, -0.10529], [2.479, 3.837, -1.251, -4.79, 5.314, -7.483, 5.985]),
        ] {
            for (a, b) in tone(at).iter().zip(want) {
                assert!((a - b).abs() < 0.08, "{at:?}: {:?}", tone(at));
            }
        }
    }

    #[test]
    fn directions_sound_as_measured() {
        // level in dB at 500 Hz, 1, 2, 4, 6, 8 and 12 kHz, from the measurements themselves
        for (name, at, want) in [
            ("ahead", [0.0000, 1.0000, 0.0000], [-0.2, -1.7, 1.8, 1.6, -4.4, -13.3, 1.4]),
            ("behind", [0.0000, -1.0000, 0.0000], [-1.3, 0.1, -1.7, -2.4, -4.5, -9.0, -1.8]),
            ("this side", [1.0000, 0.0000, 0.0000], [3.3, 3.8, 2.8, -1.2, 2.7, 4.7, 9.4]),
            ("other side", [-1.0000, -0.0000, 0.0000], [-1.1, -2.3, -4.4, -8.8, -13.7, -14.6, -18.2]),
            ("overhead", [0.0000, 0.0000, 1.0000], [-2.2, -1.0, -2.3, -1.1, -3.3, -2.9, -3.7]),
            ("high ahead", [0.0000, 0.6428, 0.7660], [-1.5, -0.6, 0.1, 0.2, 3.6, 4.3, -10.0]),
            ("low ahead", [0.0000, 0.7660, -0.6428], [-1.0, 1.3, 1.0, -0.4, -8.2, -1.4, -3.6]),
        ] {
            let t = tone(at);
            let got = [500.0, 1000.0, 2000.0, 4000.0, 6000.0, 8000.0, 12000.0].map(|f| level(&t, f));
            let off = got.iter().zip(want).map(|(a, b): (&f64, f64)| (a - b).powi(2)).sum::<f64>() / 7.0;
            println!("{name}: {:.1} dB off, {got:.1?}", off.sqrt());
            assert!(off.sqrt() < 3.0, "{name}: {got:.1?}, measured {want:?}");
        }
    }
}
