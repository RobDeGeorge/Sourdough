//! Colours the skin and the eyes of somebody, from pictures that hold each thing by itself: how much blood shows, where
//! freckles, folds, brows and stubble are (blender/people/kit/skin.py says which is in which). So a skin of any
//! tone can be old, freckled or flushed, and brows are as the hair is.
//!
//! It is done beside the game, on the processor, and only when something of it changes: what is drawn is one ordinary picture.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::folk::Person;
use super::someone::linear;

/// The files of a head: `assets/things/people/skin/<head>-<this>.png`.
pub const LAYERS: [&str; 7] = ["a", "b", "c", "d", "r", "e", "i"];
/// What a head made anew has besides: its skin as in life, without light and without stubble; its stubble, to be laid over that; how
/// high pores and lines stand (blender/people/kit/pagehead.py); and, smaller, the skin without its lines and where those are (mendskin.py).
const REAL: [&str; 4] = ["skin", "stubble", "height", "y"];

/// The files of this head.
pub fn layers_of(head: &str) -> impl Iterator<Item = &'static str> {
    LAYERS.into_iter().chain(REAL.into_iter().filter(|_| own(head).tone.is_some()))
}

/// What a head was modelled with, 0 to 1: `people/*.json`.
pub struct Own {
    id: &'static str,
    /// As `SKIN` in `folk.rs`: redness, freckles, wrinkles, tired, stubble, moles.
    much: [f32; 6],
    eye: [[f32; 3]; 2],
    /// The mean of its skin as in life, linear, if it has one: what it shows of `much` by itself is 0 then, but for its wrinkles.
    tone: Option<[f32; 3]>,
    /// How many wrinkles are in that skin, 0 to 1 as in `much`: with fewer they are taken out of it, with more others come over them.
    lines: f32,
}

const OWN: [Own; 14] = [
    Own { id: "june", much: [0.0, 0.0, 0.10, 0.0, 0.0, 0.0], eye: [[0.022, 0.011, 0.007], [0.060, 0.030, 0.015]], tone: Some([0.26941, 0.093, 0.04676]), lines: 0.10 },
    Own { id: "edda", much: [0.0, 0.0, 0.75, 0.0, 0.0, 0.0], eye: [[0.050, 0.046, 0.028], [0.130, 0.105, 0.055]], tone: Some([0.38448, 0.20358, 0.12733]), lines: 0.75 },
    Own { id: "mara", much: [0.55, 0.45, 0.35, 0.30, 0.0, 0.0], eye: [[0.055, 0.088, 0.085], [0.14, 0.135, 0.085]], tone: None, lines: 0.0 },
    Own { id: "mara2", much: [0.0, 0.0, 0.15, 0.0, 0.0, 0.0], eye: [[0.055, 0.088, 0.085], [0.14, 0.135, 0.085]], tone: Some([0.40033, 0.21728, 0.15114]), lines: 0.15 },
    Own { id: "fisher", much: [0.90, 0.25, 0.70, 0.50, 0.0, 0.0], eye: [[0.045, 0.085, 0.125], [0.11, 0.16, 0.19]], tone: None, lines: 0.0 },
    Own { id: "fisher2", much: [0.0, 0.0, 0.85, 0.0, 0.0, 0.0], eye: [[0.045, 0.085, 0.125], [0.11, 0.16, 0.19]], tone: Some([0.369, 0.18981, 0.13506]), lines: 0.85 },
    Own { id: "sailor2", much: [0.0, 0.0, 0.20, 0.0, 0.0, 0.0], eye: [[0.022, 0.011, 0.007], [0.055, 0.026, 0.013]], tone: Some([0.17799, 0.05971, 0.03671]), lines: 0.45 },
    Own { id: "sailor", much: [0.20, 0.05, 0.05, 0.10, 0.0, 0.0], eye: [[0.022, 0.011, 0.007], [0.055, 0.026, 0.013]], tone: None, lines: 0.0 },
    Own { id: "ruth", much: [0.0, 0.0, 0.12, 0.0, 0.0, 0.0], eye: [[0.022, 0.011, 0.007], [0.055, 0.026, 0.013]], tone: Some([0.06093, 0.03431, 0.02821]), lines: 0.12 },
    Own { id: "bram", much: [0.0, 0.0, 0.2, 0.0, 0.0, 0.0], eye: [[0.055, 0.088, 0.085], [0.14, 0.135, 0.085]], tone: Some([0.41047, 0.24095, 0.17729]), lines: 0.2 },
    Own { id: "silas", much: [0.0, 0.0, 0.8, 0.0, 0.0, 0.0], eye: [[0.022, 0.011, 0.007], [0.055, 0.026, 0.013]], tone: Some([0.12194, 0.05416, 0.03917]), lines: 0.8 },
    Own { id: "ines", much: [0.0, 0.0, 0.2, 0.0, 0.0, 0.0], eye: [[0.035, 0.022, 0.012], [0.085, 0.048, 0.022]], tone: Some([0.44679, 0.26114, 0.19926]), lines: 0.2 },
    Own { id: "finn", much: [0.0, 0.0, 0.15, 0.0, 0.0, 0.0], eye: [[0.045, 0.085, 0.125], [0.11, 0.16, 0.19]], tone: Some([0.35973, 0.17978, 0.11354]), lines: 0.15 },
    Own { id: "otis", much: [0.0, 0.0, 0.6, 0.0, 0.0, 0.0], eye: [[0.05, 0.046, 0.028], [0.13, 0.105, 0.055]], tone: Some([0.36879, 0.18649, 0.11931]), lines: 0.6 },
];

fn own(head: &str) -> &'static Own {
    OWN.iter().find(|o| o.id == head).unwrap_or_else(|| &OWN[2])
}

/// How much of one of `folk::SKIN` shows if nobody has said.
pub fn as_modelled(head: &str, which: usize) -> f32 {
    own(head).much[which]
}

/// All that a picture depends on.
#[derive(Clone, PartialEq, Debug)]
pub struct Wish {
    head: String,
    tone: Vec3,
    hair: Vec3,
    /// Whether hair grows on the head at all, or it is shaved: then only a shadow is left.
    much: [f32; 6],
    eye: [Vec3; 2],
    /// How light the scalp is under the hair, against hair that lies on it.
    scalp: f32,
    /// Nothing but stubble on the head.
    shaved: bool,
    /// There is no room under a hat, so what is seen of the hair below it is painted: cut short.
    clipped: bool,
}

impl Wish {
    /// How much of the lines in the skin itself stay, and how many others come over them.
    fn lines(&self) -> (f32, f32) {
        let (own, much) = (own(&self.head), self.much[2]);
        if own.tone.is_none() { (1.0, much) } else { ((much / own.lines.max(0.01)).min(1.0), ((much - own.lines) / (1.0 - own.lines)).max(0.0)) }
    }

    pub fn of(who: &Person) -> Self {
        let mut much: [f32; 6] = std::array::from_fn(|i| who.skin_part(i));
        // Years write themselves into a face, and take themselves out of it.
        let age = who.face.get("age").copied().unwrap_or(0.0);
        for (i, by) in [(2, 0.85), (3, 0.45)] {
            much[i] = if age > 0.0 { much[i] + (1.0 - much[i]) * by * age } else { much[i] * (1.0 + 0.9 * age) };
        }
        // Under a beard the skin is dark too, and thins out where that ends: else it has an edge as if glued on.
        // Its short hairs are painted (blender/people/kit/beardskin.py); stubble is nothing but those.
        much[4] = much[4].max(match who.beard.as_str() {
            "none" => 0.0,
            "stubble" => 0.62,
            _ => 1.0,
        });
        let own = own(&who.from);
        let eye = who.eyes.map_or(own.eye.map(Vec3::from), |t| [linear(t) * 0.70, linear(t) * 1.75]);
        Self { head: who.from.clone(), tone: skin_tone(who.skin), hair: linear(who.hair), much, eye, scalp: if super::figure::own_cut(who) { 0.50 } else { 1.0 }, shaved: super::folk::anew(&who.from) && who.cut == "shaved" && who.hat.is == "no_hat", clipped: super::folk::anew(&who.from) && who.hat.is != "no_hat" }
    }

    /// Whether the light falls as on the other, so that its picture can stay.
    pub fn same_relief(&self, other: &Self) -> bool {
        self.head == other.head && self.much[2] == other.much[2]
    }
}

/// What one picks is how a skin looks in good light. Under lamps as bright as a day it must itself be darker, the
/// palest most of all, or it is chalk; and with more color.
pub fn skin_tone(tone: super::someone::Tone) -> Vec3 {
    let t = linear(tone);
    let light = t.dot(Vec3::new(0.21, 0.72, 0.07));
    // Brown skin has less color than one picks for it, or it is a flowerpot; the palest has blood in it.
    let t = Vec3::splat(light) + (t - Vec3::splat(light)) * (0.74 + 0.40 * smooth(0.22, 0.60, light));
    let blood = Vec3::ONE.lerp(Vec3::new(1.03, 0.90, 0.84), smooth(0.35, 0.75, light));
    (t * blood * (1.0 - 0.46 * smooth(0.10, 0.75, light))).max(Vec3::splat(0.004))
}

/// Works out a picture in strips side by side, `each` bytes for every four of the first of `from`.
fn strips(dots: usize, each: usize, work: impl Fn(std::ops::Range<usize>, &mut Vec<u8>) + Sync) -> Vec<u8> {
    let mut out = Vec::with_capacity(dots * each * 4 / 3 + 64);
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get() * 3 / 4).clamp(4, 8);
    std::thread::scope(|s| {
        let part = dots.div_ceil(hands);
        let work = &work;
        let all: Vec<_> = (0..hands)
            .map(|i| {
                s.spawn(move || {
                    let range = (i * part).min(dots)..((i + 1) * part).min(dots);
                    let mut strip = Vec::with_capacity(range.len() * each);
                    work(range, &mut strip);
                    strip
                })
            })
            .collect();
        for strip in all {
            out.extend(strip.join().expect("a strip of a picture"));
        }
    });
    out
}

/// The pictures of a head as bytes, four to a dot.
pub struct Layers {
    size: UVec2,
    fine: UVec2,
    eye: UVec2,
    skin: [Vec<u8>; 4],
    relief: Vec<u8>,
    eyes: [Vec<u8>; 2],
    real: Option<Real>,
    /// How near the edge of the hair each place is, soft: the same whatever one wishes for, so it is worked out once.
    edge: std::sync::OnceLock<Vec<[u8; 4]>>,
}

/// Skin as in life: its colours and its stubble four bytes to a dot, its height one.
struct Real {
    size: UVec2,
    skin: Vec<u8>,
    stubble: Vec<u8>,
    height: Vec<u8>,
    /// Smaller: the skin without its lines, and where those are.
    young: Vec<u8>,
    small: UVec2,
}

impl Real {
    /// Pores where a line was: from the back of the head, mirrored from piece to piece, as mendskin.py has them.
    fn pores(&self, x: usize, y: usize) -> f32 {
        let part = |v: usize, all: u32, from: f32, long: f32| {
            let (from, long) = ((from * all as f32) as usize, ((long * all as f32) as usize).max(1));
            let k = v % (2 * long);
            from + if k < long { k } else { 2 * long - 1 - k }
        };
        self.height[part(y, self.size.y, 0.16, 0.14) * self.size.x as usize + part(x, self.size.x, 0.895, 0.07)] as f32 / 255.0
    }
}

impl Layers {
    pub fn read(images: &[&Image]) -> Option<Self> {
        let bytes = |i: &Image| i.data.clone().filter(|d| d.len() == (i.width() * i.height() * 4) as usize);
        let [a, b, c, d, r, e, i, real @ ..] = images else { return None };
        if [&b, &c, &d].iter().any(|x| x.size() != a.size()) || e.size() != i.size() {
            return None;
        }
        let real = match real {
            [skin, stubble, height, young] => {
                let one = |i: &Image| {
                    let (data, dots) = (i.data.as_ref()?, (i.width() * i.height()) as usize);
                    let each = data.len() / dots.max(1);
                    (each > 0 && data.len() == dots * each).then(|| data.iter().step_by(each).copied().collect::<Vec<u8>>())
                };
                if skin.size() != stubble.size() || skin.size() != height.size() || skin.width() < 2 {
                    return None;
                }
                Some(Real { size: skin.size(), skin: bytes(skin)?, stubble: bytes(stubble)?, height: one(height)?, young: bytes(young)?, small: young.size() })
            }
            _ => None,
        };
        Some(Self { edge: default(), real, size: a.size(), fine: r.size(), eye: e.size(), skin: [bytes(a)?, bytes(b)?, bytes(c)?, bytes(d)?], relief: bytes(r)?, eyes: [bytes(e)?, bytes(i)?] })
    }
}

fn byte(v: f32) -> u8 {
    (v * 255.0 + 0.5) as u8
}

/// Light to the numbers of a picture, quickly: 4096 steps are finer than those have.
fn table() -> Vec<u8> {
    (0..=4096).map(|i| byte(Color::linear_rgb(i as f32 / 4096.0, 0.0, 0.0).to_srgba().red)).collect()
}

/// Each half as large as the one before, down to 4 dots, or fine things flicker from afar.
fn smaller(mut data: Vec<u8>, size: UVec2, each: usize) -> (Vec<u8>, u32) {
    let (mut wide, mut high, mut from, mut many) = (size.x as usize, size.y as usize, 0, 1);
    while wide >= 8 && high >= 8 {
        let (w, h) = (wide / 2, high / 2);
        let next = data.len();
        data.reserve(w * h * each);
        for y in 0..h {
            for x in 0..w {
                for k in 0..each {
                    let at = |x: usize, y: usize| data[from + (y * wide + x) * each + k] as u32;
                    let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        (wide, high, from, many) = (w, h, next, many + 1);
    }
    (data, many)
}

fn picture(data: Vec<u8>, size: UVec2, each: usize, format: TextureFormat) -> Image {
    let (data, many) = smaller(data, size, each);
    let mut image = Image::new_uninit(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = many;
    image.data = Some(data);
    // Once round the head: what goes over the edge begins anew.
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..default() });
    image
}

/// The same picture with smaller ones for afar.
pub fn from_afar(from: &Image) -> Option<Image> {
    let data = from.data.clone().filter(|d| d.len() == (from.width() * from.height() * 4) as usize)?;
    Some(picture(data, from.size(), 4, from.texture_descriptor.format))
}

/// The painted hairs that locks are cut from, with smaller ones for afar. Those have as much hair as the large one:
/// a mean of fine hairs is thin everywhere, and a head would go bald as one steps back.
pub fn strands(from: &Image) -> Option<Image> {
    let data = from.data.clone().filter(|d| d.len() == (from.width() * from.height() * 4) as usize)?;
    let mut image = picture(data, from.size(), 4, from.texture_descriptor.format);
    let (many, data) = (image.texture_descriptor.mip_level_count, image.data.as_mut()?);
    // Each part of the picture by itself: the hairs of a brow are painted finer than those of a head, and would be gone first.
    const PARTS: (usize, usize) = (8, 2);
    let within = |part: usize, wide: usize, high: usize| {
        let (w, h) = (wide / PARTS.0, high / PARTS.1);
        let (x, y) = (part % PARTS.0 * w, part / PARTS.0 * h);
        (y..y + h).flat_map(move |y| (x..x + w).map(move |x| (y * wide + x) * 4 + 3)).collect::<Vec<usize>>()
    };
    let covered = |all: &[u8], at: &[usize], by: f32| at.iter().filter(|i| all[**i] as f32 * by >= 128.0).count() as f32 / at.len().max(1) as f32;
    let (mut wide, mut high) = (from.width() as usize, from.height() as usize);
    let whole: Vec<f32> = (0..PARTS.0 * PARTS.1).map(|p| covered(data, &within(p, wide, high), 1.0)).collect();
    let mut times = vec![1.0_f32; whole.len()];
    let mut start = 0;
    for _ in 1..many {
        start += wide * high * 4;
        (wide, high) = (wide / 2, high / 2);
        let level = &mut data[start..start + wide * high * 4];
        for (part, (whole, by)) in whole.iter().zip(&mut times).enumerate() {
            let at = within(part, wide, high);
            // Too few dots left to count: as much as the size before. Down to four it is counted: curls were a thin gray there, all of it
            // under the limit, and from 3 m on nothing was left of them but the painted scalp.
            if at.len() >= 4 {
                *by = (0..80).map(|i| 1.0 + i as f32 * 0.1).find(|by| covered(level, &at, *by) >= *whole).unwrap_or(9.0);
            }
            at.iter().for_each(|i| level[*i] = (level[*i] as f32 * *by).min(255.0) as u8);
        }
    }
    Some(image)
}

pub struct Painted {
    pub skin: Image,
    /// Not if the one of before still holds.
    pub relief: Option<Image>,
    pub eye: Image,
}

pub fn paint(from: &Layers, wish: &Wish, before: Option<&Wish>) -> Painted {
    let relief = (!before.is_some_and(|b| b.same_relief(wish))).then(|| relief(from, wish.lines()));
    Painted { skin: skin(from, wish), relief, eye: eye(from, wish) }
}

/// Where moles sit in the picture of the skin and how large they are, by chance: another number, other places. They
/// keep away from eyes and lips. Every head is laid out alike there: a radian round it is 0.2075, a metre up 3.4.
fn moles(much: f32) -> Vec<(Vec2, f32)> {
    let many = (much * 7.0).ceil() as u32;
    let mut n = (much * 100.0).round() as u32 * 7919 + 17;
    let mut throw = || {
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39) ^ (n >> 15);
        (n >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut all = vec![];
    for _ in 0..many * 20 {
        let (at, size) = (Vec2::new(0.31 + 0.38 * throw(), 0.31 + 0.41 * throw()), 0.0007 + 0.0006 * throw());
        let side = (at.x - 0.5).abs();
        let (eye, lips) = ((0.03..0.13).contains(&side) && (0.35..0.48).contains(&at.y), side < 0.075 && (0.57..0.70).contains(&at.y));
        if !eye && !lips && all.len() < many as usize {
            all.push((at, size));
        }
    }
    all
}

/// How steep the pores of a skin as in life are, for a step of its height from black to white between two dots.
const PORES: f32 = 0.15;

/// A place of a large picture in a smaller one of the same skin, between four of its dots.
struct Between {
    at: [usize; 4],
    of: [f32; 4],
}

impl Between {
    fn new(i: usize, large: UVec2, small: UVec2) -> Self {
        let (x, y) = (i as u32 % large.x, i as u32 / large.x);
        let place = |v: u32, large: u32, small: u32| (v as f32 + 0.5) * small as f32 / large as f32 - 0.5;
        let (u, v) = (place(x, large.x, small.x), place(y, large.y, small.y).clamp(0.0, small.y as f32 - 1.0));
        let (left, top) = (u.floor(), v.floor());
        let (fx, fy) = (u - left, v - top);
        // Once round the head, and not over the crown.
        let left = (left as i32).rem_euclid(small.x as i32) as usize;
        let right = (left + 1) % small.x as usize;
        let (upper, lower) = (top as usize * small.x as usize, (top as usize + 1).min(small.y as usize - 1) * small.x as usize);
        Self { at: [upper + left, upper + right, lower + left, lower + right], of: [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy] }
    }

    /// From 0 to 1.
    fn of(&self, from: &[[u8; 4]]) -> [f32; 4] {
        std::array::from_fn(|k| (0..4).map(|j| from[self.at[j]][k] as f32 * self.of[j]).sum::<f32>() / 255.0)
    }
}

fn skin(from: &Layers, wish: &Wish) -> Image {
    let [red, freckles, _, tired, stubble, _] = wish.much;
    let (stay, lines) = wish.lines();
    let (tone, table) = (wish.tone, table());
    let real = from.real.as_ref().zip(own(&wish.head).tone.map(Vec3::from));
    let size = real.map_or(from.size, |(r, _)| r.size);
    // The darker a skin, the less of the blood under it is seen, and the nearer its lips are to it.
    let light = smooth(0.02, 0.40, tone.dot(Vec3::new(0.21, 0.72, 0.07)));
    let lips = tone * Vec3::new(1.13, 0.81, 1.00).lerp(Vec3::new(0.78, 0.44, 0.52), light);
    let flush = tone * Vec3::new(1.04, 0.70, 0.66).lerp(Vec3::new(1.02, 0.52, 0.49), light);
    let vein = tone * Vec3::new(0.95, 0.42, 0.42);
    let under = tone * Vec3::new(0.80, 0.65, 0.66);
    let mole = tone * Vec3::new(0.30, 0.20, 0.17);
    // Under white hair the scalp is as light as the skin: in the dark it would edge the hairline in gray.
    let fair = smooth(0.12, 0.45, wish.hair.element_sum() / 3.0);
    let dark = smooth(0.18, 0.08, tone.element_sum() / 3.0);
    // Black hair is black over the eyes too: on pale skin, half of it seen between the hairs, such brows were light brown.
    let deep = if real.is_some() { smooth(0.09, 0.015, wish.hair.element_sum() / 3.0) } else { 0.0 };
    // Between the hairs of a brow the skin is seen: gray ones would else be blue on it.
    let (brow, root) = ((wish.hair * 0.72).lerp(tone * 0.45, 0.30 - 0.22 * deep + 0.28 * smooth(0.10, 0.35, wish.hair.element_sum() / 3.0)), (wish.hair * 0.90).lerp(tone * 0.5, 0.20));
    // Under hair in locks of its own nothing of the skin is left, or it shines red between them; and light makes skin redder yet.
    let covered = wish.scalp < 1.0;
    let root = if covered { (wish.hair.lerp(Vec3::splat(wish.hair.dot(Vec3::new(0.21, 0.72, 0.07))), 0.20) * 0.90 * wish.scalp).lerp(tone * 0.55, (0.30 + 0.45 * dark) * fair) } else { root };
    let edge = (covered && !wish.shaved).then(|| from.edge.get_or_init(|| hairline(from)));
    let shaved = (wish.shaved || wish.clipped).then(|| from.edge.get_or_init(|| hairline(from)));
    // Hairs lighter than the skin they stand in do not shade it: between them it is seen, and each is seen on it.
    let pale_hair = smooth(0.02, 0.25, (wish.hair.element_sum() - tone.element_sum()) / 3.0);
    // Under a beard of single hairs even less: half of white painted on fair skin was frost on the cheek.
    let no_shade = if stubble > 0.9 { pale_hair.max(smooth(-0.04, 0.08, (wish.hair.element_sum() - tone.element_sum()) / 3.0)) } else { pale_hair };
    // How much of the scalp is seen dark at a place: nowhere does it end sharply.
    // Before the ears most slowly: there fewer and fewer hairs grow, and a dark shape with a corner would be left between them.
    let ground = |i: usize| {
        edge.as_ref().map_or(0.0, |edge| {
            let low = smooth(0.24, 0.36, (i as u32 / size.x) as f32 / size.y as f32);
            let here = Between::new(i, size, from.size).of(edge)[0];
            smooth(0.40 + 0.14 * low, 0.97 + 0.03 * low, here)
        })
    };
    // Hair that has just been cut shows its skin between.
    let shadow = (tone * 0.30 + wish.hair * 0.50).lerp(tone * 0.10 + wish.hair * 0.85, smooth(0.6, 1.0, stubble));
    let to = |v: f32| v / 255.0;
    let [a, b, c, d] = &from.skin;
    let [a, b, c, d] = [a, b, c, d].map(|l| l.as_chunks::<4>().0);
    // A skin as in life is itself divided by its mean, times the tone one wants. Far from its own tone it is drawn more weakly,
    // or the red blotches of pale skin are dirt on dark.
    let life = real.map(|(real, own)| {
        let light = |t: Vec3| t.dot(Vec3::new(0.21, 0.72, 0.07)).max(0.004);
        let far = (light(tone) / light(own)).ln().abs();
        // Much paler than it was painted: then blood is seen through it, and in the lips.
        (real, own.recip(), 1.0 - 0.30 * smooth(0.5, 1.8, far), smooth(0.6, 1.9, (light(tone) / light(own)).ln()))
    });
    let linear: Vec<f32> = (0..256).map(|v| Color::srgb_u8(v as u8, 0, 0).to_linear().red).collect();
    let mut out = strips((size.x * size.y) as usize, 4, |range, out| for i in range {
        let [mut a, b, c, d] = match real {
            None => [a[i], b[i], c[i], d[i]].map(|q| q.map(|v| to(v as f32))),
            Some(_) => { let at = Between::new(i, size, from.size); [a, b, c, d].map(|l| at.of(l)) }
        };
        let mut q = match life {
            None => tone * Vec3::new(a[0], a[1], a[2]) * 2.0,
            Some((real, by, strong, pale)) => {
                let k = i * 4;
                let of = |v: [f32; 3]| Vec3::from(v.map(|v| linear[(v * 255.0 + 0.5) as usize]));
                let mut own = Vec3::new(linear[real.skin[k] as usize], linear[real.skin[k + 1] as usize], linear[real.skin[k + 2] as usize]);
                if stay < 1.0 {
                    let [x, y, z, there] = Between::new(i, size, real.small).of(real.young.as_chunks::<4>().0);
                    own = own.lerp(of([x, y, z]), there * (1.0 - stay));
                }
                let own = own * by;
                let hairs = Vec3::new(to(real.stubble[k] as f32), to(real.stubble[k + 1] as f32), to(real.stubble[k + 2] as f32));
                // Its lips have their color already.
                a[3] *= 0.25 + 0.50 * pale;
                tone * Vec3::ONE.lerp(Vec3::new(1.05, 0.92, 0.90), pale) * own.max(Vec3::splat(0.01)).powf(strong) * Vec3::ONE.lerp(hairs, stubble * (1.0 - pale_hair))
            }
        };
        q = q.lerp(flush, b[0] * red * 0.5);
        q = q.lerp(vein, b[1] * 0.5 * lines * red);
        q = q.lerp(under, b[2] * 0.7 * tired);
        q *= Vec3::ONE - Vec3::new(0.36, 0.50, 0.60) * (b[3] * freckles);
        q = q.lerp(lips * (d[3] * 2.0), a[3]);
        q *= Vec3::ONE - Vec3::new(0.24, 0.32, 0.32) * (c[3] * lines);
        q = q.lerp(shadow, c[2] * stubble * 0.95 * (1.0 - 0.90 * if real.is_some() { no_shade } else { 0.0 }));
        let under = ground(i);
        // Shaved: the skin with a haze of short hairs, that ends nowhere sharply.
        let haze = if wish.clipped { q * 0.50 + wish.hair * 0.22 } else { q * 0.55 + wish.hair * 0.25 };
        q = q.lerp(if shaved.is_some() { haze } else { root }, if let Some(soft) = &shaved { smooth(0.25, 1.0, Between::new(i, size, from.size).of(soft)[0]) * if wish.clipped { 0.80 } else { 0.45 } } else if covered { under } else { c[1] * 0.92 });
        // On a head made anew the hairs themselves come after, over this.
        q = q.lerp(brow, c[0] * if real.is_some() { 0.70 + 0.12 * deep - 0.45 * pale_hair * dark } else { 1.0 });
        q = q.lerp(Vec3::new(0.50, 0.235, 0.190), d[0]);
        q = q.lerp(Vec3::new(0.055, 0.028, 0.022), d[1]);
        let q = (q.clamp(Vec3::ZERO, Vec3::ONE) * 4096.0).as_uvec3();
        // How bare it is: what lies under locks neither shines nor sees the sun (painted.wesl and page_skin.wesl).
        let bare = if covered && !wish.shaved { 1.0 - (1.0 - 0.3 * fair) * under } else { 1.0 };
        out.extend([table[q.x as usize], table[q.y as usize], table[q.z as usize], (bare * 255.0 + 0.5) as u8]);
    });
    if real.is_some() {
        brow_hairs(&mut out, size, c, from.size, deep, (brow * 0.75).to_array().map(|v| byte(Color::linear_rgb(v, 0.0, 0.0).to_srgba().red) as f32));
    }
    if real.is_some() && stubble * pale_hair > 0.02 {
        let hair = (wish.hair * 0.80).to_array().map(|v| byte(Color::linear_rgb(v, 0.0, 0.0).to_srgba().red) as f32);
        pale_stubble(&mut out, size, c, from.size, stubble * pale_hair, hair);
    }
    if let Some(edge) = shaved.as_ref().filter(|_| wish.clipped) {
        // Those below lie in the shade of those above.
        let of = |c: Vec3| c.to_array().map(|v| byte(Color::linear_rgb(v, 0.0, 0.0).to_srgba().red) as f32);
        clipped_hairs(&mut out, size, edge, from.size, [of(wish.hair * 0.45), of(wish.hair * 0.95)]);
    }
    if let Some(edge) = &edge {
        let hair = (wish.hair * 0.80).lerp(tone * 0.9, 0.25 * fair);
        fine_hairs(&mut out, size, edge, from.size, hair.to_array().map(|v| byte(Color::linear_rgb(v, 0.0, 0.0).to_srgba().red) as f32));
    }
    let (whole, size) = (size, size.as_vec2());
    // How the head is laid out: a radian round it, and a metre up.
    let laid = if real.is_some() { Vec2::new(0.155, 3.3) } else { Vec2::new(0.2075, 3.4) };
    for (at, wide) in moles(wish.much[5]) {
        let (mid, reach) = (at * size, Vec2::new(size.x * laid.x / 0.085, size.y * laid.y) * wide);
        let (low, high) = ((mid - reach * 1.6).max(Vec2::ZERO).as_uvec2(), (mid + reach * 1.6).min(size - 1.0).as_uvec2());
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let far = ((Vec2::new(x as f32, y as f32) + 0.5 - mid) / reach).length();
                let (i, much) = (((y * whole.x + x) * 4) as usize, 0.85 * smooth(1.45, 0.55, far));
                for k in 0..3 {
                    let to = byte(Color::linear_rgb(mole[k], 0.0, 0.0).to_srgba().red) as f32;
                    out[i + k] = (out[i + k] as f32 + (to - out[i + k] as f32) * much) as u8;
                }
            }
        }
    }
    picture(out, whole, 4, TextureFormat::Rgba8UnormSrgb)
}

/// Two numbers to a dot: how far it leans to the side and up. The engine works out the third.
fn relief(from: &Layers, (stay, lines): (f32, f32)) -> Image {
    let slope = |v: u8| v as f32 * (2.0 / 255.0) - 1.0;
    let all = from.relief.as_chunks::<4>().0;
    if let Some(real) = &from.real {
        // Pores and lines from how high the skin stands there; years deepen them. The folds of age are the same for everybody.
        let (size, deep) = (real.size, PORES * (0.75 + 0.65 * lines));
        let (wide, high) = (size.x as usize, size.y as usize);
        let out = strips(wide * high, 2, |range, out| for i in range {
            let (x, y) = (i % wide, i / wide);
            let young = if stay < 1.0 { Between::new(i, size, real.small).of(real.young.as_chunks::<4>().0)[3] * (1.0 - stay) } else { 0.0 };
            let at = |x: usize, y: usize| {
                let own = real.height[y * wide + x] as f32 / 255.0;
                if young > 0.0 { own + (real.pores(x, y) - own) * young } else { own }
            };
            // Up in the picture is up on the skin: as the slopes of the older heads are written.
            let own = Vec2::new(at((x + 1) % wide, y) - at((x + wide - 1) % wide, y), at(x, y.saturating_sub(1)) - at(x, (y + 1).min(high - 1)));
            let r = Between::new(i, size, from.fine).of(all).map(|v| v * 2.0 - 1.0);
            let lean = Vec2::new(-own.x, -own.y) * deep + Vec2::new(r[2], r[3]) * lines;
            let lean = lean / (1.0 + lean.length_squared()).sqrt();
            out.extend([byte(lean.x * 0.5 + 0.5), byte(lean.y * 0.5 + 0.5)]);
        });
        return picture(out, size, 2, TextureFormat::Rg8Unorm);
    }
    let out = strips(all.len(), 2, |range, out| for r in &all[range] {
        let lean = Vec2::new(slope(r[0]) + slope(r[2]) * lines, slope(r[1]) + slope(r[3]) * lines);
        let lean = lean / (1.0 + lean.length_squared()).sqrt();
        out.extend([byte(lean.x * 0.5 + 0.5), byte(lean.y * 0.5 + 0.5)]);
    });
    picture(out, from.fine, 2, TextureFormat::Rg8Unorm)
}

/// The skin of a hand in layers, one for everybody and both hands (blender/people/kit/handskin.py): blood, folds, nails and
/// palm in one picture, how high it stands in the other.
pub const HAND: [&str; 2] = ["things/people/skin/hand-m.png", "things/people/skin/hand-h.png"];

/// A hand of this tone (as `skin_tone` gives it), and its relief.
pub fn hand(layers: &Image, high: &Image, tone: Vec3) -> Option<[Image; 2]> {
    let size = layers.size();
    let all = layers.data.as_ref().filter(|d| d.len() == (size.x * size.y * 4) as usize)?;
    let each = high.data.as_ref().map(|d| d.len() / (size.x * size.y) as usize).filter(|e| high.size() == size && *e > 0)?;
    let (level, all, table) = (high.data.as_ref()?, all.as_chunks::<4>().0, table());
    let light = smooth(0.03, 0.30, tone.dot(Vec3::new(0.21, 0.72, 0.07)));
    // Palms and nails stay pale however dark the skin is.
    let palm = tone.lerp(Vec3::new(0.37, 0.195, 0.142), 0.35).lerp(tone * Vec3::new(1.11, 0.96, 0.91), light);
    let nail = tone.lerp(Vec3::new(0.43, 0.24, 0.21), 0.40);
    let skin = strips(all.len(), 4, |range, out| for l in &all[range] {
        let [blood, fold, on_nail, on_palm] = l.map(|v| v as f32 / 255.0);
        let mut q = tone.lerp(palm, on_palm);
        q = q.lerp(q * Vec3::new(1.09, 0.61, 0.58), blood * (0.45 + 0.40 * light));
        q = q.lerp(nail, on_nail) * (Vec3::ONE - Vec3::new(0.75, 0.85, 0.87) * fold);
        let q = (q.clamp(Vec3::ZERO, Vec3::ONE) * 4096.0).as_uvec3();
        out.extend([table[q.x as usize], table[q.y as usize], table[q.z as usize], 255]);
    });
    // A step of the height is 0.004 mm, a dot 0.4 mm.
    let (wide, tall) = (size.x as usize, size.y as usize);
    let at = |x: usize, y: usize| level[(y * wide + x) * each] as f32 * 0.01;
    let relief = strips(all.len(), 2, |range, out| for i in range {
        let (x, y) = (i % wide, i / wide);
        let lean = Vec2::new(at(x.saturating_sub(1), y) - at((x + 1).min(wide - 1), y), at(x, (y + 1).min(tall - 1)) - at(x, y.saturating_sub(1))) * 0.5;
        let lean = lean / (1.0 + lean.length_squared()).sqrt();
        out.extend([byte(lean.x * 0.5 + 0.5), byte(lean.y * 0.5 + 0.5)]);
    });
    Some([picture(skin, size, 4, TextureFormat::Rgba8UnormSrgb), picture(relief, size, 2, TextureFormat::Rg8Unorm)])
}

fn eye(from: &Layers, wish: &Wish) -> Image {
    let ([outer, inner], table) = (wish.eye, table());
    let mut out = Vec::with_capacity(from.eyes[0].len() * 4 / 3 + 64);
    for (e, i) in from.eyes[0].as_chunks::<4>().0.iter().zip(from.eyes[1].as_chunks::<4>().0) {
        let [e, i] = [e, i].map(|q| q.map(|v| v as f32 / 255.0));
        let iris = (inner.lerp(outer, i[0]) * (i[1] * 2.0)).lerp(outer * 0.22, i[2]).lerp(Vec3::new(0.0035, 0.003, 0.003), i[3]);
        let q = (Vec3::new(e[0], e[1], e[2]).lerp(iris, e[3]).clamp(Vec3::ZERO, Vec3::ONE) * 4096.0).as_uvec3();
        out.extend([table[q.x as usize], table[q.y as usize], table[q.z as usize], 255]);
    }
    let mut image = picture(out, from.eye, 4, TextureFormat::Rgba8UnormSrgb);
    if let (true, ImageSampler::Descriptor(sampler)) = (super::folk::CLEAR_EYES.load(std::sync::atomic::Ordering::Relaxed), &mut image.sampler) {
        sampler.lod_max_clamp = SMALLEST_EYE;
    }
    image
}

/// How small the picture of an eye may become, in halves: between 16 and 8 dots. At 5 m the card would take the one of 8, where
/// white and iris run together, and a face has two grey spots. Worked out against the mean of all that lies under a point of the
/// screen: with this limit 96 of 100 parts of the contrast are left at 5 m, without it 59. From 9 m on eyes are painted.
const SMALLEST_EYE: f32 = 5.5;

/// Where hair grows, softened over some two centimetres: a half at its edge. Four times the same number, for `Between`.
fn hairline(from: &Layers) -> Vec<[u8; 4]> {
    let (w, h) = (from.size.x as usize, from.size.y as usize);
    let mut now: Vec<f32> = from.skin[2].as_chunks::<4>().0.iter().map(|c| smooth(0.25, 0.80, c[1] as f32 / 255.0)).collect();
    // Twice the mean of its neighbours, along and down: 18 dots of 1024 are a centimetre.
    let reach = (w / 110).max(1) as i32;
    let share = 1.0 / (2 * reach + 1) as f32;
    for _ in 0..2 {
        let was = now.clone();
        for y in 0..h {
            let at = |x: i32| was[y * w + x.rem_euclid(w as i32) as usize];
            let mut sum: f32 = (-reach..=reach).map(at).sum();
            for x in 0..w as i32 {
                now[y * w + x as usize] = sum * share;
                sum += at(x + reach + 1) - at(x - reach);
            }
        }
        let was = now.clone();
        for x in 0..w {
            let at = |y: i32| was[y.clamp(0, h as i32 - 1) as usize * w + x];
            let mut sum: f32 = (-reach..=reach).map(at).sum();
            for y in 0..h as i32 {
                now[y as usize * w + x] = sum * share;
                sum += at(y + reach + 1) - at(y - reach);
            }
        }
    }
    now.into_iter().map(|v| [(v * 255.0 + 0.5) as u8; 4]).collect()
}

/// Short single hairs along the edge, longer and closer in the hair, and fewer and finer toward the skin: farthest down the neck and before
/// the ears, hardly any on the forehead. `hair`: its color as it is kept in the picture.
fn fine_hairs(out: &mut [u8], size: UVec2, edge: &[[u8; 4]], small: UVec2, hair: [f32; 3]) {
    let (w, h) = (size.x as i32, size.y as i32);
    let at = |p: Vec2| {
        let (x, y) = ((p.x as i32).rem_euclid(w), (p.y as i32).clamp(0, h - 1));
        edge[(y * small.y as i32 / h * small.x as i32 + x * small.x as i32 / w) as usize][0] as f32 / 255.0
    };
    let mut seed = 0x9E37_79B9_u32;
    let mut any = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let step = w as f32 / 90.0;
    for _ in 0..(w * h / 14) {
        let (root, dice, turn, long, strong) = (Vec2::new(any() * w as f32, any() * h as f32), any(), any() - 0.5, any(), any());
        let here = at(root);
        // Below the eyes it is the neck and the sideburns.
        let low = smooth(0.34, 0.46, root.y / h as f32);
        if here > 0.97 || dice > smooth(0.20 - 0.17 * low, 0.66, here) {
            continue;
        }
        let way = Vec2::new(at(root - Vec2::X * step) - at(root + Vec2::X * step), at(root - Vec2::Y * step) - at(root + Vec2::Y * step)).normalize_or_zero();
        let way = Vec2::from_angle(turn * 1.3).rotate(way);
        // 2 to 8 millimetres, shorter toward the skin.
        let dots = w as f32 * 0.0018 * (1.2 + 3.6 * long * long + 2.0 * here);
        let much = (0.45 + 0.50 * strong) * (0.55 + 0.45 * smooth(0.05, 0.5, here));
        one_hair(out, size, root, way * dots, much, hair);
    }
}

/// Hair a few millimetres long all over the scalp, down toward the neck and a little every way; at its edge it thins out.
fn clipped_hairs(out: &mut [u8], size: UVec2, edge: &[[u8; 4]], small: UVec2, hair: [[f32; 3]; 2]) {
    let (w, h) = (size.x as f32, size.y as f32);
    let mut seed = 0x1B87_3593_u32;
    let mut any = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let all = size.x * size.y / 9;
    for n in 0..all {
        let (root, dice, turn, long, strong) = (Vec2::new(any() * w, any() * h), any(), any() - 0.5, any(), any());
        let (x, y) = ((root.x / w * small.x as f32) as usize, (root.y / h * small.y as f32) as usize);
        let here = edge[y.min(small.y as usize - 1) * small.x as usize + x.min(small.x as usize - 1)][0] as f32 / 255.0;
        if dice > smooth(0.12, 0.85, here) {
            continue;
        }
        let way = Vec2::from_angle(turn * 0.9).rotate(Vec2::Y) * w * 0.0018 * (1.0 + 2.0 * long);
        // The dark ones first, the light ones over them.
        one_hair(out, size, root, way, 0.25 + 0.45 * strong, hair[(n * 2 / all) as usize]);
    }
}

/// White stubble on a skin darker than itself: short hairs, each for itself, that lie downward and a little to the side.
fn pale_stubble(out: &mut [u8], size: UVec2, mask: &[[u8; 4]], small: UVec2, much: f32, hair: [f32; 3]) {
    let (w, h) = (size.x as f32, size.y as f32);
    let mut seed = 0x6C07_8965_u32;
    let mut any = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..(size.x * size.y / 14) {
        let (root, dice, turn, long, strong) = (Vec2::new(any() * w, any() * h), any(), any() - 0.5, any(), any());
        let (x, y) = ((root.x / w * small.x as f32) as usize, (root.y / h * small.y as f32) as usize);
        let here = mask[y.min(small.y as usize - 1) * small.x as usize + x.min(small.x as usize - 1)][2] as f32 / 255.0;
        if dice > smooth(0.30, 0.95, here) * much.min(1.0) {
            continue;
        }
        // A millimetre or two.
        let way = Vec2::from_angle(turn * 1.1).rotate(Vec2::Y) * w * 0.0018 * (0.7 + 0.9 * long);
        // Most are hardly lighter than the skin, or they lie on it like salt.
        one_hair(out, size, root, way, 0.10 + 0.30 * strong * strong, hair);
    }
}

/// The hairs of the brows one by one over their painted ground: by the nose they stand up, and lie down more and more toward the temple.
fn brow_hairs(out: &mut [u8], size: UVec2, mask: &[[u8; 4]], small: UVec2, deep: f32, hair: [f32; 3]) {
    let (w, h) = (size.x as f32, size.y as f32);
    let mut seed = 0x2545_F491_u32;
    let mut any = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    // They lie within a fifth of the picture either side of the nose, in the upper half.
    for _ in 0..(size.x * size.y / 75) {
        let (root, dice, turn, long, strong) = (Vec2::new((0.3 + 0.4 * any()) * w, (0.2 + 0.25 * any()) * h), any(), any() - 0.5, any(), any());
        let at = (root / size.as_vec2() * small.as_vec2()).as_uvec2();
        if dice * 1.1 > mask[(at.y * small.x + at.x) as usize][0] as f32 / 255.0 {
            continue;
        }
        let (side, out_there) = ((root.x / w - 0.5).abs(), (root.x - w * 0.5).signum());
        let up = (1.25 - 1.10 * smooth(0.035, 0.085, side) + turn * 0.45).clamp(0.0, 1.5);
        let way = Vec2::new(out_there * up.cos(), -up.sin());
        one_hair(out, size, root, way * w * 0.0018 * (2.2 + 1.8 * long), 0.35 + 0.45 * strong + 0.18 * deep, hair);
    }
}

/// One hair from its root, thinning out to its end. `way`: where to and how far, in dots.
fn one_hair(out: &mut [u8], size: UVec2, root: Vec2, way: Vec2, much: f32, hair: [f32; 3]) {
    let (w, h) = (size.x as i32, size.y as i32);
    let dots = way.abs().max_element();
    if dots < 1.0 {
        return;
    }
    for k in 0..dots as i32 {
        let u = k as f32 / dots;
        let p = root + way * u;
        // Between two dots side by side, or a slanting hair is a stair.
        let (flat, side) = if way.x.abs() > way.y.abs() { (p.y, IVec2::Y) } else { (p.x, IVec2::X) };
        let part = flat - flat.floor();
        for (to, share) in [(p.floor().as_ivec2(), 1.0 - part), (p.floor().as_ivec2() + side, part)] {
            if to.y < 0 || to.y >= h {
                continue;
            }
            let i = ((to.y * w + to.x.rem_euclid(w)) * 4) as usize;
            for c in 0..3 {
                out[i + c] = (out[i + c] as f32 + (hair[c] - out[i + c] as f32) * much * (1.0 - u * 0.8) * share) as u8;
            }
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::super::someone::HEADS;
    use super::*;

    /// Hair ends softly: between skin and the dark scalp lie some two centimetres, and the picture goes on round the head.
    #[test]
    fn hair_has_no_hard_edge() {
        let (w, h) = (1024, 512);
        let none = |n: usize| vec![0_u8; n * 4];
        let mut c = none(w * h);
        // Hair above the middle, and a strip over the seam.
        (0..w * h).filter(|i| i / w < 256 || i % w < 100 || i % w > 924).for_each(|i| c[i * 4 + 1] = 255);
        let size = UVec2::new(w as u32, h as u32);
        let from = Layers { edge: default(), size, fine: size, eye: UVec2::ONE, skin: [none(w * h), none(w * h), c, none(w * h)], relief: vec![], eyes: [vec![], vec![]], real: None };
        let edge = hairline(&from);
        let column: Vec<i32> = (200..320).map(|y| edge[y * w + 512][0] as i32).collect();
        assert!(column[0] == 255 && column[119] == 0 && column.windows(2).all(|p| (0..16).contains(&(p[0] - p[1]))), "{column:?}");
        assert!(edge[400 * w][0] == 255 && edge[400 * w + w - 1][0] == 255);
        // Hairs are drawn near the edge only, and none on bare skin far from it.
        let mut out = vec![200_u8; w * h * 4];
        fine_hairs(&mut out, size, &edge, size, [0.0; 3]);
        let drawn = |ys: std::ops::Range<usize>| ys.map(|y| (200..800).filter(|x| out[(y * w + x) * 4] < 200).count()).sum::<usize>();
        assert!(drawn(240..260) > 1000, "{}", drawn(240..260));
        assert_eq!(drawn(330..500), 0);
        assert!(out.chunks_exact(4).all(|p| p[3] == 200), "how bare it is stays as it was");
    }

    #[test]
    fn every_head_has_its_pictures_and_numbers() {
        for head in HEADS.iter().map(|h| h.id).chain(super::super::folk::ANEW.map(|a| a.1)) {
            assert_eq!(own(head).id, head);
            let size = |l: &str| image::image_dimensions(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/people/skin/{head}-{l}.png"))).unwrap();
            assert!(layers_of(head).skip(LAYERS.len()).filter(|l| *l != "y").all(|l| size(l) == size("skin")));
            assert!(["b", "c", "d"].iter().all(|l| size(l) == size("a")));
            assert_eq!(size("e"), size("i"));
        }
    }

    #[test]
    fn a_skin_as_in_life_takes_the_tone_one_chose() {
        let own = Vec3::from(own("mara2").tone.unwrap());
        let mean = own.to_array().map(|v| Color::linear_rgb(v, 0.0, 0.0).to_srgba().red * 255.0).map(|v| v.round() as u8);
        let flat = |q: [u8; 4], dots: usize| q.repeat(dots);
        let real = Real { size: UVec2::new(16, 8), skin: flat([mean[0], mean[1], mean[2], 255], 128), stubble: flat([255; 4], 128), height: vec![128; 128], young: flat([mean[0], mean[1], mean[2], 255], 8), small: UVec2::new(4, 2) };
        let plain = |q| flat(q, 32);
        let from = Layers { edge: default(), size: UVec2::new(8, 4), fine: UVec2::new(8, 4), eye: UVec2::ONE, skin: [plain([127, 127, 127, 0]), plain([0; 4]), plain([0; 4]), plain([0; 4])], relief: plain([128; 4]), eyes: [vec![0; 4], vec![0; 4]], real: Some(real) };
        for tone in [Vec3::new(0.45, 0.28, 0.21), Vec3::new(0.07, 0.035, 0.022)] {
            let wish = Wish { head: "mara2".into(), tone, hair: Vec3::ZERO, much: [0.0; 6], eye: [Vec3::ZERO; 2], scalp: 1.0, shaved: false, clipped: false };
            let made = skin(&from, &wish);
            let is = made.data.unwrap();
            for k in 0..3 {
                assert!((Color::srgb_u8(is[k], 0, 0).to_linear().red - tone[k]).abs() < 0.012, "{tone:?} {:?}", &is[..3]);
            }
            assert!(relief(&from, (0.3, 0.5)).data.unwrap().iter().all(|v| (127..=129).contains(v)));
        }
    }

    /// Black hair over pale skin has black brows, not light brown ones; fair hair has them as before.
    #[test]
    fn brows_are_as_dark_as_the_hair() {
        let tone = Vec3::new(0.67, 0.40, 0.25);
        let flat = |q: [u8; 4], dots: usize| q.repeat(dots);
        let real = || Real { size: UVec2::new(8, 4), skin: flat([200, 160, 140, 255], 32), stubble: flat([255; 4], 32), height: vec![128; 32], young: flat([200, 160, 140, 255], 8), small: UVec2::new(4, 2) };
        let plain = |q| flat(q, 32);
        // All of it brow, or none.
        let from = |brow: u8| Layers { edge: default(), size: UVec2::new(8, 4), fine: UVec2::new(8, 4), eye: UVec2::ONE, skin: [plain([127, 127, 127, 0]), plain([0; 4]), plain([brow, 0, 0, 0]), plain([0; 4])], relief: plain([128; 4]), eyes: [vec![0; 4], vec![0; 4]], real: Some(real()) };
        let red = |brow: u8, hair: Vec3| {
            let wish = Wish { head: "mara2".into(), tone, hair, much: [0.0; 6], eye: [Vec3::ZERO; 2], scalp: 1.0, shaved: false, clipped: false };
            Color::srgb_u8(skin(&from(brow), &wish).data.unwrap()[0], 0, 0).to_linear().red
        };
        let (black, brown, fair) = (red(255, Vec3::splat(0.012)), red(255, Vec3::new(0.10, 0.05, 0.03)), red(255, Vec3::new(0.50, 0.34, 0.18)));
        let bare = red(0, Vec3::splat(0.012));
        assert!(black < bare * 0.28, "{black} on a skin of {bare}");
        assert!(black < brown * 0.85 && brown < fair, "{black} {brown} {fair}");
    }

    /// A young one on an old head has none of its lines, and a very old one on a young head has more than it was painted with.
    #[test]
    fn lines_go_with_the_years() {
        let of = |from: &str, age: f32| Wish::of(&Person { from: from.into(), face: [("age".to_string(), age)].into(), ..default() }).lines();
        for head in ["mara2", "sailor2", "fisher2"] {
            let ((young, _), (_, more)) = (of(head, -1.0), of(head, 1.0));
            assert!(young < 0.2 && more > 0.2, "{head}: {young} {more}");
        }
        assert_eq!(of("fisher2", 0.0), (1.0, 0.0));
        assert_eq!(of("mara", 0.0).0, 1.0);
    }

    #[test]
    fn a_picture_and_all_smaller_ones_are_as_long_as_the_card_expects() {
        let (data, many) = smaller(vec![7; 64 * 32 * 2], UVec2::new(64, 32), 2);
        assert_eq!((data.len(), many), ((64 * 32 + 32 * 16 + 16 * 8 + 8 * 4) * 2, 4));
        assert!(data.iter().all(|v| *v == 7));
    }

    /// Of the smallest eye that is drawn the iris is still more than four dots wide: it is 193 of 512 in every file.
    #[test]
    fn an_iris_is_left_from_afar() {
        let file = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/people/skin/sailor2-e.png")).unwrap().to_rgba8();
        let wide = (0..file.width()).filter(|x| file.get_pixel(*x, file.height() / 2)[3] > 127).count() as f32;
        assert!(wide / SMALLEST_EYE.exp2() > 4.0);
    }

    #[test]
    fn hair_is_as_thick_from_afar() {
        let file = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/people/page/strands.png")).unwrap().to_rgba8();
        let size = Extent3d { width: file.width(), height: file.height(), depth_or_array_layers: 1 };
        let made = strands(&Image::new(size, TextureDimension::D2, file.into_raw(), TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD)).unwrap();
        let (data, mut at, mut long) = (made.data.unwrap(), 0, (size.width * size.height * 4) as usize);
        let share = |part: &[u8]| part.as_chunks::<4>().0.iter().filter(|q| q[3] > 127).count() as f32 / (part.len() / 4) as f32;
        let first = share(&data[..long]);
        for _ in 1..5 {
            (at, long) = (at + long, long / 4);
            assert!((share(&data[at..at + long]) - first).abs() < 0.12);
        }
    }

    /// Strips of curls are as narrow as a dot from 3 m on, and then the smallest pictures are asked.
    #[test]
    fn curls_are_there_from_afar() {
        for name in ["own-curls", "own-locks"] {
            let file = image::open(format!("{}/assets/things/people/page/{name}.png", env!("CARGO_MANIFEST_DIR"))).unwrap().to_rgba8();
            let (wide, high) = (file.width() as usize, file.height() as usize);
            let size = Extent3d { width: file.width(), height: file.height(), depth_or_array_layers: 1 };
            let made = strands(&Image::new(size, TextureDimension::D2, file.into_raw(), TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD)).unwrap();
            let data = made.data.unwrap();
            // The upper half, where the locks are; down to where each of the eight is one dot wide.
            let share = |start: usize, dots: usize| (0..dots).filter(|i| data[start + i * 4 + 3] > 127).count() as f32 / dots as f32;
            let first = share(0, wide * high / 2);
            let mut start = 0;
            for level in 1..=(wide / 8).ilog2() {
                start += (wide >> (level - 1)) * (high >> (level - 1)) * 4;
                let now = share(start, (wide >> level) * (high >> level) / 2);
                assert!(now > first * 0.85, "{name}, {level}: {now} of {first}");
            }
        }
    }

    #[test]
    fn brows_are_not_gone_from_afar() {
        let file = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/people/page/own-hairs.png")).unwrap().to_rgba8();
        let (wide, high) = (file.width() as usize, file.height() as usize);
        let size = Extent3d { width: file.width(), height: file.height(), depth_or_array_layers: 1 };
        let made = strands(&Image::new(size, TextureDimension::D2, file.into_raw(), TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD)).unwrap();
        let data = made.data.unwrap();
        // They are painted in the last eighth of the lower half.
        let share = |start: usize, w: usize, h: usize| {
            let dots = (h / 2..h).flat_map(|y| (w * 7 / 8..w).map(move |x| start + (y * w + x) * 4 + 3));
            dots.filter(|i| data[*i] > 127).count() as f32 / (w / 8 * (h / 2)) as f32
        };
        let first = share(0, wide, high);
        assert!(first > 0.05);
        let mut start = 0;
        for level in 1..6 {
            start += (wide >> (level - 1)) * (high >> (level - 1)) * 4;
            assert!(share(start, wide >> level, high >> level) > first * 0.9);
        }
    }

    #[test]
    fn palms_and_nails_stay_pale_on_dark_skin() {
        let size = Extent3d { width: 8, height: 8, depth_or_array_layers: 1 };
        let of = |l: [u8; 4], tone: Vec3| {
            let layers = Image::new_fill(size, TextureDimension::D2, &l, TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD);
            let high = Image::new_fill(size, TextureDimension::D2, &[128], TextureFormat::R8Unorm, RenderAssetUsages::MAIN_WORLD);
            let [skin, relief] = hand(&layers, &high, tone).unwrap();
            assert!(relief.data.unwrap().iter().all(|v| *v == 128));
            skin.data.unwrap()[..3].iter().map(|v| *v as i32).sum::<i32>()
        };
        let (dark, fair) = (Vec3::new(0.10, 0.05, 0.035), Vec3::new(0.40, 0.26, 0.19));
        assert!(of([0, 0, 0, 255], dark) > of([0; 4], dark) + 60 && of([0, 0, 255, 0], dark) > of([0; 4], dark) + 60);
        assert!((of([0, 0, 0, 255], fair) - of([0; 4], fair)).abs() < 25 && of([0, 255, 0, 0], fair) < of([0; 4], fair));
    }

    #[test]
    fn the_hand_has_both_its_pictures() {
        let size = |l: &str| image::image_dimensions(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(l)).unwrap();
        assert_eq!(size(HAND[0]), size(HAND[1]));
    }

    #[test]
    fn moles_are_few_and_never_on_eyes_or_lips() {
        assert!(moles(0.0).is_empty());
        for i in 1..=100 {
            let all = moles(i as f32 / 100.0);
            assert!((1..=7).contains(&all.len()) && all.iter().all(|(at, _)| (0.3..0.7).contains(&at.x) && (0.3..0.73).contains(&at.y)));
        }
        assert_ne!(moles(0.20), moles(0.21));
    }

    #[test]
    fn years_bring_lines_and_take_them() {
        let with = |age: f32| Wish::of(&Person { face: [("age".to_string(), age)].into(), ..default() }).much[2];
        assert!(with(1.0) > with(0.3) && with(0.3) > with(0.0) && with(0.0) > with(-1.0) && with(1.0) <= 1.0);
    }
}
