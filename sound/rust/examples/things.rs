//! A listening test for things: cargo run --release --example things
//! Writes things.wav and prints what is heard when.
mod common;
use nature_sound::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bank = Bank::new();
    bank.add(packs::THINGS)?;
    let (mut c, mut m) = engine(Config { space: Space::OpenAir, ..Config::default() }, bank);
    let mut out: Vec<f32> = vec![];
    let knock = |on, size, force| Event::Knock { on, size, force };
    let soft_to_hard = |on, size| [knock(on, size, 0.1), knock(on, size, 0.4), knock(on, size, 0.7), knock(on, size, 1.0)];
    use Matter::*;
    let parts: [(&str, &[Event], f32); 9] = [
        ("a small wooden thing", &soft_to_hard(Wood, 0.2), 0.6),
        ("a crate", &soft_to_hard(Wood, 0.5), 0.7),
        ("a boat against the dock", &soft_to_hard(Wood, 1.0), 1.0),
        ("stones", &soft_to_hard(Stone, 0.3), 0.6),
        ("rungs", &soft_to_hard(Metal, 0.15), 0.6),
        ("a ship's hull", &soft_to_hard(Metal, 1.0), 1.6),
        ("hinges, then the door", &[Event::Creak { size: 0.0 }, Event::Creak { size: 0.0 }, Event::Door, Event::Door], 1.6),
        ("timbers", &[Event::Creak { size: 1.0 }, Event::Creak { size: 1.0 }, Event::Creak { size: 0.7 }], 2.2),
        ("a rope at the mast", &[Event::Rope, Event::Rope, Event::Rope], 1.5),
    ];
    for (name, events, gap) in parts {
        println!("{:5.1} s  {name}", out.len() as f32 / 96000.0);
        let place = Place::at([0.5, -1.2, -1.5]);
        for e in events {
            c.happen(place, *e)?;
            let mut buf = [0.0; 960];
            for _ in 0..(gap * 100.0) as usize {
                c.update();
                m.render(&mut buf);
                out.extend_from_slice(&buf);
            }
        }
    }
    common::wav("things.wav", &out)?;
    println!("wrote things.wav");
    Ok(())
}
