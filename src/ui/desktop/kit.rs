//! The shape of a person: the free base body (docs/people.md) and how far each of its points goes for every slider,
//! from `assets/things/people/kit.folk`, made by `blender/people/kit/sliders.py`.
//!
//! Heads, hair and clothes were modelled apart, on that same body. Each of their points is tied once to the place
//! of the body's skin nearest to it, and goes wherever that place goes. So one slider moves a face, its hair and its
//! beard together, and new hair or a new coat fits everybody without being made for them.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;
use serde::Deserialize;

use super::folk::{FURTHER, GROWN_ON, PARTS, Person, anew, before};

/// Sliders that the base body has no list for: they weigh its ages, sexes and builds anew.
#[cfg(test)]
pub const FACE_OWN: [&str; 2] = ["age", "softness"];
#[cfg(test)]
pub const BODY_OWN: [&str; 8] = ["height", "build", "muscle", "figure", "frame", "waist", "legs", "trim"];
/// As tall as everything was modelled, and how much of that a slider adds or takes.
const TALL: f32 = 1.72;
const TALLER: f32 = 0.11;
/// Where every head was put: how high its eyes, how far ahead their front.
const EYES: f32 = 1.604;
const FRONT: f32 = 0.0776;

/// So many sliders of one group may be at their ends at once, counted as the square root of their squares.
const TOGETHER: f32 = 1.5;
/// Where there is little room and much to fold, fewer.
const CLOSE: f32 = 1.1;
/// Heads were modelled 7.6 to a body and photographs of people have nearer 7: so much larger, from the neck up.
const LARGER: f32 = 1.055;
/// So often the difference along the edge of a part is spread over it: enough for the jaw, the widest.
const EVENLY: usize = 150;
const NECK: Vec3 = Vec3::new(0.0, 1.475, 0.014);
/// Where the arms hang from, and how far they are brought in from how clothes are cut: radians.
const SHOULDER: Vec3 = Vec3::new(0.165, 1.345, 0.016);
const ARMS_IN: f32 = 0.27;
/// The pieces that are arm, in `sliders.py: dressed`.
const ARMS: [[u8; 3]; 2] = [[4, 5, 6], [10, 11, 12]];

/// Which points a slider moves, and how far.
#[derive(Default)]
struct Move {
    at: Vec<u16>,
    by: Vec<Vec3>,
}

struct Slider {
    group: String,
    body: bool,
    /// On a head made anew: `FURTHER`.
    further: [f32; 2],
    more: Move,
    less: Move,
}

pub struct Head {
    /// The base body's points as this head's.
    points: Vec<Vec3>,
    own: Macros,
}

/// What the base body weighs instead of moving: years, and the rest from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Macros {
    woman: f32,
    age: f32,
    muscle: f32,
    weight: f32,
    roots: [f32; 3],
}

/// The head whose shape a piece was made on.
fn made_on<'a>(piece: &Follows, head: &'a str) -> &'a str {
    match piece {
        Follows::Hair(_) => before(head),
        Follows::Own(_) | Follows::Hat(_) => GROWN_ON,
        _ => head,
    }
}

impl Macros {
    fn toward(&self, to: &Self, much: f32) -> Self {
        let between = |a: f32, b: f32| a + (b - a) * much;
        Self {
            woman: between(self.woman, to.woman),
            age: between(self.age, to.age),
            muscle: between(self.muscle, to.muscle),
            weight: between(self.weight, to.weight),
            roots: std::array::from_fn(|i| between(self.roots[i], to.roots[i])),
        }
    }
}

/// Between everybody: the one all clothes were cut for.
const BETWEEN: Macros = Macros { woman: 0.5, age: 30.0, muscle: 0.5, weight: 0.5, roots: [1.0; 3] };

pub struct Kit {
    base: Vec<Vec3>,
    quads: Vec<[u16; 4]>,
    sliders: BTreeMap<String, Slider>,
    corners: HashMap<String, Move>,
    heads: HashMap<String, Head>,
    eyes: [Vec<u16>; 2],
    ears: Vec<bool>,
    body: Vec<u16>,
    /// The base body as it stands inside our clothes, the piece each point is of, and how that piece was turned for it.
    dressed: Vec<Vec3>,
    piece: Vec<u8>,
    turns: Vec<Mat3>,
    /// From the tubes our clothes were cut as to a body that stands at ease: `blender/people/kit/stance.py`.
    stance: Vec<Vec3>,
    /// Where the bones meet, and which points of the body lie round each of these places.
    joints: Vec<InfoJoint>,
    beside: Vec<Vec<u16>>,
    /// How much of each point hangs from a shoulder.
    arm: Arc<Vec<Vec3>>,
}

#[derive(Deserialize)]
struct Info {
    points: usize,
    unit: f32,
    base: usize,
    quads: At,
    sliders: Vec<InfoSlider>,
    corners: Vec<InfoCorner>,
    groups: HashMap<String, At>,
    heads: Vec<InfoHead>,
    dressed: InfoDressed,
    joints: Vec<InfoJoint>,
}
#[derive(Deserialize)]
struct InfoJoint {
    name: String,
    at: Vec3,
    ring: Vec<u16>,
    /// How much of each; they add up to one.
    share: Vec<f32>,
}
#[derive(Deserialize)]
struct At {
    at: usize,
    many: usize,
    #[serde(default)]
    times: f32,
}
#[derive(Deserialize)]
struct InfoSlider {
    name: String,
    group: String,
    more: Option<At>,
    less: Option<At>,
}
#[derive(Deserialize)]
struct InfoCorner {
    name: String,
    #[serde(flatten)]
    at: At,
}
#[derive(Deserialize)]
struct InfoHead {
    id: String,
    points: usize,
    woman: f32,
    age: f32,
    muscle: f32,
    weight: f32,
    roots: [f32; 3],
}
#[derive(Deserialize)]
struct InfoDressed {
    points: usize,
    stance: usize,
    piece: usize,
    turns: Vec<[f32; 9]>,
}

/// Blender's axes to the game's: z was up and one looked along y.
fn ours(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Kit {
    /// `None` if it is no such file, or cut short.
    pub fn read(file: &[u8]) -> Option<Self> {
        let long = u32::from_le_bytes(file.get(..4)?.try_into().ok()?) as usize;
        let info: Info = serde_json::from_slice(file.get(4..4 + long)?).ok()?;
        let blob = file.get(4 + long..)?;
        let n = info.points;
        let shorts = |at: usize, many: usize| -> Option<Vec<u16>> { Some(blob.get(at..at + many * 2)?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect()) };
        let points = |at: usize| -> Option<Vec<Vec3>> {
            let all: Vec<f32> = blob.get(at..at + n * 12)?.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
            Some(all.as_chunks::<3>().0.iter().map(|p| ours(Vec3::from(*p))).collect())
        };
        let moves = |at: &At| -> Option<Move> {
            let to = shorts(at.at, at.many)?;
            let by = shorts(at.at + at.many * 2, at.many * 3)?;
            let by = by.as_chunks::<3>().0.iter().map(|p| ours(Vec3::from(p.map(|v| v as i16 as f32 * info.unit * at.times)))).collect();
            to.iter().all(|i| (*i as usize) < n).then_some(Move { at: to, by })
        };
        let end = |at: &Option<At>| at.as_ref().map_or(Some(Move::default()), moves);
        let group = |name: &str| info.groups.get(name).and_then(|g| shorts(g.at, g.many)).filter(|g| g.iter().all(|i| (*i as usize) < n));
        let quads: Vec<[u16; 4]> = shorts(info.quads.at, info.quads.many * 4)?.as_chunks::<4>().0.to_vec();
        if quads.iter().flatten().any(|i| *i as usize >= n) {
            return None;
        }
        let mut ears = vec![false; n];
        group("ears")?.iter().for_each(|i| ears[*i as usize] = true);
        let mut beside = vec![Vec::new(); n];
        for q in &quads {
            for k in 0..4 {
                let (a, b) = (q[k], q[(k + 1) % 4]);
                if a != b {
                    beside[a as usize].push(b);
                    beside[b as usize].push(a);
                }
            }
        }
        let turns: Vec<Mat3> = info
            .dressed
            .turns
            .iter()
            .map(|t| {
                // As it was, row by row, for Blender's axes: there and back.
                let was = Mat3::from_cols_array(t).transpose();
                let back = |v: Vec3| Vec3::new(v.x, -v.z, v.y);
                Mat3::from_cols(ours(was * back(Vec3::X)), ours(was * back(Vec3::Y)), ours(was * back(Vec3::Z)))
            })
            .collect();
        let piece = blob.get(info.dressed.piece..info.dressed.piece + n)?.to_vec();
        if piece.iter().any(|p| *p as usize >= turns.len()) {
            return None;
        }
        let joints: Vec<InfoJoint> = info.joints.into_iter().map(|j| InfoJoint { at: ours(j.at), ..j }).collect();
        if joints.iter().any(|j| j.ring.is_empty() || j.ring.len() != j.share.len() || j.ring.iter().any(|i| *i as usize >= n)) {
            return None;
        }
        let arm = piece.iter().map(|p| Vec3::X * f32::from(u8::from(ARMS.iter().flatten().any(|a| a == p)))).collect();
        let mut kit = Self {
            arm: Arc::new(vec![]),
            base: points(info.base)?,
            sliders: info.sliders.iter().map(|s| Some((s.name.clone(), Slider { group: s.group.clone(), body: s.group == "Body", further: FURTHER.iter().find(|f| f.0 == s.name).map_or([1.0; 2], |f| [f.1, f.2]), more: end(&s.more)?, less: end(&s.less)? }))).collect::<Option<_>>()?,
            corners: info.corners.iter().map(|c| Some((c.name.clone(), moves(&c.at)?))).collect::<Option<_>>()?,
            heads: info.heads.iter().map(|h| Some((h.id.clone(), Head { points: points(h.points)?, own: Macros { woman: h.woman, age: h.age, muscle: h.muscle, weight: h.weight, roots: h.roots } }))).collect::<Option<_>>()?,
            eyes: [group("eye_l")?, group("eye_r")?],
            body: group("body")?,
            dressed: points(info.dressed.points)?,
            stance: points(info.dressed.stance)?,
            joints,
            quads,
            ears,
            piece,
            turns,
            beside,
        };
        let mut arm: Vec<Vec3> = arm;
        kit.calm(&mut arm, 8);
        kit.arm = Arc::new(arm);
        Some(kit)
    }

    /// Whether there is such a slider, of the face or of the body.
    #[cfg(test)]
    pub fn knows(&self, name: &str, body: bool) -> bool {
        self.sliders.get(name).is_some_and(|s| s.body == body) || (if body { &BODY_OWN[..] } else { &FACE_OWN[..] }).contains(&name)
    }

    /// The base body, so old, so heavy and so on, and always as tall.
    fn weighed(&self, m: Macros) -> Vec<Vec3> {
        let mut all = self.base.clone();
        let mut add = |name: String, much: f32| {
            if let Some(corner) = self.corners.get(&name).filter(|_| much != 0.0) {
                corner.at.iter().zip(&corner.by).for_each(|(i, by)| all[*i as usize] += *by * much);
            }
        };
        let old = ((m.age - 25.0) / 65.0).clamp(0.0, 1.0);
        let whole: f32 = m.roots.iter().sum::<f32>().max(1e-6);
        let thirds = |x: f32| [("min", (1.0 - 2.0 * x).max(0.0)), ("average", 1.0 - (2.0 * x - 1.0).abs()), ("max", (2.0 * x - 1.0).max(0.0))];
        for (sex, a) in [("male", 1.0 - m.woman), ("female", m.woman)] {
            for (age, c) in [("young", 1.0 - old), ("old", old)] {
                for (root, share) in ["african", "asian", "caucasian"].iter().zip(m.roots) {
                    add(format!("{root}-{sex}-{age}"), a * c * share / whole);
                }
                for (muscle, x) in thirds(m.muscle) {
                    for (weight, y) in thirds(m.weight) {
                        add(format!("{sex}-{age}-{muscle}-{weight}"), a * c * x * y);
                    }
                }
            }
        }
        let (low, high) = self.body.iter().map(|i| all[*i as usize].y).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        let size = TALL / (high - low).max(0.1);
        all.iter_mut().for_each(|p| *p = (*p - Vec3::Y * low) * size);
        all
    }

    /// How far every point goes for the sliders of the kit alone.
    fn slid(&self, sliders: &BTreeMap<String, f32>, body: bool, further: bool, into: &mut [Vec3]) {
        // One or two may go to their ends. Many of one place together would fold it up, so they share.
        let mut much: HashMap<&str, f32> = HashMap::new();
        let known = || sliders.iter().filter_map(|(name, v)| self.sliders.get(name).filter(|s| s.body == body && v.is_finite()).map(|s| (s, v.clamp(-1.0, 1.0))));
        known().for_each(|(s, v)| *much.entry(&s.group).or_default() += v * v);
        for (slider, v) in known() {
            let most = if matches!(slider.group.as_str(), "Nose" | "Mouth" | "Jaw") { CLOSE } else { TOGETHER };
            let v = v / (much[slider.group.as_str()].sqrt() / most).max(1.0);
            let v = if further { v * slider.further[usize::from(v > 0.0)] } else { v };
            let end = if v > 0.0 { &slider.more } else { &slider.less };
            end.at.iter().zip(&end.by).for_each(|(i, by)| into[*i as usize] += *by * v.abs());
        }
    }

    /// Eyes at one height and one depth, as heads were put.
    fn put(&self, points: &mut [Vec3]) {
        let eyes = || self.eyes.iter().flatten().map(|i| points[*i as usize]);
        let front = eyes().map(|p| -p.z).fold(f32::MIN, f32::max);
        let high = eyes().map(|p| p.y).sum::<f32>() / eyes().count().max(1) as f32;
        let by = Vec3::new(0.0, EYES - high, front - FRONT);
        points.iter_mut().for_each(|p| *p += by);
    }

    /// How much a point of the face belongs to one of `PARTS`, by where it is on the head all others were made on: 1 within, 0 outside.
    fn part_of(which: usize, p: Vec3) -> f32 {
        let (x, y, z) = (p.x.abs(), p.y, p.z);
        // All eyes are at one height and as far forward, so these places hold for everybody.
        let round = |at: [f32; 3], wide: [f32; 3]| 1.0 - ((Vec3::new(x, y, z) - Vec3::from(at)) / Vec3::from(wide)).length();
        let nose = round([0.0, 1.583, -0.095], [0.027, 0.046, 0.045]);
        let ear = round([0.080, 1.583, 0.014], [0.030, 0.050, 0.046]);
        let inside = match which {
            // With the brow above them; the nose between them stays.
            0 => round([0.033, 1.612, -0.068], [0.031, 0.042, 0.050]),
            1 => nose,
            // Lips go over whole, and the skin round them needs room to follow. The nose stays as it is.
            2 => {
                let wings = round([0.0, 1.580, -0.100], [0.030, 0.0215, 0.040]);
                let all = smooth(0.0, 0.35, round([0.0, 1.532, -0.080], [0.066, 0.046, 0.066])) * smooth(-0.02, 0.25, -wings);
                return if Self::lips(p) { 1.0 } else { all };
            }
            3 => ear,
            // Chin and cheeks, up to the ear. High up the cheek it ends slowly: a narrow jaw under full cheeks left a dent there.
            _ => {
                let eye = round([0.033, 1.612, -0.068], [0.031, 0.042, 0.050]);
                return smooth(0.0, 1.0, (1.615 - y) / 0.085) * smooth(0.0, 1.0, (0.060 - z) / 0.120) * smooth(0.0, 1.0, (y - 1.475) / 0.045) * smooth(0.0, 0.8, -nose) * smooth(0.0, 0.5, -ear.max(eye));
            }
        };
        smooth(0.0, 0.35, inside)
    }

    /// The lips, on the same head.
    fn lips(p: Vec3) -> bool {
        p.z < -0.060 && Vec2::new(p.x / 0.029, (p.y - 1.5375) / 0.012).length() < 1.0
    }

    /// Lays a part of another head into this one, by its shape. What the two differ by along its edge is taken off all through
    /// it, as evenly as a stretched skin would: so there is no step, and a nose stands out from its own face as from the other.
    fn lend(&self, part: usize, head: &[Vec3], other: &[Vec3], face: &mut [Vec3]) {
        let Some(like) = self.heads.get(GROWN_ON) else { return };
        let mut much: Vec<f32> = like.points.iter().map(|p| Self::part_of(part, *p)).collect();
        let far: Vec<Vec3> = (0..head.len()).map(|i| other[i] - head[i] - face[i]).collect();
        let mut skin = vec![false; head.len()];
        self.body.iter().for_each(|i| skin[*i as usize] = true);
        let within: Vec<usize> = (0..head.len()).filter(|i| skin[*i] && much[*i] > 0.0 && !self.beside[*i].is_empty()).collect();
        if within.is_empty() {
            return;
        }
        // At the edge it is all of the difference; within, the mean of what lies beside it, until nothing changes any more.
        let mut edge = far.clone();
        let (sum, many) = within.iter().flat_map(|i| &self.beside[*i]).map(|k| *k as usize).filter(|k| much[*k] == 0.0).fold((Vec3::ZERO, 0.0), |(sum, many), k| (sum + far[k], many + 1.0_f32));
        within.iter().for_each(|i| edge[*i] = sum / many.max(1.0));
        for _ in 0..EVENLY {
            for i in &within {
                let near = &self.beside[*i];
                let mean = near.iter().map(|k| edge[*k as usize]).sum::<Vec3>() / near.len() as f32;
                edge[*i] = edge[*i] + (mean - edge[*i]) * 1.7;
            }
        }
        if part == 2 || part == 4 {
            // Spread evenly, a wider mouth would only count as a wider face. So the lips are moved as one: with the mouth they are
            // as wide and full as the other's, hung up at their upper edge, for under the nose there is little room. With the jaw they stay one's own.
            let (whole, round): (Vec<usize>, Vec<usize>) = within.iter().copied().partition(|i| Self::lips(like.points[*i]));
            let mean = |of: &dyn Fn(usize) -> Vec3, high: f32| {
                let (sum, many) = whole.iter().filter(|i| like.points[**i].y > high).fold((Vec3::ZERO, 0.0_f32), |(sum, many), i| (sum + of(*i), many + 1.0));
                sum / many.max(1.0)
            };
            if part == 2 {
                let upper = mean(&|i| far[i], 1.5445);
                whole.iter().for_each(|i| edge[*i] = upper);
            } else {
                let goes = mean(&|i| far[i] - edge[i], 0.0);
                let share = whole.iter().map(|i| much[*i]).sum::<f32>() / whole.len().max(1) as f32;
                whole.iter().for_each(|i| (edge[*i], much[*i]) = (far[*i] - goes, share));
            }
            for _ in 0..EVENLY {
                for i in &round {
                    let near = &self.beside[*i];
                    let mean = near.iter().map(|k| edge[*k as usize]).sum::<Vec3>() / near.len() as f32;
                    edge[*i] = edge[*i] + (mean - edge[*i]) * 1.7;
                }
            }
        }
        within.iter().for_each(|i| face[*i] += (far[*i] - edge[*i]) * much[*i]);
        // Eyeballs, teeth and the like hang on nothing: each goes as a whole with the skin round it.
        let mut seen = skin;
        for start in 0..head.len() {
            if seen[start] {
                continue;
            }
            let (mut all, mut next) = (vec![start], 0);
            seen[start] = true;
            while let Some(i) = all.get(next).copied() {
                next += 1;
                for k in self.beside[i].iter().map(|k| *k as usize) {
                    if !seen[k] {
                        seen[k] = true;
                        all.push(k);
                    }
                }
            }
            let mid = all.iter().map(|i| like.points[*i]).sum::<Vec3>() / all.len() as f32;
            let share = Self::part_of(part, mid);
            if share > 0.0 {
                let (sum, whole) = within.iter().fold((Vec3::ZERO, 1e-9), |(sum, whole), i| {
                    let w = (-like.points[*i].distance_squared(mid) / (0.015 * 0.015)).exp();
                    (sum + edge[*i] * w, whole + w)
                });
                all.iter().for_each(|i| face[*i] += (far[*i] - sum / whole) * share);
            }
        }
    }

    /// Where every point of the skin goes for this person.
    pub fn goes(&self, who: &Person) -> Option<Goes> {
        let head = self.heads.get(&who.from)?;
        let of = |all: &BTreeMap<String, f32>, name: &str| all.get(name).copied().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let (age, soft) = (of(&who.face, "age"), of(&who.face, "softness"));
        let (tall, build, muscle, figure) = (of(&who.body, "height"), of(&who.body, "build"), of(&who.body, "muscle"), of(&who.body, "figure"));

        // The face: from as it was modelled to as it is wanted.
        let other = self.heads.get(&who.with).filter(|_| who.mix.is_finite() && who.mix > 0.0).map(|h| (h, who.mix.min(1.0)));
        // Whoever is half another is half as old as they, too.
        let own = other.map_or(head.own, |(h, much)| head.own.toward(&h.own, much));
        let mut to = own;
        to.age = if age > 0.0 { own.age + age * (82.0 - own.age).max(0.0) } else { own.age + age * (own.age - 25.0).max(0.0) };
        // Somewhat beyond the end, so that the slider does something on both sides whoever one begins from.
        to.woman = if soft > 0.0 { own.woman + soft * (1.0 - own.woman).max(0.3) } else { own.woman + soft * 0.3_f32.max(own.woman) };
        to.weight = (own.weight + build * 0.40).clamp(0.0, 1.0);
        to.muscle = (own.muscle + muscle * 0.30).clamp(0.0, 1.0);
        let mut face = vec![Vec3::ZERO; self.base.len()];
        if to != own {
            let (mut was, mut is) = (self.weighed(own), self.weighed(to));
            self.put(&mut was);
            self.put(&mut is);
            face.iter_mut().zip(is.iter().zip(&was)).for_each(|(d, (is, was))| *d = *is - *was);
        }
        self.slid(&who.face, false, anew(&who.from), &mut face);
        self.calm(&mut face, 2);
        let mut lent = vec![Vec3::ZERO; face.len()];
        // All heads are made of the same points, so that between any two of them lies a face as well.
        if let Some((other, much)) = other {
            lent.iter_mut().zip(other.points.iter().zip(&head.points)).for_each(|(d, (is, was))| *d = (*is - *was) * much);
        }
        for (part, whose) in who.parts.iter().filter(|_| super::folk::FACE_PARTS.load(std::sync::atomic::Ordering::Relaxed)) {
            if let (Some(k), Some(other)) = (PARTS.iter().position(|p| p.0 == part), self.heads.get(whose)) {
                self.lend(k, &head.points, &other.points, &mut lent);
            }
        }
        // Age and sliders work on whatever face that makes.
        face.iter_mut().zip(&lent).for_each(|(d, lent)| *d += *lent);
        let eyes = self.eyes.each_ref().map(|eye| {
            let ball = |at: &dyn Fn(usize) -> Vec3| {
                let mid = eye.iter().map(|i| at(*i as usize)).sum::<Vec3>() / eye.len().max(1) as f32;
                (mid, eye.iter().map(|i| at(*i as usize).distance(mid)).sum::<f32>() / eye.len().max(1) as f32)
            };
            let (was, is) = (ball(&|i| head.points[i]), ball(&|i| head.points[i] + face[i]));
            Eye { was: was.0, is: is.0, size: is.1 / was.1.max(1e-6) }
        });
        // Under the jaw it becomes the one neck that all collars were made for.
        face.iter_mut().zip(&head.points).for_each(|(d, p)| *d *= smooth(1.482, 1.522, p.y));

        // The body, from the one between all others.
        let between = BETWEEN;
        let mut to = between;
        to.weight = 0.5 + build * if build > 0.0 { 0.42 } else { 0.36 };
        to.muscle = 0.5 + muscle * 0.45;
        to.woman = 0.5 + figure * 0.5;
        to.age = between.age + age.max(0.0) * 30.0;
        let mut body = vec![Vec3::ZERO; self.base.len()];
        if to != between {
            let (was, is) = (self.weighed(between), self.weighed(to));
            body.iter_mut().zip(is.iter().zip(&was)).for_each(|(d, (is, was))| *d = *is - *was);
        }
        // Its own sex, weight and years are not quite those of measured people (blender/people/kit/fit.py).
        let woman = to.woman;
        for (name, much) in [
            ("male", 1.0 - woman),
            ("female", woman),
            ("heavy-male", build.max(0.0) * (1.0 - woman)),
            ("heavy-female", build.max(0.0) * woman),
            ("thin-male", (-build).max(0.0) * (1.0 - woman)),
            ("thin-female", (-build).max(0.0) * woman),
            ("old", age.max(0.0)),
            ("strong", muscle),
        ] {
            if let Some(more) = self.corners.get(&format!("more-{name}")).filter(|_| much != 0.0) {
                more.at.iter().zip(&more.by).for_each(|(i, by)| body[*i as usize] += *by * much);
            }
        }
        self.slid(&who.body, true, false, &mut body);
        body.iter_mut().zip(&self.piece).for_each(|(d, piece)| *d = self.turns[*piece as usize] * *d);
        // Cloth lies over what is beneath it, and does not follow every hollow.
        // Calming also takes a little from what goes round a limb: that is given back.
        let as_wished = body.clone();
        self.calm(&mut body, 6);
        let mut lost: Vec<Vec3> = as_wished.iter().zip(&body).map(|(a, b)| *a - *b).collect();
        self.calm(&mut lost, 6);
        body.iter_mut().zip(&lost).for_each(|(d, lost)| *d += *lost);
        body.iter_mut().zip(&self.stance).for_each(|(d, stance)| *d += *stance);
        let mut shape = Shape::new(["frame", "waist", "legs", "trim"].map(|name| of(&who.body, name)), woman, muscle, build, self.middle_of_arm(&body));
        shape.belly = of(&who.body, "belly").max(0.0) * shape.fit * (1.0 - 0.6 * woman);
        (shape.bust, shape.hips) = ((of(&who.body, "chest") - 0.35).max(0.0) * woman * shape.fit, (of(&who.body, "hips") - 0.1).max(0.0) * woman * shape.fit);
        shape.open = matches!(who.top.is.as_str(), "shirt" | "waistcoat");
        let size = 1.0 + tall * TALLER;
        let wide = 1.0 + tall * TALLER * 0.55;
        // The collar goes as a whole, and the head with it.
        let ring = |p: Vec3| (1.44..1.50).contains(&p.y) && Vec2::new(p.x, p.z).length() < 0.10;
        let mut collar = (Vec3::ZERO, 0.0_f32);
        self.dressed.iter().zip(&body).filter(|(p, _)| ring(**p)).for_each(|(_, d)| collar = (collar.0 + *d, collar.1 + 1.0));
        let collar = Vec3::new(0.0, 1.0, 1.0) * collar.0 / collar.1.max(1.0);
        let cloth = self.hung(&body);
        // Beside a waist, and from broader shoulders, arms hang closer.
        let arms_in = ARMS_IN * (1.0 - 0.5 * build.max(0.0) - 0.25 * figure.max(0.0) - 0.15 * muscle.max(0.0)) + shape.arms_in();
        Some(Goes { face, eyes, body, cloth, collar, shape, size, wide, arm: self.arm.clone(), arms_in, lent: !who.parts.is_empty() && super::folk::FACE_PARTS.load(std::sync::atomic::Ordering::Relaxed) })
    }

    /// The middle of an arm of the body moved like this: wrist, elbow and shoulder of its bones, on the side where x is above 0.
    fn middle_of_arm(&self, body: &[Vec3]) -> [Vec3; 3] {
        ["hand", "fore", "upper"].map(|name| {
            let joint = self.joints.iter().find(|j| j.at.x > 0.0 && j.name.strip_suffix(['l', 'r']).and_then(|n| n.strip_suffix('_')) == Some(name));
            joint.map_or(SHOULDER, |j| j.at + j.ring.iter().zip(&j.share).map(|(i, much)| body[*i as usize] * *much).sum::<Vec3>())
        })
    }

    /// Where the joints were as the clothes were cut, before anybody's body moved them.
    pub fn cut_for(&self) -> Vec<(&str, Vec3)> {
        self.joints.iter().map(|j| (j.name.as_str(), j.at)).collect()
    }

    /// Where every bone of somebody begins while they stand, in the game's axes: names and order as in
    /// `blender/people/legs/rig.py` and `upper.py`, `_l` at x < 0. The feet are at the origin.
    pub fn joints(&self, goes: &Goes) -> Vec<(&str, Vec3)> {
        let ring = |all: &[Vec3], j: &InfoJoint| j.ring.iter().zip(&j.share).map(|(i, much)| all[*i as usize] * *much).sum::<Vec3>();
        self.joints.iter().map(|j| (j.name.as_str(), goes.dress(j.at, ring(&goes.body, j), ring(&goes.arm, j).x))).collect()
    }

    /// How much a point of the body lies under the front of a shirt, 0 to 1. Nearly half of those there are loose: no surface has
    /// them, no cloth is tied to them and they do not move with anybody.
    fn chest(&self, i: usize) -> f32 {
        if self.beside[i].is_empty() {
            return 0.0;
        }
        let p = self.dressed[i];
        smooth(1.02, 1.12, p.y) * smooth(1.45, 1.38, p.y) * smooth(0.05, 0.0, p.z) * smooth(0.6, 0.2, self.arm[i].x)
    }

    /// What is worn does not follow a chest like paint: it spans from where that stands out most, falls nearly straight from there,
    /// and shows nothing smaller than a hand.
    fn hung(&self, body: &[Vec3]) -> Vec<Vec3> {
        const WIDE: f32 = 0.032;
        let under: Vec<(usize, f32)> = (0..body.len()).map(|i| (i, self.chest(i))).filter(|(_, much)| *much > 0.02).collect();
        // Where points lie close together each counts for less.
        let counts: Vec<f32> = under
            .iter()
            .map(|(i, _)| {
                let near = &self.beside[*i];
                (near.iter().map(|k| self.dressed[*i].distance(self.dressed[*k as usize])).sum::<f32>() / near.len().max(1) as f32).powi(2)
            })
            .collect();
        let even = |moves: &[Vec3]| -> Vec<Vec3> {
            under
                .iter()
                .enumerate()
                .map(|(n, (i, _))| {
                    let mut sum = (Vec3::ZERO, 0.0);
                    for (((k, _), count), by) in under.iter().zip(&counts).zip(moves) {
                        let far = self.dressed[*i].distance_squared(self.dressed[*k]);
                        if far < 16.0 * WIDE * WIDE {
                            let much = (-far / (2.0 * WIDE * WIDE)).exp() * count;
                            sum = (sum.0 + *by * much, sum.1 + much);
                        }
                    }
                    if sum.1 > 0.0 { sum.0 / sum.1 } else { moves[n] }
                })
                .collect()
        };
        let own: Vec<Vec3> = under.iter().map(|(i, _)| body[*i]).collect();
        let smoothed = even(&own);
        let hangs: Vec<Vec3> = under
            .iter()
            .zip(&own)
            .map(|((i, _), by)| {
                let at = self.dressed[*i];
                let out = under.iter().zip(&smoothed).map(|((k, _), s)| {
                    let to = self.dressed[*k] - at;
                    -s.z - if to.y >= 0.0 { 0.14 * to.y } else { -1.2 * to.y } - 0.25 * to.x.abs()
                });
                by.with_z(-out.fold(f32::MIN, f32::max))
            })
            .collect();
        let mut cloth = body.to_vec();
        for ((i, much), by) in under.iter().zip(even(&hangs)) {
            cloth[*i] = cloth[*i].lerp(by, *much);
        }
        for _ in 0..6 {
            let was = cloth.clone();
            for (i, much) in &under {
                let near = &self.beside[*i];
                if !near.is_empty() {
                    let mean = near.iter().map(|k| was[*k as usize]).sum::<Vec3>() / near.len() as f32;
                    cloth[*i] = was[*i].lerp(was[*i] * 0.4 + mean * 0.6, *much);
                }
            }
        }
        cloth
    }

    fn calm(&self, moves: &mut Vec<Vec3>, times: usize) {
        for _ in 0..times {
            *moves = (0..moves.len())
                .map(|i| {
                    let near = &self.beside[i];
                    if near.is_empty() { moves[i] } else { moves[i] * 0.4 + near.iter().map(|k| moves[*k as usize]).sum::<Vec3>() * (0.6 / near.len() as f32) }
                })
                .collect();
        }
    }

    /// Ties every point to the skin nearest to it.
    /// Hair, hats and beards made for a head go over to the one that took its place: by as much as the two lie apart beneath them.
    fn carried(&self, points: &mut [Vec3], knots: &[Knot], to: &Follows) {
        let made = if matches!(to, Follows::Hat(_)) { self.off(GROWN_ON, points) } else { vec![] };
        if let Some(by) = self.carries(to) {
            let by: Vec<Vec3> = knots.iter().map(|k| k.pulls(&by)).collect();
            let by = if matches!(to, Follows::Hat(_)) { evened(points, &by) } else { by };
            points.iter_mut().zip(by).for_each(|(p, by)| *p += by);
        }
        if let Follows::Hat(head) = to {
            self.make_room(head, points, &made);
        }
    }

    /// A hat goes with the skull alone, and others are broader at the nape: there its edge was up to 6 mm under the skin. It keeps the
    /// room it was `made` with, as much of it as hair needs, and behind at least that much, for there hair comes out from under it.
    /// What lies within a few millimetres moves together, lining and cloth, and further off ever less: else it tears.
    fn make_room(&self, head: &str, points: &mut [Vec3], made: &[Option<f32>]) {
        let needs: Vec<(Vec3, f32)> = (points.iter().zip(made).zip(self.off(head, points)))
            .filter_map(|((p, made), is)| Some((*p, room(*p, (*made)?) - is?)))
            .filter(|n| n.1 > 0.0)
            .collect();
        for p in points {
            let by = needs.iter().map(|(at, much)| much * (1.0 - smooth(0.006, 0.046, at.distance(*p)))).fold(0.0, f32::max);
            *p += (*p - SKULL).normalize_or_zero() * by * 1.1;
        }
    }

    /// How far off the skin of a head each of these points lies, less than nothing inside.
    /// None beside an edge of what is asked, as round the ears, which are left out.
    fn off(&self, head: &str, points: &[Vec3]) -> Vec<Option<f32>> {
        let Some(Head { points: skin, .. }) = self.heads.get(head) else { return vec![None; points.len()] };
        let tris: Vec<[u16; 3]> = self.quads.iter().filter(|q| skin[q[0] as usize].y > 1.5 && !q.iter().any(|i| self.ears[*i as usize])).flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).filter(|t| t[0] != t[2] && t[1] != t[2]).collect();
        let net = Net::new(skin, &tris);
        points
            .iter()
            .map(|p| {
                let knot = net.nearest(skin, &tris, *p);
                let [a, b, c] = knot.at.map(|i| skin[i as usize]);
                let on = a * knot.of.x + b * knot.of.y + c * knot.of.z;
                let out = (b - a).cross(c - a).normalize_or_zero();
                let out = if out.dot(on - SKULL) < 0.0 { -out } else { out };
                ((*p - on).normalize_or(out).dot(out).abs() > 0.9).then(|| (*p - on).dot(out))
            })
            .collect()
    }

    /// How far each point of the skin lies from that of the head a thing was made on.
    pub(super) fn carries(&self, to: &Follows) -> Option<Vec<Vec3>> {
        let (Follows::Hair(head) | Follows::Own(head) | Follows::Hat(head)) = to else { return None };
        let made = made_on(to, head);
        let (was, is) = (self.heads.get(made)?, self.heads.get(head)?);
        if made == head {
            return None;
        }
        let mut by: Vec<Vec3> = is.points.iter().zip(&was.points).map(|(is, was)| *is - *was).collect();
        self.calm(&mut by, 4);
        Some(by)
    }

    /// A tie in four bytes: which half of which quad, and how much of two of its corners. And back.
    #[cfg(test)]
    pub(super) fn packed(&self, knots: &[Knot]) -> Vec<[u8; 4]> {
        let mut halves = HashMap::new();
        for (i, q) in self.quads.iter().enumerate() {
            for (half, t) in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]].into_iter().enumerate() {
                halves.entry(t).or_insert((i * 2 + half) as u16);
            }
        }
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        knots.iter().map(|k| { let [a, b] = halves[&k.at].to_le_bytes(); [a, b, byte(k.of.x), byte(k.of.y)] }).collect()
    }

    pub(super) fn unpacked(&self, ties: &[[u8; 4]]) -> Option<Vec<Knot>> {
        ties.iter()
            .map(|[a, b, x, y]| {
                let half = u16::from_le_bytes([*a, *b]);
                let q = self.quads.get(half as usize / 2)?;
                let (x, y) = (*x as f32 / 255.0, *y as f32 / 255.0);
                Some(Knot { at: if half % 2 == 0 { [q[0], q[1], q[2]] } else { [q[0], q[2], q[3]] }, of: Vec3::new(x, y, (1.0 - x - y).max(0.0)) })
            })
            .collect()
    }

    /// A number for the skin that hair made on `GROWN_ON` is tied to: another skin, another number.
    pub(super) fn grown_on(&self) -> u64 {
        let skin = self.heads.get(super::folk::GROWN_ON).into_iter().flat_map(|h| &h.points).flat_map(|p| p.to_array()).map(f32::to_bits);
        hashed(skin.chain(self.quads.iter().flatten().map(|i| *i as u32)))
    }

    pub fn tie(&self, points: &[Vec3], to: &Follows) -> Vec<Knot> {
        let (skin, wants): (&[Vec3], &dyn Fn(&[u16; 4]) -> bool) = match to {
            Follows::Dress => (&self.dressed, &|_| true),
            Follows::Skin(head) | Follows::Hair(head) | Follows::Own(head) | Follows::Hat(head) | Follows::Eye(head, _) => {
                // Hair was made on the older head: it is tied to that one, and then `carried`.
                let of = made_on(to, head);
                let Some(head) = self.heads.get(of) else { return vec![] };
                let ears = matches!(to, Follows::Hair(_) | Follows::Own(_) | Follows::Hat(_));
                (&head.points, if ears { &|q| !q.iter().any(|i| self.ears[*i as usize]) } else { &|_| true })
            }
        };
        let low = if matches!(to, Follows::Dress) { -1.0 } else { 1.38 };
        let tris: Vec<[u16; 3]> = self.quads.iter().filter(|q| wants(q) && skin[q[0] as usize].y > low).flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).filter(|t| t[0] != t[2] && t[1] != t[2]).collect();
        let net = Net::new(skin, &tris);
        // Hair that hangs beside the neck goes with the head it hangs from: else a lock is torn between the two.
        let hangs = |p: Vec3| matches!(to, Follows::Hair(_)) && (p.x.abs() > 0.07 || p.z > 0.02);
        let low = |p: Vec3| match to {
            Follows::Hat(_) => p.y.max(1.628),
            _ if hangs(p) => p.y.max(1.565),
            // A tail goes with the back of the head it hangs from: by the neck its end was bent on whoever holds theirs otherwise.
            Follows::Own(_) if p.z > 0.095 => p.y + (1.598 - p.y).max(0.0) * ((p.z - 0.095) / 0.017).min(1.0),
            _ => p.y,
        };
        let some = |points: &[Vec3]| {
            let mut knots: Vec<Knot> = Vec::with_capacity(points.len());
            for (i, p) in points.iter().enumerate() {
                // The two edges of a single strand lie on each other: one is asked for, the other goes along.
                let knot = match knots.last() {
                    Some(k) if i % 2 == 1 && p.distance_squared(points[i - 1]) < 1e-9 => *k,
                    _ => net.nearest(skin, &tris, p.with_y(low(*p))),
                };
                knots.push(knot);
            }
            knots
        };
        // A ponytail has 870 000 points and took four seconds: so much is shared out. An even number each, or pairs are parted. What is worn
        // in the world has 41 000 at most: that one hand does, for somebody plays meanwhile.
        const MANY: usize = 100_000;
        if points.len() < MANY {
            return some(points);
        }
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 6);
        std::thread::scope(|all| {
            let parts: Vec<_> = points.chunks(points.len().div_ceil(hands).next_multiple_of(2)).map(|part| all.spawn(move || some(part))).collect();
            parts.into_iter().flat_map(|part| part.join().expect("hair should be tied")).collect()
        })
    }
}

/// The kit as a file of the game.
#[derive(Asset, TypePath)]
pub struct KitFile(pub Arc<Kit>);

#[derive(TypePath, Default)]
pub struct KitLoader;

impl AssetLoader for KitLoader {
    type Asset = KitFile;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<KitFile, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Kit::read(&bytes).map(|kit| KitFile(Arc::new(kit))).ok_or_else(|| std::io::Error::other("no kit of people, or cut short"))
    }

    fn extensions(&self) -> &[&str] {
        &["folk"]
    }
}

/// What a piece follows.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Follows {
    /// The skin of a head, and what lies on it.
    Skin(String),
    /// Hair, beard and cap: the skull and the cheeks, but not the ears.
    Hair(String),
    /// Hair and beard made on `folk::GROWN_ON` and carried over to this head: tied, each to the skin it grows from.
    Own(String),
    /// A hat made on `folk::GROWN_ON`: it goes with the skull alone, or the ears and the neck below pull folds into it.
    Hat(String),
    /// Which of the two eyes in the file.
    Eye(String, usize),
    /// The body, from the neck down.
    Dress,
}

/// Three points of the base body, and how much of each.
#[derive(Clone, Copy, Debug)]
pub struct Knot {
    at: [u16; 3],
    of: Vec3,
}

impl Knot {
    fn pulls(&self, by: &[Vec3]) -> Vec3 {
        (0..3).map(|i| by[self.at[i] as usize] * self.of[i]).sum()
    }
}

/// FNV-1a: the same in every program and on every day.
pub(super) fn hashed(all: impl Iterator<Item = u32>) -> u64 {
    all.fold(0xcbf2_9ce4_8422_2325, |h, v| (h ^ v as u64).wrapping_mul(0x0100_0000_01b3))
}

pub struct Eye {
    was: Vec3,
    is: Vec3,
    size: f32,
}

/// How far everything goes for one person.
pub struct Goes {
    face: Vec<Vec3>,
    eyes: [Eye; 2],
    body: Vec<Vec3>,
    /// The same for what is worn: over the chest it hangs.
    cloth: Vec<Vec3>,
    collar: Vec3,
    shape: Shape,
    size: f32,
    wide: f32,
    arm: Arc<Vec<Vec3>>,
    arms_in: f32,
    /// Whether a part of the face is another's.
    lent: bool,
}

/// The outline of somebody, which the makers' sliders hardly reach: how broad and level the shoulders are, the waist, how long the
/// legs, and how closely trousers and hem lie. It moves the place itself, so cloth over cloth stays in its order, and bones go along.
/// All nought is how everybody was before the first of January 2027.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Shape {
    broad: f32,
    /// Shoulders further up, for women; a neck that falls to them, for men.
    level: f32,
    falls: f32,
    /// A shirt's collar lies open on the shoulders: cloth that rose beside it, as it may beside a rolled one, would stand over it.
    open: bool,
    /// What curves a woman has beyond a slender one's: clothes that follow a body would else smooth them away.
    bust: f32,
    hips: f32,
    /// And a belly, which they would flatten.
    belly: f32,
    waist: f32,
    legs: f32,
    trim: f32,
    /// How far clothes are cut to follow a body at all, 0 to 1, and what they then show of muscle and weight.
    fit: f32,
    muscle: f32,
    weight: f32,
    woman: f32,
    /// How strong an arm is beyond the others, 0 to 1: its sleeve is filled.
    big: f32,
    /// The middle of this body's own arm: wrist, elbow, shoulder.
    arm: [Vec3; 3],
}

/// What lies between the nearest two of some places, straight.
fn between<const N: usize>(at: [(f32, f32); N], x: f32) -> f32 {
    let i = at.iter().position(|a| x < a.0).unwrap_or(N);
    if i == 0 || i == N {
        return at[i.min(N - 1)].1;
    }
    let ((a, from), (b, to)) = (at[i - 1], at[i]);
    from + (to - from) * (x - a) / (b - a)
}

impl Shape {
    /// `frame`, `waist`, `legs` and `trim` are sliders from -1 to 1; the other way each goes less far.
    fn new([frame, waist, legs, trim]: [f32; 4], woman: f32, muscle: f32, build: f32, arm: [Vec3; 3]) -> Self {
        let less = |v: f32, much: f32| if v < 0.0 { v * much } else { v };
        let fit = (trim * 2.0).clamp(0.0, 1.0);
        Self {
            // A woman's shoulders stop sooner.
            broad: (less(frame, 0.4) - 1.35 * woman * (frame - 0.5).max(0.0)) * 2.15,
            big: if trim > 0.0 { ((muscle - 0.5) * 2.2 + build.max(0.0) * 0.8).clamp(0.0, 1.0) } else { 0.0 },
            // A man's shoulders are level as they are: higher they would stand up like pads.
            level: (less(frame, 0.3) * 2.5).min(1.0) * woman,
            falls: (frame * 2.2).clamp(0.0, 1.0) * (1.0 - 0.5 * woman),
            waist: less(waist, 0.5) * 1.3,
            legs: less(legs, 0.7),
            trim: less(trim, 0.4) * 1.1,
            fit,
            muscle: muscle.max(0.0) * fit,
            weight: build.max(0.0),
            woman,
            open: false,
            bust: 0.0,
            hips: 0.0,
            belly: 0.0,
            arm,
        }
    }

    /// Nobody asked for another outline: then not a hair is moved.
    fn none(&self) -> bool {
        [self.broad, self.waist, self.legs, self.trim] == [0.0; 4]
    }

    /// How much closer arms hang beside a waist, and from broader shoulders.
    fn arms_in(&self) -> f32 {
        0.05 * self.waist.max(0.0) + 0.036 * self.broad.max(0.0)
    }

    /// How much higher a place of the trunk or the legs is.
    fn lifts(&self, y: f32) -> f32 {
        self.legs * (0.055 * ((y - 0.10) / 0.785).clamp(0.0, 1.0) - 0.015 * ((y - 0.93) / 0.41).clamp(0.0, 1.0))
    }

    /// How far before the middle a sweater lies over a ribcage: fullest at the breastbone, and falling to the belt without a point.
    fn ribs(&self, x: f32, y: f32) -> f32 {
        let man = between([(0.90, 0.130), (0.96, 0.130), (1.04, 0.134), (1.12, 0.145), (1.20, 0.157), (1.26, 0.161), (1.32, 0.155), (1.36, 0.143), (1.40, 0.120)], y);
        let woman = between([(0.90, 0.130), (0.96, 0.128), (1.04, 0.126), (1.12, 0.138), (1.20, 0.160), (1.26, 0.164), (1.32, 0.150), (1.36, 0.136), (1.40, 0.114)], y);
        let out = man + (woman - man) * self.woman + 0.008 * self.muscle + 0.045 * self.weight * smooth(1.38, 1.10, y)
            + 0.060 * self.belly * (-((y - 1.03) / if y < 1.03 { 0.12 } else { 0.15 }).powi(2)).exp()
            + 0.0875 * self.bust * (-((y - 1.245) / if y < 1.245 { 0.085 } else { 0.07 }).powi(2)).exp();
        out * (1.0 - (x / 0.20).powi(2)).max(0.15).sqrt()
    }

    /// Where a place of the body goes; `arm` is how much of it hangs from a shoulder. Tried out with `blender/people/kit/outline.py`.
    fn of(&self, p: Vec3, arm: f32) -> Vec3 {
        if self.none() {
            return p;
        }
        let bell = |mid: f32, low: f32, high: f32| (-((p.y - mid) / if p.y < mid { low } else { high }).powi(2)).exp();
        let (y, side, trunk) = (p.y, if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0 - arm);
        // A hem that stands off further than the trousers comes nearer to them, whatever lies outside still outside.
        let round = (p.x / between([(0.84, 0.172), (0.90, 0.168), (1.0, 0.160)], y)).hypot(p.z / between([(0.84, 0.120), (0.90, 0.120), (1.0, 0.112)], y));
        let on = self.trim.clamp(0.0, 1.0) * trunk * smooth(0.80, 0.87, y) * smooth(1.08, 0.98, y);
        let near = if round > 1.0 { 1.0 + ((1.0 + (round - 1.0) * 0.35) / round - 1.0) * on } else { 1.0 };
        let (x, mut z) = (p.x * near, p.z * near);
        let ribs = 0.72 * self.fit * trunk * smooth(0.92, 1.0, y) * smooth(1.43, 1.38, y) * smooth(0.16, 0.09, x.abs()) * smooth(0.03, 0.07, -z);
        z -= (self.ribs(x, y) + z) * ribs;
        // Waist and seat about the middle of the trunk, more behind than in front.
        let of_trunk = smooth(0.78, 0.89, y) * trunk + arm;
        let (waist, seat) = (self.waist * bell(1.07, 0.13, 0.15), self.trim * bell(0.89, 0.09, 0.10));
        let hips = self.hips * bell(0.90, 0.10, 0.075);
        let wide = 1.0 - trunk * (waist * 0.17 + seat * 0.10 - hips * 0.16);
        let deep = 1.0 - trunk * if z > 0.0 { waist * 0.17 + seat * 0.20 - hips * 0.12 } else { waist * 0.02 + seat * 0.08 };
        // A leg about its own middle: thigh, knee and calf, one straight below the other.
        let mid = Vec2::new(between([(0.09, 0.110), (0.36, 0.114), (0.5, 0.103), (0.68, 0.092), (0.885, 0.088)], y) * side, between([(0.09, 0.01), (0.36, 0.030), (0.5, 0.0), (0.68, -0.015), (0.885, 0.005)], y));
        let leg = 1.0 - self.trim * between([(0.10, 0.0), (0.22, 0.12), (0.36, 0.17), (0.45, 0.19), (0.53, 0.22), (0.64, 0.13), (0.80, 0.08)], y)
            + self.muscle * between([(0.12, 0.0), (0.24, 0.03), (0.36, 0.15), (0.47, 0.02), (0.56, 0.0), (0.70, 0.14), (0.82, 0.08)], y)
            + self.hips * between([(0.50, 0.0), (0.66, 0.09), (0.80, 0.16)], y);
        // Between the thighs it stays as it is: drawn in there too, they would part below the seam and leave a hole.
        let inside = if (x - mid.x) * side < 0.0 { leg + (1.0 - leg) * smooth(0.60, 0.74, y) } else { leg };
        let mut limb = mid + (Vec2::new(x, z) - mid) * Vec2::new(inside, leg);
        limb.x -= side * self.fit * between([(0.0, 0.020), (0.36, 0.023), (0.52, 0.013), (0.70, 0.003), (0.82, 0.0)], y);
        limb.y -= self.fit * between([(0.10, 0.0), (0.18, 0.008), (0.36, 0.020), (0.52, 0.008), (0.70, 0.0)], y);
        if self.fit > 0.0 && y < 0.80 {
            limb.x = side * (limb.x * side).max(0.003);
        }
        let mut to = Vec2::new(x * wide, z * deep) * of_trunk + limb * (1.0 - of_trunk);
        // A sleeve is slimmer about the arm's own middle, and its cuff closes round the wrist; a hand is thinner than that and stays.
        if arm > 0.0 {
            let [wrist, elbow, shoulder] = self.arm;
            let part = |a: Vec3, b: Vec3| a.lerp(b, ((y - a.y) / (b.y - a.y).max(1e-4)).clamp(0.0, 1.0));
            let bone = if y < elbow.y { part(wrist, elbow) } else { part(elbow, shoulder) };
            let off = Vec2::new(x - bone.x * side, z - bone.z);
            let slim = arm * ((0.24 * self.trim + 0.043 * self.broad - 0.10 * self.muscle).max(0.0) - 0.22 * self.big) * smooth(0.93, 1.02, y) * smooth(1.40, 1.27, y);
            let cuff = arm * self.fit * smooth(wrist.y - 0.005, wrist.y + 0.018, y) * smooth(1.08 - 0.05 * self.big, 0.96 - 0.03 * self.big, y);
            let round = Vec2::new(off.x * 0.88, off.y).length();
            let close = if round > 0.034 { (0.034 + (round - 0.034) * 0.30) / round } else { 1.0 };
            to += off * ((1.0 - slim) * (1.0 + (close - 1.0) * cuff) - 1.0);
        }
        // An arm goes with its shoulder, as it is; the back broadens up to it.
        to.x += side * self.broad * 0.034 * (arm + trunk * smooth(0.03, 0.15, x.abs()) * smooth(0.98, 1.24, y));
        let up = self.level * 0.024 * (arm + trunk * smooth(0.075, 0.165, x.abs()) * smooth(1.24, 1.35, y));
        let (falls, off) = if self.open {
            (between([(0.06, 0.0), (0.085, 0.008), (0.105, 0.012), (0.125, 0.009), (0.15, 0.0), (0.20, -0.005)], x.abs()), smooth(0.070, 0.105, x.hypot(z)))
        } else {
            (between([(0.07, 0.0), (0.088, 0.024), (0.10, 0.022), (0.12, 0.011), (0.15, 0.0), (0.20, -0.005)], x.abs()), smooth(0.076, 0.090, x.hypot(z)))
        };
        let falls = self.falls * smooth(1.34, 1.40, y) * (trunk * off * falls - arm * 0.005);
        Vec3::new(to.x, y + up + falls + trunk * self.lifts(y) + arm * self.lifts(SHOULDER.y), to.y)
    }
}

/// A place of the head as large as heads are.
fn larger(p: Vec3) -> Vec3 {
    NECK + (p - NECK) * (1.0 + (LARGER - 1.0) * smooth(1.470, 1.525, p.y))
}

impl Goes {
    /// How much higher the neck is than it was modelled: the head goes with it, unchanged in size.
    fn neck(&self) -> Vec3 {
        const AT: f32 = 1.47;
        // Necks were modelled long: the chin comes nearer to the collar.
        const DOWN: f32 = 0.014;
        Vec3::new(self.collar.x, (AT + self.collar.y + self.shape.lifts(AT)) * self.size - AT - DOWN, self.collar.z)
    }

    /// The top of somebody's head, about.
    pub fn high(&self) -> f32 {
        larger(Vec3::Y * TALL).y + self.neck().y
    }

    pub fn eyes_at(&self) -> f32 {
        larger(Vec3::Y * EYES).y + self.neck().y
    }

    /// A place of the clothes as they were cut, moved by `d`; `arm` is how much of it hangs from a shoulder.
    fn dress(&self, p: Vec3, d: Vec3, arm: f32) -> Vec3 {
        let collar = smooth(1.385, 1.445, p.y) * smooth(0.135, 0.095, Vec2::new(p.x, p.z).length());
        let mut d = d.lerp(self.collar, collar);
        // Thin legs are thinner on the outside: else the seat of the trousers hangs between them.
        if d.x * p.x > 0.0 {
            d.x *= 1.0 - smooth(0.42, 0.62, p.y) * smooth(0.93, 0.86, p.y) * smooth(0.085, 0.030, p.x.abs());
        }
        let wide = self.wide + (1.0 - self.wide) * collar;
        let q = p + d;
        let side = p.x.signum();
        let q = self.shape.of(q, arm);
        let from = self.shape.of(SHOULDER * Vec3::new(side, 1.0, 1.0), 1.0);
        let hangs = |q: Vec3, arm: f32| from + Quat::from_rotation_z(-side * self.arms_in * arm) * (q - from);
        let mut at = hangs(q, arm);
        // Arms that hang closer do not tilt the hands, and longer legs, for which all of somebody is drawn smaller, do not shrink them:
        // a fist stays where the handle goes through it.
        let hand = if self.shape.none() { 0.0 } else { arm * smooth(0.045, 0.005, p.y + d.y - self.shape.arm[0].y) };
        if hand > 0.0 {
            let wrist = hangs(self.shape.of(self.shape.arm[0] * Vec3::new(side, 1.0, 1.0), 1.0), 1.0);
            at = wrist + Quat::from_rotation_z(side * hand * self.shape.arms_in()) * (at - wrist) * (1.0 + hand * self.shape.lifts(1.47) / EYES);
        }
        let q = at;
        Vec3::new(q.x * wide, q.y * self.size, q.z * wide)
    }

    /// What each point of a piece of cloth is moved by, and how much of an arm it is.
    fn pulled(&self, knots: &[Knot]) -> Vec<Vec4> {
        knots.iter().map(|k| (0..3).map(|i| self.cloth[k.at[i] as usize].extend(self.arm[k.at[i] as usize].x) * k.of[i]).sum()).collect()
    }

    /// The same for what was made on another head and is `carried` to this one on the way.
    pub(super) fn carried(&self, points: &[Vec3], knots: &[Knot], carries: Option<&[Vec3]>) -> Vec<Vec3> {
        let neck = self.neck();
        points.iter().zip(knots).map(|(p, k)| larger(*p + carries.map_or(Vec3::ZERO, |by| k.pulls(by)) + k.pulls(&self.face)) + neck).collect()
    }

    /// A piece's points where they are for this person.
    pub fn moved(&self, points: &[Vec3], knots: &[Knot], follows: &Follows) -> Vec<Vec3> {
        let by = |all: &[Vec3], k: &Knot| (0..3).map(|i| all[k.at[i] as usize] * k.of[i]).sum::<Vec3>();
        match follows {
            Follows::Eye(..) => {
                let mid = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
                let eye = if self.eyes[0].was.distance_squared(mid) < self.eyes[1].was.distance_squared(mid) { &self.eyes[0] } else { &self.eyes[1] };
                points.iter().map(|p| larger(eye.is + (*p - eye.was) * eye.size) + self.neck()).collect()
            }
            Follows::Skin(_) | Follows::Hair(_) | Follows::Own(_) | Follows::Hat(_) => points.iter().zip(knots).map(|(p, k)| larger(*p + by(&self.face, k)) + self.neck()).collect(),
            Follows::Dress => points
                .iter()
                .zip(knots)
                .map(|(p, k)| self.dress(*p, by(&self.cloth, k), by(&self.arm, k).x))
                .collect(),
        }
    }
}

/// Which triangles are near a place.
struct Net {
    cells: HashMap<IVec3, Vec<u32>>,
}

const CELL: f32 = 0.03;
/// What is stiff goes as its surroundings do: round the ears, which are left out, one point went with the temple and its neighbour with
/// the neck, and there was a step of 4 mm in the brim.
fn evened(points: &[Vec3], by: &[Vec3]) -> Vec<Vec3> {
    const WIDE: f32 = 0.030;
    let mut heaps: HashMap<IVec3, (Vec3, Vec3, f32)> = HashMap::new();
    for (p, by) in points.iter().zip(by) {
        let heap = heaps.entry((*p / 0.008).floor().as_ivec3()).or_default();
        *heap = (heap.0 + *p, heap.1 + *by, heap.2 + 1.0);
    }
    let mut heaps: Vec<_> = heaps.into_iter().collect();
    heaps.sort_unstable_by_key(|(cell, _)| cell.to_array());
    let heaps: Vec<(Vec3, Vec3)> = heaps.into_iter().map(|(_, (at, by, many))| (at / many, by / many)).collect();
    points.iter().zip(by).map(|(p, own)| {
        let (sum, all) = heaps.iter().fold((Vec3::ZERO, 0.0), |(sum, all), (at, by)| {
            let much = 1.0 - smooth(0.0, WIDE, at.distance(*p));
            (sum + *by * much, all + much)
        });
        if all > 1e-3 { sum / all } else { *own }
    }).collect()
}

/// The middle of a skull.
const SKULL: Vec3 = Vec3::new(0.0, 1.61, 0.012);
/// As much room as hair needs under a hat: it lies there 0.9 to 1.6 mm off the skin.
const HATROOM: f32 = 0.003;
/// And behind, where it loosens already on its way out to the knot.
const NAPEROOM: f32 = 0.0042;

/// How much room a hat is to have there, which was `made` with so much.
fn room(p: Vec3, made: f32) -> f32 {
    made.min(HATROOM).max(NAPEROOM * smooth(0.030, 0.070, p.z))
}


impl Net {
    fn new(points: &[Vec3], tris: &[[u16; 3]]) -> Self {
        let mut cells: HashMap<IVec3, Vec<u32>> = HashMap::new();
        for (i, t) in tris.iter().enumerate() {
            let [a, b, c] = t.map(|k| points[k as usize]);
            let (low, high) = ((a.min(b).min(c) / CELL).floor().as_ivec3(), (a.max(b).max(c) / CELL).floor().as_ivec3());
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        cells.entry(IVec3::new(x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
        Self { cells }
    }

    fn nearest(&self, points: &[Vec3], tris: &[[u16; 3]], p: Vec3) -> Knot {
        let mut best = (f32::MAX, Knot { at: [0; 3], of: Vec3::ZERO });
        let mid = (p / CELL).floor().as_ivec3();
        for ring in 0..16_i32 {
            // Nothing in this ring or beyond is nearer than that.
            if best.0 < ((ring - 1).max(0) as f32 * CELL).powi(2) {
                break;
            }
            for x in -ring..=ring {
                for y in -ring..=ring {
                    let edge = x.abs() == ring || y.abs() == ring;
                    for z in (-ring..=ring).step_by(if edge || ring == 0 { 1 } else { 2 * ring as usize }) {
                        for i in self.cells.get(&(mid + IVec3::new(x, y, z))).into_iter().flatten() {
                            let at = tris[*i as usize];
                            let of = closest(p, at.map(|k| points[k as usize]));
                            let far = p.distance_squared((0..3).map(|k| points[at[k] as usize] * of[k]).sum());
                            if far < best.0 {
                                best = (far, Knot { at, of });
                            }
                        }
                    }
                }
            }
        }
        best.1
    }
}

/// The place of a triangle nearest to `p`, as shares of its corners (Ericson, Real-Time Collision Detection, 5.1.5).
fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return Vec3::X;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return Vec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-12);
        return Vec3::new(1.0 - v, v, 0.0);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return Vec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-12);
        return Vec3::new(1.0 - w, 0.0, w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-12);
        return Vec3::new(0.0, 1.0 - w, w);
    }
    let whole = (va + vb + vc).max(1e-20);
    Vec3::new(va, vb, vc) / whole
}

/// A piece of a person as it was modelled, tied to the body.
pub struct Part {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// As painted, linear.
    pub colors: Vec<Vec4>,
    /// How much of a point's colour is dye, and a quarter of how many times brighter it is all worn than new.
    pub dye: Vec<Vec2>,
    pub tris: Vec<[u32; 3]>,
    /// Points in the same place share a number: a seam in a picture is none in the skin.
    welded: Vec<u32>,
    pub follows: Follows,
    knots: Vec<Knot>,
    pits: Vec<Pit>,
    round: Round,
}

/// A point of cloth in or round an armpit, and those it hangs together with.
struct Pit {
    at: u32,
    much: f32,
    near: Vec<u32>,
}

/// There one point is nearest to the arm and the next one to the trunk, and they go up to 3 cm apart.
const PIT: Vec3 = Vec3::new(0.165, 1.20, 0.015);

fn pits(points: &[Vec3], tris: &[[u32; 3]], welded: &[u32]) -> Vec<Pit> {
    let mut near: HashMap<u32, Vec<u32>> = HashMap::new();
    for t in tris {
        let t = t.map(|i| welded[i as usize]);
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (t[a], t[b])).into_iter().filter(|(a, b)| a != b) {
            for (a, b) in [(a, b), (b, a)] {
                let all = near.entry(a).or_default();
                if !all.contains(&b) {
                    all.push(b);
                }
            }
        }
    }
    let much = |p: Vec3| ((0.16 - Vec3::new(p.x.abs(), p.y, p.z).distance(PIT)) / 0.05).clamp(0.0, 1.0) * 0.6;
    let mut all: Vec<Pit> = near.into_iter().map(|(at, near)| Pit { at, much: much(points[at as usize]), near }).filter(|p| p.much > 0.0).collect();
    all.sort_by_key(|p| p.at);
    all
}

/// What the points round an armpit are moved by, shared out among neighbours. The fourth number is how much of an arm they are.
fn shared_out(by: &mut [Vec4], pits: &[Pit], welded: &[u32]) {
    for _ in 0..20 {
        let next: Vec<Vec4> = pits.iter().map(|p| by[p.at as usize].lerp(p.near.iter().map(|k| by[*k as usize]).sum::<Vec4>() / p.near.len() as f32, p.much)).collect();
        pits.iter().zip(next).for_each(|(p, to)| by[p.at as usize] = to);
    }
    for i in 0..by.len() {
        by[i] = by[welded[i] as usize];
    }
}

/// What lies inside nose and mouth, painted dark, goes where the skin before it goes: else an old nose shows its lining at the wings.
/// How deep it lies counts little: a place behind the cheek that went with the wing beside it came through as a black speck.
/// Which went with which is given back.
fn behind(points: &[Vec3], colors: &[Vec4], knots: &mut [Knot]) -> Vec<(u32, u32)> {
    let mut with = vec![];
    let face = |i: &usize| points[*i].z < -0.05 && points[*i].x.abs() < 0.05;
    let outside: Vec<usize> = (0..colors.len()).filter(|i| colors[*i].y > 0.95 && face(i)).collect();
    let flat = Vec3::new(1.0, 1.0, 0.3);
    for i in (0..colors.len()).filter(|i| colors[*i].y < 0.5) {
        let far = |k: &usize| ((points[*k] - points[i]) * flat).length_squared();
        if let Some(k) = outside.iter().min_by(|a, b| far(a).total_cmp(&far(b))) {
            knots[i] = knots[*k];
            with.push((i as u32, *k as u32));
        }
    }
    with
}

/// The skin of a face round its nose, much finer than the body it is tied to. Beside a wide nose one point goes with the nose and the next with
/// the cheek: under another's mouth the skin there folded over, with dark slits in it.
#[derive(Default)]
struct Round {
    /// By the numbers of `welded`.
    tris: Vec<[u32; 3]>,
    /// Every point of it, and those beside it.
    beside: HashMap<u32, Vec<u32>>,
    /// The lining, and the skin it goes with.
    lining: Vec<(u32, u32)>,
}

/// Turned by more than this (30 degrees) skin under the nose shows as a bright crease, by more than 60 it is as good as folded.
const FOLDS: f32 = 0.87;

impl Round {
    fn new(points: &[Vec3], colors: &[Vec4], tris: &[[u32; 3]], welded: &[u32], lining: Vec<(u32, u32)>) -> Self {
        let skin = |i: u32, low: f32, high: f32| colors[i as usize].y > 0.95 && points[i as usize].z < -0.05 && points[i as usize].x.abs() < 0.05 && (low..high).contains(&points[i as usize].y);
        let mut near: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut inner = vec![];
        for t in tris.iter().filter(|t| t.iter().all(|i| skin(*i, 1.515, 1.610))) {
            let [a, b, c] = t.map(|i| welded[i as usize]);
            for (one, other) in [(a, b), (b, c), (c, a)] {
                for (from, to) in [(one, other), (other, one)] {
                    let all = near.entry(from).or_default();
                    if from != to && !all.contains(&to) {
                        all.push(to);
                    }
                }
            }
            // The mouth itself opens and shuts: there skin lies on skin.
            if t.iter().all(|i| skin(*i, 1.551, 1.600) && points[*i as usize].x.abs() < 0.045) {
                inner.push([a, b, c]);
            }
        }
        Self { tris: inner, beside: near, lining }
    }

    /// Where it is turned too far, if every point goes `by` so much.
    fn folded<'a>(&'a self, points: &'a [Vec3], by: &'a [Vec3], turned: f32) -> impl Iterator<Item = &'a [u32; 3]> {
        self.tris.iter().filter(move |t| {
            let way = |goes: f32| {
                let [a, b, c] = t.map(|i| points[i as usize] + by[i as usize] * goes);
                (b - a).cross(c - a)
            };
            let (was, is) = (way(0.0), way(1.0));
            was.length() > 1e-10 && was.dot(is) < turned * was.length() * is.length()
        })
    }

    /// Evens out how far the points go, only there and a point round about, until nothing is folded. The lips stay as they were borrowed.
    fn unfold(&self, points: &[Vec3], welded: &[u32], by: &mut [Vec3]) {
        let was = by.to_vec();
        for _ in 0..80 {
            let mut at: Vec<u32> = self.folded(points, by, FOLDS).flatten().copied().collect();
            if at.is_empty() {
                break;
            }
            at.extend(at.clone().iter().flat_map(|i| &self.beside[i]));
            at.sort_unstable();
            at.dedup();
            let evened: Vec<(u32, Vec3)> = at.iter().map(|i| (*i, &self.beside[i])).filter(|(i, near)| near.len() > 2 && !Kit::lips(points[*i as usize])).map(|(i, near)| (i, by[i as usize].lerp(near.iter().map(|k| by[*k as usize]).sum::<Vec3>() / near.len() as f32, 0.5))).collect();
            evened.into_iter().for_each(|(i, goes)| by[i as usize] = goes);
        }
        // All points of one place go alike, and the lining with its skin.
        for i in 0..by.len() {
            let first = welded[i] as usize;
            by[i] += if first == i { Vec3::ZERO } else { by[first] - was[first] };
        }
        // In the mouth it stays with the lips.
        for (i, k) in self.lining.iter().filter(|(i, _)| !Kit::lips(points[*i as usize])) {
            let evened = by[*k as usize] - was[*k as usize];
            // So much deeper too: skin drawn flat came so near its lining that a black dot of it showed.
            by[*i as usize] += evened + Vec3::Z * evened.length();
        }
    }
}

impl Part {
    pub fn new(kit: &Kit, follows: Follows, points: Vec<Vec3>, normals: Vec<Vec3>, colors: Vec<Vec4>, dye: Vec<Vec2>, tris: Vec<[u32; 3]>) -> Self {
        let mut first = HashMap::new();
        let welded: Vec<u32> = points.iter().enumerate().map(|(i, p)| *first.entry((*p * 1e5).round().as_ivec3()).or_insert(i as u32)).collect();
        let mut points = points;
        let mut knots = if matches!(follows, Follows::Eye(..)) { vec![] } else { kit.tie(&points, &follows) };
        let face = matches!(&follows, Follows::Skin(head) if anew(head)) && colors.iter().any(|c| c.y < 0.5);
        let lining = if face { behind(&points, &colors, &mut knots) } else { vec![] };
        kit.carried(&mut points, &knots, &follows);
        let round = if face { Round::new(&points, &colors, &tris, &welded, lining) } else { Round::default() };
        let pits = if follows == Follows::Dress { pits(&points, &tris, &welded) } else { vec![] };
        Self { points, normals, colors, dye, tris, welded, follows, knots, pits, round }
    }

    fn facing(&self, points: &[Vec3]) -> Vec<Vec3> {
        let mut sums = vec![Vec3::ZERO; points.len()];
        for t in &self.tris {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|i| sums[self.welded[*i as usize] as usize] += n);
        }
        self.welded.iter().map(|i| sums[*i as usize].normalize_or_zero()).collect()
    }

    /// Points and normals for one person.
    pub fn shaped(&self, goes: &Goes) -> (Vec<Vec3>, Vec<Vec3>) {
        let points = if self.pits.is_empty() {
            let mut moved = goes.moved(&self.points, &self.knots, &self.follows);
            if goes.lent && !self.round.tris.is_empty() {
                let mut by: Vec<Vec3> = moved.iter().zip(&self.points).map(|(is, was)| *is - *was).collect();
                self.round.unfold(&self.points, &self.welded, &mut by);
                moved.iter_mut().zip(self.points.iter().zip(&by)).for_each(|(p, (was, by))| *p = *was + *by);
            }
            moved
        } else {
            let mut by = goes.pulled(&self.knots);
            shared_out(&mut by, &self.pits, &self.welded);
            self.points.iter().zip(&by).map(|(p, by)| goes.dress(*p, by.truncate(), by.w)).collect()
        };
        // A lock of hair keeps the light it was given; skin and cloth turn as they are bent.
        if matches!(self.follows, Follows::Hair(_) | Follows::Own(_) | Follows::Hat(_) | Follows::Eye(..)) {
            return (points, self.normals.clone());
        }
        let (was, is) = (self.facing(&self.points), self.facing(&points));
        let normals = self.normals.iter().zip(is.iter().zip(&was)).map(|(n, (is, was))| (*n + *is - *was).try_normalize().unwrap_or(*n)).collect();
        (points, normals)
    }

    /// Its colours, dyed from `made` to `to` and so worn.
    pub fn dyed(&self, made: Vec3, to: Vec3, worn: f32) -> Vec<Vec4> {
        let times = to / made.max(Vec3::splat(0.004));
        self.colors
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let how = self.dye.get(i).copied().unwrap_or(Vec2::new(0.0, 0.25));
                let bright = (how.y * 4.0).max(0.05).powf(worn - 0.5);
                (c.truncate() * (Vec3::ONE).lerp(times, how.x) * bright).clamp(Vec3::ZERO, Vec3::splat(0.92)).extend(1.0)
            })
            .collect()
    }
}


#[cfg(test)]
mod tests {
    use super::super::folk::{BODY, FACE, HIDDEN, Person};
    use super::super::someone::HEADS;
    use super::*;

    /// Nothing of a body is to be seen through what is worn over its chest: the cloth goes evenly there, whoever it is.
    #[test]
    fn a_shirt_hangs_from_the_chest() {
        let kit = kit();
        for (figure, build, muscle) in [(1.0, -0.3, 0.0), (1.0, 1.0, 0.0), (-1.0, 0.15, 0.55), (-1.0, 0.35, 0.0)] {
            let body = [("figure".to_string(), figure), ("build".to_string(), build), ("muscle".to_string(), muscle)].into();
            let goes = kit.goes(&Person { body, ..Default::default() }).unwrap();
            let under: Vec<usize> = (0..kit.dressed.len()).filter(|i| kit.chest(*i) > 0.9).collect();
            assert!(under.len() > 300);
            let mut steepest = 0.0_f32;
            for (n, a) in under.iter().enumerate() {
                for b in &under[n + 1..] {
                    let far = kit.dressed[*a].distance(kit.dressed[*b]);
                    if (0.004..0.012).contains(&far) {
                        steepest = steepest.max((goes.cloth[*a].z - goes.cloth[*b].z).abs() / far);
                    }
                }
            }
            assert!(steepest < 0.6, "figure {figure}, build {build}: {steepest}");
            // And it is never drawn in by more than a little: who stands out there still does.
            let out = |all: &[Vec3]| under.iter().map(|i| -all[*i].z).fold(f32::MIN, f32::max);
            assert!(out(&goes.cloth) > out(&goes.body) - 0.03, "figure {figure}, build {build}: {} of {}", out(&goes.cloth), out(&goes.body));
        }
    }

    /// Round an armpit one point goes with the arm and the next with the trunk: what they are moved by has no step in it.
    #[test]
    fn no_step_in_an_armpit() {
        // A strip of cloth from the flank through the pit to the inside of the arm, 4 mm apart.
        let points: Vec<Vec3> = (0..60).flat_map(|i| [0.0, 0.004].map(|z| PIT + Vec3::new(0.0, 0.004 * (i as f32 - 30.0), z))).collect();
        let tris: Vec<[u32; 3]> = (0..59).flat_map(|i| [[2 * i, 2 * i + 1, 2 * i + 2], [2 * i + 1, 2 * i + 3, 2 * i + 2]]).collect();
        let welded: Vec<u32> = (0..120).collect();
        let mut by: Vec<Vec4> = (0..120).map(|i| if i < 60 { Vec4::ZERO } else { Vec4::new(0.03, 0.0, 0.0, 1.0) }).collect();
        shared_out(&mut by, &pits(&points, &tris, &welded), &welded);
        let step = (0..59).map(|i| by[2 * i].distance(by[2 * i + 2])).fold(0.0, f32::max);
        assert!(step < 0.2, "{step}");
        assert!(by[0].length() < 0.02 && by[119].distance(Vec4::new(0.03, 0.0, 0.0, 1.0)) < 0.02, "and further off all is as it was: {} {}", by[0], by[119]);
    }

    /// The lining of a nostril, 9 mm behind the cheek and 6 mm beside the wing of the nose, goes with the cheek.
    #[test]
    fn the_lining_goes_with_what_is_before_it() {
        let points = [Vec3::new(0.021, 1.559, -0.090), Vec3::new(0.015, 1.559, -0.081), Vec3::new(0.021, 1.559, -0.081)];
        let colors = [Vec4::ONE, Vec4::ONE, Vec4::new(0.0, 0.0, 0.0, 1.0)];
        let mut knots: Vec<Knot> = (0..3).map(|i| Knot { at: [i; 3], of: Vec3::X }).collect();
        behind(&points, &colors, &mut knots);
        assert_eq!(knots.iter().map(|k| k.at[0]).collect::<Vec<_>>(), [0, 1, 0]);
    }

    /// The head of the page as its file has it, tied to the kit.
    fn head_of(kit: &Kit, head: &str) -> Part {
        let glb = std::fs::read(format!("{}/assets/things/people/page/{head}.glb", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let bin = &glb[28 + long..];
        let prim = &said["meshes"][0]["primitives"][0];
        let read = |acc: &serde_json::Value, many: usize| -> Vec<f32> {
            let acc = &said["accessors"][acc.as_u64().unwrap() as usize];
            let view = &said["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
            let kind = acc["componentType"].as_u64().unwrap();
            let wide = match kind { 5126 | 5125 => 4, 5123 => 2, _ => 1 };
            let [at, more, step, n] = [&view["byteOffset"], &acc["byteOffset"], &view["byteStride"], &acc["count"]].map(|v| v.as_u64().map(|v| v as usize));
            let (from, step) = (at.unwrap_or(0) + more.unwrap_or(0), step.unwrap_or(wide * many));
            let most = if acc["normalized"] == true { if wide == 2 { 65535.0 } else { 255.0 } } else { 1.0 };
            let one = |b: &[u8]| if kind == 5126 { f32::from_le_bytes(b.try_into().unwrap()) } else { b.iter().rev().fold(0_u32, |sum, byte| sum << 8 | u32::from(*byte)) as f32 / most };
            (0..n.unwrap()).flat_map(|i| (0..many).map(move |k| from + i * step + k * wide)).map(|at| one(&bin[at..at + wide])).collect()
        };
        let threes = |name: &str| read(&prim["attributes"][name], 3).as_chunks::<3>().0.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>();
        let four = said["accessors"][prim["attributes"]["COLOR_0"].as_u64().unwrap() as usize]["type"] == "VEC4";
        let many = if four { 4 } else { 3 };
        let colors = read(&prim["attributes"]["COLOR_0"], many).chunks_exact(many).map(|c| Vec4::new(c[0], c[1], c[2], 1.0)).collect();
        let tris = read(&prim["indices"], 1).as_chunks::<3>().0.iter().map(|t| t.map(|i| i as u32)).collect();
        Part::new(kit, Follows::Skin(head.into()), threes("POSITION"), threes("NORMAL"), colors, vec![], tris)
    }

    /// Whosever mouth, nose or jaw somebody takes, the skin round the nose is folded nowhere, and by evening it out the lips do not move.
    #[test]
    fn no_fold_beside_the_nose_with_another_mouth() {
        let kit = kit();
        let heads: Vec<&String> = kit.heads.keys().filter(|h| anew(h)).collect();
        assert!(heads.len() >= 11);
        let (mut folded, mut wrong) = (0, vec![]);
        for from in &heads {
            let part = head_of(&kit, from);
            assert!(part.round.tris.len() > 200 && !part.round.lining.is_empty(), "{from}: {} triangles", part.round.tris.len());
            for (name, other) in ["mouth", "nose", "jaw"].into_iter().flat_map(|name| heads.iter().filter(|o| *o != from).map(move |o| (name, *o))) {
                let goes = kit.goes(&Person { from: from.to_string(), parts: [(name.to_string(), other.clone())].into(), ..default() }).unwrap();
                let plain = goes.moved(&part.points, &part.knots, &part.follows);
                let (is, _) = part.shaped(&goes);
                let by = |to: &[Vec3]| to.iter().zip(&part.points).map(|(is, was)| *is - *was).collect::<Vec<_>>();
                folded += part.round.folded(&part.points, &by(&plain), 0.2).count();
                let [left, steep] = [0.2, 0.5].map(|turned| part.round.folded(&part.points, &by(&is), turned).count());
                if left > 0 { wrong.push(format!("{other}'s {name} on {from}: {left} folds")); }
                // The sailor's nose on the fisherman keeps one.
                if steep > 3 { wrong.push(format!("{other}'s {name} on {from}: {steep} bent by more than 60 degrees")); }
                let lips = (0..is.len()).filter(|i| Kit::lips(part.points[*i])).map(|i| is[i].distance(plain[i])).fold(0.0, f32::max);
                if lips >= 0.0003 { wrong.push(format!("{other}'s {name} on {from}: lips go {lips}")); }
                let seam = (0..is.len()).map(|i| (is[i] - part.points[i]).distance(is[part.welded[i] as usize] - part.points[part.welded[i] as usize])).fold(0.0, f32::max);
                let was = (0..is.len()).map(|i| (plain[i] - part.points[i]).distance(plain[part.welded[i] as usize] - part.points[part.welded[i] as usize])).fold(0.0, f32::max);
                if seam >= was + 1e-5 { wrong.push(format!("{other}'s {name} on {from}: a seam opens by {seam}")); }
            }
        }
        assert!(wrong.is_empty(), "{} are wrong: {}", wrong.len(), wrong.join("; "));
        assert!(folded > 50, "only {folded} folds to begin with: is this still needed?");
    }

    /// A part of another face: nothing outside it moves, there is no step at its edge, and eyes sit in their lids as on the other.
    #[test]
    fn a_part_of_another_face_goes_in_without_a_step() {
        let kit = kit();
        let like = &kit.heads[GROWN_ON].points;
        for (from, other) in [("mara2", "fisher2"), ("sailor2", "june"), ("bram", "ruth"), ("fisher2", "mara2")] {
            let (own, its) = (&kit.heads[from].points, &kit.heads[other].points);
            for (k, (part, _)) in PARTS.iter().enumerate() {
                let goes = kit.goes(&Person { from: from.into(), parts: [(part.to_string(), other.to_string())].into(), ..default() }).unwrap();
                let moved = goes.face.iter().map(|d| d.length()).fold(0.0, f32::max);
                assert!((0.0008..0.030).contains(&moved), "{part} of {other} on {from}: {moved}");
                let skin = || kit.body.iter().map(|i| *i as usize).filter(|i| like[*i].y > 1.53);
                for i in skin() {
                    assert!(Kit::part_of(k, like[i]) > 0.0 || goes.face[i].length() < 1e-5, "{part}: {i} lies outside");
                    for n in kit.beside[i].iter().map(|n| *n as usize) {
                        // Never steeper than the two heads themselves are against each other, and a little.
                        let (is, was) = (goes.face[i].distance(goes.face[n]), (its[i] - own[i]).distance(its[n] - own[n]));
                        // Behind an ear skull and shell lie close together.
                        assert!(is < was + if *part == "ears" { 0.0030 } else { 0.0016 }, "{part} of {other} on {from}: a step of {is} where they have {was}, at {}", like[i]);
                    }
                }
                if *part == "mouth" {
                    let by = |all: &dyn Fn(usize) -> Vec3, k: usize| -> f32 {
                        let (low, high) = skin().filter(|i| Kit::lips(like[*i])).map(|i| all(i)[k]).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)));
                        high - low
                    };
                    let (wide, want) = (by(&|i| own[i] + goes.face[i], 0), by(&|i| its[i], 0));
                    assert!((wide - want).abs() < 0.0005, "{other}'s lips on {from}: {wide} wide, not {want}");
                    let nose = skin().filter(|i| like[*i].x.abs() < 0.022 && (1.5605..1.600).contains(&like[*i].y) && like[*i].z < -0.088).map(|i| goes.face[i].length()).fold(0.0, f32::max);
                    assert!(nose < 0.0003, "{from}'s nose moves {nose} with {other}'s mouth");
                }
                if *part == "eyes" {
                    for eye in &kit.eyes {
                        let ball = |all: &dyn Fn(usize) -> Vec3| eye.iter().map(|i| all(*i as usize)).sum::<Vec3>() / eye.len() as f32;
                        let mid = ball(&|i| like[i]);
                        let lids: Vec<usize> = skin().filter(|i| like[*i].distance(mid) < 0.019).collect();
                        assert!(lids.len() > 20);
                        let (is, want) = (ball(&|i| own[i] + goes.face[i]), ball(&|i| its[i]));
                        let off = lids.iter().map(|i| ((own[*i] + goes.face[*i] - is) - (its[*i] - want)).length()).sum::<f32>() / lids.len() as f32;
                        assert!(off < 0.0015, "{other}'s eye in {from}'s face lies {off} off its lids");
                    }
                }
            }
        }
    }

    fn kit() -> Kit {
        Kit::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/people/kit.folk")).unwrap()).unwrap()
    }

    #[test]
    fn the_page_and_the_kit_know_the_same_sliders() {
        let kit = kit();
        let said: Vec<_> = FACE.iter().flat_map(|g| g.sliders).map(|s| (s.0, false)).chain(HIDDEN.map(|s| (s, false))).chain(BODY.sliders.iter().map(|s| (s.0, true))).collect();
        for (name, body) in &said {
            assert!(kit.knows(name, *body), "{name}");
        }
        assert_eq!(said.len(), kit.sliders.len() + FACE_OWN.len() + BODY_OWN.len());
    }

    #[test]
    fn who_was_not_changed_stays_as_modelled() {
        let kit = kit();
        for head in &HEADS {
            let goes = kit.goes(&Person { from: head.id.into(), ..default() }).unwrap();
            assert!(goes.face.iter().all(|d| d.length() < 1e-5) && goes.body.iter().zip(&kit.stance).all(|(d, s)| d.distance(*s) < 0.04), "the face as modelled, the body near it: that one is as measured people are");
            let neck = goes.neck();
            assert!(neck.length() < 0.09, "{neck}");
            let points = &kit.heads[head.id].points[..200];
            let follows = Follows::Skin(head.id.into());
            let knots = kit.tie(points, &follows);
            goes.moved(points, &knots, &follows).iter().zip(points).for_each(|(a, b)| assert!(a.distance(larger(*b) + neck) < 1e-5));
        }
    }

    /// Hair is made on one head and worn by all: as far off the skin there as here.
    #[test]
    fn hair_carried_over_lies_as_it_did() {
        let kit = kit();
        let skin: Vec<usize> = (0..kit.heads[GROWN_ON].points.len()).filter(|i| kit.heads[GROWN_ON].points[*i].y > 1.60 && !kit.beside[*i].is_empty()).step_by(40).collect();
        for head in ["sailor2", "fisher2", "june", "edda", "ruth", "bram", "silas", "ines", "finn", "otis"] {
            let follows = Follows::Own(head.into());
            let mut hair: Vec<Vec3> = skin.iter().map(|i| kit.heads[GROWN_ON].points[*i]).collect();
            let knots = kit.tie(&hair, &follows);
            kit.carried(&mut hair, &knots, &follows);
            let far = skin.iter().zip(&hair).map(|(i, p)| p.distance(kit.heads[head].points[*i])).fold(0.0, f32::max);
            assert!(!skin.is_empty() && far < 0.004, "{head}: {far}");
        }
    }

    /// The points of the first mesh in a file of the page.
    fn page(file: &str) -> Vec<Vec3> {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/people/page/{file}.glb"))).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let (said, raw): (serde_json::Value, _) = (serde_json::from_slice(&glb[20..20 + long]).unwrap(), &glb[28 + long..]);
        let is = &said["accessors"][said["meshes"][0]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
        let view = &said["bufferViews"][is["bufferView"].as_u64().unwrap() as usize];
        let (from, step) = (view["byteOffset"].as_u64().unwrap_or(0) + is["byteOffset"].as_u64().unwrap_or(0), view["byteStride"].as_u64().unwrap_or(12));
        let number = |at: u64| f32::from_le_bytes(raw[at as usize..at as usize + 4].try_into().unwrap());
        (0..is["count"].as_u64().unwrap()).map(|i| Vec3::new(number(from + i * step), number(from + i * step + 4), number(from + i * step + 8))).collect()
    }

    #[test]
    fn no_hat_sinks_into_a_broader_head() {
        let kit = kit();
        let mut faults = vec![];
        for hat in ["beanie", "flatcap", "felt", "straw", "souwester"] {
            let points = page(&format!("{GROWN_ON}-hat-{hat}"));
            let made = kit.off(GROWN_ON, &points);
            for head in kit.heads.keys().filter(|h| super::super::folk::anew(h)) {
                let to = Follows::Hat(head.clone());
                let mut there = points.clone();
                kit.carried(&mut there, &kit.tie(&points, &to), &to);
                let less = kit.off(head, &there).into_iter().zip(&made).zip(&there).filter_map(|((is, made), p)| Some((room(*p, (*made)?) - is?) * 1000.0)).fold(0.0, f32::max);
                let most = there.iter().zip(&points).map(|(is, was)| is.distance(*was) * 1000.0).fold(0.0, f32::max);
                // What was side by side stays so: a step in the brim, or a lining that comes through the cloth, is seen at once.
                let moved: Vec<Vec3> = there.iter().zip(&points).map(|(is, was)| *is - *was).collect();
                let (mut torn, mut whereabouts) = (0.0_f32, Vec3::ZERO);
                for i in 0..points.len() {
                    for j in 0..i {
                        if points[i].distance_squared(points[j]) < 0.004 * 0.004 && moved[i].distance(moved[j]) > torn {
                            (torn, whereabouts) = (moved[i].distance(moved[j]), points[i]);
                        }
                    }
                }
                println!("{hat:9} {head:8} {less:.2} mm less room, goes {most:.1} mm, torn {:.2} mm at {whereabouts:.3}, {} points", torn * 1000.0, points.len());
                if less > 0.8 || torn > 0.0018 {
                    faults.push(format!("{hat} on {head}: {less:.2} mm less room than hair needs, neighbours {:.2} mm apart at {whereabouts:.3}", torn * 1000.0));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// Shared out among several, each point is tied as it is alone.
    #[test]
    fn many_hands_tie_as_one_does() {
        let kit = kit();
        let to = Follows::Own("mara2".into());
        let many: Vec<Vec3> = (0..60_000).flat_map(|i| {
            let (a, b) = (i as f32 * 0.37, (i % 250) as f32 / 250.0);
            [Vec3::new(a.sin() * 0.09, 1.50 + 0.22 * b, a.cos() * 0.11); 2]
        }).collect();
        let knots = kit.tie(&many, &to);
        assert_eq!(knots.len(), many.len());
        for i in (0..many.len()).step_by(997) {
            let alone = kit.tie(&many[i..=i], &to)[0];
            assert!(knots[i].at == alone.at && knots[i].of.distance(alone.of) < 1e-6, "{i}: {:?} {alone:?}", knots[i]);
        }
    }

    /// A ponytail hangs as it was made, whatever neck is before it.
    #[test]
    fn a_tail_has_no_kink_on_any_head() {
        let kit = kit();
        for head in ["mara2", "sailor2", "fisher2", "june", "edda", "ruth", "bram", "silas", "ines", "finn", "otis"] {
            let follows = Follows::Own(head.into());
            let made: Vec<Vec3> = (0..40).flat_map(|i| [-0.015, 0.015].map(|x| Vec3::new(x, 1.598 - i as f32 * 0.004, 0.125))).collect();
            let mut tail = made.clone();
            let knots = kit.tie(&tail, &follows);
            kit.carried(&mut tail, &knots, &follows);
            let by = |i: usize| tail[i] - made[i];
            let far = (2..made.len()).map(|i| by(i).distance(by(i % 2))).fold(0.0, f32::max);
            assert!(far < 0.0015, "{head}: its end goes {far} another way than where it hangs");
        }
    }

    #[test]
    fn a_face_mixed_wholly_is_the_other_one() {
        let kit = kit();
        for (a, b) in [("mara2", "fisher2"), ("mara2", "sailor2"), ("fisher2", "sailor2"), ("june", "edda"), ("mara2", "june"), ("ruth", "bram"), ("silas", "ines"), ("finn", "otis")] {
            let (from, to) = (&kit.heads[a], &kit.heads[b]);
            let of = |mix| kit.goes(&Person { from: a.into(), with: b.into(), mix, ..default() }).unwrap();
            let (whole, half, none) = (of(1.0), of(0.5), of(0.0));
            for i in (0..from.points.len()).filter(|i| from.points[*i].y > 1.53) {
                let by = to.points[i] - from.points[i];
                assert!(whole.face[i].distance(by) < 1e-4 && half.face[i].distance(by * 0.5) < 1e-4 && none.face[i].length() < 1e-5, "{a} {b} {i}");
            }
            assert!(whole.eyes.iter().all(|e| (0.9..1.1).contains(&e.size)), "{a} {b}");
        }
    }

    #[test]
    fn the_bones_stand_as_people_do() {
        let kit = kit();
        for (figure, build) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, -1.0)] {
            let who = Person { from: "mara".into(), body: [("figure".to_string(), figure), ("build".to_string(), build)].into(), ..default() };
            let all = kit.joints(&kit.goes(&who).unwrap());
            assert_eq!(all.len(), 27);
            let at = |name: &str| all.iter().find(|j| j.0 == name).unwrap_or_else(|| panic!("no {name}")).1;
            for side in ["l", "r"] {
                let on = |name: &str| at(&format!("{name}_{side}"));
                assert!(on("upper").y > on("fore").y && on("fore").y > on("hand").y && on("thigh").y > on("shin").y && on("shin").y > on("foot").y, "{all:?}");
                // Arms hang: the hand is hardly further out than the shoulder, but beside a belly, and a little before it.
                assert!((on("hand").x.abs() - on("upper").x.abs()).abs() < 0.09 + 0.06 * build.max(0.0) && on("hand").z < on("fore").z, "{all:?}");
                assert_eq!(on("hand").x < 0.0, side == "l");
            }
            assert!(at("head").y > at("neck").y && at("neck").y > at("chest").y && at("chest").y > at("hips").y);
        }
    }

    #[test]
    fn a_hanging_lock_stays_in_one_piece() {
        let kit = kit();
        let follows = Follows::Hair("mara".into());
        let lock: Vec<Vec3> = (0..24).map(|i| Vec3::new(0.10, 1.62 - i as f32 * 0.01, 0.0)).collect();
        let knots = kit.tie(&lock, &follows);
        for end in [-1.0, 1.0] {
            let head = FACE.iter().find(|g| g.name == "Head, ears").unwrap().sliders.iter().map(|s| (s.0.to_string(), end)).collect();
            let goes = kit.goes(&Person { from: "mara".into(), face: head, ..default() }).unwrap();
            let moved = goes.moved(&lock, &knots, &follows);
            assert!(moved.windows(2).all(|w| w[0].distance(w[1]) < 0.02), "{moved:?}");
        }
    }

    /// Whatever is chosen, a point goes no further than a face or a body can.
    #[test]
    fn nobody_is_torn_apart() {
        let kit = kit();
        for head in HEADS.iter().map(|h| h.id).chain(crate::ui::desktop::folk::ANEW.map(|a| a.1)) {
            for end in [-1.0, 1.0] {
                for group in FACE.iter().chain([&BODY]) {
                    let mut who = Person { from: head.into(), ..default() };
                    let into = if group.name == BODY.name { &mut who.body } else { &mut who.face };
                    group.sliders.iter().for_each(|s| _ = into.insert(s.0.into(), end));
                    let goes = kit.goes(&who).unwrap();
                    // The base body also has points nobody sees, for clothes and hair of its own.
                    let far = |all: &[Vec3]| kit.body.iter().map(|i| all[*i as usize].length()).fold(0.0, f32::max);
                    assert!(far(&goes.face) < 0.09 && far(&goes.body) < 0.25, "{head} {} {end}: {} {}", group.name, far(&goes.face), far(&goes.body));
                    assert!(goes.high() > 1.4 && goes.high() < 2.1);
                }
            }
        }
    }

    #[test]
    fn a_file_cut_short_is_no_kit() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/people/kit.folk")).unwrap();
        for long in [0, 3, 4, 100, 12_000, file.len() / 2] {
            assert!(Kit::read(&file[..long]).is_none());
        }
    }
}
