//! Known places have known answers.
use nature_sound::rays::*;

/// Walls that stand along the axes: a box from one corner to the other, hollow or solid.
struct Boxes(Vec<([f32; 3], [f32; 3], Material)>);
impl World for Boxes {
    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for (low, high, material) in &self.0 {
            let (mut near, mut out, mut face, mut back) = (f32::NEG_INFINITY, f32::INFINITY, 0, 0);
            for i in 0..3 {
                let (a, b) = ((low[i] - from[i]) / way[i], (high[i] - from[i]) / way[i]);
                let (a, b) = (a.min(b), a.max(b));
                if a > near {
                    (near, face) = (a, i);
                }
                if b < out {
                    (out, back) = (b, i);
                }
            }
            if near > out || out < 0.0 {
                continue;
            }
            let (distance, axis) = if near >= 0.0 { (near, face) } else { (out, back) };
            if distance < far && best.is_none_or(|b| distance < b.distance) {
                let mut normal = [0.0; 3];
                normal[axis] = -way[axis].signum();
                best = Some(Hit { distance, normal, material: *material, onward: None });
            }
        }
        best
    }
}

fn listen(world: &impl World, ear: [f32; 3], at: [f32; 3], times: usize) -> Tracer {
    let mut t = Tracer::new(3);
    for _ in 0..times {
        t.listen(world, ear, &[Source { id: 1, at }], 200, 1.0 / 60.0);
    }
    t
}
const HARD: Material = Material { name: "hard", swallows: [0.1, 0.2, 0.4], rough: 0.5, lets: [0.0; 3], skin: 0 };

#[test]
fn a_wall_answers_on_time_and_from_its_side() {
    // 17 metres off, there and back at 340 a second: a tenth of a second
    let world = Boxes(vec![([17.0, -50.0, -50.0], [18.0, 50.0, 50.0], Material::GLASS)]);
    let t = listen(&world, [0.0; 3], [0.0, 0.0, -0.2], 60);
    let h = t.heard(1).unwrap();
    assert_eq!(h.echoes.len(), 1, "{h:?}");
    let (e, name) = h.echoes[0];
    assert!((e.delay - 0.1).abs() < 0.001 && e.from[0] > 0.99 && name == "glass", "{e:?}");
    // there is a mirror 34 metres off
    assert!((e.gain[1] * 34.0 - 0.9).abs() < 0.15, "{e:?}");
}

#[test]
fn a_box_rings_as_long_as_the_formula_says() {
    let (x, y, z) = (10.0f32, 5.0f32, 8.0f32);
    let world = Boxes(vec![([0.0; 3], [x, y, z], HARD)]);
    let t = listen(&world, [3.0, 1.7, 3.0], [7.0, 1.5, 5.0], 200);
    let (volume, surface) = (x * y * z, 2.0 * (x * y + y * z + x * z));
    let room = t.room();
    for (b, s) in HARD.swallows.into_iter().enumerate() {
        let eyring = 13.8155 * 4.0 * volume / (AIR * surface * -(1.0 - s).ln());
        assert!((room.decay[b] / eyring - 1.0).abs() < 0.15, "pitch {b}: {} s, Eyring says {eyring}", room.decay[b]);
        // and as loud: sixteen pi over what the walls swallow, without the first stretch, which is the sound itself
        let loud = (16.0 * std::f32::consts::PI * (1.0 - s) / (surface * -(1.0 - s).ln())).sqrt();
        assert!((room.level[b] / loud - 1.0).abs() < 0.2, "pitch {b}: level {}, by the formula {loud}", room.level[b]);
    }
    assert!(room.open == 0.0 && (room.path / (4.0 * volume / surface) - 1.0).abs() < 0.15, "{room:?}");
}

/// A cave: rock all round and a mouth of two by two and a half metres. It rings as a room of its size, less what goes out there.
#[test]
fn a_cave_with_a_mouth_still_rings() {
    let r = Material::ROCK;
    let world = Boxes(vec![
        ([-9.0, -1.0, -9.0], [9.0, 0.0, 9.0], r),
        ([-9.0, 6.0, -9.0], [9.0, 7.0, 9.0], r),
        ([-6.0, 0.0, -9.0], [-5.0, 6.0, 9.0], r),
        ([-5.0, 0.0, -7.0], [5.0, 6.0, -6.0], r),
        ([-5.0, 0.0, 6.0], [5.0, 6.0, 7.0], r),
        ([5.0, 0.0, -6.0], [6.0, 6.0, -1.0], r),
        ([5.0, 0.0, 1.0], [6.0, 6.0, 6.0], r),
        ([5.0, 2.5, -1.0], [6.0, 6.0, 1.0], r),
    ]);
    // and the same with a hill in sight, far out
    let mut hill = world.0.clone();
    hill.push(([150.0, -20.0, -80.0], [151.0, 60.0, 80.0], r));
    for world in [world, Boxes(hill)] {
        let room = listen(&world, [-1.0, 1.7, 1.0], [2.0, 1.5, -3.0], 200).room();
        let (volume, surface, mouth) = (720.0f32, 504.0f32, 5.0f32);
        let takes = (surface - mouth) * -(1.0 - r.swallows[1]).ln() + mouth;
        // the air takes half a decibel in a hundred metres at this pitch, and the way is long
        let takes = takes + 4.0 * volume * 0.005 * 10f32.ln() / 10.0;
        let (loud, long) = ((16.0 * std::f32::consts::PI / takes).sqrt(), 13.8155 * 4.0 * volume / (AIR * takes));
        let db = 20.0 * (room.level[1] / loud).log10();
        assert!(db.abs() < 2.5 && (room.decay[1] / long - 1.0).abs() < 0.3, "{db} dB beside the formula, {long} s by it, {room:?}");
    }
}

#[test]
fn an_open_field_has_no_tail() {
    let world = Boxes(vec![([-500.0, -1.0, -500.0], [500.0, 0.0, 500.0], Material::GRASS)]);
    let room = listen(&world, [0.0, 1.7, 0.0], [5.0, 1.0, 0.0], 100).room();
    assert!(room.level[1] < 0.005 && (room.open - 0.5).abs() < 0.08, "{room:?}");
}

#[test]
fn round_a_corner_it_is_duller_and_comes_from_the_edge() {
    // a wall between them that ends at z = 0
    let world = Boxes(vec![([-0.1, -50.0, -50.0], [0.1, 50.0, 0.0], Material::ROCK), ([-60.0, -60.0, -60.0], [60.0, 60.0, 60.0], Material::ROCK)]);
    let (ear, at) = ([-4.0, 0.0, -3.0], [4.0, 0.0, -3.0]);
    let t = listen(&world, ear, at, 300);
    let h = t.heard(1).unwrap();
    let detour = 2.0 * (16.0f32 + 9.0).sqrt() - 8.0;
    let (lost, open) = (bend(detour), 1.0 / (8.0 + detour));
    assert!(h.bent, "{h:?}");
    for b in 0..3 {
        let db = 20.0 * (h.direct.gain[b] / (lost[b] * open)).log10();
        assert!(db.abs() < 3.0, "pitch {b}: {db} dB from the rule");
    }
    assert!(h.direct.gain[2] < h.direct.gain[0] * 0.5 && h.direct.from[2] > 0.5, "{h:?}");
}

#[test]
fn nothing_jumps_on_the_way_through_a_door() {
    // two rooms, 6 by 6 and 14 by 10, and a door a metre wide between them
    let wall = Material::WOOD;
    let world = Boxes(vec![
        ([-6.0, 0.0, -3.0], [14.0, 3.0, 7.0], wall),
        ([-0.1, 0.0, -3.0], [0.1, 3.0, 0.0], wall),
        ([-0.1, 0.0, 1.0], [0.1, 3.0, 7.0], wall),
    ]);
    let mut t = Tracer::new(9);
    let at = Source { id: 1, at: [-4.0, 1.0, -2.0] };
    let (mut was, mut worst) = (None::<f32>, 0.0f32);
    for n in 0..600 {
        // at a walk, from one room into the other
        let ear = [-3.0 + n as f32 * 0.02, 1.6, 0.5 + 2.5 * (n as f32 / 200.0 - 1.0).clamp(0.0, 1.0)];
        t.listen(&world, ear, &[at], 200, 1.0 / 60.0);
        if n % 3 == 0 && n > 60 {
            let g = t.heard(1).unwrap().direct.gain[0];
            if let Some(w) = was {
                worst = worst.max((20.0 * (g / w).log10()).abs());
            }
            was = Some(g);
        }
    }
    assert!(worst < 1.0, "{worst} dB within a twentieth of a second");
}

/// A wall between two halves of the world, and a portal on each side of it.
struct Joined;
impl World for Joined {
    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
        let d = -from[0] / way[0];
        (d > 0.0 && d < far).then_some(Hit { distance: d, normal: [-way[0].signum(), 0.0, 0.0], material: Material::ROCK, onward: None })
    }
    fn portals(&self) -> [Option<([f32; 3], [f32; 3])>; 2] {
        let (a, b) = ([-0.1, 0.0, 6.0], [0.1, 0.0, -30.0]);
        [Some((a, b)), Some((b, a))]
    }
}

#[test]
fn what_is_behind_a_portal_is_heard_from_it() {
    let t = listen(&Joined, [-3.0, 0.0, 2.0], [2.0, 0.0, -30.0], 60);
    let h = t.heard(1).unwrap();
    // three across and four along to the one, two from the other
    let whole = (2.9f32 * 2.9 + 16.0).sqrt() + 1.9;
    assert!((h.direct.delay - whole / AIR).abs() < 0.0005 && h.direct.from[2] > 0.7 && h.bent, "{h:?}");
}

#[test]
fn sound_goes_through_a_portal() {
    // the wall at x = 5 has one; whoever goes in comes out at x = 100
    let world = |from: [f32; 3], way: [f32; 3], far: f32| {
        let to = |x: f32| (x - from[0]) / way[0];
        let d = to(5.0);
        if from[0] < 5.0 && way[0] > 0.0 && d < far {
            let p = [5.0, from[1] + way[1] * d, from[2] + way[2] * d];
            let on = (p[1].abs() < 1.0 && p[2].abs() < 1.0).then_some(([100.0, p[1], p[2]], way));
            return Some(Hit { distance: d, normal: [-1.0, 0.0, 0.0], material: Material::ROCK, onward: on });
        }
        let d = to(120.0);
        (from[0] < 120.0 && way[0] > 0.0 && d < far).then_some(Hit { distance: d, normal: [-1.0, 0.0, 0.0], material: Material::GLASS, onward: None })
    };
    let through = (0..400).any(|i| {
        let mut spark = Spark::new([0.0; 3], i, 400);
        spark.follow(&world, 0.15);
        spark.turns.windows(2).any(|w| w[1].at[0] == 100.0 && w[0].time == w[1].time) && spark.turns.iter().any(|t| t.met.is_some_and(|m| m.0 == "glass"))
    });
    assert!(through);
}

#[test]
fn the_way_round_is_no_matter_of_luck() {
    let r = Material::ROCK;
    let world = Boxes(vec![([-0.1, -50.0, -50.0], [0.1, 50.0, 0.0], r), ([-60.0, -60.0, -60.0], [60.0, 60.0, 60.0], r)]);
    let (ear, at) = ([-4.0, 0.0, -3.0], [4.0, 0.0, -3.0]);
    let all: Vec<f32> = (1..13)
        .map(|seed| {
            let mut t = Tracer::new(seed);
            (0..150).for_each(|_| t.listen(&world, ear, &[Source { id: 1, at }], 60, 1.0 / 60.0));
            20.0 * t.heard(1).unwrap().direct.gain[1].log10()
        })
        .collect();
    let (least, most) = all.iter().fold((0.0f32, -200.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
    // less than that is hardly to be heard; it was six and a half after five seconds when it was left to chance
    assert!(most - least < 2.0, "after two and a half seconds: {all:?}");
}

#[test]
fn a_new_sound_behind_a_wall_is_right_at_once() {
    let r = Material::ROCK;
    let world = Boxes(vec![([-0.1, -50.0, -50.0], [0.1, 50.0, 0.0], r), ([-60.0, -60.0, -60.0], [60.0, 60.0, 60.0], r)]);
    let ear = [-4.0, 0.0, -3.0];
    let mut off: Vec<f32> = (1..41)
        .map(|seed| {
            let mut t = Tracer::new(seed);
            (0..60).for_each(|_| t.listen(&world, ear, &[], 60, 1.0 / 60.0));
            t.listen(&world, ear, &[Source { id: 1, at: [4.0, 0.0, -3.0] }], 60, 1.0 / 60.0);
            20.0 * t.heard(1).unwrap().direct.gain[1].log10() + 44.1
        })
        .collect();
    off.sort_by(f32::total_cmp);
    assert!(off[20] > -4.0 && off[4] > -9.0, "beside the best way: {off:?}");
}

/// Shut in on all sides, as in a cockpit or a house with its door closed.
#[test]
fn thin_walls_let_a_muffled_sound_through_and_rock_none() {
    let (ear, at) = ([0.0, 0.0, 0.0], [4.0, 0.3, 0.2]);
    let shut_in = |m: Material| {
        let world = Boxes(vec![([-1.0; 3], [1.0; 3], m)]);
        listen(&world, ear, at, 60).heard(1).map_or([0.0; 3], |h| h.direct.gain)
    };
    let db = |g: f32| 20.0 * g.max(1e-9).log10();
    let open = {
        let world = Boxes(vec![]);
        listen(&world, ear, at, 60).heard(1).unwrap().direct.gain
    };
    for m in [Material::GLASS, Material::METAL, Material::WOOD] {
        let lost = [0, 1, 2].map(|b| db(open[b]) - db(shut_in(m)[b]));
        assert!(lost[0] > 6.0 && lost[0] < 14.0 && lost[1] > lost[0] + 3.0 && lost[2] > lost[1] + 5.0 && lost[2] < 32.0, "{}: {lost:?}", m.name);
    }
    assert!(shut_in(Material::ROCK)[0] < 1e-4 && shut_in(Material::EARTH)[0] < 1e-4);
}

/// Two boards on the way are twice the loss; and what lies open is heard as before.
#[test]
fn an_open_way_is_still_better_than_a_wall() {
    let at = [4.0, 0.0, 0.0];
    let gain = |walls: &[f32]| {
        let world = Boxes(walls.iter().map(|x| ([*x, -40.0, -40.0], [x + 0.001, 40.0, 40.0], Material::WOOD)).collect());
        listen(&world, [0.0; 3], at, 60).heard(1).unwrap().direct.gain[1]
    };
    let (none, one, two) = (gain(&[]), gain(&[1.5]), gain(&[1.5, 2.5]));
    assert!((one / none - 0.15).abs() < 0.02 && (two / none - 0.0225).abs() < 0.01, "{none} {one} {two}");
    // A small screen: round its edge it is louder than through it.
    let world = Boxes(vec![([1.9, -0.3, -0.3], [1.901, 0.3, 0.3], Material::METAL), ([-20.0; 3], [20.0; 3], Material::ROCK)]);
    let mut t = listen(&world, [0.0; 3], at, 60);
    t.listen(&world, [0.0; 3], &[Source { id: 1, at }], 200, 1.0 / 60.0);
    assert!(t.heard(1).unwrap().bent);
}

/// How much of the middle notes is left, straight through walls at those places: (where, how thick, of what).
fn left(walls: &[(f32, f32, Material)], ear: f32) -> f32 {
    let world = Boxes(walls.iter().map(|(x, thick, m)| ([*x, -40.0, -40.0], [x + thick, 40.0, 40.0], *m)).collect());
    let at = [12.0, 0.0, 0.0];
    let gain = |w: &Boxes| listen(w, [ear, 0.0, 0.0], at, 60).heard(1).map_or(0.0, |h| h.direct.gain[1]);
    gain(&world) / gain(&Boxes(vec![]))
}

#[test]
fn walls_are_counted_and_not_their_faces() {
    let (cloth, wood, rock) = (Material::CLOTH, Material::WOOD, Material::ROCK);
    let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.03;
    // A board has two sides and is one wall.
    assert!(near(left(&[(2.0, 0.04, wood)], 0.0), wood.lets[1]));
    // Five curtains, each by itself.
    let five: Vec<_> = (1..6).map(|x| (x as f32 * 2.0, 0.01, cloth)).collect();
    assert!(near(left(&five, 0.0), cloth.lets[1].powi(5)), "{}", left(&five, 0.0));
    // Rock behind wood, close or not, and wood behind rock.
    for walls in [[(2.0, 0.05, wood), (2.1, 0.5, rock)], [(2.0, 0.05, wood), (6.0, 0.5, rock)], [(2.0, 0.5, rock), (6.0, 0.05, wood)]] {
        assert!(left(&walls, 0.0) < 1e-4);
    }
    // The ear in something that is full: only its far side is between. From outside through all of it, both.
    assert!(near(left(&[(-1.0, 3.0, wood)], 0.0), wood.lets[1]));
    assert!(near(left(&[(2.0, 3.0, wood)], 0.0), wood.lets[1].powi(2)));
    // A ship of four full bodies, whichever way they lie, is one skin; a board behind it is one more.
    let hull = Material { skin: 7, ..Material::METAL };
    let ship = [(-1.0, 3.0, hull), (0.5, 3.0, hull), (3.0, 2.0, hull), (4.5, 2.0, hull)];
    assert!(near(left(&ship, 0.0), hull.lets[1]));
    let mut all = ship.to_vec();
    all.push((9.0, 0.04, wood));
    assert!(near(left(&all, 0.0), hull.lets[1] * wood.lets[1]));
    // Three full bodies that reach into one another are one skin from inside.
    assert!(near(left(&[(-1.0, 3.0, wood), (-0.5, 2.7, wood), (-0.2, 2.5, wood)], 0.0), wood.lets[1]));
}

/// Where the way round and the way through are about alike, it does not go to and fro between them.
#[test]
fn it_stays_with_one_way_while_both_are_alike() {
    let world = Boxes(vec![([2.0, -40.0, -40.0], [2.001, 40.0, 1.6], Material::WOOD), ([-60.0; 3], [60.0; 3], Material::ROCK)]);
    let mut t = Tracer::new(5);
    let (mut was, mut turns) = (false, 0);
    for n in 0..600 {
        // Along the wall towards its edge and past it, at a walk.
        let ear = [0.0, 0.0, -6.0 + n as f32 / 60.0 * 0.9];
        t.listen(&world, ear, &[Source { id: 1, at: [4.0, 0.0, -1.0] }], 200, 1.0 / 60.0);
        let now = t.heard(1).unwrap().bent;
        turns += (n > 60 && now != was) as usize;
        was = now;
    }
    assert!(turns <= 3, "{turns} times from one to the other");
}
