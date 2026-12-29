//! `cargo run --release --example raw -- out.f32`: the waterfall alone, thirty seconds, raw stereo f32 at 44100, to set beside
//! `node render.js falls 30 out.wav` of the engine.
fn main() {
    let voices = wild_sound::Voices::new(44100).unwrap();
    let mut voice = voices.voice(wild_sound::Kind::Falls { flow: 0.55, height: 0.6 }, 5).unwrap();
    let mut out = Vec::new();
    for _ in 0..44100 * 30 / 128 {
        let (mut l, mut r) = ([0.0; 128], [0.0; 128]);
        voice.render(&mut l, &mut r);
        out.extend(l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes));
    }
    std::fs::write(std::env::args().nth(1).unwrap(), out).unwrap();
}
