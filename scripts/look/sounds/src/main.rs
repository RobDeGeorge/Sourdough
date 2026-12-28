// The desktop's sounds written to files, to lay beside the browser's: parts <out dir>
#[path = "../../../../src/ui/synth.rs"]
mod synth;
use synth::{Air, Engine, Synth};
use web_audio_api::context::{BaseAudioContext, OfflineAudioContext};
const R: f32 = 48000.0;
fn write(name: &str, seconds: f32, act: &dyn Fn(&mut Synth<OfflineAudioContext>, f64)) {
    let mut s = Synth::new(OfflineAudioContext::new(2, (R * seconds) as usize, R), 4242);
    s.set_volume(1.0);
    let mut t = 0.0;
    while t < seconds as f64 { s.tick(t); act(&mut s, t); t += 0.05; }
    let began = std::time::Instant::now();
    let b = s.ctx.start_rendering_sync();
    let took = began.elapsed().as_secs_f32();
    let (l, r) = (b.get_channel_data(0), b.get_channel_data(1));
    let raw: Vec<u8> = l.iter().zip(r).flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat()).collect();
    std::fs::write(name, raw).unwrap();
    println!("{name}: {:.1} % of one core", 100.0 * took / seconds);
}
fn main() {
    let out = std::env::args().nth(1).unwrap(); std::fs::create_dir_all(&out).unwrap();
    // With a second word only what has that in its name.
    let only = std::env::args().nth(2).unwrap_or_default();
    let write = |name: &str, seconds: f32, act: &dyn Fn(&mut Synth<OfflineAudioContext>, f64)| if name.rsplit('/').next().unwrap().contains(&only) { write(name, seconds, act) };
    let still = Air { facing: [1.0, 0.0, 0.0], sea_way: [0.0, 0.0, -1.0], sea_wide: 0.4, fire_way: [0.7, 0.0, 0.7], ..Default::default() };
    for (name, air) in [("bed-sea", Air { sea: 0.8, ..still }), ("bed-wind", Air { wind: 0.8, grass: 0.8, ..still }), ("bed-crickets", Air { crickets: 0.8, ..still }), ("bed-fire", Air { fire: 0.8, ..still }), ("bed-indoors", Air { sea: 0.5, wind: 0.5, fire: 0.6, indoors: 1.0, ..still }), ("all", Air { sea: 0.6, wind: 0.6, grass: 0.6, crickets: 0.6, fire: 0.6, ..still })] {
        write(&format!("{out}/{name}.f32"), 40.0, &|s, _| { s.air(air); if name == "all" { s.engine(Engine { power: 0.6, burn: 0.0, speed: 15.0, near: 0.7, way: [0.0, 0.0, -1.0], inside: false }) } });
    }
    // Rain: beginning, in the open, by the door of a house, in a tent, deep in a house, and in the cave.
    for (name, rain, roof, indoors) in [("rain-few", 0.06, 0.0, 0.0), ("rain-open", 1.0, 0.0, 0.0), ("rain-shed", 0.55, 0.75, 0.0), ("rain-tent", 0.6, 1.0, 0.0), ("rain-house", 0.35, 0.8, 1.0), ("rain-cave", 0.02, 0.0, 0.9)] {
        write(&format!("{out}/{name}.f32"), 24.0, &|s, _| s.air(Air { rain, roof, indoors, wind: 0.3, ..still }));
    }
    write(&format!("{out}/bed-ship.f32"), 40.0, &|s, _| { s.air(still); s.engine(Engine { power: 0.6, burn: 0.0, speed: 15.0, near: 0.7, way: [0.0, 0.0, -1.0], inside: false }) });
    write(&format!("{out}/bed-ship-hurry.f32"), 40.0, &|s, _| { s.air(still); s.engine(Engine { power: 1.0, burn: 1.0, speed: 30.0, near: 0.7, way: [0.0, 0.0, -1.0], inside: false }) });
    // The pan by the camp fire from a metre and a half, as `fries` in hearing.rs has it, and the fire alone.
    let near = Air { fire: 0.8, ..still };
    write(&format!("{out}/pan-fire-alone.f32"), 30.0, &|s, _| s.air(near));
    write(&format!("{out}/pan-with-fire.f32"), 30.0, &|s, _| s.air(Air { pan: 0.53, ..near }));
    // A slide as hearing.rs lays it down, and running beside it.
    for (name, what, apart) in [("run-slide_soft", "slide_soft", 3), ("run-slide_hard", "slide_hard", 3), ("run-step_grass", "step_grass", 6), ("run-step_stone", "step_stone", 6)] {
        write(&format!("{out}/{name}.f32"), 6.0, &|s, t| { let n = (t / 0.05).round() as u32; if n % apart == 0 && n % 60 < 30 { s.play(what, 0.8, [0.0, -1.0, 0.0]); } });
    }
    // What hums in one place, close by, beside the fire and the sea as they are close by.
    for (what, _, _) in synth::HUMS { write(&format!("{out}/hum-{what}.f32"), 30.0, &|s, _| s.hum(what, 1.0, [0.7, 0.0, 0.7])); }
    // In the rock: a step and a blow, with its answer.
    for what in ["step_stone", "clang"] { write(&format!("{out}/hollow-{what}.f32"), 36.0, &|s, t| { s.hum("hollow", 1.0, [0.0, 1.0, 0.0]); if (t / 0.05).round() as u32 % 60 == 10 { s.play(what, 1.0, [1.0, 0.0, 0.0]); } }); }
    // Comes and goes: afterwards it must be silent, and cost nothing.
    write(&format!("{out}/leave-portal.f32"), 30.0, &|s, t| s.hum("portal", if t % 12.0 < 4.0 { 1.0 } else { 0.0 }, [0.7, 0.0, 0.7]));
    // The werewolf as prowl.rs lets him be heard: a howl from two hundred metres off and the hill's answer; then he comes by, twelve metres off to two.
    write(&format!("{out}/scene-howl.f32"), 36.0, &|s, t| { let n = (t / 0.05).round() as u32; if n % 240 == 20 { s.play("howl", 0.30, [0.8, 0.0, -0.6]); } if n % 240 == 48 { s.play("howl_back", 0.16, [-0.6, 0.0, 0.8]); } });
    write(&format!("{out}/scene-wolf.f32"), 30.0, &|s, t| {
        let n = (t / 0.05).round() as u32;
        let near = 1.0 / (1.0 + ((12.0 - t as f32 * 0.4).max(2.0) / 5.0).powi(2));
        s.air(Air { wind: 0.2, grass: 0.4, crickets: 0.0, ..still });
        if n % 17 == 5 { s.play("wolf_step", near, [0.7, -0.2, 0.7]); }
        if n % 52 == 30 { s.play("wolf_breath", near * 0.6, [0.7, 0.2, 0.7]); }
        if n % 190 == 120 { s.play("growl", near, [0.7, 0.2, 0.7]); }
        if n == 260 { s.play("branch", near, [0.7, -0.2, 0.7]); }
    });
    // One every three seconds, twelve of them.
    for name in synth::SOUNDS { write(&format!("{out}/{name}.f32"), 36.0, &|s, t| { if (t / 0.05).round() as u32 % 60 == 10 { s.play(name, 1.0, [1.0, 0.0, 0.0]); } }); }
}
