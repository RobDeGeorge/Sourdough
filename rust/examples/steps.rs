//! A listening test for footsteps: cargo run --release --example steps
//! Writes steps.wav and prints what is heard when.
mod common;
use nature_sound::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use Motion::*;
    use Surface::*;
    let mut bank = Bank::new();
    bank.add(packs::FOOTSTEPS)?;
    let (mut c, mut m) = engine(Config { space: Space::OpenAir, ..Config::default() }, bank);
    let feet = c.play(Sound::Feet, Place::at([0.0, -1.2, -1.0]).volume(0.8))?;
    let mut out: Vec<f32> = vec![];
    let mut wait = |c: &mut Control, sec: f32| {
        let mut buf = [0.0; 960];
        for _ in 0..(sec * 100.0) as usize {
            c.update();
            m.render(&mut buf);
            out.extend_from_slice(&buf);
        }
        out.len() as f32 / 96000.0
    };
    let base = Step { cloth: 0.3, gear: 0.0, ..Step::default() };
    let wet = |surface, wet| Step { surface, wet, ..base };
    let on = |surface| Step { surface, ..base };
    // name, step, movements, seconds between them
    let parts: [(&str, Step, &[Motion], f32); 20] = [
        ("dry pavement", on(Pavement), &[Walk; 8], 0.55),
        ("pavement after rain", wet(Pavement, 0.3), &[Walk; 8], 0.55),
        ("pavement, puddles", wet(Pavement, 1.0), &[Walk; 8], 0.55),
        ("grass", on(Grass), &[Walk; 8], 0.55),
        ("soggy ground", on(Mud), &[Walk; 10], 0.62),
        ("mud", wet(Mud, 0.5), &[Walk; 10], 0.62),
        ("deep mud", wet(Mud, 1.0), &[Walk; 10], 0.7),
        ("running in mud", Step { pace: 160.0, force: 0.8, ..wet(Mud, 0.5) }, &[Walk; 8], 0.37),
        ("jump and land, mud", wet(Mud, 0.5), &[Jump, Land, Jump, Land], 0.8),
        ("shallow water", on(Water), &[Walk; 10], 0.62),
        ("running in water", Step { pace: 160.0, force: 0.8, ..on(Water) }, &[Walk; 8], 0.37),
        ("jump and land, water", on(Water), &[Jump, Land, Jump, Land], 0.8),
        ("wooden stairs, up", on(Wood), &[Up; 9], 0.5),
        ("wooden stairs, down", on(Wood), &[Down; 9], 0.42),
        ("turning on gravel", on(Gravel), &[Turn; 5], 0.5),
        ("turning on pavement", on(Pavement), &[Turn; 5], 0.5),
        ("scuffs on pavement", on(Pavement), &[Scuff; 4], 0.7),
        ("jump and land, wood", on(Wood), &[Jump, Land, Jump, Land], 0.75),
        ("jump and land, gravel", on(Gravel), &[Jump, Land, Jump, Land], 0.75),
        ("running, then stopping short on gravel", Step { pace: 165.0, force: 0.8, ..on(Gravel) }, &[Walk, Walk, Walk, Walk, Walk, Walk, Walk, Scuff], 0.36),
    ];
    let mut now = 0.0;
    for (name, step, motions, gap) in parts {
        println!("{now:5.1} s  {name}");
        for (i, &motion) in motions.iter().enumerate() {
            c.step(feet, Step { motion, ..step });
            wait(&mut c, gap * (1.0 + 0.03 * (i as f32 * 2.4).sin()));
        }
        now = wait(&mut c, 0.9);
    }
    common::wav("steps.wav", &out)?;
    println!("wrote steps.wav");
    Ok(())
}
