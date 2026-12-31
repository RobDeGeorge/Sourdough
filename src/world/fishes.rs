//! The larger fish, after `reference/mackerel`, `pollack`, `wrasse` and `flounder`; the models are
//! `assets/things/sea_fish`, bent and lit by `fish.wesl` as the small ones are.
//!
//! Each has ways of its own. Mackerel never stand still: a school that circles in the upper water off the dock.
//! Pollack hang in the dim water below the headland, a few together. A wrasse lives by itself round one rock,
//! rows to and fro and looks into the cracks. A flounder lies on the sand, half in it, until one nearly treads on it.
//!
//! `Group` is only the movement and knows nothing of the game: `Water` is what it may ask.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::air::Air;
use super::day::Now;
use super::doze::{Doze, Eyes, Since, steps};
use super::origin::{Origin, Shifted};
use super::pseudo_rand;
use super::shoal::{Around, FishMaterial, Heart, SHOALS, Water};
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Further off than this nobody sees them, and they stand still.
const SEEN: f32 = 50.0;
/// How far round the rough place a good one is looked for.
const LOOKED: usize = 420;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ways {
    Pack,
    Rock,
    Sand,
}

struct Kind {
    file: &'static str,
    ways: Ways,
    /// Metres from nose to tail in the file, and how large they grow of that.
    long: f32,
    size: [f32; 2],
    /// Closer than this they are drawn with every fin.
    close: f32,
    /// How deep the water is where they live, and the least they put up with.
    liked: f32,
    least: f32,
    /// Metres a second: at their ease, and in fright.
    ease: f32,
    rush: f32,
    /// How far they see each other, and how far apart they keep.
    sees: f32,
    apart: f32,
    /// How far from home they go, and how high in the water: 0 the bed, 1 the surface.
    roam: f32,
    high: f32,
    /// How much of themselves they put into swimming: a wrasse rows with its fins.
    sway: f32,
}

const MACKEREL: Kind = Kind { file: "mackerel", ways: Ways::Pack, long: 0.34, size: [0.85, 1.1], close: 5.0, liked: 3.2, least: 1.2, ease: 0.85, rush: 3.2, sees: 1.9, apart: 0.42, roam: 6.0, high: 0.62, sway: 0.9 };
const POLLACK: Kind = Kind { file: "pollack", ways: Ways::Pack, long: 0.60, size: [0.85, 1.15], close: 8.0, liked: 4.0, least: 1.4, ease: 0.28, rush: 2.4, sees: 4.0, apart: 1.1, roam: 3.0, high: 0.45, sway: 0.8 };
const WRASSE: Kind = Kind { file: "wrasse", ways: Ways::Rock, long: 0.40, size: [0.6, 1.1], close: 5.0, liked: 1.9, least: 0.9, ease: 0.30, rush: 1.7, sees: 1.0, apart: 0.5, roam: 2.2, high: 0.3, sway: 0.4 };
const FLOUNDER: Kind = Kind { file: "flounder", ways: Ways::Sand, long: 0.30, size: [0.7, 1.1], close: 5.0, liked: 1.3, least: 0.6, ease: 0.25, rush: 1.5, sees: 1.0, apart: 0.5, roam: 9.0, high: 0.0, sway: 1.5 };

/// Of which kind, roughly where (x and z), and how many.
pub struct Lives(&'static Kind, Vec2, usize);

const fn lives(kind: &'static Kind, x: f32, z: f32, many: usize) -> Lives {
    Lives(kind, Vec2::new(x, z), many)
}

pub const GROUPS: [Lives; 13] = [
    lives(&MACKEREL, -4.0, -31.0, 24),
    lives(&POLLACK, -150.0, -80.0, 5),
    lives(&WRASSE, 12.0, -16.0, 1),
    lives(&FLOUNDER, 150.0, 124.0, 1),
    lives(&FLOUNDER, -9.0, -19.0, 1),
    lives(&WRASSE, -17.0, -13.0, 2),
    lives(&WRASSE, -112.0, -68.0, 2),
    lives(&WRASSE, -168.0, -66.0, 1),
    lives(&FLOUNDER, 172.0, 128.0, 1),
    lives(&FLOUNDER, 140.0, 152.0, 1),
    lives(&FLOUNDER, 24.0, 232.0, 1),
    lives(&FLOUNDER, 36.0, 226.0, 1),
    lives(&FLOUNDER, 88.0, 38.0, 1),
];

#[derive(Clone, Copy)]
struct Fish {
    at: Vec3,
    vel: Vec3,
    facing: Vec3,
    /// Up from the ground it lies on.
    up: Vec3,
    fright: f32,
    beat: f32,
    effort: f32,
    curl: f32,
    lean: f32,
    round: Vec3,
    hold: f32,
    /// Where a wrasse or a flounder is bound, and seconds until it wants to go elsewhere.
    goal: Vec3,
    wait: f32,
    going: bool,
    /// How often it has chosen, so that every choice is another.
    chosen: u32,
    /// The same for life.
    own: [f32; 3],
}

struct Group {
    kind: &'static Kind,
    fish: Vec<Fish>,
    home: Vec2,
    t: f32,
    turn: usize,
    seed: u32,
}

impl Group {
    fn new(kind: &'static Kind, many: usize, home: Vec2, water: &impl Water, seed: u32) -> Option<Self> {
        let (bed, top) = water.at(home)?;
        let fish = (0..many as u32)
            .map(|i| {
                let r = |k: u32| pseudo_rand(seed.wrapping_add(i * 13 + k));
                let off = Vec2::new(r(0) - 0.5, r(1) - 0.5) * kind.apart * (many as f32).sqrt() * 1.6;
                let facing = Vec2::from_angle(if kind.ways == Ways::Pack { r_of(seed) * TAU } else { r(2) * TAU }).extend(0.0).xzy();
                let at = (home + off).extend(bed.lerp(top, kind.high.max(0.02)) + (r(3) - 0.5) * kind.apart).xzy();
                Fish { at, vel: facing * kind.ease, facing, up: Vec3::Y, fright: 0.0, beat: r(4), effort: 0.0, curl: 0.0, lean: 0.0, round: Vec3::ZERO, hold: 0.0, goal: at, wait: 4.0 * r(5), going: false, chosen: 0, own: [r(6), r(7), r(8)] }
            })
            .collect();
        let mut group = Self { kind, fish, home, t: r_of(seed ^ 0x5EA) * 300.0, turn: 0, seed };
        if kind.ways == Ways::Sand {
            group.fish.iter_mut().for_each(|f| lie_down(f, water));
        }
        Some(group)
    }

    fn shift(&mut self, by: Vec3) {
        self.home -= by.xz();
        for f in &mut self.fish {
            f.at -= by;
            f.goal -= by;
        }
    }

    /// `threat` is whoever is in the water, and how fast.
    fn swim(&mut self, water: &impl Water, threat: Option<(Vec3, f32)>, dt: f32) {
        self.t += dt;
        self.turn += 1;
        let before = self.fish.clone();
        for i in 0..self.fish.len() {
            let mut f = self.fish[i];
            // A flounder in flight goes all the way.
            if !(self.kind.ways == Ways::Sand && f.going) {
                f.fright = (f.fright - dt / 2.5).max(0.0);
            }
            match self.kind.ways {
                Ways::Pack => self.follow(&mut f, i, &before, water, threat, dt),
                Ways::Rock => self.potter(&mut f, i, water, threat, dt),
                Ways::Sand => self.lie(&mut f, i, water, threat, dt),
            }
            self.fish[i] = f;
        }
    }

    /// Where a pack as a whole is bound: about its home, never twice the same way.
    fn bound(&self) -> Vec2 {
        let t = self.t * self.kind.ease;
        self.home + Vec2::new((t * 0.13).sin() + 0.5 * (t * 0.29 + 1.0).sin(), (t * 0.10 + 2.0).sin() + 0.5 * (t * 0.24).sin()) * (self.kind.roam / 1.5)
    }

    /// Among its own: neither alone nor in anybody's way, and as fast as they.
    fn follow(&self, f: &mut Fish, i: usize, before: &[Fish], water: &impl Water, threat: Option<(Vec3, f32)>, dt: f32) {
        let k = self.kind;
        let (mut apart, mut along, mut heart, mut near) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0);
        for (j, o) in before.iter().enumerate() {
            let off = o.at - f.at;
            let far = off.length().max(0.01);
            if i == j || far > k.sees {
                continue;
            }
            let w = (0.35 + 0.65 * (off.dot(f.facing) / far * 0.5 + 0.5)) * (1.0 - far / k.sees);
            along += o.vel * w;
            heart += o.at * w;
            near += w;
            apart -= off / far * ((k.apart - far) / k.apart).max(0.0);
            if far < k.apart * 2.5 {
                f.fright = f.fright.max(o.fright - 0.15);
            }
        }
        let mut want = Vec3::ZERO;
        if near > 0.0 {
            want += (along / near - f.vel) * 1.4 + (heart / near - f.at) * 0.7;
        }
        want += apart * 4.0;
        if let Some((off, much)) = afraid(f, threat, 2.2) {
            f.fright = f.fright.max(much);
            let side = off.with_y(0.0).normalize_or(f.facing);
            let past = f.facing - side * f.facing.dot(side);
            want += (off * 8.0 + past * 4.0) * much;
        }
        let to = self.bound() - f.at.xz();
        want += (to.normalize_or_zero() * ((to.length() - 0.3 * k.roam) / k.roam).clamp(0.0, 1.0) * 1.1 * k.ease.max(0.5)).extend(0.0).xzy();
        self.keep_off(f, i, water, &mut want);
        self.go(f, water, want, k.ease * (0.88 + 0.24 * f.own[1]), dt);
    }

    /// From one crack in the rock to the next, with a long look into each.
    fn potter(&self, f: &mut Fish, i: usize, water: &impl Water, threat: Option<(Vec3, f32)>, dt: f32) {
        let k = self.kind;
        f.wait -= dt;
        if let Some((off, much)) = afraid(f, threat, 1.7) {
            if f.fright < 0.3 {
                f.goal = f.at + off.with_y(0.0).normalize_or(f.facing) * 2.5;
                f.goal.y = f.at.y - 0.3;
                (f.wait, f.going) = (3.0, true);
            }
            f.fright = f.fright.max(much);
        } else if f.wait < 0.0 {
            let r = self.choice(f, i);
            f.going = !f.going;
            if f.going {
                let p = self.home + Vec2::from_angle(r(0) * TAU) * k.roam * r(1).sqrt();
                if let Some((bed, top)) = water.at(p).filter(|(bed, top)| top - bed > k.least * 0.7) {
                    f.goal = p.extend(bed + (0.22 + 0.55 * r(2)).min((top - bed) * 0.6)).xzy();
                }
                f.wait = 6.0;
            } else {
                f.wait = 2.0 + 7.0 * r(3);
            }
        }
        let to = f.goal - f.at;
        if f.going && to.length() < 0.25 && f.fright < 0.1 {
            f.wait = f.wait.min(0.0);
        }
        // Hanging in one place it still gives way to the swell a little.
        let rock = Vec3::new((self.t * 0.9 + f.own[0] * TAU).sin(), 0.35 * (self.t * 0.6).sin(), (self.t * 0.7).cos()) * 0.05;
        let ease = k.ease * (0.8 + 0.4 * f.own[1]);
        let speed = if f.going { (to.length() * 1.2).min(ease) } else { 0.0 };
        let speed = speed.lerp(k.rush, f.fright);
        let mut want = (to.normalize_or(f.facing) * speed + rock - f.vel) * 3.0;
        self.keep_off(f, i, water, &mut want);
        self.go(f, water, want, 0.0, dt);
        if !f.going && f.fright < 0.1 {
            // Nose down, at whatever sits in the crack.
            let look = Vec3::new(f.facing.x, -0.35, f.facing.z).normalize_or(f.facing);
            f.facing = f.facing.lerp(look, 1.0 - (-dt * 1.2).exp()).normalize_or(f.facing);
        }
    }

    /// Still, and then a few metres off low over the sand, and still again.
    fn lie(&self, f: &mut Fish, i: usize, water: &impl Water, threat: Option<(Vec3, f32)>, dt: f32) {
        let k = self.kind;
        if !f.going {
            f.wait -= dt;
            f.effort *= (-dt * 5.0).exp();
            f.vel = Vec3::ZERO;
            let scared = afraid(f, threat, 1.25);
            if scared.is_none() && f.wait > 0.0 {
                return;
            }
            let r = self.choice(f, i);
            let (way, far) = match scared {
                Some((off, _)) => (off.xz().normalize_or(f.facing.xz()), 3.5 + 2.5 * r(0)),
                None => (Vec2::from_angle(r(1) * TAU), 0.6 + 1.2 * r(0)),
            };
            // Any way that is not up the beach nor too far from home, the straightest first.
            let goal = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4].iter().map(|a| f.at.xz() + Vec2::from_angle(a + 0.5 * (r(2) - 0.5)).rotate(way) * far).find(|p| {
                p.distance(self.home) < k.roam && water.at(*p).is_some_and(|(bed, top)| top - bed > k.least)
            });
            f.wait = 50.0 + 140.0 * r(3);
            let Some(goal) = goal else { return };
            f.goal = goal.extend(f.at.y).xzy();
            f.going = true;
            f.fright = if scared.is_some() { 1.0 } else { 0.0 };
        }
        let to = f.goal.xz() - f.at.xz();
        let speed = k.ease.lerp(k.rush, f.fright).min(0.12 + to.length() * 1.6);
        let mut want = to.normalize_or(f.facing.xz()).extend(0.0).xzy() * speed;
        if to.length() < 0.08 {
            lie_down(f, water);
            return;
        }
        let Some((bed, normal)) = ground(f.at, water) else {
            f.going = false;
            return;
        };
        let over = 0.03 + 0.12 * (to.length() * 0.8).min(1.0);
        want.y = (bed + over - f.at.y) * 5.0;
        f.vel = f.vel.lerp(want, 1.0 - (-dt * 6.0).exp());
        f.at += f.vel * dt;
        f.at.y = f.at.y.max(bed + 0.01);
        f.up = f.up.lerp(normal, 1.0 - (-dt * 6.0).exp()).normalize_or(Vec3::Y);
        let old = f.facing;
        f.facing = old.lerp(f.vel.normalize_or(old), 1.0 - (-dt * 9.0).exp()).normalize_or(old);
        f.effort += ((0.5 + 0.6 * f.vel.length()).min(1.3) * k.sway - f.effort) * (1.0 - (-dt * 8.0).exp());
        f.beat = (f.beat + dt * (1.2 + 1.6 * f.vel.length())).fract();
    }

    /// Four numbers from 0 to 1 that are others each time.
    fn choice(&self, f: &mut Fish, i: usize) -> impl Fn(u32) -> f32 + use<> {
        f.chosen = f.chosen.wrapping_add(1);
        let seed = self.seed.wrapping_add(i as u32 * 7919).wrapping_add(f.chosen.wrapping_mul(104_729));
        move |k| pseudo_rand(seed.wrapping_add(k))
    }

    /// Off the bed, off the surface, off the shore and off what is solid.
    fn keep_off(&self, f: &mut Fish, i: usize, water: &impl Water, want: &mut Vec3) {
        let k = self.kind;
        let ahead = f.at + f.vel * 0.7 + f.facing * k.long * 0.6;
        match water.at(ahead.xz()).filter(|(bed, top)| top - bed > k.least * 0.7) {
            Some((bed, top)) => {
                let room = top - bed;
                if k.ways == Ways::Pack {
                    want.y += (bed + room * (k.high + 0.22 * (f.own[2] - 0.5)) - f.at.y) * 0.5;
                }
                let margin = (room * 0.3).min(k.long);
                want.y += (((bed + margin - ahead.y) / margin).max(0.0) - ((ahead.y - top + margin) / margin).max(0.0)) * 5.0;
            }
            None => *want += ((self.home - f.at.xz()).normalize_or_zero() * 5.0).extend(0.0).xzy(),
        }
        // They take turns at looking for posts and stones.
        if (i + self.turn).is_multiple_of(6) {
            let way = f.vel.normalize_or(f.facing);
            let most = k.long + f.vel.length() * 0.6;
            if let Some((far, faces)) = water.ahead(f.at, way, most) {
                f.round = (faces + (way - faces * way.dot(faces)) * 0.8).normalize_or(faces) * (1.0 - far / most).max(0.35);
                f.hold = 0.35;
            }
        }
        if f.hold > 0.0 {
            f.hold -= 1.0 / 60.0;
            *want += f.round * 5.0;
        }
    }

    /// One step: `cruise` is what it always keeps up, 0 for one that may hang still.
    fn go(&self, f: &mut Fish, water: &impl Water, mut want: Vec3, cruise: f32, dt: f32) {
        let k = self.kind;
        if cruise > 0.0 {
            want += f.vel.normalize_or(f.facing) * (cruise.lerp(k.rush, f.fright) - f.vel.length()) * 2.0;
        }
        let mut vel = f.vel + want.clamp_length_max(1.5 + 4.0 * cruise + 14.0 * f.fright) * dt;
        vel.y *= 1.0 - 1.5 * dt;
        f.vel = vel.clamp_length_max(k.rush * 1.1);
        f.at += f.vel * dt;
        if let Some((bed, top)) = water.at(f.at.xz()) && top - bed > 0.4 {
            f.at.y = f.at.y.clamp(bed + 0.14 * k.long + 0.03, top - 0.3 * k.long);
        }
        // The nose follows, but not for the little drift of one that hangs still.
        let old = f.facing;
        let speed = f.vel.length();
        let aim = Vec3::new(f.vel.x, f.vel.y * 0.6, f.vel.z).normalize_or(old);
        let turns = (4.0 + 9.0 * f.fright) * ((speed - 0.06) / 0.12).clamp(0.0, 1.0);
        f.facing = old.lerp(aim, 1.0 - (-dt * turns).exp()).normalize_or(old);
        let turned = old.xz().perp_dot(f.facing.xz()) / dt.max(1e-4);
        let ease = 1.0 - (-dt * 6.0).exp();
        f.curl += ((turned * 0.30).clamp(-1.0, 1.0) - f.curl) * ease;
        f.lean += ((turned * 0.22).clamp(-0.6, 0.6) - f.lean) * ease;
        let hard = (0.35 + 0.55 * speed / k.ease.max(0.3)).min(1.7) * k.sway;
        f.effort += (hard - f.effort) * (1.0 - (-dt * 5.0).exp());
        // The larger the fish the slower it beats.
        f.beat = (f.beat + dt * (0.5 + 0.9 * speed / k.long).min(6.0)).fract();
    }
}

fn r_of(seed: u32) -> f32 {
    pseudo_rand(seed ^ 0x3C1)
}

/// Away from whoever comes too near, and how much of a fright it is. Somebody who hangs still is let much closer.
fn afraid(f: &Fish, threat: Option<(Vec3, f32)>, room: f32) -> Option<(Vec3, f32)> {
    let (who, fast) = threat?;
    let off = f.at - who;
    let room = room * (0.6 + 0.4 * (fast / 1.5).min(1.0));
    let far = off.length().max(0.05);
    (far < room).then(|| (off / far, (1.5 * (1.0 - far / room)).clamp(0.1, 1.0)))
}

/// The sand under it as it can be stepped on, which is what is drawn, and which way that faces.
fn ground(at: Vec3, water: &impl Water) -> Option<(f32, Vec3)> {
    let (bed, _) = water.at(at.xz())?;
    let from = Vec3::new(at.x, bed.max(at.y) + 0.4, at.z);
    Some(water.ahead(from, Vec3::NEG_Y, 1.2).filter(|(_, up)| up.y > 0.5).map_or((bed, Vec3::Y), |(far, up)| (from.y - far, up)))
}

fn lie_down(f: &mut Fish, water: &impl Water) {
    if let Some((bed, up)) = ground(f.at, water) {
        f.at.y = bed + 0.001;
        f.up = up;
    }
    f.facing = (f.facing - f.up * f.facing.dot(f.up)).normalize_or(f.facing);
    (f.going, f.vel, f.fright) = (false, Vec3::ZERO, 0.0);
}

impl Fish {
    fn placed(&self, kind: &Kind) -> Transform {
        let size = Vec3::splat(kind.size[0].lerp(kind.size[1], self.own[0]));
        if kind.ways == Ways::Sand {
            // In the file it stands on edge, its two eyes at +x: that side comes up.
            let up = self.up;
            let back = -(self.facing - up * self.facing.dot(up)).normalize_or(up.any_orthonormal_vector());
            return Transform { translation: self.at, rotation: Quat::from_mat3(&Mat3::from_cols(up, back.cross(up), back)), scale: size };
        }
        Transform::from_translation(self.at).looking_to(self.facing, Vec3::Y).with_scale(size) * Transform::from_rotation(Quat::from_rotation_z(-self.lean))
    }

    /// As in `shoal.rs`: `fish.wesl` takes it apart.
    fn tag(&self) -> u32 {
        let bits = |v: f32, many: u32| (v.clamp(0.0, 1.0) * ((1 << many) - 1) as f32).round() as u32;
        bits(self.beat, 10) | bits(self.effort / 2.0, 6) << 10 | bits(self.curl * 0.5 + 0.5, 8) << 16 | bits(self.own[1], 8) << 24
    }
}

/// The best place near where they ought to live: about as deep as they like it, deep all round, and for one that
/// lives by a rock, with something solid close by.
fn settle(rough: Vec2, kind: &Kind, water: &impl Water) -> Option<Vec2> {
    let deep = |p: Vec2| water.at(p).map_or(0.0, |(bed, top)| top - bed);
    let round = if kind.ways == Ways::Pack { 3.0 } else { 1.2 };
    let ways = |i: i32| Vec2::from_angle(i as f32 * PI / 4.0);
    let mut good: Vec<(f32, Vec2)> = (0..LOOKED)
        .map(|i| rough + Vec2::from_angle(i as f32 * 2.399_963) * (i as f32).sqrt())
        .filter(|p| (0..8).all(|i| deep(p + ways(i) * round) >= kind.least))
        .map(|p| ((deep(p) - kind.liked).abs() + p.distance(rough) * 0.10, p))
        .collect();
    good.sort_by(|a, b| a.0.total_cmp(&b.0));
    if kind.ways == Ways::Rock {
        for (worth, p) in good.iter_mut().take(90) {
            let Some((bed, _)) = water.at(*p) else { continue };
            let from = p.extend(bed + 0.5).xzy();
            let stones = (0..8).filter(|i| water.ahead(from, ways(*i).extend(0.0).xzy(), 1.8).is_some_and(|(far, faces)| far > 0.3 && faces.y < 0.8)).count();
            *worth -= 0.6 * stones.min(4) as f32;
        }
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    good.first().map(|(_, p)| *p)
}

pub struct FishesPlugin;

impl Plugin for FishesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Fishes>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, (live, light).chain().run_if(resource_exists::<Fishes>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing)).and_then(awake)));
    }
}

/// A kind as it is drawn: close by, far off, and its skin.
struct Look {
    file: &'static str,
    shapes: [Handle<Mesh>; 2],
    paint: Handle<FishMaterial>,
}

#[derive(Resource)]
struct Fishes {
    looks: Vec<Look>,
    /// A home that turned out too shallow stays empty.
    groups: [Option<Group>; GROUPS.len()],
    settled: [bool; GROUPS.len()],
    before: Option<Vec3>,
}

/// Which fish of which group.
#[derive(Component)]
struct OfGroup(usize, usize);

/// They doze while nobody can see any of them. A place that is still to be found counts as if they were there.
fn awake(fishes: Res<Fishes>, sea: Sea, origin: Res<Origin>, eyes: Eyes, mut doze: Doze) -> bool {
    let level = sea.level().unwrap_or(0.0);
    let near = fishes.groups.iter().zip(&GROUPS).zip(fishes.settled).any(|((group, Lives(kind, rough, _)), settled)| {
        let home = match group {
            Some(group) => group.home,
            None if settled => return false,
            None => rough - origin.patterns(),
        };
        eyes.may_see(home.extend(level - 2.0).xzy(), kind.roam + 5.0, SEEN + 10.0)
    });
    doze.over(near, 0.12)
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>, mut paints: ResMut<Assets<FishMaterial>>) {
    if area.id != "island_cove" || area.def.water_level_y.is_none() || !switches.on("big_fish") {
        return;
    }
    let looks = [&MACKEREL, &POLLACK, &WRASSE, &FLOUNDER]
        .map(|kind| {
            let file = format!("things/sea_fish/{}.glb", kind.file);
            let shape = |mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(file.clone()));
            let picture = |n| assets.load(GltfAssetLabel::Texture(n).from_asset(file.clone()));
            let sea = Vec4::new(0.0, kind.long, f32::from(u8::from(kind.ways == Ways::Sand)), 0.0);
            Look { file: kind.file, shapes: [shape(1), shape(0)], paint: paints.add(FishMaterial { sea, skin: picture(0), silver: picture(1), air: Air::of(&area) }) }
        })
        .into();
    commands.insert_resource(Fishes { looks, groups: [const { None }; GROUPS.len()], settled: [false; GROUPS.len()], before: None });
}

#[allow(clippy::too_many_arguments)]
fn live(
    mut commands: Commands,
    mut fishes: ResMut<Fishes>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, mut slept): (Res<Time>, Local<Since>),
    eye: Single<&Transform, With<PlayerCamera>>,
    mut shifts: MessageReader<Shifted>,
    mut heart: ResMut<Heart>,
    mut fish: Query<(&OfGroup, &mut Transform, &mut MeshTag, &mut Mesh3d, &mut Visibility), Without<PlayerCamera>>,
) {
    let (Some(level), Some(middle)) = (sea.level(), area.def.water_level_y) else { return };
    let fishes = &mut *fishes;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    fishes.groups.iter_mut().flatten().for_each(|g| g.shift(moved));
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let water = Around { level, middle, surf: &surf, land, off: origin.patterns(), space: &space };
    let who = eye.translation;
    // Looked for when somebody comes near: only then are the stones there that a ray can meet.
    let next = (0..GROUPS.len()).find(|n| !fishes.settled[*n] && (GROUPS[*n].1 - water.off).distance(who.xz()) < SEEN + 15.0 && water.known(GROUPS[*n].1));
    if let Some(n) = next {
        fishes.settled[n] = true;
        let Lives(kind, rough, many) = &GROUPS[n];
        let at_mean = Around { level: middle, ..water };
        let group = settle(rough - water.off, kind, &at_mean).and_then(|home| Group::new(kind, *many, home, &water, 501 + n as u32 * 877));
        match &group {
            Some(g) => info!("fishes: {} {} live near {:.1}", many, kind.file, g.home + water.off),
            None => warn!("fishes: no place for a {} near {rough}", kind.file),
        }
        let Some(look) = fishes.looks.iter().find(|l| l.file == kind.file) else { return };
        for (i, f) in group.iter().flat_map(|g| g.fish.iter().enumerate()) {
            commands.spawn(((InArea, Layer::Animals), OfGroup(n, i), NotShadowCaster, NoFrustumCulling, Mesh3d(look.shapes[1].clone()), MeshMaterial3d(look.paint.clone()), MeshTag::new(f.tag()), f.placed(kind), Visibility::Hidden));
        }
        fishes.groups[n] = group;
        return;
    }
    let since = slept.last(&time);
    let (many, dt) = steps(since);
    // Who has just been put here from elsewhere did not swim here.
    let fast = fishes.before.map_or(0.0, |b| (who + moved - b).length() / since.max(1e-3));
    let fast = if fast > 12.0 { 0.0 } else { fast };
    fishes.before = Some(who);
    // Wading counts too: legs are in the water, a metre and a half below the eyes.
    let threat = (who.y < level + 1.5 && water.at(who.xz()).is_some()).then(|| (who.with_y(who.y.min(level - 0.35)), fast));
    for (n, group) in fishes.groups.iter_mut().enumerate() {
        let Some(group) = group else { continue };
        if group.home.distance(who.xz()) < SEEN + group.kind.roam {
            // Whoever stands on the sand treads on a flounder with their feet.
            let threat = threat.map(|(at, fast)| if group.kind.ways == Ways::Sand { (at.with_y(at.y.min(who.y - 1.0)), fast) } else { (at, fast) });
            (0..many).for_each(|_| group.swim(&water, threat, dt));
        }
        if let Some(heart) = heart.0.get_mut(SHOALS + n) {
            *heart = group.fish.iter().map(|f| f.at).sum::<Vec3>() / group.fish.len() as f32;
        }
    }
    for (of, mut at, mut tag, mut shape, mut shown) in &mut fish {
        let Some(Some(group)) = fishes.groups.get(of.0) else { continue };
        let Some(look) = fishes.looks.iter().find(|l| l.file == group.kind.file) else { continue };
        let f = &group.fish[of.1];
        let far = f.at.distance(who);
        shown.set_if_neq(if far < SEEN { Visibility::Inherited } else { Visibility::Hidden });
        if far > SEEN {
            continue;
        }
        at.set_if_neq(f.placed(group.kind));
        if tag.value != f.tag() {
            tag.value = f.tag();
        }
        // A little slack, or one at the edge would flicker between the two.
        let close = shape.0 == look.shapes[0];
        let wanted = far < group.kind.close + if close { 0.6 } else { 0.0 };
        if wanted != close {
            shape.0 = look.shapes[usize::from(!wanted)].clone();
        }
    }
}

fn light(fishes: Res<Fishes>, area: Res<CurrentArea>, now: Option<Res<Now>>, sea: Sea, origin: Res<Origin>, mut paints: ResMut<Assets<FishMaterial>>, mut last: Local<f32>, fresh: Query<(), Added<OfGroup>>) {
    let (Some(now), Some(level)) = (now, sea.level()) else { return };
    if !now.is_changed() && !origin.is_changed() && fresh.is_empty() && (level - *last).abs() < 0.003 {
        return;
    }
    *last = level;
    let off = origin.patterns();
    for look in &fishes.looks {
        let Some(mut paint) = paints.get_mut(&look.paint) else { continue };
        paint.air = Air::at(&area, &now);
        (paint.air.origin.x, paint.air.origin.z) = (off.x, off.y);
        paint.sea.x = level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bay that slopes off to the west, flat from there, with one stone in it.
    struct Bay;

    const STONE: Vec2 = Vec2::new(2.0, -18.0);

    impl Water for Bay {
        fn at(&self, p: Vec2) -> Option<(f32, f32)> {
            let bed = (0.15 * (p.y + 4.0)).clamp(-4.0, 1.0);
            (bed < 0.0).then_some((bed, 0.0))
        }

        fn ahead(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, Vec3)> {
            (1..40).map(|i| i as f32 / 40.0 * most).find_map(|s| {
                let p = from + way * s;
                let off = p.xz() - STONE;
                if off.length() < 0.5 && p.y < -1.0 {
                    return Some((s, off.normalize_or(Vec2::X).extend(0.0).xzy()));
                }
                self.at(p.xz()).filter(|(bed, _)| p.y < *bed).map(|_| (s, Vec3::Y))
            })
        }
    }

    fn some(kind: &'static Kind, many: usize) -> Group {
        let home = settle(Vec2::new(0.0, -17.0), kind, &Bay).unwrap();
        Group::new(kind, many, home, &Bay, 9).unwrap()
    }

    #[test]
    fn all_of_them_stay_in_the_water_near_their_home() {
        for (kind, many) in [(&MACKEREL, 24), (&POLLACK, 5), (&WRASSE, 2), (&FLOUNDER, 1)] {
            for dt in [1.0 / 60.0, 0.05] {
                let mut g = some(kind, many);
                for step in 0..(200.0 / dt) as usize {
                    // Somebody swims through them now and then.
                    let who = (step % 1500 > 1300).then(|| (g.fish[0].at + Vec3::new(0.7, 0.1, 0.4), 1.2));
                    g.swim(&Bay, who, dt);
                    for f in &g.fish {
                        let (bed, top) = Bay.at(f.at.xz()).unwrap_or_else(|| panic!("a {} is on the beach", kind.file));
                        // The ray here finds the bed to three centimetres.
                        assert!(f.at.is_finite() && f.facing.is_normalized() && f.at.y >= bed - 0.035 && f.at.y < top, "{} {} at {step}, bed {bed}", kind.file, f.at);
                        assert!(f.placed(kind).rotation.is_normalized());
                    }
                }
                let far = g.fish.iter().map(|f| f.at.xz().distance(g.home)).fold(0.0, f32::max);
                assert!(far < kind.roam + 9.0, "a {} is {far:.1} m from home", kind.file);
            }
        }
    }

    #[test]
    fn mackerel_never_stand_still_and_keep_together() {
        let mut g = some(&MACKEREL, 24);
        let mut slowest = f32::MAX;
        for step in 0..60 * 120 {
            g.swim(&Bay, None, 1.0 / 60.0);
            if step > 600 {
                slowest = g.fish.iter().map(|f| f.vel.length()).fold(slowest, f32::min);
            }
        }
        assert!(slowest > 0.2, "one went at {slowest:.2} m/s");
        let middle = g.fish.iter().map(|f| f.at).sum::<Vec3>() / 24.0;
        let mut far: Vec<f32> = g.fish.iter().map(|f| f.at.distance(middle)).collect();
        far.sort_by(f32::total_cmp);
        assert!((0.4..4.0).contains(&far[20]), "most are within {:.1} m", far[20]);
    }

    #[test]
    fn a_flounder_lies_still_until_it_is_nearly_trodden_on() {
        let mut g = some(&FLOUNDER, 1);
        g.fish[0].wait = 99.0;
        let was = g.fish[0].at;
        (0..600).for_each(|_| g.swim(&Bay, Some((was + Vec3::new(3.0, 0.3, 0.0), 1.0)), 1.0 / 60.0));
        assert_eq!(g.fish[0].at, was);
        // Its eyes look up, and its nose along the sand.
        let placed = g.fish[0].placed(&FLOUNDER);
        assert!((placed.rotation * Vec3::X).distance(g.fish[0].up) < 1e-3 && (placed.rotation * Vec3::NEG_Z).distance(g.fish[0].facing) < 1e-3);
        let who = was + Vec3::new(0.4, 0.2, 0.0);
        (0..60 * 12).for_each(|_| g.swim(&Bay, Some((who, 1.0)), 1.0 / 60.0));
        assert!(g.fish[0].at.distance(was) > 2.0 && !g.fish[0].going, "it went {:.1} m", g.fish[0].at.distance(was));
        assert!((g.fish[0].at.y - Bay.at(g.fish[0].at.xz()).unwrap().0).abs() < 0.05);
    }

    #[test]
    fn a_wrasse_lives_by_a_stone() {
        let g = some(&WRASSE, 1);
        assert!(g.home.distance(STONE) < 2.6, "{} is no rock", g.home);
    }

    #[test]
    fn every_kind_has_its_file_as_long_as_is_said_here() {
        for Lives(kind, ..) in &GROUPS {
            let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/sea_fish/{}.glb", kind.file))).unwrap();
            let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
            let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
            assert!(said["meshes"][1]["name"].as_str().unwrap().ends_with("_Near"));
            let at = &said["accessors"][said["meshes"][1]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let size = at["max"][2].as_f64().unwrap() - at["min"][2].as_f64().unwrap();
            assert!((size as f32 - kind.long).abs() < 0.02, "{} {size}", kind.file);
        }
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(begin).initialize(&mut world);
        _ = IntoSystem::into_system(live).initialize(&mut world);
        _ = IntoSystem::into_system(light).initialize(&mut world);
    }
}
