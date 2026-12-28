//! A listening test for headphones: cargo run --release --example around
//! Writes around.wav. Seconds 0-14: someone walks round you once, from ahead to your right, behind you and back.
//! 15-25: a fire passes over your head from ahead to behind. 26-40: the walk again, made for speakers.
use nature_sound::*;
use std::{f32::consts::PI, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bank = Bank::new();
    bank.add(packs::FIRE)?;
    bank.add(packs::FOOTSTEPS)?;
    let (mut c, mut m) = engine(Config { space: Space::Forest, air: 0.1, ..Config::default() }, bank);
    let mut out: Vec<f32> = vec![];
    let mut part = |c: &mut Control, sound, sec: f32, path: &dyn Fn(f32) -> [f32; 3]| {
        let id = c.play(sound, Place::at(path(0.0)).size(0.1).volume(0.65)).unwrap();
        let mut buf = [0.0; 960];
        for i in 0..(sec * 100.0) as usize + 100 {
            let t = i as f32 / 100.0;
            if t < sec {
                c.place(id, Place::at(path(t / sec)).size(0.1).volume(0.65));
            } else {
                c.stop(id);
            }
            c.update();
            m.render(&mut buf);
            out.extend_from_slice(&buf);
        }
    };
    let walk = Sound::Walker(Step { surface: Surface::Gravel, ..Step::default() });
    let circle = |u: f32| [(u * 2.0 * PI).sin() * 2.5, -1.4, -(u * 2.0 * PI).cos() * 2.5];
    let over = |u: f32| [0.0, (u * PI).sin() * 2.5, -(u * PI).cos() * 2.5];
    part(&mut c, walk, 14.0, &circle);
    part(&mut c, Sound::Fire(Fire { size: 0.4, crackle: 0.9 }), 10.0, &over);
    c.hearing(Hearing::Speakers);
    part(&mut c, walk, 14.0, &circle);

    let mut f = std::io::BufWriter::new(std::fs::File::create("around.wav")?);
    let n = out.len() as u32 * 2;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + n).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    for v in [16u32, 2 << 16 | 1, 48000, 48000 * 4, 16 << 16 | 4] {
        f.write_all(&v.to_le_bytes())?;
    }
    f.write_all(b"data")?;
    f.write_all(&n.to_le_bytes())?;
    for x in out {
        f.write_all(&((x * 32767.0) as i16).to_le_bytes())?;
    }
    println!("wrote around.wav");
    Ok(())
}
