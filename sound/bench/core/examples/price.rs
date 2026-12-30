//! What each sound costs, in percent of one core at 48 kHz, while it sounds.   cargo run --release --example price
//! With --readme it writes the table into ../README.md. Do it when nothing else is running.
//! Each is played three times and the cheapest counts, since whatever else the computer does only adds. Loops: all inputs full.
use sound_bench::{Patch, Player};
use std::time::Instant;

const RATE: f32 = 48000.0;

fn price(patch: &Patch) -> (f64, f64) {
    let mut p = Player::new(RATE, 3);
    p.load(patch);
    patch.inputs.iter().enumerate().for_each(|(i, _)| p.input_at(i, 1.0));
    let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
    p.start(0.0, 1.0);
    let (mut all, mut n, mut tenth, mut top) = (0.0, 0, 0.0, 0f64);
    while p.sounds() && n < 800 {
        let t = Instant::now();
        p.render(&mut l, &mut r);
        let t = t.elapsed().as_secs_f64();
        std::hint::black_box((&l, &r));
        all += t;
        tenth += t;
        n += 1;
        if n % 10 == 0 {
            top = top.max(tenth / 0.1);
            tenth = 0.0;
        }
    }
    (100.0 * all / (n as f64 * 0.01), 100.0 * top)
}

fn main() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../sounds");
    let best = |p: &Patch| (0..5).map(|_| price(p)).fold((f64::MAX, f64::MAX), |a, b| (a.0.min(b.0), a.1.min(b.1)));
    let mut rows: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")).map(|path| {
        let patch = Patch::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let full = best(&patch);
        // The cheaper settings matter for the dear ones only.
        let lean = (full.0 > 2.5).then(|| [4, 3].map(|v| best(&patch.clone().lean(v)).0));
        let alone = (full.0 > 2.5 && !patch.stack.is_empty()).then(|| best(&Patch { stack: Vec::new(), ..patch.clone().lean(3) }).0);
        (path.file_stem().unwrap().to_string_lossy().into_owned(), full, lean, alone)
    }).collect();
    rows.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let some = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.1}"));
    let mut table = String::from("| Sound | on average | dearest 0.1 s | `lean(4)` | `lean(3)` | `lean(3)`, no stack |\n|---|--:|--:|--:|--:|--:|\n");
    for (name, (mean, top), lean, alone) in &rows {
        table += &format!("| {name} | {mean:.1} | {top:.1} | {} | {} | {} |\n", some(lean.map(|l| l[0])), some(lean.map(|l| l[1])), some(*alone));
    }
    print!("{table}");
    if std::env::args().any(|a| a == "--readme") {
        let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../README.md");
        let text = std::fs::read_to_string(at).unwrap();
        let (before, rest) = text.split_once("<!-- prices -->\n").unwrap();
        let (_, after) = rest.split_once("<!-- /prices -->").unwrap();
        std::fs::write(at, format!("{before}<!-- prices -->\n{table}<!-- /prices -->{after}")).unwrap();
    }
}
