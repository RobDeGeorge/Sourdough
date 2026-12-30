//! Works a song out into raw samples (32-bit floats, left and right by turns), and says what it costs.   cargo run --release --example song -- still_water out.raw
use sound_bench::{Band, Patch, Song};
use std::io::Write;

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or("still_water".into());
    let read = |f: String| std::fs::read_to_string(format!("{}/../{f}.json", env!("CARGO_MANIFEST_DIR")));
    let song = Song::read(&read(format!("songs/{name}")).unwrap()).unwrap();
    let held = || std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<f64>().ok()).unwrap_or(0.0) * 4096.0 / 1e6;
    let before = held();
    let mut band = Band::new(48000.0, &song, |f| Patch::read(&read(format!("sounds/{f}")).ok()?).ok()).unwrap();
    let (mut l, mut r, mut all) = ([0.0; 480], [0.0; 480], Vec::new());
    // Once round, or what is only reserved is not counted.
    let mut after = 0.0;
    let (mut took, mut worst) = (0.0, 0f64);
    while !band.over() {
        let t = std::time::Instant::now();
        band.render(&mut l, &mut r);
        let t = t.elapsed().as_secs_f64();
        (took, worst) = (took + t, worst.max(t));
        after = held() - before - all.len() as f64 / 1e6;
        all.extend(l.iter().zip(&r).flat_map(|(l, r)| [l.to_le_bytes(), r.to_le_bytes()]).flatten());
    }
    println!("the band itself holds {after:.0} MB; all of the song would be {:.0} MB", band.seconds() * 48000.0 * 8.0 / 1e6);
    println!("{name}: {:.0} s, {:.1} % of a core on average, {:.1} % at its dearest 10 ms", band.seconds(), 100.0 * took / band.seconds(), 100.0 * worst / 0.01);
    if let Some(to) = args.next() {
        std::fs::File::create(to).unwrap().write_all(&all).unwrap();
    }
}
