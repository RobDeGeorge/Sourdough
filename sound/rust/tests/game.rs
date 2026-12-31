//! What a game relies on.
use nature_sound::*;

fn bank() -> Bank {
    let mut b = Bank::new();
    for p in ["rain", "wind", "fire", "sea", "stream", "falls", "birds", "owl", "crickets", "gull", "things", "footsteps"] {
        b.add(&std::fs::read(format!("packs/{p}.nspk")).unwrap()).unwrap();
    }
    b
}
fn start(cfg: Config) -> (Control, Mixer) {
    engine(cfg, bank())
}
/// Plays `sec` seconds the way a game does: a frame, then some audio.
fn run(c: &mut Control, m: &mut Mixer, sec: f64) -> Vec<f32> {
    let frames = (sec * 60.0).round() as usize;
    let n = m.sample_rate() as usize / 60 * 2;
    let mut out = vec![0.0; frames * n];
    for f in out.chunks_mut(n) {
        c.update();
        m.render(f);
    }
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    out
}
fn rms(x: impl Iterator<Item = f32>) -> f64 {
    let (n, s) = x.fold((0, 0.0), |(n, s), x| (n + 1, s + x as f64 * x as f64));
    (s / n as f64).sqrt()
}
fn ears(x: &[f32]) -> (f64, f64) {
    (rms(x.iter().step_by(2).copied()), rms(x.iter().skip(1).step_by(2).copied()))
}
/// Energy of the fast changes, as a share of the whole.
fn bright(x: &[f32]) -> f64 {
    let l: Vec<f32> = x.iter().step_by(2).copied().collect();
    rms(l.windows(2).map(|w| w[1] - w[0])) / rms(l.iter().copied())
}
const FIRE: Sound = Sound::Fire(Fire { size: 0.5, crackle: 0.6, snaps: 1.0 });

/// Without the background air, so that only the sounds are measured.
const BARE: Config = Config { sample_rate: 48000, seed: 1, max_active: 32, max_work: f32::INFINITY, max_sounds: 256, space: Space::OpenAir, air: 0.0, hearing: Hearing::Headphones };

fn fire_at(p: Place) -> Vec<f32> {
    let (mut c, mut m) = start(BARE);
    c.play(FIRE, p).unwrap();
    run(&mut c, &mut m, 0.5);
    run(&mut c, &mut m, 4.0)
}

#[test]
fn sounds_come_from_where_they_are() {
    // a fire is mostly low sound, which goes round a head easily; the ears then go by the time difference
    let (l, r) = ears(&fire_at(Place::at([5.0, 0.0, 0.0])));
    assert!(r > l * 1.5, "right side: {l} {r}");
    let (l, r) = ears(&fire_at(Place::at([-5.0, 0.0, 0.0])));
    assert!(l > r * 1.5, "left side: {l} {r}");
    let (l, r) = ears(&fire_at(Place::at([0.0, 0.0, -5.0])));
    assert!((l / r - 1.0).abs() < 0.25, "ahead: {l} {r}");
    // look the other way and right becomes left
    let (mut c, mut m) = start(Config::default());
    c.listener(Listener { forward: [0.0, 0.0, 1.0], ..Listener::default() });
    c.play(FIRE, Place::at([5.0, 0.0, 0.0])).unwrap();
    run(&mut c, &mut m, 0.5);
    let (l, r) = ears(&run(&mut c, &mut m, 3.0));
    assert!(l > r * 1.5, "turned round: {l} {r}");
}

#[test]
fn the_far_ear_hears_it_later() {
    let x = fire_at(Place::at([5.0, 0.0, 0.0]).size(0.0));
    let ear = |e: usize| x.iter().skip(e).step_by(2).copied().collect::<Vec<f32>>();
    let (l, r) = (ear(0), ear(1));
    let alike = |d: usize| l[d..].iter().zip(&r).map(|(a, b)| (a * b) as f64).sum::<f64>();
    let best = (0..60).max_by(|&a, &b| alike(a).total_cmp(&alike(b))).unwrap();
    assert!((28..44).contains(&best), "{} ms", best as f64 / 48.0);
}

#[test]
fn headphones_tell_ahead_from_behind_and_above_from_below() {
    let shape = |at: [f32; 3], hearing| {
        let (mut c, mut m) = start(Config { hearing, ..BARE });
        c.play(FIRE, Place::at(at).size(0.0)).unwrap();
        run(&mut c, &mut m, 0.5);
        let x = run(&mut c, &mut m, 4.0);
        // levels in dB in half-octave bands
        [500.0, 1000.0, 2000.0, 3500.0, 5000.0, 7000.0, 9500.0, 12500.0].map(|f: f64| {
            let w = 2.0 * std::f64::consts::PI * f / 48000.0;
            let al = w.sin() / 6.0;
            let (mut x1, mut x2, mut y1, mut y2, mut e) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for v in x.iter().step_by(2) {
                let v = *v as f64;
                let y = (al * (v - x2) + 2.0 * w.cos() * y1 - (1.0 - al) * y2) / (1.0 + al);
                (x2, x1, y2, y1) = (x1, v, y1, y);
                e += y * y;
            }
            10.0 * (e / x.len() as f64).log10()
        })
    };
    let apart = |a: [f64; 8], b: [f64; 8]| {
        let d: [f64; 8] = std::array::from_fn(|i| a[i] - b[i]);
        let mean = d.iter().sum::<f64>() / 8.0;
        (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 8.0).sqrt()
    };
    let places = [[0.0, 0.0, -5.0], [0.0, 0.0, 5.0], [0.0, 5.0, -0.01], [0.0, -5.0, -0.01], [0.0, 3.5, -3.5]];
    let real = places.map(|p| shape(p, Hearing::Headphones));
    for i in 0..5 {
        for j in 0..i {
            println!("{:?} and {:?}: {:.1} dB apart", places[j], places[i], apart(real[i], real[j]));
            // below 40 degrees down nobody measured, so straight down differs least from the rest
            assert!(apart(real[i], real[j]) > if i == 3 || j == 3 { 1.2 } else { 1.7 });
        }
    }
    // speakers leave height alone
    let [a, b] = [places[0], places[2]].map(|p| shape(p, Hearing::Speakers));
    assert!(apart(a, b) < 0.2, "{a:?} {b:?}");
}

#[test]
fn far_is_quieter_and_duller_and_walls_muffle() {
    let near = fire_at(Place::at([0.0, 0.0, -2.0]));
    let far = fire_at(Place::at([0.0, 0.0, -25.0]));
    let walled = fire_at(Place::at([0.0, 0.0, -2.0]).blocked(1.0));
    let gone = fire_at(Place::at([0.0, 0.0, -110.0]));
    assert!(ears(&near).0 > ears(&far).0 * 3.0);
    assert!(bright(&near) > bright(&far) * 1.5, "{} {}", bright(&near), bright(&far));
    assert!(ears(&near).0 > ears(&walled).0 * 3.0);
    assert!(bright(&near) > bright(&walled) * 2.0);
    assert!(ears(&gone).0 < 1e-6, "{}", ears(&gone).0);
}

#[test]
fn a_step_is_heard_at_once() {
    for surface in [Surface::Gravel, Surface::Wood, Surface::Snow, Surface::DryLeaves, Surface::Pavement, Surface::Sand] {
        let mut late: Vec<f64> = vec![];
        for seed in 1..13 {
            let (mut c, mut m) = start(Config { seed, ..Config::default() });
            let feet = c.play(Sound::Feet, Place::at([0.0, -1.7, 0.0])).unwrap();
            run(&mut c, &mut m, 1.0); // standing still first
            c.step(feet, Step { surface, cloth: 0.0, gear: 0.0, ..Step::default() });
            let x = run(&mut c, &mut m, 0.5);
            let e: Vec<f64> = x.chunks(96).map(|w| rms(w.iter().copied())).collect(); // 1 ms each
            let peak = e.iter().cloned().fold(0.0, f64::max);
            assert!(peak > 0.01, "{surface:?} cannot be heard: {peak}");
            // some crunches swell slowly, so look for the beginning and not for the loudest part
            late.push(e.iter().position(|&v| v > peak * 0.12).unwrap() as f64);
        }
        late.sort_by(f64::total_cmp);
        println!("{surface:?}: usually {} ms, at most {} ms", late[6], late[11]);
        assert!(late[6] <= 25.0 && late[11] <= 50.0, "{surface:?} {late:?}");
    }
}

#[test]
fn a_crowd_can_walk_at_once() {
    let (mut c, mut m) = start(Config::default());
    let all: Vec<_> = (0..10)
        .map(|i| {
            let a = i as f32 * 0.6;
            let s = Step { pace: 90.0 + 8.0 * i as f32, ..Step::default() };
            c.play(Sound::Walker(s), Place::at([a.cos() * 5.0, 0.0, a.sin() * 5.0])).unwrap()
        })
        .collect();
    let mut steps = std::collections::HashMap::new();
    for _ in 0..600 {
        for cue in c.update() {
            if let CueKind::Step { .. } = cue.kind {
                *steps.entry(cue.id).or_insert(0) += 1;
            }
        }
        m.render(&mut [0.0; 1600]);
    }
    for (i, id) in all.iter().enumerate() {
        let (n, want) = (steps[id] as f32, (90.0 + 8.0 * i as f32) / 6.0);
        assert!((n - want).abs() <= 2.0, "walker {i}: {n} steps, expected {want}");
    }
}

#[test]
fn many_sounds_stay_within_the_limits() {
    let (mut c, mut m) = start(Config { max_active: 12, max_sounds: 100, ..Config::default() });
    let mut ids = vec![];
    for i in 0..100 {
        ids.push(c.play(FIRE, Place::at([i as f32, 0.0, 1.0])).unwrap());
    }
    assert_eq!(c.play(FIRE, Place::everywhere()), Err(PlayError::TooMany));
    let x = run(&mut c, &mut m, 3.0);
    assert_eq!(m.load(), (12, 100));
    assert!(ears(&x).0 > 0.02);
    for id in ids.drain(..) {
        c.stop(id);
    }
    run(&mut c, &mut m, 1.5);
    c.update();
    assert_eq!(m.load(), (0, 0));
    assert!(c.play(FIRE, Place::everywhere()).is_ok());
}

#[test]
fn single_steps_clean_up_after_themselves() {
    let (mut c, mut m) = start(Config::default());
    for i in 0..300 {
        let _ = c.step_at(Place::at([(i % 7) as f32, 0.0, -2.0]), Step::default());
        run(&mut c, &mut m, 0.05);
    }
    run(&mut c, &mut m, 3.0);
    assert_eq!(m.load(), (0, 0));
}

#[test]
fn steps_nobody_could_hear_are_not_played_later() {
    let (mut c, mut m) = start(BARE);
    let id = c.play(Sound::Feet, Place::at([500.0, 0.0, 0.0])).unwrap();
    for _ in 0..20 {
        c.step(id, Step::default());
        run(&mut c, &mut m, 0.1);
    }
    c.place(id, Place::at([1.0, 0.0, 0.0]));
    let x = run(&mut c, &mut m, 1.0);
    assert!(ears(&x).0 < 1e-6, "{}", ears(&x).0);
    c.step(id, Step::default());
    assert!(ears(&run(&mut c, &mut m, 0.4)).0 > 4e-3);
}

#[test]
fn pausing_freezes_and_resumes() {
    let (mut c, mut m) = start(Config::default());
    c.play(FIRE, Place::at([1.0, 0.0, 0.0])).unwrap();
    let before = ears(&run(&mut c, &mut m, 3.0)).0;
    c.pause(true);
    run(&mut c, &mut m, 1.0);
    c.update();
    let t = c.time();
    assert!(run(&mut c, &mut m, 1.0).iter().all(|&x| x == 0.0));
    c.update();
    assert_eq!(c.time(), t);
    c.pause(false);
    run(&mut c, &mut m, 0.3);
    let after = ears(&run(&mut c, &mut m, 3.0)).0;
    assert!((after / before - 1.0).abs() < 0.5, "{before} {after}");
}

#[test]
fn moving_and_changing_places_never_clicks() {
    let jolt = |x: &[f32]| x.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0, f32::max);
    let wind = Sound::Wind(Wind { leaves: 0.0, whistle: 0.0, strength: 0.4, ..Wind::default() });
    let (mut c, mut m) = start(Config::default());
    let id = c.play(wind, Place::at([3.0, 0.0, 0.0])).unwrap();
    run(&mut c, &mut m, 1.0);
    let still = jolt(&run(&mut c, &mut m, 4.0));
    let mut worst = 0f32;
    for i in 0..40 {
        c.place(id, Place::at([if i % 2 == 0 { -3.0 } else { 3.0 }, 0.0, 0.0]));
        c.space(Space::ALL[i % 10]);
        c.hearing([Hearing::Headphones, Hearing::Speakers][i / 3 % 2]);
        c.listener(Listener { at: [0.0, i as f32 * 0.05, 0.0], ..Listener::default() });
        worst = worst.max(jolt(&run(&mut c, &mut m, 0.1)));
    }
    println!("largest jump: still {still}, moving {worst}");
    assert!(worst < still * 3.0);
}

#[test]
fn a_stalled_game_or_audio_device_does_no_harm() {
    let (mut c, mut m) = start(Config::default());
    let id = c.play(Sound::Walker(Step { pace: 180.0, ..Step::default() }), Place::everywhere()).unwrap();
    // the audio device is gone, and the game carries on
    for i in 0..20_000 {
        c.place(id, Place::at([i as f32 * 0.001, 0.0, 0.0]));
        c.listener(Listener::default());
        c.step(id, Step::default());
        c.set(id, Sound::Walker(Step::default()));
        c.update();
    }
    run(&mut c, &mut m, 2.0);
    // the game hangs, and the audio carries on
    let mut out = vec![0.0; 960];
    for _ in 0..12_000 {
        m.render(&mut out);
    }
    assert!(ears(&out).0 > 0.0);
    c.stop(id);
    run(&mut c, &mut m, 2.0);
    c.update();
    assert!(!c.is_playing(id));
}

#[test]
fn nonsense_from_the_game_is_harmless() {
    let (mut c, mut m) = start(Config { sample_rate: 0, max_active: 0, ..Config::default() });
    let nan = f32::NAN;
    let id = c.play(Sound::Fire(Fire { size: nan, crackle: 1e30, snaps: nan }), Place { at: Some([nan; 3]), volume: nan, reach: 0.0, size: -1.0, blocked: 9.0, aside: false }).unwrap();
    let w = c.play(Sound::Walker(Step { pace: f32::INFINITY, weight: -5.0, ..Step::default() }), Place::at([0.0; 3]).volume(1e9)).unwrap();
    c.listener(Listener { at: [nan; 3], forward: [0.0; 3], up: [0.0; 3] });
    c.listener(Listener { at: [0.0; 3], forward: [0.0; 3], up: [0.0; 3] });
    c.step_in(w, Step { force: nan, ..Step::default() }, f64::NAN);
    c.step_in(w, Step { force: nan, ..Step::default() }, -3.0);
    c.pop(id, nan);
    c.set(id, Sound::Rain(Rain::default()));
    c.place(w, Place::at([f32::MAX; 3]));
    run(&mut c, &mut m, 2.0);
    c.place(w, Place::at([0.0; 3]));
    c.stop(id);
    c.stop(id);
    assert!(ears(&run(&mut c, &mut m, 2.0)).0 > 0.0);
}

#[test]
fn the_same_seed_gives_the_same_sound_in_any_buffer_size() {
    let go = |size: usize| {
        let (mut c, mut m) = start(Config { sample_rate: 44100, ..Config::default() });
        c.play(FIRE, Place::at([2.0, 0.0, 1.0])).unwrap();
        c.play(Sound::Rain(Rain::default()), Place::everywhere()).unwrap();
        c.update();
        let mut out = vec![0.0; 88200];
        for f in out.chunks_mut(size) {
            m.render(f);
        }
        out
    };
    let a = go(1024);
    assert!(a == go(1024) && a == go(74) && a == go(8192));
}

#[test]
fn damaged_packs_are_refused() {
    let good = std::fs::read("packs/fire.nspk").unwrap();
    let mut b = Bank::new();
    assert!(b.add(b"").is_err() && b.add(b"not a pack").is_err() && b.add(&good[..good.len() / 2]).is_err());
    assert_eq!(engine(Config::default(), b).0.play(FIRE, Place::everywhere()), Err(PlayError::NeedsPack("fire")));
    // the same damage, but hidden inside a valid archive
    use flate2::{read::GzDecoder, write::GzEncoder, Compression};
    use std::io::{Read, Write};
    let mut raw = vec![];
    GzDecoder::new(&good[..]).read_to_end(&mut raw).unwrap();
    let zip = |raw: &[u8]| {
        let mut z = GzEncoder::new(vec![], Compression::fast());
        z.write_all(raw).unwrap();
        z.finish().unwrap()
    };
    for i in 0..24 {
        assert!(Bank::new().add(&zip(&raw[..raw.len() * i / 24])).is_err());
    }
    for i in 0..120 {
        let mut bad = raw[..].to_vec();
        bad[(i * 7) % 600] ^= 1 << (i % 8) | 0x40;
        let mut b = Bank::new();
        if b.add(&zip(&bad)).is_ok() {
            // still readable, so it must at least play without trouble
            let (mut c, mut m) = engine(Config::default(), b);
            if c.play(FIRE, Place::everywhere()).is_ok() && i % 6 == 0 {
                run(&mut c, &mut m, 0.5);
            }
        }
    }
}

#[test]
fn loud_scenes_are_turned_down_together_but_pops_do_not_dip_the_rest() {
    let (mut c, mut m) = start(BARE);
    for _ in 0..40 {
        c.play(Sound::Rain(Rain { intensity: 1.0, ..Rain::default() }), Place::everywhere().volume(1.0)).unwrap();
    }
    run(&mut c, &mut m, 1.0);
    let x = run(&mut c, &mut m, 2.0);
    let flat = x.iter().filter(|x| x.abs() > 0.9).count() as f64 / x.len() as f64;
    assert!(ears(&x).0 > 0.1 && ears(&x).0 < 0.35 && flat < 0.002, "{} {flat}", ears(&x).0);

    // wind on its own, then the same wind while a fire far to the right pops hard
    let go = |pops: bool| {
        let (mut c, mut m) = start(BARE);
        c.play(Sound::Wind(Wind::default()), Place::everywhere()).unwrap();
        let f = c.play(Sound::Fire(Fire { size: 0.0, crackle: 0.0, snaps: 1.0 }), Place::at([1.0, 0.0, 0.0]).volume(1.0)).unwrap();
        run(&mut c, &mut m, 1.0);
        let mut quiet = vec![];
        for _ in 0..10 {
            if pops {
                c.pop(f, 1.0);
            }
            run(&mut c, &mut m, 0.25); // the pop itself
            quiet.extend(run(&mut c, &mut m, 0.15)); // just after it
        }
        ears(&quiet).0
    };
    let (alone, popping) = (go(false), go(true));
    assert!((popping / alone - 1.0).abs() < 0.15, "{alone} {popping}");
}

const GROUNDS: [Surface; 9] = [Surface::Gravel, Surface::Wood, Surface::Snow, Surface::DryLeaves, Surface::Pavement, Surface::Sand, Surface::Grass, Surface::Mud, Surface::Water];

/// Left ear of eight single steps, half a second each.
fn steps(step: Step) -> Vec<f32> {
    let (mut c, mut m) = start(Config { air: 0.0, hearing: Hearing::Speakers, ..Config::default() });
    let feet = c.play(Sound::Feet, Place::at([0.0, 0.0, -1.0])).unwrap();
    let mut out = vec![];
    for _ in 0..8 {
        c.step(feet, Step { cloth: 0.0, gear: 0.0, ..step });
        out.extend(run(&mut c, &mut m, 0.5).iter().step_by(2));
    }
    out
}

#[test]
fn every_movement_is_heard_at_once_on_every_ground() {
    use Motion::*;
    for surface in GROUNDS {
        for motion in [Walk, Up, Down, Turn, Scuff, Jump, Land] {
            for wet in [0.0, 1.0] {
                let x = steps(Step { surface, motion, wet, ..Step::default() });
                let what = format!("{surface:?} {motion:?} wet {wet}");
                assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{what}");
                for (i, one) in x.chunks_exact(x.len() / 8).enumerate() {
                    let level = rms(one.iter().copied());
                    assert!(level > 0.0008, "{what}: step {i} is lost at {level}");
                    let top = one.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                    let first = one.iter().position(|v| v.abs() > top * 0.1).unwrap() as f32 / 48.0;
                    let late = match motion { Turn | Scuff => 170.0, Down => 110.0, _ => 90.0 };
                    assert!(first < late, "{what}: step {i} starts after {first} ms");
                }
            }
        }
    }
}

#[test]
fn movements_differ_the_way_they_do_in_life() {
    for surface in GROUNDS {
        let level = |motion| rms(steps(Step { surface, motion, ..Step::default() }).into_iter());
        let (up, walk, down, turn, land) = (level(Motion::Up), level(Motion::Walk), level(Motion::Down), level(Motion::Turn), level(Motion::Land));
        assert!(up < down && land > walk * 1.15 && turn < walk * 0.75, "{surface:?}: up {up} walk {walk} down {down} turn {turn} land {land}");
    }
}

/// Eight steps told part by part, `gap` seconds between the first and the second.
fn in_parts(surface: Surface, parts: [Motion; 2], gap: f64) -> Vec<f32> {
    let (mut c, mut m) = start(Config { air: 0.0, hearing: Hearing::Speakers, ..Config::default() });
    let feet = c.play(Sound::Feet, Place::at([0.0, 0.0, -1.0])).unwrap();
    let mut out = vec![];
    for _ in 0..8 {
        for (motion, lead) in parts.into_iter().zip([0.02, 0.02 + gap]) {
            c.step_in(feet, Step { surface, motion, cloth: 0.0, gear: 0.0, ..Step::default() }, lead);
        }
        out.extend(run(&mut c, &mut m, 0.5).iter().step_by(2));
    }
    out
}

#[test]
fn heel_and_toe_one_by_one_make_a_step() {
    for surface in GROUNDS {
        let whole = rms(steps(Step { surface, ..Step::default() }).into_iter());
        let walked = rms(in_parts(surface, [Motion::Heel, Motion::Toe], 0.125).into_iter());
        let ran = rms(in_parts(surface, [Motion::Ball, Motion::Settle], 0.05).into_iter());
        let db = |v: f64| 20.0 * (v / whole).log10();
        println!("{surface:?}: heel and toe {:+.1} dB beside a whole step, ball and heel {:+.1}", db(walked), db(ran));
        assert!(db(walked).abs() < 4.0 && db(ran).abs() < 6.0, "{surface:?}: {} {}", db(walked), db(ran));
        if matches!(surface, Surface::Mud | Surface::Water) {
            continue; // there the foot goes in and out as one
        }
        // Drawn slowly, one hears two.
        let slow = in_parts(surface, [Motion::Heel, Motion::Toe], 0.35);
        let one = |from: f32, to: f32| rms(slow.chunks_exact(slow.len() / 8).flat_map(|s| s[(from * 48000.0) as usize..(to * 48000.0) as usize].iter().copied()));
        let (heel, between, toe) = (one(0.0, 0.10), one(0.25, 0.30), one(0.34, 0.44));
        println!("    heel {heel:.4}, between {between:.4}, toe {toe:.4}");
        assert!(toe > 1.5 * between && heel > between, "{surface:?}: {heel} {between} {toe}");
    }
}

/// The same at the paces and with the force of the game, thirty-two steps each: whoever turns the parts on hears no fainter steps.
#[test]
fn in_parts_a_step_is_as_loud_at_every_pace() {
    for surface in [Surface::Grass, Surface::Sand, Surface::Wood, Surface::Gravel, Surface::Pavement] {
        for (speed, first, gap) in [(1.4f32, [Motion::Heel, Motion::Toe], 0.11f32), (4.2, [Motion::Ball, Motion::Settle], 0.05), (7.5, [Motion::Ball, Motion::Settle], 0.04)] {
            let step = Step { surface, force: (0.40 + speed * 0.025).min(0.7), pace: (88.0 + speed * 12.0).clamp(50.0, 175.0), cloth: 0.25, gear: 0.0, ..Step::default() };
            let made = |parts: &[(Motion, f32)]| {
                let (mut c, mut m) = start(Config { air: 0.0, hearing: Hearing::Speakers, ..Config::default() });
                let feet = c.play(Sound::Feet, Place::at([0.0, 0.0, -1.0])).unwrap();
                let mut out = vec![];
                for _ in 0..32 {
                    for &(motion, lead) in parts {
                        c.step_in(feet, Step { motion, ..step }, 0.02 + lead as f64);
                    }
                    out.extend(run(&mut c, &mut m, 0.5).iter().step_by(2));
                }
                out
            };
            let (whole, parts) = (made(&[(Motion::Walk, 0.0)]), made(&[(first[0], 0.0), (first[1], gap)]));
            let bands = |x: &[f32]| [rms(x.iter().copied()), above(1000.0, x), above(4000.0, x)];
            let less: Vec<f64> = bands(&parts).iter().zip(bands(&whole)).map(|(p, w)| 20.0 * (p / w).log10()).collect();
            println!("{surface:?} at {speed} m/s: {:+.1} dB, over 1 kHz {:+.1}, over 4 kHz {:+.1}", less[0], less[1], less[2]);
            assert!(less[0].abs() < 2.5 && less[1].abs() < 4.5, "{surface:?} at {speed}: {less:?}");
        }
    }
}

/// Level above a frequency, in the left ear of eight steps.
fn above(hz: f32, x: &[f32]) -> f64 {
    let (mut low, k) = (0.0, 1.0 - (-std::f32::consts::TAU * hz / 48000.0).exp());
    rms(x.iter().map(|&v| { low += (v - low) * k; v - low }))
}

#[test]
fn wet_ground_adds_water() {
    for surface in [Surface::Pavement, Surface::Wood] {
        let water = |wet| above(1500.0, &steps(Step { surface, wet, ..Step::default() }));
        let (dry, damp, puddle) = (water(0.0), water(0.3), water(1.0));
        assert!(damp > dry * 1.1 && puddle > damp * 1.15, "{surface:?}: {dry} {damp} {puddle}");
    }
}

/// How much a sound rings, as bubbles do: 2 for plain noise, more when the energy sits in a few pitches.
fn ringing(x: &[f32]) -> f64 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for w in x.as_chunks::<480>().0 {
        // the power at 20 pitches from 600 to 2500 Hz
        let p: Vec<f64> = (0..20).map(|k| {
            let step = std::f64::consts::TAU * (600.0 + 100.0 * k as f64) / 48000.0;
            let (c, s) = w.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, &v)| {
                let v = v as f64 * (std::f64::consts::PI * i as f64 / 480.0).sin();
                (c + v * (step * i as f64).cos(), s + v * (step * i as f64).sin())
            });
            c * c + s * s
        }).collect();
        let mean = p.iter().sum::<f64>() / 20.0;
        sum += p.iter().map(|v| v * v).sum::<f64>() / 20.0 / mean.max(1e-20);
        weight += mean;
    }
    sum / weight
}

#[test]
fn water_is_made_of_bubbles_not_of_noise() {
    let ring = |surface| ringing(&steps(Step { surface, ..Step::default() }));
    let (water, sand) = (ring(Surface::Water), ring(Surface::Sand));
    println!("water {water:.2}, sand {sand:.2}");
    assert!(water > 2.4 && water > sand * 1.15, "water {water}, sand {sand}");
}

#[test]
fn a_wave_breaks_when_the_game_says() {
    let sea = Sound::Sea(Sea { size: 0.6, period: 0.0, foam: 0.6 });
    for due in [1.0, 4.0, 6.0] {
        let (mut late, mut n) = (0.0, 0.0);
        for seed in 0..6 {
            let (mut c, mut m) = start(Config { seed, ..BARE });
            let id = c.play(sea, Place::everywhere()).unwrap();
            let still = run(&mut c, &mut m, 6.0);
            c.wave(id, due, 0.9);
            let wave = run(&mut c, &mut m, due + 5.0);
            // half a second at a time: with no wave asked for there is none
            let level = |x: &[f32]| x.chunks(48000).map(|x| rms(x.iter().copied())).collect::<Vec<_>>();
            let (quiet, loud) = (level(&still[96000..]), level(&wave));
            let (murmur, top) = (quiet.iter().cloned().fold(0.0, f64::max), loud.iter().cloned().fold(0.0, f64::max));
            assert!(top > murmur * 2.0, "due {due}: the wave {top:.4}, the murmur {murmur:.4}");
            late += loud.iter().position(|&x| x == top).unwrap() as f64 * 0.5 + 0.25 - due;
            n += 1.0;
        }
        // the breaker is loudest when due; a second one follows it within 1.3 seconds and now and then is louder
        assert!((-0.8..1.4).contains(&(late / n)), "due in {due} s: loudest {:.2} s after that", late / n);
    }
}

#[test]
fn a_fire_can_be_calmer_without_being_softer() {
    let hear = |snaps: f32| {
        let (mut c, mut m) = start(BARE);
        c.play(Sound::Fire(Fire { snaps, ..Fire::default() }), Place::at([0.0, 0.0, -2.0]).volume(0.6)).unwrap();
        run(&mut c, &mut m, 3.0);
        let mut x: Vec<f32> = run(&mut c, &mut m, 12.0).iter().map(|x| x.abs()).collect();
        x.sort_by(f32::total_cmp);
        (x[x.len() / 2] as f64, x[x.len() - 1] as f64)
    };
    let ((bed, top), (calm_bed, calm_top)) = (hear(1.0), hear(0.0));
    assert!(calm_top < top * 0.6, "snaps {top:.3} and calm {calm_top:.3}");
    assert!((calm_bed / bed - 1.0).abs() < 0.15, "the fire itself {bed:.4} and calm {calm_bed:.4}");
}

const KINDS: [BirdKind; 7] = [BirdKind::Robin, BirdKind::SongSparrow, BirdKind::Thrush, BirdKind::Wren, BirdKind::WhiteCrown, BirdKind::Chickadee, BirdKind::Grosbeak];

#[test]
fn every_animal_calls_when_told() {
    let birds = KINDS.map(|k| Sound::Birds(Birds { count: 1, activity: 0.0, kind: Some(k), hush: 1.0 }));
    for sound in birds.into_iter().chain([Sound::Gull(Gull { activity: 0.0 }), Sound::Owl(Owl { hush: 1.0, ..Owl::default() })]) {
        let (mut c, mut m) = start(BARE);
        let id = c.play(sound, Place::at([4.0, 3.0, 0.0])).unwrap();
        let before = rms(run(&mut c, &mut m, 1.0).into_iter());
        assert!(before < 1e-4, "{sound:?} calls although it is hushed: {before}");
        c.call(id);
        let mut said = 0.0;
        let n = m.sample_rate() as usize / 60 * 2;
        let (mut heard, mut f) = (vec![], vec![0.0; n]);
        for _ in 0..180 {
            for cue in c.update() {
                if let CueKind::Call { seconds } = cue.kind {
                    said = seconds;
                }
            }
            m.render(&mut f);
            heard.extend_from_slice(&f);
        }
        let (l, r) = ears(&heard);
        // an owl is so low that it goes round the head easily
        assert!(said > 0.2 && r > 0.001 && r > l * 1.15, "{sound:?}: {l} {r}, says {said} seconds");
    }
}

#[test]
fn one_that_is_told_at_once_calls_at_once() {
    for sound in [Sound::Birds(Birds { count: 1, activity: 0.0, kind: Some(BirdKind::Thrush), hush: 1.0 }), Sound::Gull(Gull { activity: 0.0 })] {
        let (mut c, mut m) = start(BARE);
        let id = c.play(sound, Place::at([4.0, 3.0, 0.0])).unwrap();
        c.call(id);
        assert!(rms(run(&mut c, &mut m, 1.0).into_iter()) > 0.001, "{sound:?}");
    }
}

#[test]
fn no_song_is_sung_twice() {
    let (mut c, mut m) = start(BARE);
    let id = c.play(Sound::Birds(Birds { count: 1, activity: 0.0, kind: Some(BirdKind::Wren), hush: 1.0 }), Place::everywhere()).unwrap();
    run(&mut c, &mut m, 0.1);
    let mut songs = vec![];
    for _ in 0..6 {
        c.call(id);
        songs.push(run(&mut c, &mut m, 5.0));
    }
    for (i, a) in songs.iter().enumerate() {
        for b in &songs[..i] {
            let differs = rms(a.iter().zip(b).map(|(x, y)| x - y)) / rms(a.iter().copied());
            assert!(differs > 0.5, "too much the same: {differs}");
        }
    }
}

#[test]
fn rain_silences_the_birds() {
    let sung = |hush| {
        let (mut c, mut m) = start(BARE);
        c.play(Sound::Birds(Birds { count: 6, activity: 1.0, hush, ..Birds::default() }), Place::everywhere()).unwrap();
        rms(run(&mut c, &mut m, 40.0).into_iter())
    };
    assert!(sung(0.95) < sung(0.0) * 0.6);
}

fn knock(on: Matter, size: f32) -> Event {
    Event::Knock { on, size, force: 0.6 }
}

#[test]
fn what_happens_once_is_heard_at_once_and_is_over() {
    let all = [Event::Splash { size: 0.05 }, Event::Splash { size: 0.3 }, Event::Splash { size: 1.0 }, Event::Drip { size: 0.0 }, Event::Drip { size: 1.0 }, Event::Oar { pull: true }, Event::Oar { pull: false }, Event::Door, Event::Creak { size: 0.0 }, Event::Creak { size: 1.0 }, Event::Rope, knock(Matter::Wood, 0.1), knock(Matter::Wood, 1.0), knock(Matter::Stone, 0.3), knock(Matter::Metal, 0.1), knock(Matter::Metal, 1.0)];
    for event in all {
        let (mut c, mut m) = start(BARE);
        let id = c.happen(Place::at([1.0, 0.0, -2.0]), event).unwrap();
        c.update();
        let now = rms(run(&mut c, &mut m, 0.15).into_iter());
        assert!(now > 1e-4, "{event:?}: {now}");
        run(&mut c, &mut m, 5.0);
        assert!(!c.is_playing(id), "{event:?} goes on");
        assert!(rms(run(&mut c, &mut m, 0.5).into_iter()) < 1e-5, "{event:?} leaves something behind");
    }
}

#[test]
fn a_big_splash_is_louder_and_deeper_than_a_small_one() {
    let hear = |size: f32| {
        let mut all = vec![];
        for n in 0..6 {
            let (mut c, mut m) = start(Config { seed: n, ..BARE });
            c.happen(Place::at([0.0, 0.0, -2.0]), Event::Splash { size }).unwrap();
            all.extend(run(&mut c, &mut m, 0.6));
        }
        // the share of what is under some 150 Hz
        let mut low = 0.0;
        let deep = rms(all.iter().step_by(2).map(|x| {
            low += (x - low) * 0.02;
            low
        }));
        (rms(all.iter().copied()), deep / rms(all.iter().step_by(2).copied()))
    };
    let (small, big) = (hear(0.05), hear(1.0));
    assert!(big.0 > small.0 * 4.0 && big.1 > small.1 * 1.3, "{small:?} {big:?}");
}

#[test]
fn water_laps_without_a_beat() {
    let (mut c, mut m) = start(BARE);
    c.play(Sound::Laps(Laps { chop: 0.6 }), Place::at([0.0, 0.0, -1.0])).unwrap();
    let v = run(&mut c, &mut m, 40.0);
    let half: Vec<f64> = v.chunks(48000).map(|b| rms(b.iter().copied())).collect();
    assert!(half.iter().filter(|x| **x > 1e-3).count() > half.len() / 3, "too still: {half:?}");
    let (mean, spread) = (half.iter().sum::<f64>() / half.len() as f64, half.iter().fold(0f64, |a, b| a.max(*b)));
    assert!(spread > mean * 1.5, "all the same: {half:?}");
}

/// A tone from elsewhere, for so many samples, and what became of it.
struct Tone {
    left: usize,
    at: f32,
    skipped: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    gone: std::sync::Arc<std::sync::Mutex<Option<std::thread::ThreadId>>>,
}
impl Guest for Tone {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.left > 0 {
                self.left -= 1;
                self.at += 440.0 / 48000.0;
                let x = (self.at * std::f32::consts::TAU).sin() * 0.3;
                *l += x;
                *r += x;
            }
        }
    }
    fn quiet(&self) -> bool {
        self.left == 0
    }
    fn skipped(&mut self, samples: usize) {
        self.skipped.fetch_add(samples, std::sync::atomic::Ordering::Relaxed);
    }
}
impl Drop for Tone {
    fn drop(&mut self) {
        *self.gone.lock().unwrap() = Some(std::thread::current().id());
    }
}

#[test]
fn a_guest_is_heard_like_all_others() {
    let tone = |left| {
        let (skipped, gone) = <(std::sync::Arc<std::sync::atomic::AtomicUsize>, std::sync::Arc<std::sync::Mutex<_>>)>::default();
        (Box::new(Tone { left, at: 0.0, skipped: skipped.clone(), gone: gone.clone() }), skipped, gone)
    };
    let at = |x: f32| {
        let (mut c, mut m) = start(BARE);
        c.guest(tone(usize::MAX).0, Place::at([x, 0.0, 0.0])).unwrap();
        ears(&run(&mut c, &mut m, 1.0))
    };
    let ((l, r), (ml, mr), (fl, fr)) = (at(3.0), at(-3.0), at(20.0));
    assert!(r > l * 1.2 && ml > mr * 1.2, "it has a side: {l} {r}, {ml} {mr}");
    assert!(fl + fr < (l + r) * 0.5, "it has a distance: {} {}", fl + fr, l + r);

    // too far to be heard: nothing is worked out, but it is told that time goes by
    let (mut c, mut m) = start(BARE);
    let (far, skipped, _) = tone(4800);
    c.guest(far, Place::at([900.0, 0.0, 0.0])).unwrap();
    assert!(run(&mut c, &mut m, 1.0).iter().all(|x| x.abs() < 1e-6));
    assert!((40_000..=48_000 + 256).contains(&skipped.load(std::sync::atomic::Ordering::Relaxed)));

    // whoever was silent begins at full strength, and does not fade in
    struct Late(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Guest for Late {
        fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
            left.iter_mut().chain(right).enumerate().for_each(|(i, x)| *x += if i % 8 < 4 { 0.2 } else { -0.2 });
        }
        fn quiet(&self) -> bool {
            !self.0.load(std::sync::atomic::Ordering::Relaxed)
        }
    }
    let (mut c, mut m) = start(BARE);
    let goes = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let id = c.guest(Box::new(Late(goes.clone())), Place::at([0.0, 0.0, -2.0]).volume(0.0)).unwrap();
    run(&mut c, &mut m, 0.5);
    c.place(id, Place::at([0.0, 0.0, -2.0]));
    goes.store(true, std::sync::atomic::Ordering::Relaxed);
    let heard = run(&mut c, &mut m, 1.0);
    let (first, later) = (rms(heard[..960].iter().copied()), rms(heard[48_000..].iter().copied()));
    assert!(first > later * 0.7, "it begins at once: {first} {later}");

    // silent for a while it stays; stopped, it is freed by the game and not by the sound card's thread
    let (mut c, mut m) = start(BARE);
    let (short, _, gone) = tone(4800);
    let id = c.guest(short, Place::at([2.0, 0.0, 0.0])).unwrap();
    run(&mut c, &mut m, 1.0);
    assert!(c.is_playing(id) && gone.lock().unwrap().is_none());
    c.stop(id);
    let mut m = std::thread::spawn(move || {
        m.render(&mut vec![0.0; 48_000 * 2]);
        m
    })
    .join()
    .unwrap();
    assert!(gone.lock().unwrap().is_none(), "freed on the sound's thread");
    run(&mut c, &mut m, 0.1);
    assert_eq!(*gone.lock().unwrap(), Some(std::thread::current().id()));
    assert!(!c.is_playing(id));
}
