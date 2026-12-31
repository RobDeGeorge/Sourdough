//! Sound in a real place: late as it should be, with its echoes, and without a jump.
use nature_sound::rays::*;
use nature_sound::*;

const BARE: Config = Config { sample_rate: 48000, seed: 1, max_active: 32, max_work: f32::INFINITY, max_sounds: 256, space: Space::OpenAir, air: 0.0, hearing: Hearing::Headphones };

fn start() -> (Control, Mixer) {
    let mut b = Bank::new();
    for p in ["things", "crickets", "fire"] {
        b.add(&std::fs::read(format!("packs/{p}.nspk")).unwrap()).unwrap();
    }
    engine(BARE, b)
}

/// A frame of the game, then its sound: left and right.
fn frame(c: &mut Control, m: &mut Mixer) -> Vec<[f32; 2]> {
    c.update();
    let mut out = vec![0.0; 1600];
    m.render(&mut out);
    out.chunks(2).map(|f| [f[0], f[1]]).collect()
}

fn wall(from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
    // rock, 17 metres to the right of the origin
    let d = (17.0 - from[0]) / way[0];
    (d > 0.0 && d < far).then_some(Hit { distance: d, normal: [-way[0].signum(), 0.0, 0.0], material: Material { rough: 0.0, ..Material::GLASS }, onward: None })
}

fn loud(x: &[[f32; 2]], from: f64, to: f64) -> [f64; 2] {
    let part = &x[(from * 48000.0) as usize..(to * 48000.0) as usize];
    [0, 1].map(|e| (part.iter().map(|v| (v[e] * v[e]) as f64).sum::<f64>() / part.len() as f64).sqrt())
}

#[test]
fn far_things_are_heard_late_and_a_wall_answers() {
    let (mut c, mut m) = start();
    let mut t = Tracer::new(4);
    // 68 metres ahead: a fifth of a second
    let at = [0.0, 0.0, -68.0];
    (0..60).for_each(|_| t.listen(&wall, [0.0; 3], &[Source { id: 7, at }], 200, 1.0 / 60.0));
    let heard = t.heard(7).unwrap().clone();
    let id = c.happen(Place::at(at).reach(60.0), Event::Knock { on: Matter::Wood, size: 0.2, force: 1.0 }).unwrap();
    c.paths(id, Paths::from(&heard));
    c.room(Some(t.room()));
    let x: Vec<_> = (0..60).flat_map(|_| frame(&mut c, &mut m)).collect();
    assert!(loud(&x, 0.0, 0.19)[0] < 1e-5, "nothing yet: {:?}", loud(&x, 0.0, 0.19));
    let first = loud(&x, 0.2, 0.22);
    assert!(first[0] > 0.003, "{first:?}");
    // the wall's answer goes sqrt(34^2 + 68^2) metres, comes 24 ms after it, and from the right
    let echo = heard.echoes[0].0;
    assert!((echo.delay - 76.03 / AIR).abs() < 0.001, "{echo:?}");
}

#[test]
fn an_echo_is_there_and_on_its_side() {
    // the same knock with and without the wall; what differs is the echo
    let play = |walls: bool| {
        let (mut c, mut m) = start();
        let mut t = Tracer::new(4);
        let nothing = |_: [f32; 3], _: [f32; 3], _: f32| None::<Hit>;
        let s = [Source { id: 1, at: [0.0, 0.0, -1.0] }];
        for _ in 0..60 {
            if walls { t.listen(&wall, [0.0; 3], &s, 200, 1.0 / 60.0) } else { t.listen(&nothing, [0.0; 3], &s, 200, 1.0 / 60.0) }
        }
        let id = c.happen(Place::at(s[0].at), Event::Knock { on: Matter::Wood, size: 0.2, force: 1.0 }).unwrap();
        c.paths(id, Paths::from(t.heard(1).unwrap()));
        (0..30).flat_map(|_| frame(&mut c, &mut m)).collect::<Vec<_>>()
    };
    let (with, without) = (play(true), play(false));
    let echo: Vec<_> = with.iter().zip(&without).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    assert!(loud(&echo, 0.0, 0.099)[1] < 1e-6);
    let e = loud(&echo, 0.100, 0.13);
    assert!(e[1] > 3e-4 && e[1] > e[0] * 2.0, "{e:?}");
}

#[test]
fn nothing_clicks_when_everything_changes() {
    // a cricket goes on singing while walls, corners and distance come and go
    let (mut c, mut m) = start();
    let id = c.play(Sound::Crickets(Crickets { count: 1, ..Crickets::default() }), Place::at([3.0, 0.0, 0.0])).unwrap();
    let mut most = [0.0f32; 2];
    let mut before = [0.0; 2];
    for n in 0..600 {
        if n >= 200 && n % 40 == 0 {
            let k = (n / 40 % 3) as f32;
            let mut h = Heard { direct: Arrival { delay: 0.01 + k * 0.1, from: [1.0, 0.0, 0.0], gain: [0.3 - k * 0.1; 3], over: [0.0; 3] }, bent: k > 0.0, echoes: vec![] };
            h.echoes.push((Arrival { delay: 0.05 + k * 0.07, from: [0.0, 0.0, 1.0 - k], gain: [0.05; 3], over: [0.0; 3] }, "rock"));
            c.paths(id, Paths::from(&h));
            c.room(Some(Room { decay: [0.3 + k; 3], level: [0.2 + k * 0.2; 3], path: 2.0 + k * 9.0, open: 0.0 }));
        }
        for v in frame(&mut c, &mut m) {
            let part = (n >= 200) as usize;
            most[part] = most[part].max((v[0] - before[0]).abs().max((v[1] - before[1]).abs()));
            before = v;
        }
    }
    assert!(most[1] < most[0] * 2.0, "steps between samples: {most:?}");
}

#[test]
fn what_is_far_outside_does_not_ring_in_a_small_room() {
    // the same fire, close by and forty metres off, with and without a small hard room round the ear
    let play = |far: f32, room: bool| {
        let (mut c, mut m) = start();
        c.play(Sound::Fire(Fire::default()), Place::at([0.0, 0.0, -far]).reach(60.0)).unwrap();
        c.room(room.then_some(Room { decay: [1.0; 3], level: [1.4; 3], path: 2.2, open: 0.0 }));
        let x: Vec<_> = (0..240).flat_map(|_| frame(&mut c, &mut m)).collect();
        loud(&x, 2.0, 4.0)[0]
    };
    let more = |far| play(far, true) / play(far, false);
    let (near, off) = (more(2.0), more(40.0));
    assert!(near > 1.15 && off < 1.06, "{near} close by, {off} from outside");
}

#[test]
fn what_goes_aside_is_all_there_and_changes_over_without_a_jump() {
    // the same crickets three times: never aside, always, and with a change to and fro
    let play = |aside: &dyn Fn(usize) -> bool, apart: bool| {
        let (mut c, mut m) = start();
        let place = Place::everywhere().volume(1.0);
        let id = c.play(Sound::Crickets(Crickets { count: 6, warmth: 0.7, hush: 0.0 }), place.aside(aside(0))).unwrap();
        let (mut both, mut beside) = (vec![], vec![]);
        for n in 0..120 {
            c.place(id, place.aside(aside(n)));
            c.update();
            let (mut out, mut past) = (vec![0.0; 1600], vec![0.0; 1600]);
            if apart {
                m.render_apart(&mut out, &mut past);
            } else {
                m.render(&mut out);
            }
            both.extend(out);
            beside.extend(past);
        }
        (both, beside)
    };
    let power = |x: &[f32]| x.iter().map(|v| (v * v) as f64).sum::<f64>();
    let (plain, _) = play(&|_| false, false);
    let (out, past) = play(&|_| false, true);
    assert!(out == plain && power(&past) == 0.0 && power(&out) > 1.0);
    let (out, past) = play(&|_| true, true);
    assert!(power(&out) < 1e-12 && power(&past) > 0.9 * power(&plain), "{} and {} of {}", power(&out), power(&past), power(&plain));
    let (out, past) = play(&|n| (40..80).contains(&n), true);
    let part = |x: &[f32], from: usize, to: usize| power(&x[from * 1600..to * 1600]);
    assert!(part(&past, 0, 40) == 0.0 && part(&out, 65, 80) < 1e-6 && part(&past, 65, 80) > 0.0 && part(&past, 105, 120) < 1e-6);
    // no click: from one sample to the next it never jumps further than the crickets by themselves do
    let jump = |x: &dyn Fn(usize) -> f32| (2..plain.len()).map(|i| (x(i) - x(i - 2)).abs()).fold(0.0, f32::max);
    assert!(jump(&|i| out[i] + past[i]) <= jump(&|i| plain[i]) * 1.05);
}
