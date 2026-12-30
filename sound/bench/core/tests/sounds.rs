//! Every sound that ships: it is heard, it ends, it never breaks, and playing it never asks for memory.
use sound_bench::{COUNT, INPUTS, LAYERS, Patch, Player, find, knob};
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
        (r#"{"name":"x","prints":{"1":{"hop":0.01,"rows":["zz"]}}}"#, "letters long"),
    ] {
        let e = Patch::read(text).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}
