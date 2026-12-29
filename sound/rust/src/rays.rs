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
}

/// Starting points from published tables, rounded. Those for outdoors are thin; the last word is by ear.
impl Material {
    pub const ROCK: Self = Self { name: "rock", swallows: [0.02, 0.03, 0.05], rough: 0.5 };
    pub const WOOD: Self = Self { name: "wood", swallows: [0.20, 0.10, 0.08], rough: 0.2 };
    pub const EARTH: Self = Self { name: "earth", swallows: [0.25, 0.45, 0.60], rough: 0.6 };
    pub const GRASS: Self = Self { name: "grass", swallows: [0.20, 0.55, 0.75], rough: 0.8 };
    pub const SAND: Self = Self { name: "sand", swallows: [0.20, 0.40, 0.55], rough: 0.4 };
    pub const WATER: Self = Self { name: "water", swallows: [0.01, 0.01, 0.02], rough: 0.15 };
    pub const GLASS: Self = Self { name: "glass", swallows: [0.20, 0.08, 0.03], rough: 0.05 };
    pub const METAL: Self = Self { name: "metal", swallows: [0.05, 0.04, 0.03], rough: 0.1 };
    pub const CLOTH: Self = Self { name: "cloth", swallows: [0.10, 0.45, 0.65], rough: 0.6 };
    pub const LEAVES: Self = Self { name: "leaves", swallows: [0.10, 0.35, 0.65], rough: 1.0 };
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

/// One stretch of a wave's way, for drawing it.
#[derive(Clone, Debug, Default)]
pub struct Spark {
    /// Where it was, after how many seconds, and how much of it was left then.
    pub turns: Vec<([f32; 3], f32, [f32; 3])>,
    /// What it met there. One fewer than `turns`, or as many if the last one flew off into the open.
    pub met: Vec<&'static str>,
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

    fn any_way(&mut self) -> V {
        let y = self.r.bi() as f32;
        let turn = self.r.next() as f32 * std::f32::consts::TAU;
        let flat = (1.0 - y * y).max(0.0).sqrt();
        [flat * turn.cos(), y, flat * turn.sin()]
    }

    /// Off a surface: as from a mirror, or anywhere when it is rough.
    fn off(&mut self, way: V, normal: V, rough: f32) -> V {
        if (self.r.next() as f32) < rough {
            // the more slanting, the rarer: Lambert's law
            let any = self.any_way();
            unit(add(any, normal, 1.001))
        } else {
            unit(bounce(way, normal))
        }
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
                None => self.follow.push(Followed { id: s.id, heard: Heard::default(), mirrors: Vec::with_capacity(ECHOES + 1), corner: None, known: false, met: true }),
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
        (self.open, self.volume, self.path, self.first, self.count) = (0.0, 0.0, 0.0, 0.0, 0);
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
            let way = self.any_way();
            let ear = self.ear;
            let w = &mut self.walks[i];
            (w.at, w.way, w.time, w.left, w.bounces, w.first) = (ear, way, 0.0, [1.0; 3], 0, true);
            w.curve.clear();
        }
        let (at, way, first) = (self.walks[i].at, self.walks[i].way, self.walks[i].first);
        let met = self.cast(world, at, way, FAR);
        let far = met.as_ref().map_or(FAR, |m| m.0);
        if first {
            self.first += 1.0;
            // how much air there is round the ear: exact where every wall can be seen from it
            self.volume += (far.min(120.0) as f64).powi(3);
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
        let on = self.off(came, hit.normal, hit.material.rough);
        let w = &mut self.walks[i];
        (w.at, w.way) = (add(p, hit.normal, OFF), on);
        if w.bounces <= 2 {
            let share = self.r.next() as f32;
            let seen = Seen { at: p, normal: hit.normal, air: add(p, came, -far.min(30.0) * share) };
            if self.seen.len() < SEEN {
                self.seen.push(seen);
            } else {
                self.seen[self.at % SEEN] = seen;
            }
            self.at += 1;
        }
        if over {
            self.walks[i].bounces = BOUNCES;
            self.learn(i);
        }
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
        for x in [&mut self.open, &mut self.volume, &mut self.first] {
            *x *= keep;
        }
        self.walks[i].bounces = BOUNCES;
    }

    /// What the place is like. It settles within some hundred rays.
    pub fn room(&self) -> Room {
        if self.first < 1.0 || self.curve[0].1 < 1.0 {
            return Room::default();
        }
        let volume = self.volume / self.first * std::f64::consts::PI * 4.0 / 3.0;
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
            level[band] = (4.0 * std::f64::consts::PI * AIR as f64 * sum / volume.max(1.0)).sqrt() as f32;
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
            let tries = if self.follow[i].known { 4 } else { 12 };
            // the place between the two that is nearest to p, and p pulled towards it like a string
            let line = |p: V| add(ear, straight, (dot(sub(p, ear), straight) / dot(straight, straight).max(1e-6)).clamp(0.0, 1.0));
            let mut best: Option<(f32, V)> = None;
            for n in 0..=tries {
                let p = match (n, known) {
                    (0, Some(c)) => c,
                    (0, None) => continue,
                    (n, _) if n % 2 == 1 && best.is_some() => {
                        let c = best.map_or(ear, |b| b.1);
                        let to = sub(line(c), c);
                        let (any, wide) = (self.any_way(), 0.3 * len(to) * self.r.next() as f32);
                        let pull = self.r.next() as f32;
                        add(add(c, to, pull * pull), any, wide * pull)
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

        // the echoes that are known, and two new tries
        let mut mirrors = std::mem::take(&mut self.follow[i].mirrors);
        for _ in 0..if self.follow[i].known { 2 } else { 8 } {
            if !self.seen.is_empty() {
                let m = self.seen[self.r.below(self.seen.len())];
                mirrors.push((m.at, m.normal));
            }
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

    /// The same sound as it spreads from `from`, for drawing: `count` ways, each until it has gone so many metres.
    pub fn wave(&mut self, world: &impl World, from: [f32; 3], count: usize, far: f32) -> Vec<Spark> {
        (0..count)
            .map(|i| {
                // evenly over a ball
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
                let (flat, turn) = ((1.0 - y * y).sqrt(), i as f32 * 2.399_963);
                let mut way = [flat * turn.cos(), y, flat * turn.sin()];
                let (mut at, mut gone, mut left) = (from, 0.0, [1.0f32; 3]);
                let mut spark = Spark { turns: vec![(at, 0.0, left)], met: Vec::new() };
                while gone < far && left[1] > 1e-3 && spark.turns.len() < 24 {
                    self.asked += 1;
                    let Some(hit) = world.ray(at, way, far - gone) else {
                        spark.turns.push((add(at, way, far - gone), far / AIR, left));
                        break;
                    };
                    gone += hit.distance;
                    let p = add(at, way, hit.distance);
                    spark.turns.push((p, gone / AIR, left));
                    if let Some((there, on)) = hit.onward {
                        spark.met.push("portal");
                        spark.turns.push((there, gone / AIR, left));
                        spark.met.push("portal");
                        (at, way) = (there, on);
                        continue;
                    }
                    spark.met.push(hit.material.name);
                    for (l, s) in left.iter_mut().zip(hit.material.swallows) {
                        *l *= 1.0 - s;
                    }
                    way = self.off(way, hit.normal, hit.material.rough);
                    at = add(p, hit.normal, OFF);
                }
                spark
            })
            .collect()
    }
}
