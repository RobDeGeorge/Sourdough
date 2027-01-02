//! The ring of spells (the owner's note 177, after the owner's own carousels): while the right button is held the signs lift off the
//! pages of the spell book as seals, grow into a ring that floats over it, and the mouse or its wheel turns that. Let go, and the one in
//! front flies into the palm, the others sink back. A tap goes on by one. Switch `spell_wheel`; what it picks from is in `spells.rs`.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::shots::Faces;

/// Seconds: to open or to close, and to glide to the next.
const OPENS: f32 = 0.30;
const GLIDES: f32 = 0.32;
/// Down for less than this, and not moved, it was a tap.
const TAP: f32 = 0.18;
/// The hand rests when it has not moved for so long.
const RESTS: f32 = 0.09;
/// Pixels of the mouse from one to the next, and how many move the ring at all.
pub(super) const PIXELS: f32 = 170.0;
const MEANT: f32 = 6.0;
/// How long sparks and dust fly after it has opened.
const DUST: f32 = 1.1;
pub(super) const MOTES: u32 = 16;

/// As the eye sees it, from the middle of the book: where the middle of the ring is, how wide that is, how much higher its back is than its
/// front, and how wide a seal in front.
const MIDDLE: Vec3 = Vec3::new(0.135, 0.275, -0.13);
const WIDE: f32 = 0.200;
const RISES: f32 = 0.085;
const SEAL: f32 = 0.145;

fn eased(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// How the ring stands and where it is going.
#[derive(Resource, Default)]
pub(super) struct Wheel {
    /// In spells: number i is in front when this is i.
    pos: f32,
    glides: Option<(f32, f32, f32)>,
    /// 0 shut, 1 open, and whether it opens.
    lin: f32,
    opens: bool,
    /// Seconds since the button went down, while it is; how far the mouse has gone since; how fast, in spells a second, and how long it rests.
    held: Option<f32>,
    moved: f32,
    speed: f32,
    rests: f32,
    was_down: bool,
    /// Which was in front last, and where it began.
    front: usize,
    began: f32,
    /// The one that flies into the hand while the ring shuts.
    pub chosen: Option<usize>,
    /// Seconds since it began to open.
    pub age: f32,
    /// How near a wall lets it be, 1 for all of its way.
    pub near: f32,
}

/// What the hand does to it in one picture.
#[derive(Clone, Copy, Default)]
pub(super) struct Asked {
    pub down: bool,
    pub pixels: f32,
    pub notches: f32,
    /// Pixels from one to the next.
    pub each: f32,
}

/// What came of it.
#[derive(Default, PartialEq, Debug)]
pub(super) struct Came {
    pub opened: bool,
    /// Another one is in front.
    pub passes: Option<usize>,
    pub chosen: Option<usize>,
}

impl Wheel {
    /// How far it is open, and whether anything of it is to be seen.
    pub fn open(&self) -> f32 {
        eased(self.lin)
    }

    pub fn seen(&self) -> bool {
        self.opens || self.lin > 0.0
    }

    /// While it is, the mouse turns the ring and not the view, and nothing is cast.
    pub fn busy(&self) -> bool {
        self.opens
    }

    /// The book is gone from the hand.
    pub fn shut(&mut self) {
        *self = Self { was_down: self.was_down, ..default() };
    }

    fn at_front(&self, of: usize) -> usize {
        (self.pos.round() as i32).rem_euclid(of.max(1) as i32) as usize
    }

    /// Where it will stand.
    fn goal(&self) -> f32 {
        self.glides.map_or(self.pos, |g| g.1).round()
    }

    fn glide(&mut self, to: f32) {
        self.glides = ((to - self.pos).abs() > 1e-3).then_some((self.pos, to, 0.0));
    }

    pub fn step(&mut self, asked: Asked, page: usize, of: usize, dt: f32) -> Came {
        let mut came = Came::default();
        // Written down in every picture, also when it is let go: else the ring opened once and never again.
        let was_down = std::mem::replace(&mut self.was_down, asked.down);
        let pressed = asked.down && !was_down;
        if pressed && !self.opens {
            *self = Self { pos: page as f32, began: page as f32, front: page, opens: true, held: Some(0.0), was_down: true, lin: self.lin, near: self.near, ..default() };
            came.opened = true;
        } else if pressed && self.held.is_none() {
            // Tapped again while it still turns: one further from where it is going.
            (self.held, self.began, self.moved, self.rests) = (Some(0.0), self.goal(), 0.0, 0.0);
        }
        if let Some(held) = self.held.filter(|_| asked.down) {
            self.held = Some(held + dt);
            self.moved += asked.pixels.abs();
            if asked.pixels != 0.0 && self.moved > MEANT {
                // It follows the hand, as a real one would.
                let by = -asked.pixels / asked.each.max(1.0);
                (self.pos, self.glides, self.rests) = (self.pos + by, None, 0.0);
                self.speed = self.speed * 0.5 + by / dt.max(1e-3) * 0.5;
            } else {
                self.rests += dt;
                if self.rests > RESTS && self.glides.is_none() {
                    // A flick carries on a little, a hand that stopped first does not.
                    let carries = (std::mem::take(&mut self.speed) * 0.18).clamp(-2.0, 2.0);
                    self.glide((self.pos + carries).round());
                }
            }
            if asked.notches != 0.0 {
                let from = self.glides.map_or(self.pos, |g| g.1);
                (self.moved, self.speed) = (self.moved + MEANT, 0.0);
                self.glide(from.round() + asked.notches.round());
            }
        } else if let Some(held) = self.held.take() {
            if held < TAP && self.goal() == self.began {
                // Also of somebody who looks about while tapping.
                self.glide(self.began + 1.0);
            } else if self.glides.is_none() {
                let carries = if self.rests < RESTS { (self.speed * 0.18).clamp(-2.0, 2.0) } else { 0.0 };
                self.glide((self.pos + carries).round());
            }
        }
        if let Some((from, to, t)) = self.glides {
            let t = t + dt / GLIDES;
            self.pos = from + (to - from) * eased(t);
            self.glides = (t < 1.0).then_some((from, to, t));
        }
        if self.opens {
            let front = self.at_front(of);
            if front != std::mem::replace(&mut self.front, front) {
                came.passes = Some(front);
            }
            if self.held.is_none() && self.glides.is_none() {
                (self.opens, self.chosen, came.chosen) = (false, Some(front), Some(front));
            }
        }
        self.lin = (self.lin + if self.opens { dt } else { -dt } / OPENS).clamp(0.0, 1.0);
        self.age += dt;
        came
    }

    /// Where number `i` of so many is: along the ring from the front, the short way, radians; the more there are the further those beside
    /// the front one make way for it.
    fn along(&self, i: usize, of: usize) -> f32 {
        let n = of.max(1) as f32;
        let d = (i as f32 - self.pos).rem_euclid(n);
        let a = std::f32::consts::TAU * if d > n / 2.0 { d - n } else { d } / n;
        a + ((n - 5.0) / 7.0).clamp(0.0, 1.0) * 0.6 * a.sin()
    }

    /// Where and how large a seal is, for an eye that looks along -z at the book's middle, and how bright, 0 to 1. `page` is where the
    /// signs lie, `palm` where the chosen one goes.
    pub fn place(&self, i: usize, of: usize, page: Transform, palm: Vec3, size: f32) -> (Transform, f32) {
        let a = self.along(i, of);
        let front = (1.0 + a.cos()) / 2.0;
        // The carousel this is after goes down to 0.3; these are so much nearer to the eye that the ring would not be seen as one.
        let large = 0.48 + 0.52 * front * front;
        let floats = 0.004 * (self.age * 1.7 + i as f32 * 1.9).sin();
        let ring = Transform::from_translation(MIDDLE + Vec3::new(a.sin() * WIDE, RISES * (1.0 - 2.0 * front) + floats, a.cos() * WIDE) * size)
            .with_rotation(Quat::from_rotation_y(0.45 * a.sin()))
            .with_scale(Vec3::splat(SEAL * large * size));
        let k = self.open();
        // Out of the page they go up first and then apart.
        let flies = self.chosen == Some(i) && !self.opens;
        // As large as its sign on the page it would lie there as a dark disc as it comes and goes: that sign grows in its stead.
        let from = if flies { Transform::from_translation(palm) } else { page }.with_scale(Vec3::splat(0.02));
        let at = Transform {
            translation: from.translation.lerp(ring.translation, k) + Vec3::Y * 0.05 * (k * std::f32::consts::PI).sin(),
            rotation: from.rotation.slerp(ring.rotation, k),
            scale: Vec3::splat(from.scale.x + (ring.scale.x - from.scale.x) * k),
        };
        (at, (0.35 + 0.65 * front.powi(3)) * k.sqrt())
    }
}

/// So much nearer to the eye everything is, and as much smaller, that it looks the same and is not in the wall. `eye` in the same measure.
pub(super) fn nearer(at: Transform, eye: Vec3, near: f32) -> Transform {
    Transform { translation: eye + (at.translation - eye) * near, scale: at.scale * near, ..at }
}

/// How near it has to be if something stands so far before the eye.
pub(super) fn room(free: f32) -> f32 {
    ((free - 0.05) / (0.92 + WIDE)).clamp(0.30, 1.0)
}

/// Where a spark or a flake of paper is so long after the ring began to open, and how large; `page` and `to` as above.
fn mote(k: u32, age: f32, page: Vec3) -> Option<(Vec3, f32)> {
    let r = |n: u32| crate::world::pseudo_rand(k.wrapping_mul(7919).wrapping_add(n));
    let t = (age - 0.25 * r(0)) / (DUST * (0.55 + 0.45 * r(1)) - 0.25);
    if !(0.0..1.0).contains(&t) {
        return None;
    }
    let spark = is_spark(k);
    let out = Vec3::new(r(2) - 0.5, 0.0, r(3) - 0.5);
    let up = if spark { 0.34 * eased(t) } else { 0.16 * eased(t) - 0.07 * t * t };
    let sways = 0.012 * (age * (5.0 + 4.0 * r(4)) + 6.0 * r(5)).sin();
    let at = page + out * (0.10 + 0.22 * eased(t)) + Vec3::new(sways, up, 0.02);
    Some((at, if spark { 0.007 } else { 0.0045 } * (0.6 + 0.8 * r(6)) * (1.0 - t).min(t * 8.0)))
}

pub(super) fn is_spark(k: u32) -> bool {
    k % 2 == 0
}

/// The sign as a seal has it: its rim as it is, small marks inside that, and the sign itself stepping back behind what lives before it.
pub(super) fn sealed(mut sign: Image) -> Image {
    let wide = sign.width() as usize;
    for (i, dot) in sign.data.iter_mut().flat_map(|d| d.chunks_exact_mut(4)).enumerate() {
        let p = Vec2::new((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5) / wide as f32 * 2.0 - 1.0;
        let (out, round) = (p.length(), p.y.atan2(p.x) / std::f32::consts::TAU * 24.0);
        let steps_back = 0.12 + 0.88 * ((out - 0.74) / 0.06).clamp(0.0, 1.0);
        let mark = if (0.70..0.77).contains(&out) && (round - round.round()).abs() < 0.10 { 150.0 } else { 0.0 };
        for c in &mut dot[..3] {
            *c = (*c as f32 * steps_back).max(mark) as u8;
        }
        dot[3] = dot[3].max(mark as u8);
    }
    sign
}

/// What the ring hangs on: it stands where the book is, and looks where the eye does.
#[derive(Component)]
pub(super) struct Ring;
#[derive(Component)]
pub(super) struct Seal(pub usize);
/// Its sign, with how bright it was made and how much of that it shows now.
#[derive(Component)]
pub(super) struct Shines(pub usize, pub Handle<StandardMaterial>, pub LinearRgba, pub f32);
#[derive(Component)]
pub(super) struct Mote(pub u32);
/// What is drawn of a spell on its seal: hidden itself and not only its seal, for what moves it looks at that.
#[derive(Component, Clone, Copy)]
pub(super) struct Lives;

pub(super) fn motes(commands: &mut Commands, ring: Entity, sheet: &Handle<Mesh>, [spark, dust]: [Handle<StandardMaterial>; 2]) {
    for k in 0..MOTES {
        let paint = if is_spark(k) { spark.clone() } else { dust.clone() };
        commands.spawn((Mote(k), Name::new("Spell_Wheel_Mote"), Faces::Round, Mesh3d(sheet.clone()), MeshMaterial3d(paint), Transform::from_scale(Vec3::ZERO), Visibility::Hidden, NotShadowCaster, ChildOf(ring)));
    }
}

/// Everything at its place. `root` is the ring's own, `page` the sign's place in it, `palm` and `eye` too.
#[allow(clippy::type_complexity)]
pub(super) fn lay(
    wheel: &Wheel,
    of: usize,
    (page, palm, eye, size): (Transform, Vec3, Vec3, f32),
    looks: &mut Assets<StandardMaterial>,
    seals: &mut Query<(&Seal, &mut Transform, &mut Visibility), (Without<Ring>, Without<Mote>, Without<Lives>)>,
    signs: &mut Query<&mut Shines>,
    specks: &mut Query<(&Mote, &mut Transform, &mut Visibility), (Without<Ring>, Without<Seal>, Without<Lives>)>,
) {
    for (seal, mut at, mut seen) in seals {
        seen.set_if_neq(if seal.0 < of { Visibility::Inherited } else { Visibility::Hidden });
        *at = nearer(wheel.place(seal.0, of, page, palm, size).0, eye, wheel.near);
    }
    for mut sign in signs {
        let bright = wheel.place(sign.0, of, page, palm, size).1;
        if (bright - sign.3).abs() > 0.02 && let Some(mut paint) = looks.get_mut(&sign.1) {
            paint.emissive = sign.2 * bright;
            sign.3 = bright;
        }
    }
    for (one, mut at, mut seen) in specks {
        let now = mote(one.0, wheel.age, page.translation);
        seen.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((to, large)) = now {
            let to = nearer(Transform::from_translation(to).with_scale(Vec3::splat(large)), eye, wheel.near);
            (at.translation, at.scale) = (to.translation, to.scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const HAND: Asked = Asked { down: true, pixels: 0.0, notches: 0.0, each: PIXELS };

    /// So long with the same hand; what came of it, put together.
    fn goes(wheel: &mut Wheel, asked: Asked, seconds: f32, of: usize) -> (Option<usize>, Vec<usize>) {
        let (mut chosen, mut passed) = (None, vec![]);
        for _ in 0..(seconds / DT).round() as u32 {
            let came = wheel.step(asked, 0, of, DT);
            chosen = chosen.or(came.chosen);
            passed.extend(came.passes);
        }
        (chosen, passed)
    }

    #[test]
    fn a_tap_goes_on_by_one_and_is_over_before_the_next() {
        let mut wheel = Wheel::default();
        assert!(wheel.step(HAND, 3, 4, DT).opened);
        goes(&mut wheel, HAND, 0.08, 4);
        assert_eq!(goes(&mut wheel, Asked { down: false, ..HAND }, 0.68, 4), (Some(0), vec![0]), "round again after the last");
        assert!(!wheel.seen());
    }

    /// It opened once and never again, and the tests each had a new one: the film with three taps showed it.
    #[test]
    fn it_opens_again_and_again() {
        for between in [1.0, 0.15] {
            let (mut wheel, mut page, mut seen) = (Wheel::default(), 0, vec![]);
            for tap in 0..14 {
                for n in 0..((0.08 + if tap < 12 { between } else { 1.5 }) / DT) as u32 {
                    let came = wheel.step(Asked { down: n < 5 && tap < 12, ..HAND }, page, 4, DT);
                    seen.extend(came.passes);
                    page = came.chosen.unwrap_or(page);
                }
            }
            assert_eq!(seen, (1..=12).map(|n| n % 4).collect::<Vec<_>>(), "every {between} s");
            assert!(page == 0 && !wheel.seen());
        }
        let mut wheel = Wheel::default();
        for _ in 0..3 {
            assert!(goes(&mut wheel, HAND, 0.5, 4).0.is_none() && wheel.open() == 1.0);
            assert_eq!(goes(&mut wheel, Asked { down: false, ..HAND }, 1.0, 4).0, Some(0));
        }
    }

    #[test]
    fn held_it_stays_open_and_what_is_in_front_is_taken() {
        let mut wheel = Wheel::default();
        assert_eq!(goes(&mut wheel, HAND, 3.0, 4), (None, vec![]));
        assert_eq!(wheel.open(), 1.0);
        let drag = Asked { pixels: -PIXELS * DT, ..HAND };
        assert_eq!(goes(&mut wheel, drag, 1.9, 4), (None, vec![1, 2]));
        goes(&mut wheel, HAND, 0.6, 4);
        assert!((wheel.pos - 2.0).abs() < 1e-4, "it has caught at {}", wheel.pos);
        assert_eq!(goes(&mut wheel, Asked { down: false, ..HAND }, 0.05, 4).0, Some(2));
    }

    #[test]
    fn a_flick_carries_on_but_not_for_ever() {
        for (fast, far) in [(8.0, 1.0..=2.0), (200.0, 1.0..=3.0)] {
            let mut wheel = Wheel::default();
            goes(&mut wheel, HAND, 0.4, 12);
            let was = wheel.pos;
            goes(&mut wheel, Asked { pixels: -PIXELS * DT * fast, ..HAND }, 0.05, 12);
            let let_go = wheel.pos;
            goes(&mut wheel, HAND, 0.6, 12);
            assert!(far.contains(&(wheel.pos - let_go).max(1.0)) && wheel.pos > was && wheel.pos.fract() == 0.0, "{let_go} to {}", wheel.pos);
        }
    }

    #[test]
    fn the_wheel_goes_by_one_each() {
        let mut wheel = Wheel::default();
        goes(&mut wheel, HAND, 0.3, 4);
        wheel.step(Asked { notches: -1.0, ..HAND }, 0, 4, DT);
        wheel.step(Asked { notches: -1.0, ..HAND }, 0, 4, DT);
        goes(&mut wheel, HAND, 0.5, 4);
        assert_eq!(wheel.at_front(4), 2);
    }

    /// With four and with twelve: the front one is the largest and brightest, none hides another's middle, all keep before the eye.
    #[test]
    fn it_looks_well_with_few_and_with_many() {
        for of in 2..=12 {
            let wheel = Wheel { lin: 1.0, opens: true, ..default() };
            let all: Vec<_> = (0..of).map(|i| wheel.place(i, of, Transform::default(), Vec3::ZERO, 1.0)).collect();
            assert!(all[1..].iter().all(|(at, bright)| at.scale.x < all[0].0.scale.x * 0.9 && *bright < all[0].1 * 0.8), "{of}");
            for (i, (a, _)) in all.iter().enumerate() {
                for (b, _) in &all[..i] {
                    let apart = (a.translation - b.translation).truncate().length();
                    assert!(apart > 0.35 * a.scale.x.max(b.scale.x), "{of}: {apart}");
                }
            }
        }
    }

    #[test]
    fn it_comes_out_of_the_page_and_the_chosen_one_goes_into_the_palm() {
        let (page, palm) = (Transform::from_xyz(0.1, 0.0, 0.0).with_scale(Vec3::splat(0.125)), Vec3::new(0.45, -0.02, 0.1));
        let shut = Wheel { chosen: Some(1), ..default() };
        assert!(shut.place(1, 4, page, palm, 1.0).0.translation.distance(palm) < 1e-4);
        assert!(shut.place(2, 4, page, palm, 1.0).0.translation.distance(page.translation) < 1e-4);
        assert!((0..4).all(|i| shut.place(i, 4, page, palm, 1.0).0.scale.x < 0.25 * page.scale.x), "a dark disc lies on the page");
        assert!((0..MOTES).all(|k| mote(k, DUST, Vec3::ZERO).is_none()), "no dust is left");
    }

    #[test]
    fn before_a_wall_it_is_nearer_and_looks_the_same() {
        let (eye, at) = (Vec3::new(0.2, 0.2, 0.6), Transform::from_xyz(0.1, 0.2, -0.3));
        let to = nearer(at, eye, room(0.5));
        assert!(room(3.0) == 1.0 && (to.translation - eye).normalize().dot((at.translation - eye).normalize()) > 0.9999);
        assert!((to.scale.x / (to.translation - eye).length() - 1.0 / (at.translation - eye).length()).abs() < 1e-4);
        assert!(eye.z - to.translation.z < 0.5);
    }
}
