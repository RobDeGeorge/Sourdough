//! A listening test for small water: cargo run --release --example water
//! Writes water.wav and prints what is heard when.
mod common;
use nature_sound::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bank = Bank::new();
    bank.add(packs::FOOTSTEPS)?;
    let (mut c, mut m) = engine(Config { space: Space::OpenAir, ..Config::default() }, bank);
    let mut out: Vec<f32> = vec![];
    let splash = |size| Event::Splash { size };
    let parts: [(&str, &[Event], f32); 6] = [
        ("pebbles", &[splash(0.05); 5], 0.9),
        ("stones", &[splash(0.3); 4], 1.4),
        ("somebody jumps in", &[splash(1.0); 3], 2.5),
        ("drops, small to large", &[Event::Drip { size: 0.0 }, Event::Drip { size: 0.2 }, Event::Drip { size: 0.4 }, Event::Drip { size: 0.6 }, Event::Drip { size: 0.8 }, Event::Drip { size: 1.0 }], 0.8),
        ("rowing", &[Event::Oar { pull: true }, Event::Oar { pull: false }, Event::Oar { pull: true }, Event::Oar { pull: false }, Event::Oar { pull: true }, Event::Oar { pull: false }], 1.3),
        ("water under a boat", &[], 12.0),
    ];
    for (name, events, gap) in parts {
        println!("{:5.1} s  {name}", out.len() as f32 / 96000.0);
        let place = Place::at([0.5, -1.2, -1.5]);
        let laps = events.is_empty().then(|| c.play(Sound::Laps(Laps::default()), place)).transpose()?;
        for i in 0..events.len().max(1) {
            if let Some(e) = events.get(i) {
                c.happen(place, *e)?;
            }
            let mut buf = [0.0; 960];
            for _ in 0..(gap * 100.0) as usize {
                c.update();
                m.render(&mut buf);
                out.extend_from_slice(&buf);
            }
        }
        if let Some(id) = laps {
            c.stop(id);
        }
    }
    common::wav("water.wav", &out)?;
    println!("wrote water.wav");
    Ok(())
}
