//! Every sound that ships: it is heard, it ends, it never breaks, and playing it never asks for memory.
use sound_bench::{COUNT, LAYERS, Patch, Player, knob};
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
        (r#"{"name":"x","prints":{"1":{"hop":0.01,"rows":["zz"]}}}"#, "letters long"),
    ] {
        let e = Patch::read(text).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}
