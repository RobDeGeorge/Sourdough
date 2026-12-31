//! Where a sound really goes: rays through the game's own world. The game answers one question, [`World::ray`];
//! what comes out is the straight way or the way round a corner, single echoes, and the length and strength of the tail.
//!
//! Everything is found a little at a time and corrected, never replaced, so nothing jumps.
use crate::dsp::{lerp, Rng};

type V = [f32; 3];
fn add(a: V, b: V, s: f32) -> V {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn sub(a: V, b: V) -> V {
    add(a, b, -1.0)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    let l = len(a);
    if l > 1e-9 { a.map(|x| x / l) } else { [0.0, 1.0, 0.0] }
}
fn bounce(d: V, n: V) -> V {
    add(d, n, -2.0 * dot(d, n))
}

/// Metres a second, in air of 15 degrees.
pub const AIR: f32 = 340.0;
/// And under water.
pub const WATER: f32 = 1480.0;
/// The middles of the three pitches that are followed, in Hz.
pub const PITCHES: [f32; 3] = [250.0, 1000.0, 4000.0];

/// What a surface does to sound, for low, middle and high notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub name: &'static str,
    /// The share of the energy that does not come back, 0..1.
    pub swallows: [f32; 3],
    /// How much of the rest goes off in all directions and not as from a mirror, 0..1.
    pub rough: f32,
    /// How much of the loudness (not the energy) gets through one face of it: thin things let the low notes through, rock nothing.
    pub lets: [f32; 3],
    /// Many faces with the same number are one skin, however many full bodies it is made of: a ship. 0 is a thing by itself.
    pub skin: u32,
}

/// Starting points from published tables, rounded. Those for outdoors are thin; the last word is by ear.
impl Material {
    pub const ROCK: Self = Self { name: "rock", swallows: [0.02, 0.03, 0.05], rough: 0.5, lets: [0.00, 0.00, 0.00], skin: 0 };
    pub const WOOD: Self = Self { name: "wood", swallows: [0.20, 0.10, 0.08], rough: 0.2, lets: [0.35, 0.15, 0.05], skin: 0 };
    pub const EARTH: Self = Self { name: "earth", swallows: [0.25, 0.45, 0.60], rough: 0.6, lets: [0.00, 0.00, 0.00], skin: 0 };
    pub const GRASS: Self = Self { name: "grass", swallows: [0.20, 0.55, 0.75], rough: 0.8, lets: [0.00, 0.00, 0.00], skin: 0 };
    pub const SAND: Self = Self { name: "sand", swallows: [0.20, 0.40, 0.55], rough: 0.4, lets: [0.00, 0.00, 0.00], skin: 0 };
    pub const WATER: Self = Self { name: "water", swallows: [0.01, 0.01, 0.02], rough: 0.15, lets: [0.00, 0.00, 0.00], skin: 0 };
    pub const GLASS: Self = Self { name: "glass", swallows: [0.20, 0.08, 0.03], rough: 0.05, lets: [0.35, 0.18, 0.08], skin: 0 };
    pub const METAL: Self = Self { name: "metal", swallows: [0.05, 0.04, 0.03], rough: 0.1, lets: [0.28, 0.12, 0.05], skin: 0 };
    pub const CLOTH: Self = Self { name: "cloth", swallows: [0.10, 0.45, 0.65], rough: 0.6, lets: [0.80, 0.60, 0.35], skin: 0 };
    pub const LEAVES: Self = Self { name: "leaves", swallows: [0.10, 0.35, 0.65], rough: 1.0, lets: [0.95, 0.80, 0.55], skin: 0 };
}

/// What a ray met.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f32,
    /// Away from the surface.
    pub normal: [f32; 3],
    pub material: Material,
    /// Nothing solid but a portal: the ray goes on from there, that way.
    pub onward: Option<([f32; 3], [f32; 3])>,
}

/// The game's world. `way` has length 1. None when there is nothing within `far` metres.
pub trait World {
    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit>;
    /// Portals, if there are any: a place just before the one and just before the other. What goes in there comes out here.
    /// Both ways have to be named.
    fn portals(&self) -> [Option<([f32; 3], [f32; 3])>; 2] {
        [None; 2]
    }
}
impl<F: Fn([f32; 3], [f32; 3], f32) -> Option<Hit>> World for F {
    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
        self(from, way, far)
    }
}

/// Something that sounds, by a number of the game's own.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub id: u64,
    pub at: [f32; 3],
}

/// One sound that reaches the ear on one way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrival {
    /// Seconds after the source made it.
    pub delay: f32,
    /// Where it seems to come from, seen from the ear. Length 1.
    pub from: [f32; 3],
    /// How loud, against the same sound one metre off in the open: 1 is the same. For the three pitches.
    pub gain: [f32; 3],
    /// Where it bounced or bent last. The source itself if it did neither.
    pub over: [f32; 3],
}

pub const ECHOES: usize = 6;

/// How one source is heard.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// The straight way, or if that is `bent` the shortest one round.
    pub direct: Arrival,
    pub bent: bool,
    /// The strongest first, each with what it bounced off.
    pub echoes: Vec<(Arrival, &'static str)>,
}

/// What the place does to everything in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Room {
    /// Seconds until the tail is 60 dB down, for the three pitches.
    pub decay: [f32; 3],
    /// How loud the tail is, against the same sound one metre off in the open.
    pub level: [f32; 3],
    /// Metres from one wall to the next, on average.
    pub path: f32,
    /// The share of all directions that lead outside, 0..1.
    pub open: f32,
}

/// Where a spark was, and when. `left` is what goes on from there of its energy.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    pub at: [f32; 3],
    /// Seconds since it set out.
    pub time: f32,
    pub left: [f32; 3],
    /// What it met there, and which way that faces. None where it set out, in a portal, and in the open air.
    pub met: Option<(&'static str, [f32; 3])>,
}

/// One of the many ways a sound goes out, for drawing it. It asks the world only as far as it has come:
/// by the same rules as what is heard.
#[derive(Clone, Debug)]
pub struct Spark {
    pub turns: Vec<Turn>,
    way: V,
    r: Rng,
    over: bool,
}

impl Spark {
    /// The one numbered `i` of `count` that go out evenly all round.
    pub fn new(from: [f32; 3], i: usize, count: usize) -> Self {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count.max(1) as f32;
        let (flat, turn) = ((1.0 - y * y).max(0.0).sqrt(), i as f32 * 2.399_963);
        Self::toward(from, [flat * turn.cos(), y, flat * turn.sin()], i as u32)
    }

    /// One that sets out that way. `seed` says how it is scattered.
    pub fn toward(from: [f32; 3], way: [f32; 3], seed: u32) -> Self {
        let start = Turn { at: from, time: 0.0, left: [1.0; 3], met: None };
        Spark { turns: vec![start], way: unit(way), r: Rng::new(seed.wrapping_add(1)), over: false }
    }

    /// Goes on until so many seconds after it set out. Returns how often it had to ask.
    pub fn follow(&mut self, world: &impl World, until: f32) -> usize {
        let mut asked = 0;
        while !self.over {
            let Some(last) = self.turns.last().copied() else { break };
            if last.time >= until {
                break;
            }
            if last.left[1] < 1e-4 || self.turns.len() > 40 {
                self.over = true;
                break;
            }
            asked += 1;
            // no surface twice, but the place itself stays where it is
            let from = last.met.map_or(last.at, |m| add(last.at, m.1, OFF));
            let Some(hit) = world.ray(from, self.way, FAR) else {
                self.turns.push(Turn { at: add(from, self.way, FAR), time: last.time + FAR / AIR, met: None, ..last });
                self.over = true;
                break;
            };
            let (at, time) = (add(from, self.way, hit.distance), last.time + hit.distance / AIR);
            if let Some((there, on)) = hit.onward {
                self.turns.push(Turn { at, time, met: None, ..last });
                self.turns.push(Turn { at: there, time, met: None, ..last });
                self.way = on;
                continue;
            }
            let left = std::array::from_fn(|b| last.left[b] * (1.0 - hit.material.swallows[b]));
            self.turns.push(Turn { at, time, left, met: Some((hit.material.name, hit.normal)) });
            self.way = off(&mut self.r, self.way, hit.normal, hit.material.rough);
        }
        asked
    }

    /// The stretches it went between two moments: from, to, and what was left of it there.
    pub fn between(&self, from: f32, to: f32) -> impl Iterator<Item = ([f32; 3], [f32; 3], [f32; 3])> + '_ {
        self.turns.windows(2).filter_map(move |w| {
            let (a, b) = (w[0], w[1]);
            let (start, end) = (from.max(a.time), to.min(b.time));
            let long = b.time - a.time;
            let on = |t: f32| add(a.at, sub(b.at, a.at), (t - a.time) / long);
            (end > start && long > 1e-7).then(|| (on(start), on(end), a.left))
        })
    }
}

fn any_way(r: &mut Rng) -> V {
    let y = r.bi() as f32;
    let turn = r.next() as f32 * std::f32::consts::TAU;
    let flat = (1.0 - y * y).max(0.0).sqrt();
    [flat * turn.cos(), y, flat * turn.sin()]
}

/// Off a surface: as from a mirror, or anywhere when it is rough.
fn off(r: &mut Rng, way: V, normal: V, rough: f32) -> V {
    if (r.next() as f32) < rough {
        // the more slanting, the rarer: Lambert's law
        unit(add(any_way(r), normal, 1.001))
    } else {
        unit(bounce(way, normal))
    }
}

/// Nothing is followed further than this.
const FAR: f32 = 400.0;
/// The tail is counted in steps of so many seconds.
const STEP: f32 = 0.01;
const STEPS: usize = 300;
const BOUNCES: usize = 40;
/// So many of the ear's ways are remembered.
const MEMORY: f32 = 400.0;

struct Walk {
    at: V,
    way: V,
    time: f32,
    left: [f32; 3],
    bounces: usize,
    /// What was left at each step of time, up to `filled`.
    curve: Vec<[f32; 3]>,
    first: bool,
}

#[derive(Clone, Copy)]
struct Seen {
    at: V,
    normal: V,
    /// A place in the open air on the way there.
    air: V,
}

struct Followed {
    id: u64,
    heard: Heard,
    /// The mirrors its echoes come from, as a point and what stands up from it there.
    mirrors: Vec<(V, V)>,
    /// Where it bends round the corner.
    corner: Option<V>,
    /// It was heard through a wall the last time.
    walled: bool,
    known: bool,
    met: bool,
}

/// Follows the sounds round the listener. One for each listener.
pub struct Tracer {
    r: Rng,
    ear: V,
    walks: Vec<Walk>,
    next: usize,
    /// Sum and count of what was left at each step.
    curve: Vec<([f64; 3], f64)>,
    open: f64,
    volume: f64,
    /// How far it was to the walls, all told.
    walls: f64,
    /// And the logarithms of that: the few that look far out through a mouth do not move their mean.
    logs: f64,
    path: f64,
    first: f64,
    count: u64,
    seen: Vec<Seen>,
    at: usize,
    follow: Vec<Followed>,
    turn: usize,
    /// Rays asked for so far.
    pub asked: u64,
}

const SEEN: usize = 256;

/// Rays that start on a surface must not meet it again at once.
const OFF: f32 = 0.01;

/// Loss round an edge from the length of the detour, by Maekawa's rule. As a share of the loudness, not of the energy.
pub fn bend(detour: f32) -> [f32; 3] {
    PITCHES.map(|f| {
        let n = 2.0 * detour.max(0.0) * f / AIR;
        10f32.powf(-(10.0 * (3.0 + 20.0 * n).log10()).min(30.0) / 20.0)
    })
}

/// What the air itself takes from so many metres. As a share of the loudness.
fn air(far: f32) -> [f32; 3] {
    // dB in a hundred metres, at 15 degrees and half damp
    [0.1, 0.5, 3.0].map(|db: f32| 10f32.powf(-db * far / 100.0 / 20.0))
}

impl Tracer {
    pub fn new(seed: u32) -> Self {
        Tracer {
            r: Rng::new(seed),
            ear: [0.0; 3],
            walks: (0..32).map(|_| Walk { at: [0.0; 3], way: [0.0; 3], time: 0.0, left: [0.0; 3], bounces: BOUNCES, curve: Vec::with_capacity(STEPS), first: true }).collect(),
            next: 0,
            curve: vec![([0.0; 3], 0.0); STEPS],
            open: 0.0,
            volume: 0.0,
            walls: 0.0,
            logs: 0.0,
            path: 0.0,
            first: 0.0,
            count: 0,
            seen: Vec::with_capacity(SEEN),
            at: 0,
            follow: Vec::new(),
            turn: 0,
            asked: 0,
        }
    }

    /// Asks the world, and goes through portals by itself. None when it ends in the open.
    fn cast(&mut self, world: &impl World, mut from: V, mut way: V, mut far: f32) -> Option<(f32, V, V, Hit)> {
        let mut gone = 0.0;
        for _ in 0..4 {
            self.asked += 1;
            let hit = world.ray(from, way, far)?;
            gone += hit.distance;
            if let Some((at, on)) = hit.onward {
                (from, way) = (at, on);
                far -= hit.distance;
                if far <= 0.0 {
                    return None;
                }
                continue;
            }
            return Some((gone, add(from, way, hit.distance), way, hit));
        }
        None
    }

    /// Whether nothing stands between two places.
    fn sees(&mut self, world: &impl World, a: V, b: V) -> bool {
        let to = sub(b, a);
        let far = len(to);
        if far < 0.05 {
            return true;
        }
        self.asked += 1;
        world.ray(a, unit(to), far - 0.03).is_none()
    }

    /// Goes on listening from `ear` with about `rays` questions to the world. `dt` is how long ago the last time was.
    pub fn listen(&mut self, world: &impl World, ear: [f32; 3], sources: &[Source], rays: usize, dt: f32) {
        // after a jump nothing that was known counts any more
        if len(sub(ear, self.ear)) > 8.0 {
            self.forget();
        }
        self.ear = ear;
        for f in &mut self.follow {
            f.met = false;
        }
        for s in sources {
            match self.follow.iter_mut().find(|f| f.id == s.id) {
                Some(f) => f.met = true,
                None => self.follow.push(Followed { id: s.id, heard: Heard::default(), mirrors: Vec::with_capacity(ECHOES + 1), corner: None, walled: false, known: false, met: true }),
            }
        }
        self.follow.retain(|f| f.met);
        let until = self.asked + rays as u64;
        // half for the place, half for the sources, a new source first
        let half = self.asked + rays as u64 / 2;
        while self.asked < half {
            self.walk(world);
        }
        let mut order: Vec<usize> = (0..sources.len()).filter(|i| self.follow.iter().any(|f| f.id == sources[*i].id && !f.known)).collect();
        for n in 0..sources.len() {
            let i = (self.turn + n) % sources.len();
            if !order.contains(&i) {
                order.push(i);
            }
        }
        let fresh = order.iter().filter(|i| self.follow.iter().any(|f| f.id == sources[**i].id && !f.known)).count();
        for (n, i) in order.into_iter().enumerate() {
            if n >= fresh.max(1) && self.asked >= until {
                break;
            }
            self.source(world, sources[i], dt * (sources.len() as f32).max(1.0));
            self.turn = (i + 1) % sources.len();
        }
    }

    pub fn forget(&mut self) {
        for w in &mut self.walks {
            w.bounces = BOUNCES;
            w.curve.clear();
        }
        self.curve.fill(([0.0; 3], 0.0));
        (self.open, self.volume, self.walls, self.logs, self.path, self.first, self.count) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0);
        self.seen.clear();
        self.at = 0;
        for f in &mut self.follow {
            f.mirrors.clear();
            f.corner = None;
            f.known = false;
        }
    }

    /// One of the ear's ways goes on by one stretch.
    fn walk(&mut self, world: &impl World) {
        let i = self.next;
        self.next = (i + 1) % self.walks.len();
        if self.walks[i].bounces >= BOUNCES || self.walks[i].left[0].max(self.walks[i].left[1]) < 1e-5 {
            let way = any_way(&mut self.r);
            let ear = self.ear;
            let w = &mut self.walks[i];
            (w.at, w.way, w.time, w.left, w.bounces, w.first) = (ear, way, 0.0, [1.0; 3], 0, true);
            w.curve.clear();
        }
        let (at, way, first) = (self.walks[i].at, self.walks[i].way, self.walks[i].first);
        // The hills one sees from a cave are none of its walls: what comes back from there has nothing to do with how it rings.
        let near = self.first - self.open;
        let round = if near > 20.0 { ((self.logs / near).exp() as f32 * 6.0).max(15.0) } else { 40.0 };
        let met = self.cast(world, at, way, FAR);
        // They are remembered all the same: sound may bend round them.
        if let Some((far, p, came, hit)) = met.as_ref().filter(|m| m.0 >= round) {
            self.remember(*p, *came, *far, hit.normal);
        }
        let met = met.filter(|m| m.0 < round);
        let far = met.as_ref().map_or(FAR, |m| m.0);
        if first {
            self.first += 1.0;
            // how much air there is round the ear: exact where every wall can be seen from it
            if met.is_some() {
                self.volume += (far.min(120.0) as f64).powi(3);
                self.walls += far.min(120.0) as f64;
                self.logs += (far.max(0.05) as f64).ln();
            }
            self.open += met.is_none() as u8 as f64;
        }
        self.walks[i].first = false;
        let Some((_, p, came, hit)) = met else {
            // gone for good: from here on there is nothing of it, and that is known
            self.walks[i].curve.resize(STEPS, [0.0; 3]);
            self.walks[i].left = [0.0; 3];
            return self.learn(i);
        };
        let w = &mut self.walks[i];
        w.time += far / AIR;
        // until it has met something it is the sound itself and no tail
        let rings = if first { [0.0; 3] } else { w.left };
        while w.curve.len() < STEPS && ((w.curve.len() as f32) + 0.5) * STEP < w.time {
            w.curve.push(rings);
        }
        self.path += far as f64;
        self.count += 1;
        let takes = air(far);
        let w = &mut self.walks[i];
        for ((l, s), a) in w.left.iter_mut().zip(hit.material.swallows).zip(takes) {
            *l *= (1.0 - s) * a * a;
        }
        w.bounces += 1;
        let over = w.bounces >= BOUNCES || w.left[0].max(w.left[1]) < 1e-5 || w.curve.len() == STEPS;
        let on = off(&mut self.r, came, hit.normal, hit.material.rough);
        let w = &mut self.walks[i];
        (w.at, w.way) = (add(p, hit.normal, OFF), on);
        if w.bounces <= 2 {
            self.remember(p, came, far, hit.normal);
        }
        if over {
            self.walks[i].bounces = BOUNCES;
            self.learn(i);
        }
    }

    /// A place on a wall, and one in the air before it, for those who look for a way round.
    fn remember(&mut self, p: V, came: V, far: f32, normal: V) {
        let share = self.r.next() as f32;
        let seen = Seen { at: p, normal, air: add(p, came, -far.min(30.0) * share) };
        if self.seen.len() < SEEN {
            self.seen.push(seen);
        } else {
            self.seen[self.at % SEEN] = seen;
        }
        self.at += 1;
    }

    /// A way has come to its end: what was left of it, and when, goes into the common curve.
    fn learn(&mut self, i: usize) {
        let keep = (1.0 - 1.0 / MEMORY) as f64;
        for (n, (sum, count)) in self.curve.iter_mut().enumerate() {
            sum.iter_mut().for_each(|s| *s *= keep);
            *count *= keep;
            if let Some(left) = self.walks[i].curve.get(n) {
                for (s, l) in sum.iter_mut().zip(left) {
                    *s += *l as f64;
                }
                *count += 1.0;
            }
        }
        for x in [&mut self.open, &mut self.volume, &mut self.walls, &mut self.logs, &mut self.first] {
            *x *= keep;
        }
        self.walks[i].bounces = BOUNCES;
    }

    /// What the place is like. It settles within some hundred rays.
    pub fn room(&self) -> Room {
        if self.first < 1.0 || self.curve[0].1 < 1.0 {
            return Room::default();
        }
        // What looks out at the mouth of a cave does not make the cave a hall: the air out there is not what rings. It counts as
        // twice as far as the walls are. The more is open, the less of it comes round to the ear again.
        let shut = (1.0 - self.open / self.first).max(0.0);
        let mouth = self.open * (2.0 * self.walls / (self.first - self.open).max(1.0)).powi(3);
        let volume = (self.volume + mouth) / self.first * std::f64::consts::PI * 4.0 / 3.0;
        let (mut decay, mut level) = ([0.0; 3], [0.0; 3]);
        for band in 0..3 {
            // a straight line through the logarithm, for as long as there is enough to go by
            let (mut n, mut x, mut y, mut xx, mut xy, mut sum) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            let at = |i: usize| if self.curve[i].1 > 0.0 { self.curve[i].0[band] / self.curve[i].1 } else { 0.0 };
            // it swells first, until every way has met something
            let top = (0..STEPS).fold(0, |b, i| if at(i) > at(b) { i } else { b });
            sum += (0..top).map(at).sum::<f64>() * STEP as f64;
            for (i, (_, count)) in self.curve.iter().enumerate().skip(top) {
                let e = at(i);
                if e < 1e-4 || *count < self.curve[0].1 * 0.05 {
                    break;
                }
                let t = (i as f64 + 0.5) * STEP as f64;
                sum += e * STEP as f64;
                // the end is made by a few ways only
                let w = e.sqrt();
                n += w;
                x += w * t;
                y += w * e.ln();
                xx += w * t * t;
                xy += w * t * e.ln();
            }
            let slope = (n * xy - x * y) / (n * xx - x * x);
            if slope.is_finite() && slope < -1e-3 {
                decay[band] = (13.8155 / -slope).min(20.0) as f32;
            }
            level[band] = (4.0 * std::f64::consts::PI * AIR as f64 * sum / volume.max(1.0)).sqrt() as f32 * (shut * shut) as f32;
        }
        Room { decay, level, path: (self.path / self.count.max(1) as f64) as f32, open: (self.open / self.first) as f32 }
    }

    pub fn heard(&self, id: u64) -> Option<&Heard> {
        self.follow.iter().find(|f| f.id == id && f.known).map(|f| &f.heard)
    }

    /// Where an echo of `s` off the mirror through `p` really bounces. On round rock the mirror is moved there and tried again.
    fn mirrored(&mut self, world: &impl World, s: V, mut p: V, mut n: V) -> Option<(Arrival, V, V, &'static str)> {
        for _ in 0..3 {
            let high = dot(sub(s, p), n);
            if high < 0.05 || dot(sub(self.ear, p), n) < 0.05 {
                return None;
            }
            let image = add(s, n, -2.0 * high);
            let to = sub(image, self.ear);
            let (way, whole) = (unit(to), len(to));
            self.asked += 1;
            let hit = world.ray(self.ear, way, whole)?;
            if hit.onward.is_some() {
                return None;
            }
            let q = add(self.ear, way, hit.distance);
            // the same mirror, or as good as
            if dot(sub(q, p), n).abs() < 0.03 + whole * 0.002 && dot(hit.normal, n) > 0.995 {
                if !self.sees(world, add(q, hit.normal, OFF), s) {
                    return None;
                }
                let takes = air(whole);
                let m = hit.material;
                let gain = std::array::from_fn(|b| ((1.0 - m.swallows[b]) * (1.0 - m.rough)).sqrt() * takes[b] / whole.max(1.0));
                return Some((Arrival { delay: whole / AIR, from: way, gain, over: q }, q, hit.normal, m.name));
            }
            (p, n) = (q, hit.normal);
        }
        None
    }

    /// Straight through what stands between, if it is thin: a canopy, boards, sheet. How much of each pitch is left of it.
    fn through(&mut self, world: &impl World, a: V, b: V) -> Option<[f32; 3]> {
        /// Rays at most.
        const FACES: usize = 16;
        /// What lies so close behind a face belongs to the same wall: the other side of a board, plaster and what it is on, a hull
        /// made of bodies that reach into one another. The best of it counts, once.
        const THICK: f32 = 0.4;
        let (whole, way) = (len(sub(b, a)), unit(sub(b, a)));
        // `done` is what the walls before this one left; this one began at `wall`.
        let (mut on, mut done, mut this, mut wall) = (0.0, [1.0f32; 3], [1.0f32; 3], f32::NEG_INFINITY);
        let mut skin = 0;
        for _ in 0..FACES {
            self.asked += 1;
            let hit = world.ray(add(a, way, on), way, whole - on);
            let Some(hit) = hit else { return Some(std::array::from_fn(|i| done[i] * this[i])) };
            if hit.onward.is_some() || !hit.distance.is_finite() {
                return None;
            }
            on += hit.distance.max(0.0);
            // What it stands against, or in, is not between.
            if on >= whole - 0.05 {
                return Some(std::array::from_fn(|i| done[i] * this[i]));
            }
            if hit.material.skin != 0 && hit.material.skin == skin {
                on += 0.02;
                continue;
            }
            if hit.material.skin != 0 {
                skin = hit.material.skin;
            }
            let lets = hit.material.lets;
            if on - wall <= THICK {
                this = std::array::from_fn(|i| this[i].min(lets[i]));
            } else {
                done = std::array::from_fn(|i| done[i] * this[i]);
                (this, wall) = (lets, on);
            }
            if done[0] * this[0] < 0.003 {
                return None;
            }
            on += 0.02;
        }
        None
    }

    fn source(&mut self, world: &impl World, s: Source, dt: f32) {
        let Some(i) = self.follow.iter().position(|f| f.id == s.id) else { return };
        let ear = self.ear;
        let straight = sub(s.at, ear);
        let far = len(straight);
        let plain = |whole: f32| air(whole).map(|a| a / whole.max(1.0));
        let (mut now, mut bent) = (None, false);
        if self.sees(world, ear, s.at) {
            now = Some(Arrival { delay: far / AIR, from: unit(straight), gain: plain(far), over: s.at });
            self.follow[i].corner = None;
        } else {
            // the best way round that is known, that one moved a little, and some others
            let known = self.follow[i].corner;
            // A new one has to be right at once: it may be over before it has settled.
            let tries = if self.follow[i].known { 6 } else { 60 };
            // the place between the two that is nearest to p, and p pulled towards it like a string
            let line = |p: V| add(ear, straight, (dot(sub(p, ear), straight) / dot(straight, straight).max(1e-6)).clamp(0.0, 1.0));
            let mut best: Option<(f32, V)> = None;
            for n in 0..=tries {
                let p = match (n, known) {
                    (0, Some(c)) => c,
                    (0, None) => continue,
                    (n, _) if (n % 3 != 0 || n > 12) && best.is_some() => {
                        let c = best.map_or(ear, |b| b.1);
                        let (any, far, step) = (any_way(&mut self.r), len(sub(line(c), c)), self.r.next() as f32);
                        let slide = if self.follow[i].known { step * step } else { step };
                        // It slides back along either of its two legs, which is always shorter, until it lies at the edge; and
                        // along the edge by a step anywhere, now a long one, now a short one.
                        match self.r.below(4) {
                            0 => add(c, sub(ear, c), slide),
                            1 => add(c, sub(s.at, c), slide),
                            _ => add(c, any, far * step * step),
                        }
                    }
                    _ if self.seen.is_empty() => continue,
                    _ => self.seen[self.r.below(self.seen.len())].air,
                };
                let whole = len(sub(p, ear)) + len(sub(s.at, p));
                if best.is_some_and(|b| whole >= b.0) {
                    continue;
                }
                if self.sees(world, ear, p) && self.sees(world, p, s.at) {
                    best = Some((whole, p));
                }
            }
            self.follow[i].corner = best.map(|b| b.1);
            if let Some((whole, p)) = best {
                let (lost, open) = (bend(whole - far), plain(whole));
                bent = true;
                now = Some(Arrival { delay: whole / AIR, from: unit(sub(p, ear)), gain: std::array::from_fn(|b| lost[b] * open[b]), over: p });
            }
        }

        // What is shut in, or shut out, is heard through the wall, if that is thin; and often better so than by a long way round.
        let mut walled = false;
        let thin = if bent || now.is_none() { self.through(world, ear, s.at) } else { None };
        if let Some(left) = thin {
            let gain = plain(far);
            let one = Arrival { delay: far / AIR, from: unit(straight), gain: std::array::from_fn(|b| left[b] * gain[b]), over: s.at };
            // Whichever it was stays until the other is clearly louder: two that are alike would take turns with every step.
            let edge = if self.follow[i].walled { 0.8 } else { 1.25 };
            if now.map_or(true, |n| n.gain[1] * edge < one.gain[1]) {
                now = Some(one);
                (bent, walled) = (false, true);
            }
        }
        self.follow[i].walled = walled;

        // the echoes that are known, and two new tries
        let mut mirrors = std::mem::take(&mut self.follow[i].mirrors);
        for _ in 0..if self.follow[i].known { 2 } else { 8 } {
            if !self.seen.is_empty() {
                let m = self.seen[self.r.below(self.seen.len())];
                mirrors.push((m.at, m.normal));
            }
        }
        // Through a portal: in there, out here. An opening as large as a door lets the low notes through worst.
        let mut through: Option<Arrival> = None;
        for (a, b) in world.portals().into_iter().flatten() {
            let whole = len(sub(a, ear)) + len(sub(s.at, b));
            if whole < FAR && self.sees(world, ear, a) && self.sees(world, b, s.at) {
                let gain = plain(whole);
                let one = Arrival { delay: whole / AIR, from: unit(sub(a, ear)), gain: [0.35 * gain[0], 0.6 * gain[1], 0.75 * gain[2]], over: a };
                if through.is_none_or(|t| one.gain[1] > t.gain[1]) {
                    through = Some(one);
                }
            }
        }
        // It is the sound itself where nothing louder arrives, else one more echo.
        if let Some(t) = through.filter(|t| now.is_none_or(|n| n.gain[1] < t.gain[1])) {
            through = now.filter(|_| bent || walled);
            now = Some(t);
            bent = true;
        }

        let first = now.map_or(0.0, |n| n.delay);
        let mut found: Vec<(Arrival, V, V, &'static str)> = Vec::with_capacity(mirrors.len());
        for (p, n) in mirrors.drain(..) {
            let Some(e) = self.mirrored(world, s.at, p, n) else { continue };
            // one that comes with the sound itself is part of it
            if e.0.delay < first + 0.002 {
                continue;
            }
            if !found.iter().any(|f| (f.0.delay - e.0.delay).abs() < 0.0015 && dot(f.0.from, e.0.from) > 0.97) {
                found.push(e);
            }
        }
        found.sort_by(|a, b| b.0.gain[1].total_cmp(&a.0.gain[1]));
        found.truncate(ECHOES);
        mirrors.extend(found.iter().map(|f| (f.1, f.2)));
        if let Some(t) = through.filter(|t| t.delay > first + 0.002) {
            found.truncate(ECHOES - 1);
            found.push((t, t.over, t.from, "portal"));
        }

        let f = &mut self.follow[i];
        f.mirrors = mirrors;
        // where it comes from follows quickly, how loud it is more slowly: the edge of a shadow is not sharp
        let soft = |long: f32| if f.known { 1.0 - (-dt.max(0.0) / long).exp() } else { 1.0 };
        let (k, slow) = (soft(0.08), soft(0.3));
        let mix = |was: Arrival, to: Arrival| Arrival {
            delay: was.delay + (to.delay - was.delay) * k,
            from: unit(add(was.from.map(|x| x * (1.0 - k)), to.from, k)),
            gain: std::array::from_fn(|b| lerp(was.gain[b] as f64, to.gain[b] as f64, slow as f64) as f32),
            over: to.over,
        };
        f.heard.direct = match now {
            Some(to) if f.known && f.heard.direct.gain[0] > 0.0 => mix(f.heard.direct, to),
            Some(to) => to,
            // shut in: it dies away where it was
            None => Arrival { gain: f.heard.direct.gain.map(|g| g * (1.0 - slow)), ..f.heard.direct },
        };
        f.heard.bent = bent;
        // an echo goes on as itself: the same wall, a little later
        let mut was = std::mem::take(&mut f.heard.echoes);
        let mut echoes = Vec::with_capacity(ECHOES * 2);
        for e in &found {
            let same = was.iter().position(|w| w.1 == e.3 && (w.0.delay - e.0.delay).abs() < 0.004 && dot(w.0.from, e.0.from) > 0.9);
            let old = same.map_or(Arrival { gain: [0.0; 3], ..e.0 }, |n| was.swap_remove(n).0);
            echoes.push((if f.known { mix(old, e.0) } else { e.0 }, e.3));
        }
        for (w, name) in was {
            let gain = w.gain.map(|g| g * (1.0 - slow));
            if gain[1] > 1e-4 {
                echoes.push((Arrival { gain, ..w }, name));
            }
        }
        echoes.sort_by(|a, b| b.0.gain[1].total_cmp(&a.0.gain[1]));
        echoes.truncate(ECHOES);
        f.heard.echoes = echoes;
        f.known = true;
    }
}
