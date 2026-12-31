//! What a face does: expressions that flow into each other, blinking, eyes that wander and look at somebody, and a mouth that
//! follows a voice. Only the arithmetic: which way each bone of the face goes. `bones.rs` hangs them on the head.
//! The shapes at full strength are Jr's, `assets/things/people/faces.json`; what is measured on people: `docs/people-facts.md` 8.

use bevy::prelude::*;
use serde_json::Value;

/// The bones of a face, in the order of its file.
pub const NAMES: [&str; 20] = [
    "jaw", "corner_l", "corner_r", "lid_l", "lid_r", "low_l", "low_r", "brow_in_l", "brow_out_l", "brow_in_r", "brow_out_r", "eye_l", "eye_r", "lip_up", "lip_low", "cheek_l",
    "cheek_r", "nose", "chin", "tongue",
];
const JAW: usize = 0;
pub const LIDS: [usize; 2] = [3, 4];
pub const LOWS: [usize; 2] = [5, 6];
pub const EYES: [usize; 2] = [11, 12];
pub const FEELINGS: [&str; 5] = ["smile", "anger", "surprise", "fear", "sadness"];
/// The mouth's shapes for a voice: wide open, drawn wide, round.
const SOUNDS: [&str; 3] = ["open", "wide", "round"];
const SAID: &str = include_str!("../../assets/things/people/faces.json");

/// Eyes turn no further than this in the head, to the side and up or down: the rest is the neck's.
const EYES_GO: Vec2 = Vec2::new(0.6, 0.4);
/// A lid falls faster than it rises.
const FALLS: f32 = 0.09;
const RISES: f32 = 0.18;

/// Something like speech, to try the mouth with: syllables, words, short breaks. `t` in seconds.
pub fn babble(t: f32) -> Vec2 {
    let word = ((t * 4.1).sin() + (t * 2.3 + 1.0).sin() * 0.6 + 0.5).clamp(0.0, 1.0);
    Vec2::new(word * (0.35 + 0.65 * (t * 14.5 + (t * 3.7).sin() * 2.0).sin().abs()), 0.5 + 0.5 * (t * 6.3 + (t * 2.9).sin() * 3.0).sin())
}

/// How far each bone goes: shift in metres, turn as axis times angle.
/// Whose heads there are.
pub const HEADS: [&str; 3] = ["mara", "sailor", "fisher"];
type Shape = [(Vec3, Vec3); 20];

#[derive(Resource)]
pub struct Shapes {
    /// How each of `HEADS` looks with nothing on their mind: never quite the same left and right. All else is added to it.
    resting: [Shape; 3],
    feelings: [Shape; 5],
    /// What each of `HEADS` has over and above that in a smile: behind a beard it is the cheeks and the eyes that smile.
    smiles: [Shape; 3],
    sounds: [Shape; 3],
}

impl Shapes {
    pub fn read() -> Option<Self> {
        let said: Value = serde_json::from_str(SAID).ok()?;
        let point = |v: &Value| Some(Vec3::new(v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32));
        let shape = |group: &str, name: &str| -> Option<Shape> {
            let mut all = [(Vec3::ZERO, Vec3::ZERO); 20];
            for (bone, goes) in said[group][name].as_object()? {
                all[NAMES.iter().position(|n| n == bone)?] = (point(&goes["shift"])?, point(&goes["turn"])?);
            }
            Some(all)
        };
        // At 3 m one hardly saw them: what is asked for in full is more than was drawn, above all round the eyes.
        let strong = |mut shape: Shape| {
            for (name, (shift, turn)) in NAMES.iter().zip(&mut shape) {
                let much = if ["brow", "lid_", "low_"].iter().any(|n| name.starts_with(n)) { 1.45 } else { 1.25 };
                (*shift, *turn) = (*shift * much, *turn * much);
            }
            shape
        };
        let smiles = HEADS.map(|who| shape("smiles", who).map_or([(Vec3::ZERO, Vec3::ZERO); 20], strong));
        let all = |group: &str, names: &[&str]| names.iter().map(|n| shape(group, n)).collect::<Option<Vec<_>>>();
        Some(Self { resting: all("resting", &HEADS)?.try_into().ok()?, feelings: all("expressions", &FEELINGS)?.into_iter().map(strong).collect::<Vec<_>>().try_into().ok()?, smiles, sounds: all("sounds", &SOUNDS)?.try_into().ok()? })
    }
}

/// Where the bones of somebody's face are, in the space of the head.
pub struct Skull {
    pub middle: [Vec3; 20],
    /// How far each upper lid turns until it is shut.
    pub shut: [f32; 2],
    /// How far the upper lids hang while nothing else moves them: old ones are heavy.
    pub heavy: f32,
    /// Which bones go with the jaw, and how much of its turn they take.
    pub with_jaw: [f32; 20],
}

/// Somebody's face from one picture to the next.
#[derive(Component, Clone)]
pub struct Face {
    seed: u32,
    /// Which of `HEADS` it is.
    pub whose: usize,
    /// Each feeling on the left and on the right: where it came from, where it goes, how long it has been under way and how long it takes.
    feels: [[Way; 2]; 5],
    blink: f32,
    next_blink: f32,
    /// Where the eyes look, and the little leaps they make round it.
    gaze: Vec2,
    leap: Vec2,
    next_leap: f32,
    /// Eyes as measured on people, switch `lively_eyes`: now and then away from whoever is looked at, more so while talking.
    pub lively: bool,
    /// The last leap: from where, how long ago, how long it takes, and whether the eyes are away now.
    from: Vec2,
    leapt: f32,
    takes: f32,
    away: bool,
    /// Seconds since the voice was last heard: between two words one is still talking.
    quiet: f32,
    mouth: [f32; 3],
    /// How loud the voice is and how bright, 0 to 1.
    pub voice: Vec2,
    /// How far open and how round the mouth is, 0 to 1, for a sound that knows it itself; else it follows the voice.
    pub mouths: Option<Vec2>,
    /// What the eyes are to look at, seen from the head: left and up, radians.
    pub look: Vec2,
    /// Lids held that far shut, 0 to 1: asked for in a film, to look at them.
    pub held: Option<f32>,
}

#[derive(Clone, Copy, Default)]
struct Way {
    from: f32,
    to: f32,
    gone: f32,
    long: f32,
}

impl Way {
    fn now(&self) -> f32 {
        let t = if self.long > 0.0 { (self.gone / self.long).min(1.0) } else { 1.0 };
        self.from + (self.to - self.from) * t * t * (3.0 - 2.0 * t)
    }
}

impl Face {
    pub fn new(seed: u32) -> Self {
        let mut face = Self {
            seed,
            whose: 0,
            feels: default(),
            blink: 1.0,
            next_blink: 0.0,
            gaze: Vec2::ZERO,
            leap: Vec2::ZERO,
            next_leap: 0.0,
            lively: false,
            from: Vec2::ZERO,
            leapt: 0.0,
            takes: 0.0,
            away: false,
            quiet: f32::MAX,
            mouth: [0.0; 3],
            voice: Vec2::ZERO,
            mouths: None,
            look: Vec2::ZERO,
            held: None,
        };
        // Not everybody blinks when the world begins.
        face.next_blink = face.between(0.5, 5.0);
        face
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let x = (self.seed ^ (self.seed >> 15)).wrapping_mul(0x2c1b_3c6d);
        low + (high - low) * ((x ^ (x >> 12)) >> 8) as f32 / (1u32 << 24) as f32
    }

    /// From now on this is what it shows; all else fades. `None`: a face at rest.
    pub fn feel(&mut self, which: Option<usize>, much: f32) {
        // One side is always a little ahead of the other, and a little stronger.
        let long = self.between(0.25, 0.45);
        for i in 0..FEELINGS.len() {
            for side in 0..2 {
                let to = if which == Some(i) { much.clamp(0.0, 1.0) * self.between(0.88, 1.0) } else { 0.0 };
                let long = long * self.between(0.85, 1.1);
                let way = &mut self.feels[i][side];
                *way = Way { from: way.now(), to, gone: 0.0, long };
            }
        }
    }

    /// Whoever is startled blinks, before they know why.
    pub fn flinch(&mut self) {
        (self.blink, self.next_blink) = (0.0, self.between(0.9, 2.5));
    }

    /// The next leap of lively eyes. How far: Lee, Badler and Badler 2002, most of them small, the chance falling by e every 6.9
    /// degrees; how long: 20 ms and 2 more for each degree. How long they rest is not from there but chosen by eye.
    fn leaps(&mut self) {
        let talks = self.quiet < 1.0;
        self.from = self.gaze - self.look.clamp(-EYES_GO, EYES_GO);
        self.away = !self.away && self.between(0.0, 1.0) < if talks { 0.55 } else { 0.25 };
        self.leap = if self.away {
            let far = (2.5 - 6.9 * self.between(0.02, 1.0).ln()).min(if talks { 12.0 } else { 10.0 }).to_radians();
            // Sideways and down rather than up.
            let side = if self.between(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
            let up = self.between(-0.6, 0.3);
            Vec2::new(side * up.cos(), up.sin()) * far
        } else {
            // From one eye of the other to the other, and to the mouth.
            Vec2::new(self.between(-0.03, 0.03), self.between(-0.030, 0.012))
        };
        self.next_leap = match (self.away, talks) {
            (true, true) => self.between(0.5, 1.6),
            (true, false) => self.between(0.3, 0.9),
            (false, true) => self.between(0.4, 1.8),
            (false, false) => self.between(0.4, 2.4),
        };
        self.leapt = 0.0;
        self.takes = 0.020 + 0.002 * self.from.distance(self.leap).to_degrees();
    }

    pub fn step(&mut self, dt: f32) {
        self.quiet = if self.voice.x > 0.1 { 0.0 } else { self.quiet + dt };
        self.feels.iter_mut().flatten().for_each(|w| w.gone += dt);
        self.blink += dt;
        self.next_blink -= dt;
        if self.next_blink <= 0.0 {
            self.blink = 0.0;
            // Now and then twice in a row.
            self.next_blink = if self.between(0.0, 1.0) < 0.15 { self.between(0.35, 0.5) } else { self.between(1.8, 6.5) };
            // 26 a minute while talking, 17 at rest: Bentivoglio and others 1997.
            if self.lively && self.quiet < 1.0 {
                self.next_blink *= 17.0 / 26.0;
            }
        }
        self.next_leap -= dt;
        self.leapt += dt;
        if self.next_leap <= 0.0 && self.lively {
            self.leaps();
        } else if self.next_leap <= 0.0 {
            self.leap = Vec2::new(self.between(-0.03, 0.03), self.between(-0.018, 0.018));
            self.next_leap = self.between(0.3, 2.2);
        }
        // Eyes do not glide, they leap: there in a twentieth of a second.
        let to = (self.look + self.leap).clamp(-EYES_GO, EYES_GO);
        self.gaze = if self.lively {
            let t = if self.takes > 0.0 { (self.leapt / self.takes).min(1.0) } else { 1.0 };
            let at = self.from.lerp(self.leap, t * t * (3.0 - 2.0 * t));
            // What is looked at may leap as well: that part follows as it always did.
            let to = (self.look + at).clamp(-EYES_GO, EYES_GO);
            if t < 1.0 { to } else { self.gaze.lerp(to, 1.0 - (-60.0 * dt).exp()) }
        } else {
            self.gaze.lerp(to, 1.0 - (-60.0 * dt).exp())
        };
        let (loud, bright) = (self.voice.x.clamp(0.0, 1.0), self.voice.y.clamp(0.0, 1.0));
        let shall = [loud, loud * (bright * 2.0 - 1.0).max(0.0) * 0.7, loud * (1.0 - bright * 2.0).max(0.0) * 0.8];
        if let Some(so) = self.mouths {
            // It is told anew in every picture: only as much ease as hides a jump.
            let so = so.clamp(Vec2::ZERO, Vec2::ONE);
            for (now, to) in self.mouth.iter_mut().zip([so.x, 0.0, so.y]) {
                *now += (to - *now) * (1.0 - (-60.0 * dt).exp());
            }
            return;
        }
        for (now, to) in self.mouth.iter_mut().zip(shall) {
            *now += (to - *now) * (1.0 - (-dt * if to > *now { 30.0 } else { 14.0 }).exp());
        }
    }

    /// In the middle of a blink, with the lids that far shut.
    #[cfg(test)]
    pub fn shut_by(&mut self, much: f32) {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..24 {
            self.blink = (low + high) * 0.5 * FALLS;
            if self.lid() < much { low = self.blink / FALLS } else { high = self.blink / FALLS }
        }
    }

    /// How far shut the lids are, 0 to 1.
    fn lid(&self) -> f32 {
        if let Some(much) = self.held {
            return much;
        }
        let t = if self.blink < FALLS { self.blink / FALLS } else { 1.0 - ((self.blink - FALLS) / RISES).min(1.0) };
        t * t * (3.0 - 2.0 * t)
    }

    /// Where each bone's middle is in the space of the head, and how it is turned there.
    pub fn bones(&self, shapes: &Shapes, skull: &Skull) -> [(Vec3, Quat); 20] {
        let mut goes = [(Vec3::ZERO, Vec3::ZERO); 20];
        let mut add = |shape: &Shape, much: [f32; 2]| {
            for (b, (to, by)) in goes.iter_mut().zip(shape).enumerate() {
                // What lies in the middle takes from both sides.
                let much = if NAMES[b].ends_with("_l") { much[0] } else if NAMES[b].ends_with("_r") { much[1] } else { (much[0] + much[1]) * 0.5 };
                *to = (to.0 + by.0 * much, to.1 + by.1 * much);
            }
        };
        add(&shapes.resting[self.whose.min(HEADS.len() - 1)], [1.0; 2]);
        for (shape, sides) in shapes.feelings.iter().zip(&self.feels) {
            add(shape, sides.map(|w| w.now()));
        }
        add(&shapes.smiles[self.whose.min(HEADS.len() - 1)], self.feels[0].map(|w| w.now()));
        // Wide and round open the jaw themselves: the three together never more than one of them.
        let all = self.mouth.iter().sum::<f32>().max(1.0);
        for (shape, much) in shapes.sounds.iter().zip(self.mouth) {
            add(shape, [much / all; 2]);
        }
        let (shut, up) = (self.lid(), self.gaze.y);
        for i in 0..2 {
            // Lids go along with the eye, the upper one most of the way; and shut is shut, whatever the face shows.
            let open = goes[LIDS[i]].1.x + skull.heavy + up * if up < 0.0 { 0.70 } else { 0.55 };
            // Raised further, one sees its inside from below, and the lashes stand above that like a drawn line.
            goes[LIDS[i]].1.x = (open.min(0.11) + (skull.shut[i] - open.min(0.11)) * shut).max(skull.shut[i]);
            // Under a shut lid the ball draws back a little, as a real one does: the bulge before the iris never comes through.
            let t = ((shut - 0.7) / 0.3).clamp(0.0, 1.0);
            goes[EYES[i]].0.z += 0.001 * t * t * (3.0 - 2.0 * t);
            goes[LOWS[i]].1.x = (goes[LOWS[i]].1.x + (up * if up < 0.0 { 0.28 } else { 0.10 }).clamp(-0.157, 0.052)) * (1.0 - shut);
        }
        let jaw = goes[JAW].1.x;
        let hinge = skull.middle[JAW];
        let mut all = [(Vec3::ZERO, Quat::IDENTITY); 20];
        for (b, bone) in all.iter_mut().enumerate() {
            let (shift, turn) = goes[b];
            let turn = if EYES.contains(&b) { Quat::from_rotation_y(self.gaze.x) * Quat::from_rotation_x(up) } else { Quat::from_scaled_axis(turn) };
            let along = Quat::from_rotation_x(if b == JAW { 0.0 } else { jaw * skull.with_jaw[b] });
            *bone = (hinge + along * (skull.middle[b] + shift - hinge), along * turn);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn skull() -> Skull {
        let mut middle = [Vec3::new(0.0, 1.55, -0.09); 20];
        middle[JAW] = Vec3::new(0.0, 1.5655, 0.0);
        let mut with_jaw = [0.0; 20];
        (with_jaw[1], with_jaw[2], with_jaw[14], with_jaw[18], with_jaw[19]) = (0.517, 0.517, 1.0, 1.0, 1.0);
        Skull { middle, shut: [-0.53, -0.537], heavy: 0.0, with_jaw }
    }

    #[test]
    fn every_shape_can_be_read() {
        let shapes = Shapes::read().expect("faces.json");
        for shape in shapes.feelings.iter().chain(&shapes.sounds) {
            assert!(shape.iter().any(|(s, t)| *s != Vec3::ZERO || *t != Vec3::ZERO));
            assert!(shape.iter().all(|(s, t)| s.length() < 0.02 && t.length() < 0.6));
        }
    }

    /// Uneven, but as often as people do: somewhere between eight and thirty times a minute, and each time all the way.
    #[test]
    fn a_face_at_rest_is_not_the_same_left_and_right() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        for whose in 0..HEADS.len() {
            let all = Face { whose, ..Face::new(3) }.bones(&shapes, &skull);
            let off = [(1, 2), (7, 9), (8, 10)].map(|(l, r)| ((all[l].0 - skull.middle[l]).y - (all[r].0 - skull.middle[r]).y).abs());
            let most = off.into_iter().fold(0.0, f32::max);
            assert!((0.0002..0.006).contains(&most), "{} {off:?}", HEADS[whose]);
        }
    }

    /// Lively eyes: away for a good part of the time while talking, less while listening; never without end, and most leaps are small.
    #[test]
    fn lively_eyes_look_away_more_while_talking() {
        let share = |talks: bool| {
            let (mut away, mut blinks, mut far) = (0, 0, 0.0_f32);
            for seed in 1..9 {
                let mut face = Face { lively: true, ..Face::new(seed) };
                let mut was = false;
                for i in 0..(120.0 / DT) as usize {
                    face.voice = if talks { babble(i as f32 * DT) } else { Vec2::ZERO };
                    face.step(DT);
                    far = far.max(face.gaze.length().to_degrees());
                    away += usize::from(face.gaze.length() > 0.05);
                    let now = face.lid() > 0.5;
                    blinks += usize::from(now && !was);
                    was = now;
                }
            }
            (away as f32 * DT / 960.0, blinks as f32 / 16.0, far)
        };
        let (talking, listening) = (share(true), share(false));
        println!("away, blinks a minute, furthest: talking {talking:?}, listening {listening:?}");
        assert!((0.2..0.5).contains(&talking.0) && (0.05..0.25).contains(&listening.0) && talking.0 > listening.0 * 1.3, "{talking:?} {listening:?}");
        assert!((21.0..32.0).contains(&talking.1) && (13.0..21.0).contains(&listening.1), "{talking:?} {listening:?}");
        assert!(talking.2 < 13.0 && listening.2 < 11.0, "{talking:?} {listening:?}");
    }

    #[test]
    fn blinks_come_unevenly_and_shut_the_eye() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        for seed in 1..6 {
            let mut face = Face::new(seed);
            face.feel(Some(2), 1.0);
            let (mut at, mut was, mut shut) = (vec![], false, 0);
            for i in 0..(120.0 / DT) as usize {
                face.step(DT);
                let now = face.lid() > 0.5;
                if now && !was {
                    at.push(i as f32 * DT);
                }
                was = now;
                let lid = face.bones(&shapes, &skull)[LIDS[0]].1.to_scaled_axis().x;
                shut += usize::from(lid < skull.shut[0] * 0.9);
            }
            assert!((16..60).contains(&at.len()), "{} blinks in two minutes", at.len());
            assert!(shut >= at.len(), "the eye hardly ever shuts");
            let gaps: Vec<f32> = at.windows(2).map(|w| w[1] - w[0]).collect();
            let (least, most) = gaps.iter().fold((f32::MAX, 0f32), |(a, b), g| (a.min(*g), b.max(*g)));
            assert!(most > least * 2.0, "like a clock: {least} to {most}");
        }
    }

    #[test]
    fn a_smile_grows_within_half_a_second_without_a_jerk_and_is_not_quite_even() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        let mut face = Face::new(3);
        let rest = face.bones(&shapes, &skull)[1].0;
        let mut last = 0.0;
        let mut there = None;
        // Halfway in, another feeling: from where the face is, not from rest.
        for i in 0..90 {
            if i == 0 {
                face.feel(Some(0), 1.0);
            } else if i == 50 {
                face.feel(Some(4), 1.0);
            } else if i == 58 {
                face.feel(Some(0), 1.0);
            }
            face.step(DT);
            let bones = face.bones(&shapes, &skull);
            let up = bones[1].0.y - rest.y;
            assert!((up - last).abs() < 0.0016, "a jerk of {} mm at {i}", (up - last).abs() * 1000.0);
            last = up;
            if there.is_none() && face.feels[0][0].now() > 0.85 {
                there = Some(i as f32 * DT);
            }
            if i == 45 {
                let (l, r) = (face.feels[0][0].now(), face.feels[0][1].now());
                assert!(l != r && (l - r).abs() < 0.15, "{l} {r}");
            }
        }
        assert!(there.is_some_and(|t| (0.15..0.5).contains(&t)), "{there:?}");
    }

    #[test]
    fn the_old_man_smiles_with_his_cheeks_and_keeps_his_eyes_open() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        let [mara, _, fisher] = [0, 1, 2].map(|whose| {
            let mut face = Face { whose, ..Face::new(3) };
            let before = face.bones(&shapes, &skull);
            face.feel(Some(0), 1.0);
            face.feels.iter_mut().flatten().for_each(|w| w.gone = 1.0);
            let after = face.bones(&shapes, &skull);
            (after[15].0.y - before[15].0.y, after[LOWS[0]].1.to_scaled_axis().x - before[LOWS[0]].1.to_scaled_axis().x)
        });
        assert!(fisher.0 > mara.0 + 0.003, "{fisher:?} {mara:?}");
        assert!(fisher.1 < 0.2, "the lower lid shuts the eye: {fisher:?}");
    }

    #[test]
    fn a_voice_opens_the_mouth_and_silence_shuts_it() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        let mut face = Face::new(8);
        let jaw = |f: &Face| f.bones(&shapes, &skull)[JAW].1.to_scaled_axis().x.abs();
        face.voice = Vec2::new(1.0, 0.5);
        (0..12).for_each(|_| face.step(DT));
        let open = jaw(&face);
        assert!(open > 0.1, "{open}");
        // The lower lip goes down with the jaw, the upper one stays.
        let bones = face.bones(&shapes, &skull);
        assert!(bones[14].0.y < skull.middle[14].y - 0.005 && (bones[13].0.y - skull.middle[13].y).abs() < 0.005);
        face.voice = Vec2::ZERO;
        (0..30).for_each(|_| face.step(DT));
        assert!(jaw(&face) < open * 0.05);
    }

    #[test]
    fn eyes_go_where_they_are_told_and_no_further_than_they_can() {
        let (shapes, skull) = (Shapes::read().unwrap(), skull());
        let mut face = Face::new(5);
        for (look, limit) in [(Vec2::new(0.3, -0.2), 0.36), (Vec2::new(2.0, 1.0), EYES_GO.length() + 0.001)] {
            face.look = look;
            (0..10).for_each(|_| face.step(DT));
            let ahead = face.bones(&shapes, &skull)[EYES[0]].1 * Vec3::NEG_Z;
            // +y turns to the left, which is -x.
            assert!(ahead.x < -0.2 && ahead.y.signum() == look.y.signum(), "{ahead}");
            assert!(face.gaze.length() < limit + 0.04);
        }
    }
}
