//! Every sound that ships: it is heard, it ends, it never breaks, and playing it never asks for memory.
use sound_bench::{Band, COUNT, INPUTS, LAYERS, Patch, Player, Pool, Song, find, knob};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counts;
thread_local!(static ASKED: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ASKED.try_with(|a| a.set(a.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static MEMORY: Counts = Counts;

const RATE: f32 = 48000.0;

fn shipped() -> Vec<(String, Patch)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../sounds");
    let all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json"))
        // What only lies on this computer: pieces of records, own recordings.
        .filter(|p| !p.file_stem().is_some_and(|n| ["private_", "rec_"].iter().any(|own| n.to_string_lossy().starts_with(own))))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), Patch::read(&std::fs::read_to_string(&p).unwrap()).unwrap_or_else(|e| panic!("{p:?}: {e}")))).collect();
    assert!(!all.is_empty());
    all
}

fn hears(p: &mut Player, seconds: f32) -> f32 {
    let (mut l, mut r, mut peak) = ([0.0; 480], [0.0; 480], 0f32);
    for _ in 0..(seconds * 100.0) as usize {
        p.render(&mut l, &mut r);
        for x in l.iter().chain(&r) {
            assert!(x.is_finite() && x.abs() <= 1.0, "{x}");
            peak = peak.max(x.abs());
        }
    }
    peak
}

#[test]
fn each_is_heard_and_ends_and_asks_for_no_memory() {
    for (name, patch) in shipped() {
        let mut p = Player::new(RATE, 3);
        p.load(&patch);
        let before = ASKED.get();
        for (i, _) in patch.inputs.iter().enumerate() {
            p.input_at(i, 1.0);
        }
        p.start(0.0, 1.0);
        let peak = hears(&mut p, 1.5);
        p.stop();
        hears(&mut p, 20.0);
        assert_eq!(ASKED.get(), before, "{name} asked for memory");
        assert!(peak > 0.05, "{name} is hardly heard: {peak}");
        assert!(!p.sounds(), "{name} never ends");
    }
}

#[test]
fn what_goes_on_goes_on_until_stopped() {
    let (_, patch) = shipped().into_iter().find(|(n, _)| n == "thruster").unwrap();
    let mut p = Player::new(RATE, 3);
    p.load(&patch);
    p.start(0.0, 1.0);
    hears(&mut p, 10.0);
    assert!(hears(&mut p, 0.5) > 0.02);
}

/// Each engine is heard, dies away once let go, and playing it asks for no memory.
#[test]
fn every_engine_is_heard_and_ends() {
    for engine in 0..24 {
        let mut patch = Patch::read(r#"{"name":"x","knobs":{"1.kind":"plaits","1.sustain":1,"1.level":0}}"#).unwrap();
        patch.knobs[find("1.engine").unwrap()] = engine as f32;
        let mut p = Player::new(RATE, 3);
        p.load(&patch);
        let before = ASKED.get();
        p.start(0.0, 1.0);
        assert!(hears(&mut p, 1.5) > 0.02, "engine {engine} is not heard");
        hears(&mut p, 1.0);
        assert!(!p.sounds(), "engine {engine} never ends");
        assert_eq!(ASKED.get(), before, "engine {engine} asked for memory");
    }
}

/// Each table under each warp, through each filter: heard, sane, ends, and asks for no memory.
#[test]
fn every_table_warp_and_filter_works() {
    let (tables, warps, filters) = (knob(find("1.table").unwrap()).choices.len(), knob(find("1.warp").unwrap()).choices.len(), knob(find("1.filter").unwrap()).choices.len());
    for n in 0..tables * warps {
        let mut patch = Patch::read(r#"{"name":"x","knobs":{"1.kind":"wave","1.sustain":1,"1.voices":7,"1.warp_by":0.6,"1.q":6,"1.cutoff":1500}}"#).unwrap();
        for (id, v) in [("1.table", n % tables), ("1.warp", n / tables), ("1.filter", n % filters)] {
            patch.knobs[find(id).unwrap()] = v as f32;
        }
        let mut p = Player::new(RATE, 3);
        p.load(&patch);
        let before = ASKED.get();
        p.start(0.0, 1.0);
        assert!(hears(&mut p, 0.4) > 0.02, "{n} is not heard");
        hears(&mut p, 2.0);
        assert!(!p.sounds(), "{n} never ends");
        assert_eq!(ASKED.get(), before, "{n} asked for memory");
    }
}

/// A drawn wobble and an envelope move what they should, when they should.
#[test]
fn what_is_drawn_is_what_moves() {
    let text = r#"{"name":"x","knobs":{"loops":"yes","1.kind":"tone","1.sustain":1,"lfo1.shape":"drawn","lfo1.rate":1,"lfo1.once":"once","env1.attack":0.5,"env1.sustain":1},
        "curves":{"lfo1":[[0,-1],[0.5,-1],[0.51,1],[1,0]]},"routes":[{"from":"lfo1","to":"1.pan","by":0.5},{"from":"env1","to":"1.cutoff","by":0.2}]}"#;
    let mut p = Player::new(RATE, 3);
    p.load(&Patch::read(text).unwrap());
    p.start(0.0, 1.0);
    let pan = find("1.pan").unwrap();
    hears(&mut p, 0.25);
    assert!((p.seen()[pan] + 1.0).abs() < 0.01, "{}", p.seen()[pan]);
    assert!((p.movers()[INPUTS + 5] - 0.5).abs() < 0.02, "half way up: {}", p.movers()[INPUTS + 5]);
    hears(&mut p, 0.27);
    assert!(p.seen()[pan] > 0.9, "{}", p.seen()[pan]);
    hears(&mut p, 1.0);
    assert!(p.seen()[pan].abs() < 0.01, "it stays where it ended");
    p.stop();
    hears(&mut p, 0.1);
    assert!(p.movers()[INPUTS + 5] < 0.5);
}

/// Notes that push one another out do it without a click.
#[test]
fn many_at_once_make_no_click() {
    let mut p = Player::with_voices(RATE, 3, 2);
    p.load(&Patch::read(r#"{"name":"x","knobs":{"1.kind":"tone","1.shape":0,"1.pitch":60,"1.attack":0.02,"1.decay":15,"1.level":-12}}"#).unwrap());
    let (mut l, mut r, mut last, mut step) = ([0.0; 32], [0.0; 32], 0f32, 0f32);
    for n in 0..1500 {
        if n % 97 == 0 {
            p.start(0.0, 1.0);
        }
        p.render(&mut l, &mut r);
        for x in l {
            step = step.max((x - last).abs());
            last = x;
        }
    }
    assert!(step < 0.02, "a step of {step}");
}

/// Drips over a bed: they come again and again, never quite alike, and stop with it.
#[test]
fn what_comes_again_comes_until_let_go() {
    let text = r#"{"name":"bed","knobs":{"loops":"yes","1.kind":"noise","1.level":-60,"1.sustain":1},
        "stack":[{"every":0.5,"loose":0.6,"roam":1,"sound":{"name":"drip","knobs":{"1.kind":"tone","1.shape":0,"1.pitch":900,"1.decay":0.05}}}]}"#;
    let mut p = Player::new(RATE, 5);
    p.load(&Patch::read(text).unwrap());
    let (mut l, mut r, mut drips, mut quiet) = ([0.0; 480], [0.0; 480], Vec::with_capacity(2000), true);
    let before = ASKED.get();
    p.start(0.0, 1.0);
    for n in 0..2000 {
        p.render(&mut l, &mut r);
        let (a, b) = [&l, &r].map(|s| s.iter().fold(0f32, |m, x| m.max(x.abs()))).into();
        if quiet && a.max(b) > 0.02 {
            drips.push((n, a / (a + b)));
        }
        quiet = a.max(b) < 0.01;
    }
    assert!((25..60).contains(&drips.len()), "{} in 20 s", drips.len());
    assert!(drips.iter().any(|d| d.1 > 0.65) && drips.iter().any(|d| d.1 < 0.35), "left and right");
    p.stop();
    hears(&mut p, 2.0);
    assert!(!p.sounds());
    assert_eq!(ASKED.get(), before);
}

const PILE: &str = r#"{"name":"low","knobs":{"1.kind":"tone","1.shape":0,"1.pitch":100,"1.decay":0.1},
    "stack":[{"delay":0.5,"level":-6,"sound":{"name":"high","knobs":{"1.kind":"tone","1.shape":0,"1.pitch":2000,"1.decay":0.1}}}]}"#;

#[test]
fn what_lies_on_top_comes_when_it_should_and_ends() {
    let mut p = Player::new(RATE, 3);
    p.load(&Patch::read(PILE).unwrap());
    let before = ASKED.get();
    p.start(0.0, 1.0);
    assert!(hears(&mut p, 0.2) > 0.1);
    assert!(hears(&mut p, 0.25) < 0.001, "nothing yet");
    assert!(p.sounds(), "it is still to come");
    assert!(hears(&mut p, 0.2) > 0.05, "there it is");
    hears(&mut p, 1.0);
    assert!(!p.sounds());
    assert_eq!(ASKED.get(), before);
}

#[test]
fn what_goes_on_ends_with_what_it_lies_on() {
    for (under, stop) in [("no", false), ("yes", true)] {
        let text = format!(r#"{{"name":"a","knobs":{{"loops":"{under}","1.kind":"tone","1.sustain":1}},"stack":[{{"sound":{{"name":"b","knobs":{{"loops":"yes","1.kind":"noise","1.sustain":1}}}}}}]}}"#);
        let mut p = Player::new(RATE, 3);
        p.load(&Patch::read(&text).unwrap());
        p.start(0.0, 1.0);
        hears(&mut p, 1.5);
        if stop {
            assert!(p.sounds());
            p.stop();
            hears(&mut p, 1.5);
        }
        assert!(!p.sounds(), "loops {under}");
    }
}

/// Every knob at its ends and anywhere between, all at once: ugly, but never broken.
#[test]
fn no_setting_breaks_it() {
    let mut seed = 77u32;
    let mut roll = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for round in 0..60 {
        let mut patch = Patch::default();
        for i in 0..COUNT {
            let t = roll();
            patch.knobs[i] = knob(i).value(if round % 2 == 0 { t } else { t.round() });
        }
        let mut p = Player::new([22050.0, 44100.0, 48000.0, 96000.0][round % 4], round as u32);
        p.load(&patch);
        for n in 0..6 {
            p.start(n as f32 * 9.0 - 24.0, 1.0);
            hears(&mut p, 0.1);
            p.turn((roll() * COUNT as f32) as usize, roll() * 100.0);
        }
    }
    assert_eq!(LAYERS, 6);
}

/// Longer, shorter, higher, and turned while it plays: a recording asks for no memory, stays sane, and lasts as long as it should.
#[test]
fn a_recording_follows_without_asking_for_memory() {
    // 16 bits in base64: a saw of 64 samples, a second and a half of it.
    let bytes: Vec<u8> = (0..72000i32).flat_map(|i| (((i % 64) * 600 - 19200) as i16).to_le_bytes()).collect();
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let data: String = bytes.chunks_exact(3).flat_map(|b| { let n = (b[0] as usize) << 16 | (b[1] as usize) << 8 | b[2] as usize; [18, 12, 6, 0].map(|s| LETTERS[n >> s & 63] as char) }).collect();
    for way in ["voice", "drums", "music"] {
        for (bpm, seconds) in [(75.0, 2.0), (100.0, 1.5), (150.0, 1.0)] {
            let mut p = Player::new(RATE, 1);
            p.load(&Patch::read(&format!(r#"{{"name":"x","knobs":{{"loops":"yes","1.kind":"sample","1.sustain":1,"1.level":0,"1.way":"{way}"}},"samples":{{"1":[{{"rate":48000,"bpm":100,"from":"t","licence":"t","data":"{data}"}}]}}}}"#)).unwrap());
            let before = ASKED.get();
            p.tempo(bpm);
            p.start(0.0, 1.0);
            assert!(hears(&mut p, seconds - 0.1) > 0.3, "{way} at {bpm} is not heard");
            assert!(p.sounds());
            hears(&mut p, 0.2);
            assert!(hears(&mut p, 0.1) < 0.01, "{way} at {bpm} is too long");
            p.start(7.0, 1.0);
            p.skip(0.5);
            for by in [0.1, 0.5, 1.0, 3.0, 10.0] {
                p.set("1.stretch", by);
                assert!(hears(&mut p, 0.1) < 1.5);
            }
            assert_eq!(ASKED.get(), before, "{way} at {bpm} asked for memory");
        }
    }
}

#[test]
fn mistakes_are_said() {
    for (text, says) in [
        (r#"{"name":"x","knobs":{"1.pich":1}}"#, "no knob"),
        (r#"{"name":"x","knobs":{"1.pan":3}}"#, "not between"),
        (r#"{"name":"x","knobs":{"1.kind":"flute"}}"#, "one of"),
        (r#"{"name":"x","routes":[{"from":"power","to":"1.pan","by":1}]}"#, "neither an input"),
        (r#"{"name":"x","sounds":1}"#, "unknown field"),
        (r#"{"name":"x","curves":{"lfo1":[[0,0],[0.5,2]]}}"#, "2 to 32 points"),
        (r#"{"name":"x","stack":[{"delay":-1,"sound":{"name":"y"}}]}"#, "not between"),
        (r#"{"name":"x","stack":[{"sound":{"name":"y","stack":[{"sound":{"name":"z"}}]}}]}"#, "nothing can lie on it"),
        (r#"{"name":"x","samples":{"1":[{"rate":48000,"bpm":5,"from":"t","licence":"t","data":"AAAAAAAA"}]}}"#, "beats a minute"),
        (r#"{"name":"x","prints":{"1":{"hop":0.01,"rows":["zz"]}}}"#, "letters long"),
    ] {
        let e = Patch::read(text).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}

fn hum(pitch: f32) -> Player {
    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(&format!(r#"{{"name":"hum","knobs":{{"loops":"yes","1.kind":"tone","1.shape":0,"1.pitch":{pitch},"1.sustain":1,"1.level":-12}}}}"#)).unwrap());
    p
}

/// Never more than so many; the quietest go, come back when there is room, and nothing clicks or asks for memory.
#[test]
fn a_pool_keeps_the_loudest() {
    let mut pool = Pool::new(RATE, 16, 4);
    let keys: Vec<_> = (0..10).map(|i| pool.add(hum(90.0 + 7.0 * i as f32)).ok().unwrap()).collect();
    let before = ASKED.get();
    for (i, k) in keys.iter().enumerate() {
        pool.ears(*k, 0.02 * (i + 1) as f32, 0.02 * (i + 1) as f32);
        pool.player(*k).unwrap().start(0.0, 1.0);
    }
    let (mut l, mut r) = ([0.0; 256], [0.0; 256]);
    let (mut last, mut jump) = (None, 0f32);
    let mut run = |pool: &mut Pool, blocks: usize| {
        for _ in 0..blocks {
            pool.render(&mut l, &mut r);
            assert!(pool.awake() <= 4);
            for x in l {
                jump = jump.max((x - last.unwrap_or(x)).abs());
                last = Some(x);
            }
        }
    };
    run(&mut pool, 100);
    assert_eq!(pool.awake(), 4);
    // The quietest comes near: it is heard, and the others make room.
    pool.ears(keys[0], 0.5, 0.5);
    run(&mut pool, 40);
    // All far but three, then the limit falls and rises.
    keys[1..8].iter().for_each(|k| pool.ears(*k, 0.0, 0.0));
    run(&mut pool, 40);
    pool.limit(1);
    run(&mut pool, 40);
    assert_eq!(pool.awake(), 1);
    pool.limit(4);
    run(&mut pool, 40);
    assert_eq!(pool.awake(), 4);
    assert!(keys.iter().all(|k| pool.sounds(*k)), "what sleeps goes on");
    keys.iter().for_each(|k| pool.player(*k).unwrap().stop());
    run(&mut pool, 400);
    assert!(keys.iter().all(|k| !pool.sounds(*k)));
    assert_eq!((pool.awake(), ASKED.get()), (0, before));
    // Ten hums of 0.02 to 0.5 at 150 Hz at most: a step from one sample to the next is far smaller than a click.
    assert!(jump < 0.012, "a step of {jump}");
    let old = keys[3];
    assert!(pool.remove(old).is_some() && pool.remove(old).is_none());
    let new = pool.add(hum(100.0)).ok().unwrap();
    assert!(new != old && pool.player(old).is_none());
}

/// A near shot is heard even when all places are taken; a far one is let go and does not come late.
#[test]
fn a_shot_takes_a_place_or_is_gone() {
    let mut pool = Pool::new(RATE, 8, 2);
    for i in 0..2 {
        let k = pool.add(hum(100.0 + i as f32)).ok().unwrap();
        pool.ears(k, 0.2, 0.2);
        pool.player(k).unwrap().start(0.0, 1.0);
    }
    let mut shot = Player::new(RATE, 2);
    shot.load(&Patch::read(r#"{"name":"shot","knobs":{"1.kind":"tone","1.pitch":2000,"1.decay":0.2}}"#).unwrap());
    let shot = pool.add(shot).ok().unwrap();
    let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
    pool.render(&mut l, &mut r);
    let mut fire = |pool: &mut Pool, near: f32| {
        pool.ears(shot, near, near);
        pool.player(shot).unwrap().start(0.0, 1.0);
        let mut peak = 0f32;
        for _ in 0..4 {
            pool.render(&mut l, &mut r);
            peak = l.iter().fold(peak, |a, x| a.max(x.abs()));
        }
        peak
    };
    assert!(fire(&mut pool, 0.01) < 0.2 && !pool.sounds(shot), "too far");
    assert!(fire(&mut pool, 1.0) > 0.3 && pool.sounds(shot), "near");
}

/// No number that is none gets in by `start`: a Plaits voice would keep it in its filters for good.
#[test]
fn a_bad_start_breaks_nothing() {
    for knobs in [r#""1.kind":"plaits""#, r#""1.kind":"wave""#, r#""1.kind":"tone""#, r#""1.kind":"struck""#] {
        for loops in ["no", "yes"] {
            let patch = Patch::read(&format!(r#"{{"name":"n","knobs":{{{knobs},"loops":"{loops}"}}}}"#)).unwrap();
            let engines = if knobs.contains("plaits") { 24 } else { 1 };
            for engine in 0..engines {
                let mut p = Player::new(RATE, 1);
                p.load(&patch);
                p.set("1.engine", engine as f32);
                for (semitones, loud) in [(f32::NAN, 1.0), (0.0, f32::NAN), (f32::INFINITY, 1.0), (-f32::INFINITY, 1.0), (1e30, 1.0), (-1e30, 1.0), (0.0, f32::INFINITY)] {
                    p.start(semitones, loud);
                    assert!(hears(&mut p, 0.2).is_finite());
                    p.cut();
                    p.start(0.0, 1.0);
                    let peak = hears(&mut p, 0.3);
                    // Particles (18) come by chance, now and then none.
                    assert!(peak.is_finite() && (peak > 0.01 || engine == 18), "{knobs} engine {engine} loops {loops} after ({semitones}, {loud}): {peak}");
                    p.cut();
                }
            }
        }
    }
}

/// The tenth strike is no fainter than the first (one that swells slowly may be louder: it goes on from where it was, as a DX7 does). The dx7 engines once grew fainter with each.
#[test]
fn every_strike_is_alike() {
    for engine in 2..5 {
        for place in 0..12 {
            let mut p = Player::new(RATE, 1);
            p.load(&Patch::read(&format!(r#"{{"name":"n","knobs":{{"1.kind":"plaits","1.harmonics":{}}}}}"#, place as f32 / 11.0)).unwrap());
            p.set("1.engine", engine as f32);
            let all: Vec<f32> = (0..10).map(|_| { p.start(0.0, 1.0); let peak = hears(&mut p, 0.3); p.cut(); peak }).collect();
            assert!(all.iter().all(|x| *x > all[0] * 0.5), "engine {engine} at {place}: {all:?}");
        }
    }
}

/// A pool with both places taken by hums, and a third sound that goes on, started and not loud enough for one.
fn full(json: &str) -> (Pool, sound_bench::Key) {
    let mut pool = Pool::new(RATE, 8, 2);
    let mut p = Player::new(RATE, 2);
    p.load(&Patch::read(json).unwrap());
    let key = pool.add(p).ok().unwrap();
    pool.player(key).unwrap().start(0.0, 1.0);
    for i in 0..2 {
        let k = pool.add(hum(100.0 + i as f32)).ok().unwrap();
        pool.ears(k, 0.25, 0.25);
        pool.player(k).unwrap().start(0.0, 1.0);
    }
    (pool, key)
}

/// Whether it has a place: alone at the left ear, the hums at the right.
fn left(pool: &mut Pool, key: sound_bench::Key, seconds: f32) -> f32 {
    let (mut l, mut r) = (vec![0.0; (seconds * RATE) as usize], vec![0.0; (seconds * RATE) as usize]);
    pool.ears(key, 1.0, 1.0);
    pool.render(&mut l, &mut r);
    l.iter().zip(&r).fold(0f32, |a, (l, r)| a.max(l.abs().max(r.abs())))
}

const ENGINE: &str = r#"{"name":"engine","inputs":[{"name":"power","at":0}],"knobs":{"loops":"yes","ease":0.5,"1.kind":"tone","1.pitch":300,"1.sustain":1,"1.attack":0.02,"1.level":-60},
    "routes":[{"from":"power","to":"1.level","by":0.8}]}"#;

/// It fell asleep silent, with the throttle shut. Opened, it is heard, though all places are taken.
#[test]
fn a_sleeper_that_is_turned_up_is_heard() {
    let (mut pool, engine) = full(ENGINE);
    let idle = left(&mut pool, engine, 12.0);
    assert!(idle < 0.2 && pool.sounds(engine), "{idle}");
    // Slowly, as a throttle goes: no step is large by itself.
    for i in 1..=100 {
        pool.player(engine).unwrap().input("power", i as f32 / 100.0);
        left(&mut pool, engine, 0.01);
    }
    let on = left(&mut pool, engine, 0.5);
    assert!(on > 0.35, "still asleep: {on}");
    // And shut again it does not keep its place for ever.
    pool.player(engine).unwrap().input("power", 0.0);
    left(&mut pool, engine, 15.0);
    let idle = left(&mut pool, engine, 0.5);
    assert!(idle < 0.2, "{idle}");
}

/// What comes up slowly, and what is quiet until something in it comes by chance, are not taken for silent.
#[test]
fn slow_and_seldom_keep_their_place() {
    let slow = r#"{"name":"slow","knobs":{"loops":"yes","1.kind":"tone","1.pitch":300,"1.sustain":1,"1.attack":3,"1.level":-3}}"#;
    let (mut pool, key) = full(slow);
    left(&mut pool, key, 4.0);
    assert!(left(&mut pool, key, 0.5) > 0.35, "slow");
    let storm = r#"{"name":"storm","knobs":{"loops":"yes","1.kind":"noise","1.sustain":1,"1.level":-50},
        "stack":[{"every":20,"loose":0,"delay":10,"sound":{"name":"clap","knobs":{"1.kind":"tone","1.pitch":200,"1.decay":1,"1.level":0}}}]}"#;
    let (mut pool, key) = full(storm);
    assert!(left(&mut pool, key, 9.0) < 0.2);
    assert!(left(&mut pool, key, 2.0) > 0.35, "the clap");
}

/// A shot that is dropped before it was heard leaves the echo of the one before alone.
#[test]
fn a_dropped_shot_keeps_the_echo() {
    let shot = r#"{"name":"shot","knobs":{"1.kind":"tone","1.pitch":600,"1.decay":0.05,"echo.mix":1,"echo.time":0.3,"echo.feedback":0.8}}"#;
    let mut p = Player::new(RATE, 2);
    p.load(&Patch::read(shot).unwrap());
    let mut pool = Pool::new(RATE, 4, 1);
    let key = pool.add(p).ok().unwrap();
    pool.player(key).unwrap().start(0.0, 1.0);
    assert!(left(&mut pool, key, 0.1) > 0.2);
    pool.player(key).unwrap().start(0.0, 1.0);
    assert!(left(&mut pool, key, 0.1) > 0.2);
    assert!(left(&mut pool, key, 0.5) > 0.05, "the echo");
}

/// The game turns inputs by their names, and where a file says they stand at first, there they stand; in what lies on top too.
#[test]
fn inputs_are_known_by_name() {
    for (name, patch) in shipped() {
        let mut p = Player::new(RATE, 1);
        p.load(&patch);
        assert!(!p.input("no such thing", 1.0));
        for (i, input) in patch.inputs.iter().enumerate() {
            p.start(0.0, 1.0);
            hears(&mut p, 0.01);
            assert!((p.movers()[i] - input.at).abs() < 0.001, "{name}: {} begins at {}", input.name, p.movers()[i]);
            assert!(p.input(&input.name, 1.0), "{name} does not know {}", input.name);
            p.cut();
        }
    }
    let routed = r#""inputs":[{"name":"power","at":0}],"knobs":{"loops":"yes","1.kind":"tone","1.sustain":1,"1.level":-60},"routes":[{"from":"power","to":"1.level","by":0.8}]"#;
    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(&format!(r#"{{"name":"under","inputs":[{{"name":"power","at":0}}],"knobs":{{"loops":"yes","1.kind":"noise","1.level":-60,"1.sustain":1}},"stack":[{{"sound":{{"name":"over",{routed}}}}}]}}"#)).unwrap());
    p.start(0.0, 1.0);
    assert!(hears(&mut p, 0.5) < 0.01);
    p.input("power", 1.0);
    assert!(hears(&mut p, 0.5) > 0.2, "what lies on top follows");
}

fn band(text: &str) -> Band {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../sounds/");
    Band::new(RATE, &Song::read(text).unwrap(), |f| Patch::read(&std::fs::read_to_string(format!("{dir}{f}.json")).ok()?).ok()).unwrap()
}

/// Every shipped song plays to its end, asks for no memory while it does, and never goes over 1.
#[test]
fn songs_play_to_their_end() {
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../songs")).unwrap().map(|f| f.unwrap().path()).filter(|f| !f.file_stem().is_some_and(|n| n.to_string_lossy().starts_with("private_"))) {
        let mut band = band(&std::fs::read_to_string(&f).unwrap());
        let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
        let (before, mut top, mut blocks) = (ASKED.get(), 0f32, 0);
        while !band.over() {
            band.render(&mut l, &mut r);
            top = l.iter().chain(&r).fold(top, |a, x| a.max(x.abs()));
            blocks += 1;
        }
        assert_eq!(ASKED.get(), before, "{f:?} asked for memory");
        assert!(top > 0.2 && top < 1.0, "{f:?}: {top}");
        assert!((blocks as f64 * 0.01 - band.seconds()).abs() < 0.02 && band.seconds() > 30.0);
    }
}

/// Again and again, softly in and out, and mistakes are said.
#[test]
fn a_song_goes_round_and_fades() {
    let text = r#"{"name":"two","bpm":120,"bars":2,"tracks":[{"sound":"dub_kick","ducks":{"long":0.2},"notes":[[0,0,1],[16,0,1]]},{"sound":"dub_pad","under":0.5,"notes":[[0,0,0.5]]}]}"#;
    let mut b = band(text);
    let bar = |b: &mut Band| {
        let (mut l, mut r) = (vec![0.0; 192_000], vec![0.0; 192_000]);
        b.render(&mut l, &mut r);
        l.iter().fold(0f32, |a, x| a.max(x.abs()))
    };
    b.again(true);
    let first = bar(&mut b);
    let second = bar(&mut b);
    assert!(first > 0.2 && (second / first - 1.0).abs() < 0.1, "{first} {second}");
    b.level(0.0, 1.0);
    bar(&mut b);
    assert_eq!(bar(&mut b), 0.0);
    b.again(false);
    b.level(1.0, 0.0);
    bar(&mut b);
    assert!(b.over());
    assert_eq!(bar(&mut b), 0.0);
    let wrong = |t: &str| Song::read(t).and_then(|s| Band::new(RATE, &s, |_| None).map(|_| ())).unwrap_err();
    assert!(wrong(text).contains("no sound \"dub_kick\""));
    assert!(wrong(r#"{"name":"x","bpm":5,"bars":2,"tracks":[]}"#).contains("bpm"));
    for note in ["[0,1]", "[0,0,1,0]", "[0,0,1,-2]", "[0,0,1,1,3]", "[-1,0,1]", "[7000,0,1]", "[0,0,1,\"2\"]", "[0,0,1,1,{},1]", "[0,200,1]"] {
        assert!(wrong(&format!(r#"{{"name":"x","bpm":100,"bars":2,"tracks":[{{"sound":"a","notes":[{note}]}}]}}"#)).contains("a note of"), "{note}");
    }
    for (of, what) in [(r#""level":10000"#, "level"), (r#""under":1.5"#, "under"), (r#""ducks":{"long":0}"#, "ducks.long"), (r#""ducks":{"long":1,"by":-1}"#, "ducks.by")] {
        assert!(wrong(&format!(r#"{{"name":"x","bpm":100,"bars":2,"tracks":[{{"sound":"a",{of},"notes":[]}}]}}"#)).contains(what), "{of}");
    }
    assert!(wrong(r#"{"name":"x","bpm":100,"bars":2,"push":99,"tracks":[{"sound":"a","notes":[]}]}"#).contains("push"));
    assert!(wrong(r#"{"name":"x","bpm":100,"bars":2,"ride":[[0,1e9]],"tracks":[{"sound":"a","notes":[]}]}"#).contains("ride"));
    // It comes in softly, and each time round it is the same, whatever its notes have turned.
    let text = r#"{"name":"x","bpm":120,"bars":2,"tracks":[{"sound":"calm_keys","notes":[[0,0,1],[8,0,1,1,{"1.level":-60,"2.level":-60,"3.level":-60}]]}]}"#;
    let mut b = band(text);
    b.level(0.0, 0.0);
    b.level(1.0, 3.0);
    let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
    b.render(&mut l, &mut r);
    assert!(l.iter().all(|x| x.abs() < 0.01));
    let mut b = band(text);
    b.again(true);
    let (first, second) = (bar(&mut b), bar(&mut b));
    assert!((second / first - 1.0).abs() < 0.3, "{first} {second}");
}

/// Turned up in one step while it is about to fall asleep, and slow to follow: it comes back, though nothing is turned any more.
#[test]
fn turned_up_at_the_last_moment() {
    for early in 0..60 {
        let (mut pool, engine) = full(&ENGINE.replace("\"ease\":0.5", "\"ease\":1.4"));
        left(&mut pool, engine, 0.02 + 0.005 * early as f32);
        pool.player(engine).unwrap().input("power", 1.0);
        left(&mut pool, engine, 3.0);
        let on = left(&mut pool, engine, 0.3);
        assert!(on > 0.35, "turned up after {early} steps it is lost: {on}");
    }
}

/// A silent thing in a trembling hand does not push out what can be heard, also after it was swung once.
#[test]
fn trembling_takes_no_place() {
    let mut pool = Pool::new(RATE, 8, 2);
    let mut p = Player::new(RATE, 2);
    p.load(&Patch::read(ENGINE).unwrap());
    let engine = pool.add(p).ok().unwrap();
    // One hum at each ear, so that neither hides that the other is gone.
    for i in 0..2 {
        let k = pool.add(hum(200.0 + i as f32)).ok().unwrap();
        pool.ears(k, 0.25 * (1 - i) as f32, 0.25 * i as f32);
        pool.player(k).unwrap().start(0.0, 1.0);
    }
    pool.player(engine).unwrap().start(0.0, 1.0);
    let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
    let mut least = |pool: &mut Pool, seconds: f32, at: &dyn Fn(usize) -> f32| {
        let mut least = f32::MAX;
        for i in 0..(seconds * 100.0) as usize {
            pool.player(engine).unwrap().input("power", at(i));
            pool.render(&mut l, &mut r);
            for side in [&l, &r] {
                least = least.min(side.iter().fold(0f32, |a, x| a.max(x.abs())));
            }
        }
        least
    };
    let trembles = |i: usize| 0.06 * ((i * 7919) % 13) as f32 / 13.0;
    least(&mut pool, 6.0, &trembles);
    let calm = least(&mut pool, 6.0, &|_| 0.0);
    assert!(calm > 0.02, "{calm}");
    let trembling = least(&mut pool, 6.0, &trembles);
    assert!(trembling > calm * 0.9, "{trembling} {calm}");
    least(&mut pool, 0.5, &|_| 1.0);
    least(&mut pool, 20.0, &trembles);
    let trembling = least(&mut pool, 6.0, &trembles);
    assert!(trembling > calm * 0.9, "after a swing: {trembling} {calm}");
}

/// What swells once in fifteen seconds is not forgotten in its trough.
#[test]
fn a_slow_swell_comes_back() {
    let swell = r#"{"name":"swell","inputs":[{"name":"wind","at":0}],"knobs":{"loops":"yes","lfo1.rate":0.067,"1.kind":"tone","1.pitch":300,"1.sustain":1,"1.level":-32},"routes":[{"from":"lfo1","to":"1.level","by":0.38}]}"#;
    let (mut pool, key) = full(swell);
    let mut alone = Player::new(RATE, 2);
    alone.load(&Patch::read(swell).unwrap());
    alone.start(0.0, 1.0);
    let crest = hears(&mut alone, 15.0);
    left(&mut pool, key, 14.0);
    let heard: Vec<f32> = (0..4).map(|_| left(&mut pool, key, 15.0)).collect();
    assert!(crest > 0.2 && heard.iter().all(|x| *x > crest * 0.9), "{crest} {heard:?}");
}

/// Joined, an engine is there without its ignition, and as loud as one that has been going.
#[test]
fn joined_without_its_start() {
    let json = r#"{"name":"engine","knobs":{"loops":"yes","1.kind":"tone","1.pitch":200,"1.sustain":1,"1.attack":0.05,"1.level":-20,"2.kind":"noise","2.sustain":0,"2.decay":0.5,"2.level":0},
        "stack":[{"sound":{"name":"ignition","knobs":{"1.kind":"tone","1.pitch":900,"1.level":0,"1.decay":0.6}}},{"every":3,"loose":0,"delay":1,"sound":{"name":"tick","knobs":{"1.kind":"tone","1.level":-3}}}]}"#;
    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(json).unwrap());
    p.start(0.0, 1.0);
    let started = hears(&mut p, 0.5);
    hears(&mut p, 0.4);
    p.cut();
    p.join(0.0, 1.0);
    let joined = hears(&mut p, 0.5);
    assert!(started > 0.4 && joined < 0.1 && joined > 0.03, "{started} {joined}");
    assert!(hears(&mut p, 1.0) > 0.2, "what comes again still comes");
    p.stop();
    hears(&mut p, 5.0);
    assert!(!p.sounds());
    // Slides, envelopes and sweeps are where they end; what is switched off stays off.
    let glides = r#"{"name":"g","knobs":{"loops":"yes","env1.attack":2,"env1.decay":3,"env1.sustain":0.25,"sweep.fall":4,"lfo1.once":"once","lfo1.rate":0.2,"1.kind":"tone","1.sustain":1,"1.level":-20},
        "routes":[{"from":"env1","to":"1.pitch","by":0.3},{"from":"sweep","to":"1.cutoff","by":0.3}],"stack":[{"off":true,"sound":{"name":"o","knobs":{"loops":"yes","1.kind":"noise","1.sustain":1,"1.level":6}}}]}"#;
    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(glides).unwrap());
    p.join(0.0, 1.0);
    let peak = hears(&mut p, 0.2);
    let (pitch, cutoff) = (find("1.pitch").unwrap(), find("1.cutoff").unwrap());
    let at = [p.seen()[pitch], p.seen()[cutoff], p.movers()[INPUTS]];
    let more = hears(&mut p, 3.0);
    let then = [p.seen()[pitch], p.seen()[cutoff], p.movers()[INPUTS]];
    assert!(at.iter().zip(&then).all(|(a, b)| (a - b).abs() < 0.01 * a.abs().max(0.1)), "{at:?} {then:?}");
    assert!(peak < 0.12 && more < 0.12, "{peak} {more}");
}

/// Tracks come and go with a mood, without asking for memory; what is made to go round has no hole where it begins again.
#[test]
fn a_song_with_moods() {
    let text = r#"{"name":"m","bpm":120,"bars":2,"round":true,"moods":[{"name":"danger","rise":0.5}],"tracks":[{"sound":"calm_pad","notes":[[0,0,0.8,32]]},{"sound":"boss_lead","moods":{"danger":[0.4,0.8]},"notes":[[0,0,0.8,2],[16,0,0.8,2],[20,0,0.8,2]]}]}"#;
    let hear = |b: &mut Band, seconds: f32| {
        let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
        (0..(seconds * 100.0) as usize).map(|_| { b.render(&mut l, &mut r); l.iter().map(|x| x * x).sum::<f32>() / 480.0 }).sum::<f32>() / (seconds * 100.0)
    };
    assert_eq!(Song::read(text).unwrap().moods().collect::<Vec<_>>(), ["danger"]);
    let (mut calm, mut turned, mut bare) = (band(text), band(text), band(&text.replace(r#","moods":{"danger":[0.4,0.8]},"notes":[[0,0,0.8,2],[16,0,0.8,2],[20,0,0.8,2]]"#, r#","notes":[]"#)));
    let before = ASKED.get();
    assert!(!turned.mood("joy", 1.0));
    assert_eq!(hear(&mut calm, 1.0), hear(&mut bare, 1.0), "nothing of it is heard");
    hear(&mut turned, 1.0);
    assert!(turned.mood("danger", 1.0));
    hear(&mut turned, 1.0);
    hear(&mut calm, 1.0);
    let (a, b) = (hear(&mut calm, 1.0), hear(&mut turned, 1.0));
    assert!(b > 1.5 * a, "{a} {b}");
    // Over the seam, four seconds in: again and again, and quiet nowhere.
    calm.rewind();
    calm.again(true);
    hear(&mut calm, 3.0);
    let usual = hear(&mut calm, 0.5);
    let seam = (0..10).map(|_| hear(&mut calm, 0.1)).fold(f32::MAX, f32::min);
    assert!(seam > 0.1 * usual, "{usual} {seam}");
    assert_eq!(ASKED.get(), before, "asked for memory");
    for bad in [r#""moods":{"joy":[0,1]}"#, r#""moods":{"danger":[0.4,0.4]}"#, r#""moods":{"danger":[0,2]}"#] {
        assert!(Song::read(&text.replace(r#""moods":{"danger":[0.4,0.8]}"#, bad)).unwrap_err().contains("follows the mood"), "{bad}");
    }
}

/// Worked out by another thread and copied, a song is what it is without; the level is heard at once, and what comes too late makes no click.
#[test]
fn a_song_from_another_thread() {
    let text = r#"{"name":"two","bpm":120,"bars":2,"tracks":[{"sound":"calm_pulse","notes":[[0,0,1],[4,0,1],[16,0,1]]}]}"#;
    let (mut l, mut r) = ([0.0; 500], [0.0; 500]);
    let mut own = band(text);
    let mut want = Vec::new();
    while !own.over() {
        own.render(&mut l, &mut r);
        want.extend(l);
    }
    let (mut ahead, mut song) = band(text).ahead(0.5);
    assert!(ahead.fill());
    let worker = std::thread::spawn(move || {
        while ahead.fill() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
    let (mut got, before) = (Vec::with_capacity(want.len() + 1000), ASKED.get());
    while !song.over() {
        // Faster than time, but not faster than the other.
        std::thread::sleep(std::time::Duration::from_millis(3));
        song.render(&mut l, &mut r);
        got.extend(l);
    }
    assert_eq!(ASKED.get(), before);
    worker.join().unwrap();
    if song.missed() == 0 {
        assert!(want.iter().zip(&got).all(|(a, b)| a == b));
    }

    // Nobody fills it any more: it dies away.
    let (mut ahead, mut song) = band(text).ahead(0.1);
    ahead.fill();
    let (mut last, mut jump) = (0f32, 0f32);
    for _ in 0..40 {
        song.render(&mut l, &mut r);
        for x in l {
            jump = jump.max((x - last).abs());
            last = x;
        }
    }
    let most = want.windows(2).fold(0f32, |a, w| a.max((w[1] - w[0]).abs()));
    assert!(song.missed() > 10_000 && last == 0.0 && jump <= most * 1.01, "{jump} {most}");
    // Level, and nobody listening.
    let (_ahead, mut soft) = { let (mut a, s) = band(text).ahead(1.0); a.fill(); (a, s) };
    soft.level(0.0, 0.0);
    soft.level(1.0, 1.0);
    soft.render(&mut l, &mut r);
    assert!(l.iter().zip(&want).all(|(a, b)| a.abs() <= b.abs() * 0.011 + 1e-6), "comes in softly");
    song.level(0.0, 0.0);
    song.render(&mut l, &mut r);
    ahead.fill();
    song.render(&mut l, &mut r);
    assert_eq!(l, [0.0; 500]);
    drop(song);
    assert!(!ahead.fill());
}

/// The boost comes each time it is switched on, once, and not with the start; what goes on lasts as long as it is on.
#[test]
fn what_waits_for_an_input() {
    let make = |on_top: &str| format!(r#"{{"name":"e","inputs":[{{"name":"boost","at":0}}],"knobs":{{"loops":"yes","1.kind":"tone","1.sustain":1,"1.level":-60}},"stack":[{{"when":"boost","sound":{{"name":"b","knobs":{on_top}}}}}]}}"#);
    let once = make(r#"{"1.kind":"tone","1.pitch":440,"1.decay":0.1,"1.level":-6}"#);
    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(&once).unwrap());
    p.start(0.0, 1.0);
    assert!(hears(&mut p, 0.5) < 0.01, "not with the start");
    for _ in 0..2 {
        p.input("boost", 1.0);
        assert!(hears(&mut p, 0.3) > 0.1);
        hears(&mut p, 1.0);
        // Still on, and trembling about the half.
        for v in [0.45, 0.55, 0.4, 1.0] {
            p.input("boost", v);
            assert!(hears(&mut p, 0.2) < 0.01, "once");
        }
        p.input("boost", 0.0);
        assert!(hears(&mut p, 0.2) < 0.01);
    }
    p.input("boost", 1.0);
    p.join(0.0, 1.0);
    assert!(hears(&mut p, 0.5) < 0.01, "on already");

    let mut p = Player::new(RATE, 1);
    p.load(&Patch::read(&make(r#"{"loops":"yes","1.kind":"tone","1.pitch":440,"1.sustain":1,"1.release":0.1,"1.level":-6}"#)).unwrap());
    p.start(0.0, 1.0);
    assert!(hears(&mut p, 0.5) < 0.01);
    p.input("boost", 1.0);
    hears(&mut p, 2.0);
    assert!(hears(&mut p, 0.2) > 0.1);
    p.input("boost", 0.0);
    hears(&mut p, 1.0);
    assert!(hears(&mut p, 0.2) < 0.01);

    assert!(Patch::read(&once.replace(r#""when":"boost""#, r#""when":"bost""#)).unwrap_err().contains("bost"));
    assert!(Patch::read(&once.replace(r#""when":"boost""#, r#""when":"boost","every":2"#)).unwrap_err().contains("not both"));
}
