//! The audio thread must never ask the system for memory, because that can make the sound stutter.
use nature_sound::*;
use std::{alloc::{GlobalAlloc, Layout, System}, cell::Cell};

thread_local!(static WATCH: Cell<Option<u32>> = const { Cell::new(None) });
struct Watched;
fn count() {
    let _ = WATCH.try_with(|w| w.set(w.get().map(|n| n + 1)));
}
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { count(); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { count(); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { count(); System.realloc(p, l, n) }
}
#[global_allocator]
static A: Watched = Watched;

#[test]
fn the_audio_thread_never_touches_memory_management() {
    let mut bank = Bank::new();
    for p in ["rain", "wind", "fire", "sea", "stream", "falls", "birds", "owl", "crickets", "gull", "things", "footsteps"] {
        bank.add(&std::fs::read(format!("packs/{p}.nspk")).unwrap()).unwrap();
    }
    let (mut c, mut m) = engine(Config::default(), bank);
    let mut ids = std::collections::VecDeque::new();
    let mut out = vec![0.0; 1600];
    let (mut worst, mut total) = (0.0f64, 0.0);
    for f in 0..1800 {
        let p = Place::at([(f % 40) as f32 - 20.0, 0.0, -3.0]);
        if f % 10 == 0 {
            let s = match f / 10 % 12 {
                0 => Sound::Rain(Rain { intensity: 1.0, drips: 1.0, on: RainOn::Roof }),
                1 => Sound::Wind(Wind { whistle: 1.0, ..Wind::default() }),
                2 => Sound::Fire(Fire { size: 1.0, crackle: 1.0, snaps: 0.2 }),
                3 => Sound::Sea(Sea { size: 1.0, period: 3.0, foam: 1.0 }),
                4 => Sound::Stream(Stream { flow: 1.0, ..Stream::default() }),
                5 => Sound::Falls(Falls::default()),
                6 => Sound::Birds(Birds { count: 10, activity: 1.0, ..Birds::default() }),
                7 => Sound::Birds(Birds { count: 1, activity: 1.0, kind: Some(BirdKind::Wren), hush: 0.0 }),
                8 => Sound::Crickets(Crickets { count: 24, warmth: 36.0, hush: 0.0 }),
                9 => Sound::Gull(Gull::default()),
                10 => Sound::Laps(Laps { chop: 1.0 }),
                _ => Sound::Walker(Step { pace: 180.0, gear: 1.0, ..Step::default() }),
            };
            ids.push_back(c.play(s, p).unwrap());
            if ids.len() > 12 {
                c.stop(ids.pop_front().unwrap());
            }
        }
        // every sound takes real ways, and they change all the time
        let h = nature_sound::rays::Heard {
            direct: nature_sound::rays::Arrival { delay: 0.01 + (f % 50) as f32 * 0.002, from: [1.0, 0.0, 0.0], gain: [0.1; 3], over: [0.0; 3] },
            bent: false,
            echoes: (0..6).map(|i| (nature_sound::rays::Arrival { delay: 0.03 * (i + 1 + f / 30 % 3) as f32, from: [0.0, 0.0, 1.0], gain: [0.05; 3], over: [0.0; 3] }, "rock")).collect(),
        };
        ids.iter().for_each(|id| c.paths(*id, Paths::from(&h)));
        c.room((f % 400 < 300).then_some(nature_sound::rays::Room { decay: [1.0; 3], level: [0.5; 3], path: 5.0, open: 0.1 }));
        if f % 6 == 0 {
            let surface = [Surface::Wood, Surface::Mud, Surface::Gravel, Surface::Water, Surface::Grass][f / 6 % 5];
            let motion = [Motion::Walk, Motion::Up, Motion::Down, Motion::Turn, Motion::Scuff, Motion::Jump, Motion::Land][f / 6 % 7];
            let _ = c.step_at(p, Step { surface, motion, wet: (f % 4) as f32 / 2.0, ..Step::default() });
        }
        if f % 9 == 0 {
            let _ = c.happen(p, [Event::Splash { size: 1.0 }, Event::Drip { size: 0.4 }, Event::Oar { pull: true }, Event::Oar { pull: false }, Event::Door, Event::Creak { size: 1.0 }, Event::Rope, Event::Knock { on: Matter::Metal, size: 1.0, force: 1.0 }, Event::Knock { on: Matter::Wood, size: 1.0, force: 1.0 }][f / 9 % 9]);
        }
        if f % 40 == 0 {
            for &id in &ids {
                c.wave(id, (f % 7) as f64, 0.8); // only a sea listens
                c.call(id); // and only animals to this
            }
        }
        if f % 25 == 0 {
            c.space(Space::ALL[f / 25 % 10]);
        }
        c.place(ids[f % ids.len()], p);
        c.update();
        let t = std::time::Instant::now();
        WATCH.with(|w| w.set(Some(0)));
        m.render(&mut out);
        let n = WATCH.with(|w| w.take()).unwrap();
        assert_eq!(n, 0, "frame {f}");
        let t = t.elapsed().as_secs_f64();
        worst = worst.max(t);
        total += t;
    }
    println!("about 13 sounds at once: {:.0}% of one core on average, slowest 16.7 ms frame took {:.1} ms", total / 30.0 * 100.0, worst * 1e3);
}
