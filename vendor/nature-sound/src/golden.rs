//! Checks this port against the original JavaScript engine, whose output is in tests/golden.
//! Both make the same random choices, so the sound has to agree sample by sample, not just in style.
use crate::{dsp::{Rng, BLOCK}, maker::Carriers, space::{Reverb, Space}, voices::*, Bank};

pub(crate) fn bank() -> Bank {
    let mut b = Bank::new();
    for p in ["rain", "wind", "fire", "sea", "stream", "falls", "birds", "owl", "crickets", "gull", "things", "footsteps"] {
        b.add(&std::fs::read(format!("packs/{p}.nspk")).unwrap()).unwrap();
    }
    b
}

/// Signal to error, in dB, over every 61st sample.
fn agreement(name: &str, left: &[f32], right: &[f32]) -> f64 {
    let raw = std::fs::read(format!("tests/golden/{name}.f32")).unwrap();
    let want: Vec<f64> = raw.chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap()) as f64).collect();
    let got: Vec<f64> = left.iter().zip(right).step_by(61).flat_map(|(&l, &r)| [l as f64, r as f64]).collect();
    assert_eq!(want.len(), got.len(), "{name}");
    let signal: f64 = want.iter().map(|x| x * x).sum();
    let error: f64 = want.iter().zip(&got).map(|(a, b)| (a - b).powi(2)).sum();
    assert!(signal > 1e-6, "{name} is silent");
    10.0 * (signal / error.max(1e-30)).log10()
}

#[test]
fn voices_match_the_original() {
    let bank = bank();
    let made = [44100, 48000].map(|sr| Carriers::new(sr as f64));
    let mut worst = f64::INFINITY;
    for line in std::fs::read_to_string("tests/golden/cases.txt").unwrap().lines() {
        let w: Vec<&str> = line.split(' ').collect();
        let v: Vec<f32> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
        let p = &v[3..];
        let sound = match &w[0][3..] {
            "rain" => Sound::Rain(Rain { intensity: p[0], drips: p[1], on: [RainOn::Ground, RainOn::Roof, RainOn::Puddles][p[2] as usize] }),
            "wind" => Sound::Wind(Wind { strength: p[0], gusts: p[1], whistle: p[2], leaves: p[3] }),
            "fire" => Sound::Fire(Fire { size: p[0], crackle: p[1], ..Fire::default() }),
            "waves" => Sound::Sea(Sea { size: p[0], period: p[1], foam: p[2] }),
            "stream" => Sound::Stream(Stream { flow: p[0], depth: p[1] }),
            "falls" => Sound::Falls(Falls { flow: p[0], height: p[1] }),
            "birds" => Sound::Birds(Birds { count: p[0] as u8, activity: p[1], ..Birds::default() }),
            "owl" => Sound::Owl(Owl { every: p[0], spotted: p[1] == 1.0, hush: 0.0 }),
            "crickets" => Sound::Crickets(Crickets { count: p[0] as u8, warmth: p[1], hush: 0.0 }),
            _ => {
                use Surface::*;
                let surface = [Gravel, Wood, Snow, DryLeaves, Pavement, Sand][p[5] as usize];
                Sound::Walker(Step { pace: p[0], weight: p[1], cloth: p[2], gear: p[3], boots: p[4] == 1.0, surface, force: 0.6, ..Step::default() })
            }
        };
        let c = &made[(v[0] == 48000.0) as usize];
        let mut voice = Voice::new(&sound, &bank, c, v[2] as u32).unwrap();
        voice.plain = true;
        let (mut left, mut right) = (vec![], vec![]);
        for _ in 0..v[1] as usize {
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            voice.render(&sound, f64::INFINITY, &mut l, &mut r, &mut |_, _| {});
            left.extend(l);
            right.extend(r);
        }
        let db = agreement(w[0], &left, &right);
        println!("{:14} {:6} agrees to {db:.0} dB", w[0], v[0]);
        worst = worst.min(db);
    }
    assert!(worst > 80.0, "a voice drifted from the original: {worst:.0} dB");
}

#[test]
fn spaces_match_the_original() {
    // the original lists them in this order
    use Space::*;
    for (i, space) in [OpenAir, Forest, Lakeshore, DeepSnow, WoodenPorch, Room, Canyon, Rainforest, Farmyard, Cave].into_iter().enumerate() {
        let (mut reverb, mut rng) = (Reverb::new(space, 44100.0), Rng::new(5));
        let (mut left, mut right) = (vec![], vec![]);
        for b in 0..1000 {
            let input = std::array::from_fn(|_| if b * BLOCK < 44032 { (rng.bi() * 0.3) as f32 } else { 0.0 });
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            reverb.render(&input, &mut l, &mut r);
            left.extend(l);
            right.extend(r);
        }
        let db = agreement(&format!("space{i}"), &left, &right);
        println!("{space:?} agrees to {db:.0} dB");
        assert!(db > 120.0, "{space:?}: {db:.0} dB");
    }
}
