//! How much of one processor core each sound takes: cargo run --release --example cost
use nature_sound::*;
use std::time::Instant;
fn main() {
    let mut bank = Bank::new();
    for p in ["rain", "wind", "fire", "sea", "stream", "falls", "birds", "owl", "crickets", "gull", "things", "footsteps"] {
        bank.add(&std::fs::read(format!("packs/{p}.nspk")).unwrap()).unwrap();
    }
    let t = Instant::now();
    let _ = engine(Config::default(), bank.clone());
    println!("getting ready: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    let fire = Sound::Fire(Fire::default());
    let walk = Sound::Walker(Step::default());
    let run = Sound::Walker(Step { pace: 180.0, gear: 1.0, ..Step::default() });
    let (rain, wind) = (Sound::Rain(Rain::default()), Sound::Wind(Wind::default()));
    let storm = Sound::Rain(Rain { intensity: 1.0, drips: 1.0, on: RainOn::Roof });
    let mixes: [(&str, Vec<Sound>); 23] = [
        ("nothing (echo only)", vec![]), ("rain", vec![rain]), ("heaviest rain", vec![storm]), ("wind", vec![wind]), ("fire", vec![fire]), ("sea", vec![Sound::Sea(Sea { period: 3.0, ..Sea::default() })]), ("stream", vec![Sound::Stream(Stream::default())]), ("waterfall", vec![Sound::Falls(Falls::default())]), ("4 birds", vec![Sound::Birds(Birds::default())]), ("one bird in its tree", vec![Sound::Birds(Birds { count: 1, activity: 1.0, kind: Some(BirdKind::Wren), hush: 0.0 })]), ("12 trees with a bird", vec![Sound::Birds(Birds { count: 1, activity: 0.6, kind: Some(BirdKind::Robin), hush: 0.0 }); 12]), ("owl", vec![Sound::Owl(Owl::default())]), ("crickets", vec![Sound::Crickets(Crickets::default())]), ("water under a boat", vec![Sound::Laps(Laps::default())]), ("walker", vec![walk]), ("runner", vec![run]), ("walker in puddles", vec![Sound::Walker(Step { wet: 1.0, ..Step::default() })]), ("walker in mud", vec![Sound::Walker(Step { surface: Surface::Mud, ..Step::default() })]),
        ("a camp: rain, wind, 2 fires, 6 walkers", [vec![rain, wind, fire, fire], vec![walk; 6]].concat()),
        ("32 fires", vec![fire; 32]),
        ("12 fires", vec![fire; 12]),
        ("12 fires in a real place", vec![fire; 12]),
        ("a walker in a real place", vec![walk]),
    ];
    for (name, sounds) in mixes {
        // the same sound three times, keeping the quickest time for each buffer, so that other programs
        // on this computer do not count
        let mut best = vec![f64::INFINITY; 700];
        let mut start = f64::INFINITY;
        for _ in 0..3 {
            let (mut c, mut m) = engine(Config { space: Space::Forest, ..Config::default() }, bank.clone());
            let t = Instant::now();
            for (i, s) in sounds.iter().enumerate() {
                let id = c.play(*s, Place::at([i as f32 * 0.5, 0.0, -2.0])).unwrap();
                if name.contains("real place") {
                    use nature_sound::rays::{Arrival, Heard, Room};
                    let way = |delay: f32| Arrival { delay, from: [1.0, 0.0, 0.0], gain: [0.1; 3], over: [0.0; 3] };
                    let h = Heard { direct: way(0.02), bent: false, echoes: (1..7).map(|n| (way(0.02 + n as f32 * 0.021), "rock")).collect() };
                    c.paths(id, Paths::from(&h));
                    c.room(Some(Room { decay: [1.5, 1.0, 0.5], level: [0.5; 3], path: 5.0, open: 0.0 }));
                }
            }
            start = start.min(t.elapsed().as_secs_f64() * 1e3 / sounds.len().max(1) as f64);
            let mut out = [0.0; 1024];
            for b in &mut best {
                c.update();
                let t = Instant::now();
                m.render(&mut out);
                *b = b.min(t.elapsed().as_secs_f64());
            }
        }
        let (total, worst, n) = (best.iter().sum::<f64>(), best.iter().skip(2).cloned().fold(0.0, f64::max), best.len());
        println!("{name:40} {:5.1}% of a core, slowest {:.2} of {:.1} ms, starting one takes {start:.2} ms", total / (n as f64 * 512.0 / 48000.0) * 100.0, worst * 1e3, 512.0 / 48.0);
    }
}
