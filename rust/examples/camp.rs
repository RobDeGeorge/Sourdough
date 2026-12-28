//! A short scene written to a file: cargo run --release --example camp -- camp.wav
use nature_sound::*;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bank = Bank::new();
    for p in ["rain", "wind", "fire", "footsteps"] {
        bank.add(&std::fs::read(format!("{}/packs/{p}.nspk", env!("CARGO_MANIFEST_DIR")))?)?;
    }
    let (mut c, mut m) = engine(Config { space: Space::Forest, ..Config::default() }, bank);
    c.play(Sound::Fire(Fire::default()), Place::at([0.0, -1.2, -2.5]))?;
    c.play(Sound::Wind(Wind { strength: 0.3, ..Wind::default() }), Place::everywhere().volume(0.5))?;
    let feet = c.play(Sound::Feet, Place::at([0.0; 3]))?;
    let mut rain = None;
    let (fps, mut out, mut next) = (60, vec![], 0.5);
    for f in 0..36 * fps {
        let t = f as f64 / fps as f64;
        // someone walks two circles around you: gravel first, then dry leaves, then a run over wood
        let a = (t * 0.55) as f32;
        c.place(feet, Place::at([a.sin() * 3.0, -1.6, -a.cos() * 3.0]));
        let (surface, pace) = if t < 12.0 { (Surface::Gravel, 104.0) } else if t < 22.0 { (Surface::DryLeaves, 100.0) } else { (Surface::Wood, 160.0) };
        if t >= next && t < 28.0 {
            c.step(feet, Step { surface, pace, ..Step::default() });
            next += 60.0 / pace as f64;
        }
        if f == 14 * fps {
            rain = Some(c.play(Sound::Rain(Rain { intensity: 0.45, ..Rain::default() }), Place::everywhere().volume(0.6))?);
        }
        if f == 29 * fps {
            // indoors: the weather is muffled, and the room answers
            c.space(Space::Room);
            c.place(rain.unwrap(), Place::everywhere().volume(0.6).blocked(0.7));
        }
        c.update();
        let mut buf = [0.0; 1600];
        m.render(&mut buf);
        out.extend(buf);
    }
    let n = out.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + n as usize);
    w.extend(b"RIFF");
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    w.extend(48000u32.to_le_bytes());
    w.extend(192000u32.to_le_bytes());
    w.extend(b"\x04\0\x10\0data");
    w.extend(n.to_le_bytes());
    w.extend(out.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()));
    let path = std::env::args().nth(1).unwrap_or("camp.wav".into());
    std::fs::write(&path, w)?;
    println!("wrote {path}");
    Ok(())
}
