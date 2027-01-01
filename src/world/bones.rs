//! A trial, switch `new_bones`, off: one bare figure in a close suit on the bones that come with the makers' body, collar
//! bones, blades and a back in three parts among them (`docs/skeleton.md`). `gait.rs` and `postures.rs` still say how one
//! moves, in 27 bones; here that is carried over to the new ones by the rules in `anatomy.rs`.
//! The figure: `blender/people/bones/export.py`.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfAssetLabel;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};

use super::anatomy::{self, Arm, Reach};
use super::body::{Figure, Piece};
use super::faces::{EYES, LIDS, LOWS, NAMES, Skull};
use super::gait::{ARMS, BONES, CHEST, HEAD, HIPS, LEGS, NECK, Places, Pose, smooth};
use super::islanders::Folk;
use crate::player::EYE_HEIGHT;
use crate::switches::Switches;

/// Whose bodies there are, by the name of the head on the page: what their files are called, and what is said about them.
pub const WHOSE: [(&str, &str, &str); 3] = [
    ("mara", "islander-mara", include_str!("../../assets/things/people/islander-mara.json")),
    ("sailor", "islander-sailor", include_str!("../../assets/things/people/islander-sailor.json")),
    ("fisher", "islander-fisher", include_str!("../../assets/things/people/islander-fisher.json")),
];
/// The heads made anew, switch `new_heads`, by the order of `WHOSE`: file, what is said about it, the picture its strands are cut
/// from. The body beneath is the same one. Whoever has none yet keeps today's.
const ANEW: [Option<(&str, &str, &str)>; 3] = [
    Some(("islander-mara-b", include_str!("../../assets/things/people/islander-mara-b.json"), "tufts-tied-b")),
    Some(("islander-sailor-b", include_str!("../../assets/things/people/islander-sailor-b.json"), "tufts-curls-b")),
    Some(("islander-fisher-b", include_str!("../../assets/things/people/islander-fisher-b.json"), "tufts-full-b")),
];

/// Whose new face has folds that stand out by themselves, not only in its colours: how far each dot leans, as with the hands.
const FOLDS: [Option<&str>; 3] = [None, None, Some("islander-fisher-b-folds")];

/// File, what is said about it, and the picture of its strands: today's or made anew.
fn whom(whose: usize, anew: bool) -> (&'static str, &'static str, &'static str) {
    ANEW[whose].filter(|_| anew).unwrap_or((WHOSE[whose].1, WHOSE[whose].2, TUFTS[whose]))
}

/// Suit, skin with the face, hands, shoes. The plain eyes in the file are only for looking at it elsewhere.
const PIECES: usize = 4;
/// Where teeth and tongue are in the file, behind those eyes; and among the pieces once they are read, the last one.
const MOUTH: usize = 6;
/// Behind it hair, brows and beard in strands cut out of one picture. From further off, and for the sun, there
/// is a closed shape instead.
const STRANDS: usize = 7;
/// Whose file has them once more behind everything, by the order of `WHOSE`: a quarter as many and wider, for the first of the lighter
/// shapes. Its closed one then only throws the shadow (`blender/people/kit/newstrands.py`).
const COARSER: [bool; 3] = [true; 3];
const COARSE: usize = 8;
/// By the order of `WHOSE`: the picture their strands are cut from, tied hair or curls.
const TUFTS: [&str; 3] = ["tufts-tied", "tufts-curls", "tufts-tied"];
/// The lighter shapes bring their hair with them.
const FAR_PIECES: usize = PIECES + 1;

/// The new bone in the place of each of `BONES`.
const SAME: [&str; 27] = [
    "hips", "spine_1", "chest", "neck_1", "head", "shoulder_half_l", "shoulder_half_r", "upper_l", "elbow_half_l", "fore_l", "hand_l", "upper_r", "elbow_half_r", "fore_r", "hand_r", "hip_half_l",
    "hip_half_r", "thigh_l", "knee_half_l", "shin_l", "foot_l", "toe_l", "thigh_r", "knee_half_r", "shin_r", "foot_r", "toe_r",
];

/// The bones between, and those that only the new body has: left, then right.
struct Side {
    collar: usize,
    blade: usize,
    muscle: usize,
    twist: usize,
    arm: Arm,
    /// Three to a finger, the thumb first.
    fingers: [usize; 15],
    /// The collar bone and the blade as an arm that hangs leaves them.
    hangs: [Quat; 2],
}

/// What a hand does. `bound`: how much it stays at its place, wherever the shoulder goes; `grip` and `flat`: how far it is closed
/// round something or spread; what is left of the two hangs loose.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hold {
    pub bound: f32,
    pub grip: f32,
    pub flat: f32,
    /// How far the four fingers lie side by side instead of being spread like a fan: 0 as they were made, 1 all the way the middle one goes.
    pub close: f32,
    /// How much further than the knuckles the middle and the end of the four fingers are closed: round something wider than a handle.
    pub wrap: f32,
    /// How far it is closed round a ball that lies in the palm, whatever the others say: `BALL`.
    pub ball: f32,
}

/// How far thumb, index, middle, ring and little finger close round a ball of 77 mm, and how much more their middles and ends: each
/// comes to lie on it to a millimetre, with the hands of all three. Worked out with the skin of the hands themselves.
const BALL: ([f32; 5], f32) = ([0.30, 0.40, 0.30, 0.30, 0.75], 0.65);
/// Where its middle is then, from the wrist: so much of the way to the middle knuckle, and metres to the thumb's side and off the palm.
const IN_PALM: Vec3 = Vec3::new(0.77, 0.005, 0.060);

impl Hold {
    pub fn towards(&mut self, to: Hold, much: f32) {
        self.bound += (to.bound - self.bound) * much;
        self.grip += (to.grip - self.grip) * much;
        self.flat += (to.flat - self.flat) * much;
        self.close += (to.close - self.close) * much;
        self.wrap += (to.wrap - self.wrap) * much;
        self.ball += (to.ball - self.ball) * much;
    }
}

#[derive(Clone, Copy)]
struct Lash {
    at: Vec3,
    bones: [u16; 4],
    much: [f32; 4],
}

pub struct Frame {
    pub names: Vec<String>,
    /// Where the joints are in the makers' own pose, and how each bone turns from there until the body stands.
    made: Vec<Vec3>,
    stance: Vec<Quat>,
    /// Where they are then.
    rest: Vec<Vec3>,
    parents: Vec<usize>,
    same: [usize; 27],
    sides: [Side; 2],
    spine_2: usize,
    neck_2: usize,
    /// How far the bone in the shoulder muscle rises with a lifted arm. It holds less than half of any point.
    lifts: f32,
    /// The bones of the face, and which of ours they are. None: a file without them.
    face: Option<(Skull, [usize; 20])>,
    /// The lashes, point by point as the page has them: where they are here, and the bones they hang on.
    lashes: Vec<Lash>,
    /// How wide an eyeball is in this head, in metres, where that was measured: too wide, it comes through a shut lid.
    ball: Option<f32>,
    /// The middle of each eye in the head. None: it is not one of the page's.
    sees: Option<[Vec3; 2]>,
    /// The fingers of a right hand, each bone turned from the hand: hanging, flat, closed. The left one is its mirror.
    shapes: [[Quat; 15]; 3],
    /// Where a handle goes through the closed right hand, from its wrist as the arm hangs.
    pub fist: Vec3,
    /// What `gait.rs` has to know of it.
    pub places: Places,
    pub eyes: Vec3,
}

/// The figure as it can be hung up.
#[derive(Resource)]
pub struct Bare {
    /// Which of `WHOSE`, and so of `faces::HEADS`.
    pub whose: usize,
    /// This one's skin where the page's has the hair painted on.
    unpainted: Handle<Image>,
    /// The folds of this one's face, if they are more than paint.
    folds: Option<Handle<Image>>,
    pub frame: Frame,
    pub pieces: Vec<Piece>,
    /// Lighter shapes of the same body, each with how many metres off it begins, near to far.
    pub far: Vec<(f32, Vec<Piece>)>,
}

/// Over this part of its distance one shape gives way to the next, dot by dot.
const FADES: f32 = 0.15;

/// From where to where a shape is drawn: `begin` says where each one begins, the full one at 0. The last goes on for ever.
pub fn drawn(begin: &[f32], which: usize) -> VisibilityRange {
    let fade = |at: f32| at..at * (1.0 + FADES);
    VisibilityRange { start_margin: fade(begin[which]), end_margin: begin.get(which + 1).map_or(1.0e4..1.0e4, |at| fade(*at)), use_aabb: false }
}

/// Where the bones of one hand's fingers are.
fn fingers(find: &impl Fn(&str) -> Option<usize>, side: &str) -> Option<[usize; 15]> {
    let all: Vec<usize> = (0..15).filter_map(|k| find(&format!("f{}_{}_{side}", k / 3 + 1, k % 3 + 1))).collect();
    all.try_into().ok()
}

/// What a full breath does: how far the shoulders come up, in metres, and how much wider and deeper the chest gets.
const RISES: Vec3 = Vec3::new(0.0, 0.008, 0.0);
const WIDENS: Vec3 = Vec3::new(0.012, 0.0, 0.035);

impl Frame {
    /// `like`: whose arms and legs hang the way this one's shall. `said`: the third of `WHOSE`.
    pub fn new(said: &str, like: &Places) -> Option<Self> {
        let said: serde_json::Value = serde_json::from_str(said).ok()?;
        let point = |v: &serde_json::Value| Some(Vec3::new(v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32));
        let names: Vec<String> = said["bones"].as_array()?.iter().filter_map(|n| n.as_str().map(String::from)).collect();
        let parents: Vec<usize> = said["parents"].as_array()?.iter().filter_map(|n| n.as_u64().map(|n| n as usize)).collect();
        let eyes = point(&said["eyes"])?;
        let made: Vec<Vec3> = said["made"].as_array()?.iter().filter_map(point).collect();
        if made.len() != names.len() || parents.len() != names.len() {
            return None;
        }
        let find = |name: &str| names.iter().position(|n| n == name);
        let mut same = [0; 27];
        for (to, name) in same.iter_mut().zip(SAME) {
            *to = find(name)?;
        }
        let mut stance = vec![Quat::IDENTITY; names.len()];
        let way = |from: usize, to: usize| (made[same[to]] - made[same[from]]).normalize_or(Vec3::NEG_Y);
        let shall = |from: usize, to: usize| (like[to] - like[from]).normalize_or(Vec3::NEG_Y);
        let mut hangs = [[Quat::IDENTITY; 2]; 2];
        for (i, side) in ["l", "r"].into_iter().enumerate() {
            let sign = if i == 0 { -1.0 } else { 1.0 };
            let [_, upper, _, fore, hand] = ARMS[i];
            let (was, now) = (anatomy::girdle(way(upper, fore), sign), anatomy::girdle(shall(upper, fore), sign));
            hangs[i] = [now.0, now.1];
            stance[find(&format!("collar_{side}"))?] = now.0 * was.0.inverse();
            stance[find(&format!("blade_{side}"))?] = now.1 * was.1.inverse();
            let arm = Quat::from_rotation_arc(way(upper, fore), shall(upper, fore));
            let low = Quat::from_rotation_arc(arm * way(fore, hand), shall(fore, hand)) * arm;
            stance[same[upper]] = arm;
            for bone in [same[fore], same[hand], find(&format!("fore_twist_{side}"))?] {
                stance[bone] = low;
            }
            for finger in fingers(&find, side)? {
                stance[finger] = low;
            }
            let [_, thigh, _, shin, foot, _] = LEGS[i];
            stance[same[thigh]] = Quat::from_rotation_arc(way(thigh, shin), shall(thigh, shin));
            stance[same[shin]] = Quat::from_rotation_arc(way(shin, foot), shall(shin, foot));
        }
        let mut rest = made.clone();
        for b in 1..rest.len() {
            rest[b] = rest[parents[b]] + stance[parents[b]] * (made[b] - made[parents[b]]);
        }
        // The soles stay on the ground when the legs hang straighter, and the eyes come to be where everybody's are.
        let foot = same[LEGS[0][4]];
        let up = Vec3::Y * (made[foot].y - rest[foot].y);
        rest.iter_mut().for_each(|p| *p += up);
        let places: Places = same.map(|b| rest[b]);
        let from = rest[find("chest")?];
        let side = |i: usize, name: &str| -> Option<Side> {
            let [_, upper, _, fore, hand] = ARMS[i];
            let collar = find(&format!("collar_{name}"))?;
            let at = |b: usize| rest[b] - from;
            let arm = Arm { collar: at(collar), shoulder: at(same[upper]), elbow: at(same[fore]), wrist: at(same[hand]), side: if i == 0 { -1.0 } else { 1.0 } };
            Some(Side { collar, blade: find(&format!("blade_{name}"))?, muscle: find(&format!("muscle_{name}"))?, twist: find(&format!("fore_twist_{name}"))?, fingers: fingers(&find, name)?, arm, hangs: hangs[i] })
        };
        let (sides, spine_2, neck_2) = ([side(0, "l")?, side(1, "r")?], find("spine_2")?, find("neck_2")?);
        let lifts = said["muscle"].as_f64()? as f32;
        let ball = said["eye_wide"].as_f64().map(|b| b as f32);
        let sees = point(&said["sees"][0]).zip(point(&said["sees"][1])).map(|(l, r)| [l, r]);
        let face = (|| {
            let of = &said["face"];
            let all: Vec<usize> = NAMES.iter().map(|n| find(n)).collect::<Option<_>>()?;
            let all: [usize; 20] = all.try_into().ok()?;
            let ride = of["ride"].as_f64()? as f32;
            let with_jaw = std::array::from_fn(|i| if NAMES[i].starts_with("corner") { ride } else if i > 0 && parents[all[i]] == all[0] { 1.0 } else { 0.0 });
            Some((Skull { middle: all.map(|b| made[b]), shut: [of["shut"][0].as_f64()? as f32, of["shut"][1].as_f64()? as f32], heavy: of["heavy"].as_f64().unwrap_or(0.0) as f32, with_jaw }, all))
        })();
        let lashes = said["face"]["lashes"].as_array().map_or(vec![], |all| {
            all.iter()
                .filter_map(|l| {
                    let n = |i: usize| l[i].as_f64().map(|v| v as f32);
                    let bone = |i: usize| find(l[i].as_str()?).map(|b| b as u16);
                    Some(Lash { at: point(l)?, bones: [same[HEAD] as u16, bone(6)?, bone(7)?, 0], much: (Vec4::new(0.0, n(4)?, n(5)?, 0.0) + Vec4::X * (1.0 - n(4)? - n(5)?)).to_array() })
                })
                .collect()
        });
        let shape = |name: &str| -> Option<[Quat; 15]> {
            let all: Vec<Quat> = said["hands"][name].as_array()?.iter().filter_map(|q| Some(Quat::from_array([0, 1, 2, 3].map(|i| q[i].as_f64().unwrap_or(0.0) as f32)).normalize())).collect();
            all.try_into().ok()
        };
        let shapes = [shape("hanging")?, shape("flat")?, shape("grip")?];
        let fist = stance[same[ARMS[1][4]]] * point(&said["rod"])?;
        Some(Self { fist, shapes, lifts, face, lashes, ball, sees, names, made, stance, rest, parents, same, sides, spine_2, neck_2, places, eyes: eyes + up })
    }

    /// From the makers' pose to how the body stands: what turns a bone after that is the pose alone.
    pub fn binds(&self) -> Vec<Mat4> {
        self.made.iter().zip(&self.stance).map(|(at, turn)| Mat4::from_quat(*turn) * Mat4::from_translation(-*at)).collect()
    }

    /// The new body in the pose the old one would have. `hands`: left and right. One on a
    /// rung stays there however the shoulder rises; one in the air goes up with it, or the arm would bend.
    ///
    /// `face`: what `Face::bones` says; without it the face is at rest.
    pub fn carry(&self, pose: &Pose, hands: [Hold; 2], face: Option<&[(Vec3, Quat); 20]>) -> Vec<Transform> {
        let same = &self.same;
        let mut at = self.rest.clone();
        let mut turn = vec![Quat::IDENTITY; at.len()];
        let mut long = vec![1.0; at.len()];
        for (old, new) in same.iter().enumerate() {
            (at[*new], turn[*new]) = (pose.at[old], pose.turn[old]);
        }
        let chest = pose.turn[CHEST];
        let [low, middle, _] = anatomy::back(pose.turn[HIPS], chest);
        (turn[same[1]], turn[self.spine_2]) = (low, middle);
        turn[self.neck_2] = pose.turn[NECK].slerp(pose.turn[HEAD], 0.5);
        // Up the back from the hips; a round back ends a little elsewhere than a stiff one, and the head has to be where the
        // eye is: what is missing is shared out on the way.
        let up = [same[1], self.spine_2, same[CHEST], same[NECK], self.neck_2, same[HEAD]];
        for b in up {
            let on = self.parents[b];
            at[b] = at[on] + turn[on] * (self.rest[b] - self.rest[on]);
        }
        let off = pose.at[HEAD] - at[same[HEAD]];
        for (b, part) in up.into_iter().zip([0.1, 0.35, 0.65, 0.85, 0.93, 1.0]) {
            at[b] += off * part;
        }
        // With a breath the shoulders rise; a hand that holds something stays there.
        let from = at[same[CHEST]] + chest * RISES * pose.air;
        for (i, ((side, arm), does)) in self.sides.iter().zip(ARMS).zip(hands).enumerate() {
            let [half, upper, elbow_half, fore, hand] = arm;
            let (shoulder, elbow, wrist) = (pose.at[upper], pose.at[fore], pose.at[hand]);
            // The elbow looks where it looked; of a straight arm, where its back is.
            let pole = (elbow - (shoulder + wrist) * 0.5) + pose.turn[upper] * Vec3::Z * 0.02;
            let seen = chest.inverse();
            let risen = side.arm.collar + anatomy::girdle(seen * (elbow - shoulder), side.arm.side).0 * (side.arm.shoulder - side.arm.collar);
            let goal = (risen + seen * (wrist - shoulder)).lerp(seen * (wrist - from), does.bound);
            let Reach { collar, blade, shoulder: s, elbow: e, wrist: w } = side.arm.reach(goal, seen * pole);
            (at[same[upper]], at[same[fore]], at[same[hand]]) = (from + chest * s, from + chest * e, from + chest * w);
            at[side.collar] = from + chest * side.arm.collar;
            (turn[side.collar], turn[side.blade]) = (chest * collar * side.hangs[0].inverse(), chest * blade * side.hangs[1].inverse());
            at[side.blade] = at[side.collar] + turn[side.collar] * (self.rest[side.blade] - self.rest[side.collar]);
            // Between neck and shoulder a muscle swells when the arm goes up; without it there is a hollow.
            let up = smooth(1.05, 2.88, Vec3::NEG_Y.angle_between(e - s));
            let still = from + chest * (self.made[side.blade] - self.made[same[CHEST]]);
            at[side.muscle] = still.lerp(at[side.blade], 0.5) + chest * Vec3::new(side.arm.side * 0.2, 1.0, 0.15) * self.lifts * up;
            turn[side.muscle] = self.between(&turn, same[CHEST], side.blade);
            let bring = |from: Vec3, to: Vec3, turn: Quat| Quat::from_rotation_arc(from.normalize_or(Vec3::NEG_Y), to.normalize_or(Vec3::NEG_Y)) * turn;
            turn[same[upper]] = bring(elbow - shoulder, chest * (e - s), pose.turn[upper]);
            turn[same[fore]] = bring(wrist - elbow, chest * (w - e), pose.turn[fore]);
            turn[side.twist] = anatomy::half_twist(turn[same[fore]], turn[same[hand]], (self.rest[same[hand]] - self.rest[same[fore]]).normalize_or(Vec3::NEG_Y));
            at[side.twist] = at[same[fore]].lerp(at[same[hand]], 0.5);
            (at[same[half]], at[same[elbow_half]]) = (at[same[upper]], at[same[fore]]);
            turn[same[half]] = self.between(&turn, side.blade, same[upper]);
            turn[same[elbow_half]] = self.between(&turn, same[upper], same[fore]);
            let palm = turn[same[hand]] * self.stance[same[hand]];
            for (k, b) in side.fingers.into_iter().enumerate() {
                let [hangs, flat, grip] = self.shapes.map(|s| s[k]);
                let q = hangs.slerp(flat, does.flat).slerp(grip, (does.grip + if k > 2 { does.wrap * [0.0, 0.6, 1.0][k % 3] } else { 0.0 }).min(1.0));
                let round = (BALL.0[k / 3] + if k > 2 { BALL.1 * [0.0, 0.6, 1.0][k % 3] } else { 0.0 }).min(1.0);
                let q = if does.ball > 0.0 { q.slerp(flat.slerp(grip, round), does.ball) } else { q };
                let q = if i == 0 { Quat::from_xyzw(q.x, -q.y, -q.z, q.w) } else { q };
                // The shape is told in the makers' pose, the turn from how the hand hangs.
                turn[b] = palm * q * self.stance[b].inverse();
            }
            if does.close > 0.0 {
                let of = |finger: usize| side.fingers[finger * 3];
                // Which way a finger leaves the hand, and what stands upright on the back of the hand.
                let goes = |finger: usize, turn: &[Quat]| turn[of(finger)] * (self.rest[side.fingers[finger * 3 + 1]] - self.rest[of(finger)]);
                let knuckles = self.rest[of(4)] - self.rest[of(1)];
                let middle = goes(2, &turn);
                let up = (turn[same[hand]] * knuckles).cross(middle).normalize_or(Vec3::Y);
                let level = |v: Vec3| (v - up * v.dot(up)).normalize_or(Vec3::X);
                for finger in [1, 3, 4] {
                    let (from, to) = (level(goes(finger, &turn)), level(middle));
                    let round = Quat::from_axis_angle(up, from.cross(to).dot(up).atan2(from.dot(to)) * does.close);
                    for b in &side.fingers[finger * 3..finger * 3 + 3] {
                        turn[*b] = round * turn[*b];
                    }
                }
            }
            for b in side.fingers {
                let on = self.parents[b];
                at[b] = at[on] + turn[on] * (self.rest[b] - self.rest[on]);
            }
        }
        if let Some((skull, all)) = &self.face {
            let head = same[HEAD];
            for (i, b) in all.iter().enumerate() {
                let (to, by) = face.map_or((skull.middle[i], Quat::IDENTITY), |f| f[i]);
                (at[*b], turn[*b]) = (at[head] + turn[head] * (to - self.made[head]), turn[head] * by);
            }
        }
        for leg in LEGS {
            let [half, thigh, knee_half, shin, ..] = leg;
            turn[same[half]] = self.between(&turn, same[HIPS], same[thigh]);
            turn[same[knee_half]] = self.between(&turn, same[thigh], same[shin]);
            for b in leg {
                long[same[b]] = pose.long[b];
            }
        }
        let mut all: Vec<Transform> = at.into_iter().zip(turn).zip(long).map(|((at, turn), long)| Transform { translation: at, rotation: turn, scale: Vec3::new(1.0, long, 1.0) }).collect();
        all[same[CHEST]].scale += WIDENS * pose.air;
        all
    }

    /// Half way between two bones, from how they were made and not from how they stand.
    fn between(&self, turn: &[Quat], near: usize, far: usize) -> Quat {
        (turn[near] * self.stance[near]).slerp(turn[far] * self.stance[far], 0.5)
    }

    /// How a hand has to be turned for its fingers to point there and its thumb to be on that side.
    pub fn hand_to(&self, side: usize, fingers: Vec3, thumb: Vec3) -> Quat {
        let at = |finger: usize| self.rest[self.names.iter().position(|n| *n == format!("f{finger}_1_{}", ["l", "r"][side])).unwrap_or(0)];
        let turned = |ahead: Vec3, up: Vec3| {
            let ahead = ahead.normalize_or(Vec3::NEG_Z);
            let across = ahead.cross(up).normalize_or(Vec3::X);
            Quat::from_mat3(&Mat3::from_cols(across, across.cross(ahead), -ahead))
        };
        turned(fingers, thumb) * turned(at(3) - self.rest[self.hand(side)], at(2) - at(5)).inverse()
    }

    /// Where the wrist is of a hand that has a ball in its palm. `fingers` and `thumb`: where they point, as for `hand_to`.
    pub fn under_ball(&self, side: usize, ball: Vec3, fingers: Vec3, thumb: Vec3) -> Vec3 {
        let ahead = fingers.normalize_or(Vec3::NEG_Z);
        let thumb = thumb.reject_from_normalized(ahead).normalize_or(Vec3::Y);
        let off = if side == 0 { ahead.cross(thumb) } else { thumb.cross(ahead) };
        let long = self.rest[self.sides[side].fingers[6]].distance(self.rest[self.hand(side)]);
        ball - ahead * long * IN_PALM.x - thumb * IN_PALM.y - off * IN_PALM.z
    }

    /// Where a hand is among the bones: left 0, right 1.
    pub fn hand(&self, side: usize) -> usize {
        self.same[ARMS[side][4]]
    }

    /// Where the shoes press on the ground: under each heel and under each ball of the foot, and how large that is.
    pub fn soles(&self, now: &[Transform]) -> [Vec4; 4] {
        std::array::from_fn(|i| {
            let [.., foot, toe] = LEGS[i / 2];
            let (b, ahead) = if i % 2 == 0 { (self.same[foot], 0.035) } else { (self.same[toe], 0.0) };
            // A finger's breadth over the sole, whatever the foot does.
            let at = now[b].translation + now[b].rotation * Vec3::new(0.0, 0.03 - self.rest[b].y, ahead);
            at.extend(0.045)
        })
    }

    pub fn skull(&self) -> Option<&Skull> {
        self.face.as_ref().map(|f| &f.0)
    }

    pub fn neck_made(&self) -> Vec3 {
        self.made[self.same[NECK]]
    }
}

impl Bare {
    #[cfg(test)]
    pub fn bones_only(whose: usize, frame: Frame) -> Self {
        Self { whose, unpainted: default(), folds: None, frame, pieces: vec![], far: vec![] }
    }

    /// What there is to hang up: the new body, and on its head what whoever was chosen has on theirs, the colours of the face, eyes,
    /// lashes and hair. The head is the page's own, so all of it fits once it is as large and in the same place.
    ///
    /// `far`: 0 for all of it, else one of the lighter shapes.
    pub fn worn(&self, figure: &Figure, far: usize) -> Vec<Piece> {
        let mut all = if far == 0 { self.pieces.clone() } else { self.far[far - 1].1.clone() };
        // The hands in the tone of whoever was chosen, with their folds and nails; `skin.rs` mixes it.
        if let Some([skin, relief]) = &figure.hand {
            let paint = &mut all[2].paint;
            (paint.base_color, paint.base_color_texture, paint.normal_map_texture) = (Color::WHITE, Some(skin.clone()), Some(relief.clone()));
        }
        let Some(sees) = self.frame.sees else { return all };
        if let Some(face) = figure.pieces.iter().find(|p| p.skin && p.head) {
            all[1].paint = face.paint.clone();
            all[1].paint.base_color_texture = Some(self.unpainted.clone());
            // From 3 m on nobody sees them.
            if far == 0 && self.folds.is_some() {
                all[1].paint.normal_map_texture = self.folds.clone();
            }
        }
        // From 9 m on nobody sees an eye that is not painted.
        if far > 1 {
            return all;
        }
        // The game makes heads a little larger than the page: what is on this one is measured by the eyes.
        let mut eyes = figure.pieces.iter().filter(|p| p.head && !p.skin && p.fine).filter_map(|p| middle(&p.mesh));
        let (Some(l), Some(r)) = (eyes.next(), eyes.next()) else { return all };
        let size = sees[0].distance(sees[1]) / l.distance(r).max(0.01);
        let mut which = 0;
        for piece in figure.pieces.iter().filter(|p| p.head && !p.skin && p.fine) {
            let mut piece = piece.clone();
            // Behind the two eyes come the lashes: each goes with the lid it grows on.
            let mut grows = vec![];
            if let Some(VertexAttributeValues::Float32x3(points)) = piece.mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
                // Each ball in its own socket, if the head says how large they are.
                let (from, to, size) = match self.frame.ball {
                    Some(wide) if which < 2 => ([l, r][which], sees[which], wide / width(points).max(0.01)),
                    _ => ((l + r) * 0.5, (sees[0] + sees[1]) * 0.5, size),
                };
                points.iter_mut().for_each(|p| *p = ((Vec3::from(*p) - from) * size + to).to_array());
                if let Some(face) = self.frame.face.as_ref().filter(|_| piece.fine && which == 2) {
                    grows = points.iter().map(|p| face.1[lid_of(Vec3::from(*p), sees)] as u16).collect();
                }
            }
            if let Some(VertexAttributeValues::Uint16x4(index)) = piece.mesh.attribute_mut(Mesh::ATTRIBUTE_JOINT_INDEX) {
                // The first two that are fine are the eyes, left and right: they turn by themselves.
                let own = self.frame.face.as_ref().filter(|_| piece.fine && which < 2).map(|f| f.1[EYES[which]]);
                let on = own.unwrap_or(self.frame.same[HEAD]) as u16;
                index.iter_mut().enumerate().for_each(|(n, i)| *i = [grows.get(n).copied().unwrap_or(on), 0, 0, 0]);
            }
            if which < 2 {
                in_its_shade(&mut piece.mesh, self.frame.lashes.iter().map(|l| l.at));
            }
            // Whoever's lashes were set by hand has them just before the lid, and they go with all that moves its edge.
            if piece.fine && which == 2 && !self.frame.lashes.is_empty() && (self.frame.lashes.len()..2 * UPPER).contains(&piece.mesh.count_vertices()) {
                let upper = self.frame.lashes.len();
                let mut lashes = self.frame.lashes.clone();
                // The lower ones stand where the head has them, on the lower lid.
                if let Some(points) = piece.mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) {
                    let on = |n: usize| grows.get(n).copied().unwrap_or(self.frame.same[HEAD] as u16);
                    lashes.extend(points.iter().enumerate().skip(upper).map(|(n, p)| Lash { at: Vec3::from(*p), bones: [on(n), 0, 0, 0], much: [1.0, 0.0, 0.0, 0.0] }));
                }
                piece.mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, lashes.iter().map(|l| l.at).collect::<Vec<_>>());
                piece.mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(lashes.iter().map(|l| l.bones).collect()));
                piece.mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, lashes.iter().map(|l| l.much).collect::<Vec<_>>());
                if self.frame.ball.is_some() {
                    piece.mesh = single(&lashes, upper, piece.mesh.asset_usage);
                    soften(&mut piece.paint);
                }
            }
            which += usize::from(piece.fine);
            all.push(piece);
        }
        all
    }
}

/// Whether brow and lids shade the eyes. The switch `lid_shade` says so, at the start.
pub static LID_SHADE: AtomicBool = AtomicBool::new(true);

/// Gives an eyeball the shade of its own lid. `lashes`: the strip of both eyes' upper ones, as every head has it.
pub fn in_its_shade(ball: &mut Mesh, lashes: impl Iterator<Item = Vec3>) {
    let Some(at) = middle(ball).filter(|_| LID_SHADE.load(Ordering::Relaxed)) else { return };
    let edge: Vec<Vec3> = lashes.take(UPPER).step_by(ROW).filter(|l| l.x * at.x > 0.0).collect();
    if let Some(shade) = ball.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).map(|all| all.iter().map(|p| under_lid(Vec3::from(*p), &edge)).collect::<Vec<_>>()) {
        ball.insert_attribute(Mesh::ATTRIBUTE_COLOR, shade);
    }
}

/// What is left of the light on an eyeball at `at`, in red, green and blue. `edge`: where the lashes of the upper lid stand. Brow and lid keep
/// the sky off: most right beneath the lid, nothing 7 mm further down. What gets in has touched skin, and so is a little red.
fn under_lid(at: Vec3, edge: &[Vec3]) -> [f32; 4] {
    let Some(lid) = edge.iter().min_by(|a, b| (a.x - at.x).abs().total_cmp(&(b.x - at.x).abs())) else { return [1.0; 4] };
    // Beside the corners there is only lid.
    let down = (lid.y - at.y) - (lid.x - at.x).abs();
    let open = (down / 0.007).clamp(0.0, 1.0);
    let light = 0.30 + 0.70 * open * open * (3.0 - 2.0 * open);
    [light, light.powf(1.10), light.powf(1.16), 1.0]
}

/// Lashes one by one, thin and running out to nothing. The head has them as one closed strip: over a shut eye that was a black bar,
/// and from the side a black patch in the corner of an open one. `upper`: how many of the rows' points are of the upper lid.
fn single(rows: &[Lash], upper: usize, usage: bevy::asset::RenderAssetUsages) -> Mesh {
    let (mesh, from) = apart(&rows.iter().map(|l| l.at).collect::<Vec<_>>(), upper, thick(), usage);
    let much = |(n, t): &(usize, f32)| std::array::from_fn::<f32, 4, _>(|i| rows[*n].much[i] + (rows[n + ROW].much[i] - rows[*n].much[i]) * t);
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(from.iter().map(|(n, _)| rows[*n].bones).collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, from.iter().map(much).collect::<Vec<_>>())
}

/// The points of the strip from the root to the end of a lash.
const ROW: usize = 3;
/// How many points the strip of the upper lashes of both eyes has in every head. Whatever follows is that of the lower ones (lidskin.py).
pub const UPPER: usize = 240;
/// Whether the shader keeps lashes a dot wide. The switch `soft_lashes` says so, at the start.
pub static SOFT_LASHES: AtomicBool = AtomicBool::new(true);
/// How wide a lash is in the world: nothing, for the shader makes it as wide as it has to be; or as wide as it is.
pub fn thick() -> f32 {
    if SOFT_LASHES.load(Ordering::Relaxed) { 0.0 } else { 1.0 }
}
/// What lashes are painted with in the world: soft ones are seen through.
pub fn soften(paint: &mut StandardMaterial) {
    if SOFT_LASHES.load(Ordering::Relaxed) {
        paint.alpha_mode = AlphaMode::Blend;
        // As much of the sky as skin throws back made them gray by day: that is as bright as they are themselves.
        paint.reflectance = 0.1;
    }
}

/// Points of one lash: two at each of its steps and one at its end.
const LASH: usize = 9;

/// The strips of both eyes as single lashes, and what each of their points was made of: the point of the strip it stands on, and how far on to
/// the next row. The strip only says where they stand and which way is out; a lash itself goes out, bends up (on the lower lid down) and leans
/// to its neighbour, as in life: 8 to 10 mm above, half of that below, longest past the middle. `thick`: times as wide as they are;
/// with 0 both edges lie in its middle, and the tangent says which way it runs, half how wide it is, in millimetres, and which edge this is.
pub fn apart(strip: &[Vec3], upper: usize, thick: f32, usage: bevy::asset::RenderAssetUsages) -> (Mesh, Vec<(usize, f32)>) {
    let (mut at, mut made, mut corners, mut runs) = (vec![], vec![], vec![], vec![]);
    // Soft ones cover only as much as they are wide, so there are as many as on a real lid (156 above), and they get thin only toward the end.
    let soft = thick == 0.0;
    for (begins, ends, low, each) in [(0, upper, false, if soft { 4 } else { 3 }), (upper, strip.len(), true, 2)] {
        let eye = (ends - begins) / 2;
        for side in 0..2 {
            let begins = begins + side * eye;
            let rows = eye / ROW;
            if rows < 2 {
                continue;
            }
            // Toward the ear, and whether the rows go there.
            let out = strip[begins].x.signum();
            let goes_out = strip[begins + (rows - 1) * ROW].x.abs() > strip[begins].x.abs();
            for i in 0..(rows - 1) * each {
                let any = |k: f32| ((i + side * 97 + usize::from(low) * 31) as f32 * k).sin();
                let t = ((i % each) as f32 + 0.5 + any(12.9898) * 0.35) / each as f32;
                let from = begins + i / each * ROW;
                let place = |k: usize| strip[from + k].lerp(strip[from + ROW + k], t);
                let along = (strip[from + ROW] - strip[from]).normalize_or(Vec3::X);
                let share = (i as f32 + 0.5) / ((rows - 1) * each) as f32;
                let share = if goes_out { share } else { 1.0 - share };
                let (root, ahead) = (place(0), ((place(2) - place(0)) * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::NEG_Z));
                // Shortest by the nose, longest at two thirds.
                let long = (if low { 0.0042 } else { 0.0088 }) * (0.55 + 0.45 * (1.0 - ((share - 0.68) / 0.68).powi(2)).max(0.0)) * (0.88 + 0.16 * any(78.233));
                let (first_up, last_up) = if low { (-0.20, -0.80) } else { (-0.30, 0.95 + 0.12 * any(4.7)) };
                // They lean away from the nose more and more, and a few together to one another.
                let fan = Vec3::X * out * (share - 0.30) * 0.75 + along * (((i / 4) as f32 * 2.4).sin() * 0.10 + any(37.719) * 0.12);
                let first = at.len() as u16;
                let (mut now, mut way) = (root, ahead);
                for step in 0..=4 {
                    let u = step as f32 / 4.0;
                    let wide = 1.0 - if soft { u * u } else { u } * 0.75;
                    if step < 4 {
                        let half = along * 0.00010 * thick * wide;
                        at.extend([(now - half).to_array(), (now + half).to_array()]);
                        let up: f32 = first_up + (last_up - first_up) * (u + 0.125);
                        way = (ahead * up.cos() + Vec3::Y * up.sin() + fan * (0.4 + u)).normalize_or(ahead);
                        now += way * long / 4.0;
                        runs.extend([-1.0, 1.0].map(|side| (way * 0.10 * wide).extend(side).to_array()));
                    } else {
                        at.push(now.to_array());
                        runs.push((way * 0.10 * wide).extend(1.0).to_array());
                    }
                }
                made.extend([(from, t); LASH]);
                corners.extend([0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6, 6, 5, 7, 6, 7, 8].map(|c| first + c));
            }
        }
    }
    let n = at.len();
    let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.5, -0.866]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.040, 0.025, 0.018, 1.0]; n])
        .with_inserted_indices(bevy::mesh::Indices::U16(corners));
    (if thick > 0.0 { mesh } else { mesh.with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, runs) }, made)
}

/// On which lid a lash grows, by where it is: above the middle of its eye, or below.
fn lid_of(at: Vec3, sees: [Vec3; 2]) -> usize {
    let eye = usize::from(at.distance_squared(sees[1]) < at.distance_squared(sees[0]));
    if at.y >= sees[eye].y { LIDS[eye] } else { LOWS[eye] }
}

/// How wide something is, from left to right.
fn width(points: &[[f32; 3]]) -> f32 {
    let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p[0]), high.max(p[0])));
    high - low
}

/// The middle of what a piece takes up.
fn middle(mesh: &Mesh) -> Option<Vec3> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(Vec3::from(*p)), high.max(Vec3::from(*p))));
    (!points.is_empty()).then_some((low + high) * 0.5)
}

pub struct BonesPlugin;

impl Plugin for BonesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, fetch);
    }
}

type Parts = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

/// How many metres off the lighter shapes begin that there are files for: `far` in islander-mara.json.
fn lighter(said: &str) -> Vec<u32> {
    let said: serde_json::Value = serde_json::from_str(said).unwrap_or_default();
    said["far"].as_array().map_or(vec![], |all| all.iter().filter_map(|n| n.as_u64().map(|n| n as u32)).collect())
}

/// What is on its way: whose, and the parts.
#[derive(Default)]
struct Coming {
    whose: Option<usize>,
    parts: Parts,
    pictures: Vec<Handle<Image>>,
    useless: bool,
    /// All there but the shade in its hollows: the skin of each shape, near to far.
    work: Option<(Bare, Task<Vec<Mesh>>)>,
}

type Shelves<'w> = (Res<'w, AssetServer>, Res<'w, Assets<Mesh>>, Res<'w, Assets<StandardMaterial>>, ResMut<'w, Assets<Image>>);

/// One's own, and those of the three who are to live on the island.
fn fetch(mut commands: Commands, switches: Res<Switches>, figure: Option<ResMut<Figure>>, bare: Option<Res<Bare>>, mut folk: ResMut<Folk>, mut shelves: Shelves, mut coming: Local<[Coming; 4]>, mut were: Local<Option<bool>>) {
    if !switches.on("new_bones") {
        return;
    }
    // Switched while playing: whoever looks different then is fetched again.
    let anew = switches.on("new_heads");
    if were.replace(anew).is_some_and(|w| w != anew) {
        for whose in (0..WHOSE.len()).filter(|w| ANEW[*w].is_some()) {
            coming[whose] = default();
            folk.bare[whose] = None;
        }
    }
    // One's own figure keeps the body of today, unless this trial is on as well.
    if switches.on("own_new_bones") && let Some(mut figure) = figure {
        let whose = WHOSE.iter().position(|w| w.0 == figure.head).unwrap_or(0);
        if bare.is_none_or(|b| b.whose != whose) && let Some(made) = read(&mut coming[3], whose, false, &figure.joints, &mut shelves) {
            commands.insert_resource(made);
            figure.set_changed();
        }
    }
    for whose in 0..WHOSE.len() {
        // Its files need not wait until the figure is shaped.
        if folk.wanted[whose] && folk.bare[whose].is_none() {
            begin(&mut coming[whose], whose, anew, &shelves.0);
        }
        let made = folk.figures[whose].as_ref().filter(|_| folk.bare[whose].is_none()).and_then(|figure| read(&mut coming[whose], whose, anew, &figure.joints, &mut shelves));
        if made.is_some() {
            folk.bare[whose] = made;
        }
    }
}

/// Sends for its files.
fn begin(coming: &mut Coming, whose: usize, anew: bool, assets: &AssetServer) {
    if coming.whose == Some(whose) {
        return;
    }
    let (file, said, tufts) = whom(whose, anew);
    let lighter = lighter(said);
    let mut parts = vec![];
    for (file, all) in std::iter::once((format!("things/people/{file}.glb"), (0..PIECES).chain([MOUTH, STRANDS]).collect::<Vec<_>>())).chain(lighter.iter().map(|n| (format!("things/people/{file}{n}.glb"), (0..FAR_PIECES).collect()))) {
        parts.extend(all.into_iter().map(|i| (assets.load(GltfAssetLabel::Primitive { mesh: 0, primitive: i }.from_asset(file.clone())), assets.load(format!("{file}#Material{i}/std")))));
    }
    if anew && COARSER[whose] {
        let file = format!("things/people/{file}.glb");
        parts.push((assets.load(GltfAssetLabel::Primitive { mesh: 0, primitive: COARSE }.from_asset(file.clone())), assets.load(format!("{file}#Material{COARSE}/std"))));
    }
    let mut pictures = [tufts, file].map(|p| assets.load(format!("things/people/skin/{p}.png"))).to_vec();
    if let Some(folds) = FOLDS[whose].filter(|_| anew) {
        // Numbers, not colours.
        pictures.push(assets.load_builder().with_settings(|s: &mut bevy::image::ImageLoaderSettings| s.is_srgb = false).load(format!("things/people/skin/{folds}.png")));
    }
    *coming = Coming { whose: Some(whose), parts, pictures, useless: false, work: None };
}

/// The body of one of `WHOSE`, once all of it is there. `like`: whose arms and legs hang the way this one's shall.
fn read(coming: &mut Coming, whose: usize, anew: bool, like: &Places, (assets, meshes, paints, images): &mut Shelves) -> Option<Bare> {
    if coming.useless && coming.whose == Some(whose) {
        return None;
    }
    if coming.whose == Some(whose) && let Some((_, work)) = &mut coming.work {
        let shaded = check_ready(work)?;
        let (mut bare, _) = coming.work.take()?;
        for (shape, skin) in std::iter::once(&mut bare.pieces).chain(bare.far.iter_mut().map(|(_, shape)| shape)).zip(shaded) {
            shape[1].mesh = skin;
        }
        return Some(bare);
    }
    let (file, said, _) = whom(whose, anew);
    let lighter = lighter(said);
    let near = PIECES + 2;
    begin(coming, whose, anew, assets);
    // One file that is not to be had, and there will never be a body: once is enough to say so.
    let lost = |of: bevy::asset::UntypedAssetId| assets.get_load_state(of).is_some_and(|s| s.is_failed());
    if coming.parts.iter().any(|(mesh, paint)| lost(mesh.id().untyped()) || lost(paint.id().untyped())) || coming.pictures.iter().any(|p| lost(p.id().untyped())) {
        warn!("something of {file} could not be read: today's body stays");
        coming.useless = true;
        return None;
    }
    // Asked first: a body is large, and is copied only once all of it is there.
    if !coming.parts.iter().all(|(mesh, paint)| meshes.contains(mesh) && paints.contains(paint)) || coming.pictures.iter().any(|p| !assets.is_loaded(p)) {
        return None;
    }
    let mut pieces: Vec<Piece> = coming
        .parts
        .iter()
        .enumerate()
        .filter_map(|(i, (mesh, paint))| {
            let fine = (PIECES..near).contains(&i);
            let skin = matches!(if i < near { i } else { (i - near) % FAR_PIECES }, 1 | 2) && !fine;
            Some(Piece { mesh: meshes.get(mesh)?.clone(), paint: paints.get(paint)?.clone(), skin, head: fine, fine, hand: None })
        })
        .collect();
    // The engine throws the weights away if the file has no skeleton, and a piece without them stops the game.
    if pieces.iter().any(|p| p.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).is_none()) {
        warn!("the new bones hold nothing: {file}.glb came without its weights");
        coming.useless = true;
        return None;
    }
    let Some(frame) = Frame::new(said, like) else {
        warn!("the new bones cannot be read");
        coming.useless = true;
        return None;
    };
    info!("new bones, {file}: {} of them instead of {}, {} triangles, eyes at {:.3} m of {EYE_HEIGHT}", frame.names.len(), BONES.len(), pieces.iter().filter_map(|p| p.mesh.indices()).map(|i| i.len() / 3).sum::<usize>(), frame.eyes.y);
    let coarse = if anew && COARSER[whose] { pieces.pop() } else { None };
    let mut far = vec![];
    for (k, from) in lighter.iter().enumerate().rev() {
        let mut shape = pieces.split_off(near + FAR_PIECES * k);
        // As dull as the strands close by: with the usual shine short hair turned gray at 3 m.
        if anew && let Some(hair) = shape.last_mut() {
            (hair.paint.reflectance, hair.paint.perceptual_roughness) = if TUFTS[whose] == "tufts-curls" { (0.10, 0.85) } else { (0.25, 0.7) };
        }
        far.insert(0, (*from as f32, shape));
    }
    // No open sky inside a mouth: mirrored there, it made the tongue blue.
    pieces[PIECES].paint.reflectance = 0.12;
    // Without smaller pictures for afar hair glitters like salt.
    let pair = (images.get(&coming.pictures[0]).and_then(crate::ui::from_afar), images.get(&coming.pictures[1]).and_then(crate::ui::from_afar));
    let (Some(tufts), Some(unpainted)) = pair else {
        warn!("the pictures of hair and skin for {file} are not what they should be");
        coming.useless = true;
        return None;
    };
    let folds = coming.pictures.get(2).and_then(|p| images.get(p)).and_then(crate::ui::from_afar).map(|p| images.add(p));
    let (tufts, unpainted) = (images.add(tufts), images.add(unpainted));
    let paint = &mut pieces[PIECES + 1].paint;
    (paint.base_color_texture, paint.alpha_mode) = (Some(tufts), AlphaMode::Mask(0.6));
    (paint.double_sided, paint.cull_mode, paint.reflectance) = (true, None, 0.25);
    if TUFTS[whose] == "tufts-curls" {
        // Curls look every way at once: in the sun each that faces it was a white dot on black hair.
        (paint.reflectance, paint.perceptual_roughness) = (0.10, 0.85);
    }
    // Once more over it, soft: what is finer than a point on the screen is seen through. Cut hard, a beard was blots.
    // The sea is seen through as well: the push has it drawn before the hair.
    if let (Some(mut coarse), Some((_, first))) = (coarse, far.first_mut()) {
        coarse.paint = pieces[PIECES + 1].paint.clone();
        (coarse.head, coarse.fine) = (true, true);
        if let Some(closed) = first.last_mut() {
            closed.head = true;
        }
        first.push(coarse);
    }
    let mut soft = pieces[PIECES + 1].clone();
    (soft.paint.alpha_mode, soft.paint.depth_bias) = (AlphaMode::Blend, 1000.0);
    pieces.push(soft);
    let bare = Bare { whose, unpainted, folds, frame, pieces, far };
    if !super::hollows::ON.load(Ordering::Relaxed) {
        return Some(bare);
    }
    // Chin, nose and the brim of the hat keep the sky off a face, and the collar off a neck. That takes a third of a second, so it is done beside the pictures.
    let shapes: Vec<[Mesh; 2]> = std::iter::once(&bare.pieces).chain(bare.far.iter().map(|(_, shape)| shape)).map(|shape| [shape[1].mesh.clone(), shape[0].mesh.clone()]).collect();
    let work = AsyncComputeTaskPool::get().spawn(async move {
        let begun = std::time::Instant::now();
        let shaded = shapes.into_iter().enumerate().map(|(far, [mut skin, suit])| {
            super::hollows::shade(&mut skin, std::iter::once(&suit), super::hollows::SIDES / if far == 0 { 1 } else { 2 });
            skin
        });
        let shaded = shaded.collect();
        info!("the hollows of {file}: {:.0} ms, beside the pictures", begun.elapsed().as_secs_f32() * 1000.0);
        shaded
    });
    coming.work = Some((bare, work));
    None
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// What is said about the new head.
    pub fn anew(whose: usize) -> String {
        whom(whose, true).1.into()
    }

    /// Today's body, as `whole.rs` has it for the middle one.
    pub fn like() -> Places {
        let mut at = [Vec3::ZERO; 27];
        let bare: serde_json::Value = serde_json::from_str(WHOSE[0].2).unwrap();
        let names: Vec<&str> = bare["bones"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
        for (i, name) in SAME.iter().enumerate() {
            let v = &bare["made"][names.iter().position(|n| n == name).unwrap()];
            at[i] = Vec3::new(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32, v[2].as_f64().unwrap() as f32);
        }
        for (arm, sign) in ARMS.into_iter().zip([-1.0, 1.0]) {
            let [half, upper, elbow_half, fore, hand] = arm;
            at[half] = at[upper];
            at[fore] = at[upper] + Vec3::new(sign * 0.03, -0.27, 0.01);
            at[elbow_half] = at[fore];
            at[hand] = at[fore] + Vec3::new(sign * 0.02, -0.23, -0.03);
        }
        at
    }

    fn still(at: Places) -> Pose {
        Pose { at, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 }
    }

    /// The bones of the face go with the head, and at rest nothing of it is moved from how it was made.
    #[test]
    fn lashes_are_thin_and_stay_on_their_own_eye() {
        // Two strips of ten rows, 4 mm wide.
        let strip: Vec<Vec3> = [-0.04_f32, 0.02]
            .iter()
            .flat_map(|x| (0..10).flat_map(move |row| (0..3).map(move |k| Vec3::new(x + row as f32 * 0.002, 1.6, -0.07 - k as f32 * 0.002))))
            .collect();
        let (mesh, made) = super::apart(&strip, 60, 1.0, bevy::asset::RenderAssetUsages::default());
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
        assert_eq!((points.len(), made.len()), (2 * 9 * 3 * 9, 2 * 9 * 3 * 9));
        for (lash, from) in points.chunks_exact(9).zip(made.chunks_exact(9)) {
            let (root, end) = (Vec3::from(lash[0]), Vec3::from(lash[8]));
            assert!((0.003..0.011).contains(&root.distance(end)) && end.y > root.y && end.z < root.z, "upper ones go out and up: {root} {end}");
            assert!(Vec3::from(lash[0]).distance(Vec3::from(lash[1])) < 0.0003);
            assert!(lash.iter().zip(from).all(|(p, (n, _))| (p[0] > 0.0) == (*n >= 30) && n + 3 < 60));
        }
        let (mesh, _) = super::apart(&strip, 0, 1.0, bevy::asset::RenderAssetUsages::default());
        for lash in mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap().chunks_exact(9) {
            assert!(lash[8][1] < lash[0][1] && Vec3::from(lash[0]).distance(Vec3::from(lash[8])) < 0.006, "lower ones go down, and are short");
        }
    }

    /// Soft ones are as many, and say for the shader which way they run and how thick they are: a tenth of a millimetre to either side.
    #[test]
    fn soft_lashes_say_how_wide_they_are() {
        let strip: Vec<Vec3> = (0..20).flat_map(|row| (0..3).map(move |k| Vec3::new(0.02 + row as f32 * 0.002, 1.6, -0.07 - k as f32 * 0.002))).collect();
        let (mesh, _) = super::apart(&strip, 60, 0.0, bevy::asset::RenderAssetUsages::default());
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
        let Some(VertexAttributeValues::Float32x4(runs)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT) else { panic!("no tangents") };
        assert_eq!(points.len(), runs.len());
        for (lash, runs) in points.chunks_exact(9).zip(runs.chunks_exact(9)) {
            for step in 0..4 {
                let (one, other) = (Vec4::from(runs[2 * step]), Vec4::from(runs[2 * step + 1]));
                assert!(lash[2 * step] == lash[2 * step + 1] && one.w == -1.0 && other.w == 1.0 && one.truncate() == other.truncate());
                let goes = Vec3::from(lash[2 * step + 2]) - Vec3::from(lash[2 * step]);
                assert!(goes.normalize().dot(one.truncate().normalize()) > 0.99 && (0.02..0.101).contains(&one.truncate().length()), "{goes} {one}");
            }
        }
    }

    /// Right beneath the upper lid an eye is dark, by the lower one it is not, and from one to the other nothing jumps.
    #[test]
    fn an_eye_lies_in_the_shade_of_its_lid() {
        for whose in 0..3 {
            let frame = Frame::new(whom(whose, true).1, &like()).unwrap();
            let sees = frame.sees.unwrap();
            for (side, eye) in sees.iter().enumerate() {
                let edge: Vec<Vec3> = frame.lashes.iter().step_by(ROW).map(|l| l.at).filter(|at| (at.x > 0.0) == (side == 1)).collect();
                assert_eq!(edge.len(), UPPER / ROW / 2);
                let lid = edge.iter().min_by(|a, b| (a.x - eye.x).abs().total_cmp(&(b.x - eye.x).abs())).unwrap().y;
                let down: Vec<f32> = (0..=40).map(|mm| under_lid(Vec3::new(eye.x, lid - mm as f32 * 0.00025, eye.z), &edge)[0]).collect();
                assert!(down[0] < 0.40 && down[40] > 0.95 && down.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 0.06), "{}: {down:?}", WHOSE[whose].0);
            }
        }
        assert_eq!(under_lid(Vec3::ZERO, &[]), [1.0; 4]);
    }

    #[test]
    fn lashes_grow_on_their_own_lid() {
        let sees = [Vec3::new(-0.03, 1.62, -0.08), Vec3::new(0.03, 1.62, -0.08)];
        let at = |x: f32, y: f32| lid_of(Vec3::new(x, y, -0.09), sees);
        assert_eq!([at(-0.04, 1.625), at(0.02, 1.626), at(-0.02, 1.614), at(0.04, 1.613)], [LIDS[0], LIDS[1], LOWS[0], LOWS[1]]);
    }

    /// Whoever it is, the bones are the same ones in the same order, the eyes are where everybody's are, and everything is there.
    #[test]
    fn all_three_can_stand_up() {
        let names = Frame::new(WHOSE[0].2, &like()).unwrap().names;
        for (who, file, said) in WHOSE.into_iter().chain((0..3).filter(|w| ANEW[*w].is_some()).map(|w| (WHOSE[w].0, whom(w, true).0, whom(w, true).1))) {
            let frame = Frame::new(said, &like()).unwrap_or_else(|| panic!("{who}"));
            assert_eq!(frame.names, names, "{who}");
            assert!((frame.eyes.y - EYE_HEIGHT).abs() < 0.03, "{who}: eyes at {}", frame.eyes.y);
            assert!(frame.lashes.len() == 240 && frame.lashes.iter().all(|l| (l.much.iter().sum::<f32>() - 1.0).abs() < 0.02 && l.at.distance(frame.sees.unwrap()[usize::from(l.at.x > 0.0)]) < 0.035), "{who}: lashes");
            assert!(frame.face.is_some() && frame.sees.is_some() && lighter(said) == [3, 9, 25], "{who}");
            assert!((0.05..0.12).contains(&frame.places[LEGS[0][4]].y), "{who}: ankle at {}", frame.places[LEGS[0][4]].y);
            for n in ["", "3", "9", "25"] {
                assert!(std::path::Path::new(&format!("assets/things/people/{file}{n}.glb")).exists(), "{file}{n}");
            }
        }
        assert_eq!(WHOSE.map(|w| w.0), crate::world::faces::HEADS);
    }

    /// As the card does it, and 140 m from the middle of the world: there a thousandth too much weight is a hand's breadth. A face pulled as hard as it goes moves no lash by more than a centimetre and a half, nor away from its neighbour.
    #[test]
    fn lashes_stay_at_the_eye() {
        let shapes = crate::world::faces::Shapes::read().unwrap();
        for (whose, said) in (0..3).flat_map(|w| [(w, whom(w, false).1), (w, whom(w, true).1)]) {
            let who = WHOSE[whose].0;
            let frame = Frame::new(said, &like()).unwrap();
            let binds = frame.binds();
            for feels in std::iter::once(None).chain((0..crate::world::faces::FEELINGS.len()).map(Some)) {
                let mut face = crate::world::faces::Face::new(1);
                face.whose = whose;
                face.feel(feels, 1.0);
                (0..120).for_each(|_| face.step(1.0 / 60.0));
                let now = frame.carry(&still(frame.places), Default::default(), Some(&face.bones(&shapes, frame.skull().unwrap())));
                for (i, l) in frame.lashes.iter().enumerate() {
                    let off = Vec3::new(102.6, 5.4, 92.4);
                    let at = (0..4).map(|k| (now[l.bones[k] as usize].to_matrix().mul_mat4(&binds[l.bones[k] as usize]).transform_point3(l.at) + off) * l.much[k]).sum::<Vec3>() - off;
                    assert!((at - l.at).length() < 0.05, "{who}, {feels:?}: lash {i} is made at {} and comes to {at}; on {:?} by {:?}", l.at, l.bones.map(|b| &frame.names[b as usize]), l.much);
                }
            }
        }
    }

    /// The numbers of one part of a file: `what` of the first piece of the mesh or, with `paint`, of the one that wears it.
    fn read_from(file: &str, mesh: usize, paint: Option<&str>, what: &str) -> Vec<[f32; 4]> {
        let glb = std::fs::read(format!("assets/things/people/{file}.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let (told, all): (serde_json::Value, _) = (serde_json::from_slice(&glb[20..20 + long]).unwrap(), &glb[28 + long..]);
        let pieces = told["meshes"][mesh]["primitives"].as_array().unwrap();
        let piece = pieces.iter().find(|p| paint.is_none_or(|n| told["materials"][p["material"].as_u64().unwrap() as usize]["name"] == n)).unwrap();
        let of = &told["accessors"][if what == "indices" { &piece[what] } else { &piece["attributes"][what] }.as_u64().unwrap() as usize];
        let view = &told["bufferViews"][of["bufferView"].as_u64().unwrap() as usize];
        let wide = match of["type"].as_str().unwrap() { "SCALAR" => 1, "VEC3" => 3, _ => 4 };
        let kind = of["componentType"].as_u64().unwrap();
        let each = match kind { 5121 => 1, 5123 => 2, _ => 4 };
        let begins = (view["byteOffset"].as_u64().unwrap_or(0) + of["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let step = view["byteStride"].as_u64().map_or(each * wide, |s| s as usize);
        let number = |at: usize| match kind {
            5121 => all[at] as f32,
            5123 => u16::from_le_bytes(all[at..at + 2].try_into().unwrap()) as f32,
            5125 => u32::from_le_bytes(all[at..at + 4].try_into().unwrap()) as f32,
            _ => f32::from_le_bytes(all[at..at + 4].try_into().unwrap()),
        };
        (0..of["count"].as_u64().unwrap() as usize).map(|i| std::array::from_fn(|k| if k < wide { number(begins + i * step + k * each) } else { 0.0 })).collect()
    }

    /// How far a line from `from` along `on` runs to a triangle, if it meets it.
    fn meets(from: Vec3, on: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
        let (u, v) = (b - a, c - a);
        let p = on.cross(v);
        let whole = u.dot(p);
        if whole.abs() < 1e-14 {
            return None;
        }
        let t = from - a;
        let (x, q) = (t.dot(p) / whole, t.cross(u));
        let (y, far) = (on.dot(q) / whole, v.dot(q) / whole);
        (x >= -1e-4 && y >= -1e-4 && x + y <= 1.0002 && far > 0.0).then_some(far)
    }

    /// Lid against eyeball as the game puts them together, whatever size the page has made its heads: the skin lies over the iris and
    /// its bulge wherever it covers them, half shut, nearly shut and shut, and shut it covers them all.
    #[test]
    fn no_iris_comes_through_a_shut_lid() {
        let shapes = crate::world::faces::Shapes::read().unwrap();
        for (whose, larger) in (0..3).filter(|w| ANEW[*w].is_some()).flat_map(|w| [(w, 1.0), (w, 1.055)]) {
            let (file, said, _) = whom(whose, true);
            let who = WHOSE[whose].0;
            let page = |mesh: usize| {
                let points: Vec<[f32; 3]> = read_from(&format!("page/{who}"), mesh, None, "POSITION").iter().map(|p| [p[0] * larger, p[1] * larger, p[2] * larger]).collect();
                let n = points.len();
                let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0; 4]; n]))
                    .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0]; n]);
                Piece { hand: None, mesh, paint: default(), skin: false, head: true, fine: true }
            };
            let figure = Figure { head: who.into(), pieces: vec![page(1), page(2), page(3)], joints: like(), bulk: default(), eyes: Vec3::ZERO, hand: None, palm: None };
            let bare = Bare::bones_only(whose, Frame::new(said, &like()).unwrap());
            let (worn, frame) = (bare.worn(&figure, 0), &bare.frame);
            assert_eq!(worn.len(), 3, "{who}");
            // A head made anew has lower ones too.
            let low = if page(3).mesh.count_vertices() > UPPER { 2 * 23 * 2 * 9 } else { 0 };
            assert!(worn[2].mesh.count_vertices() == 2 * 39 * 4 * 9 + low, "{who}: lashes one by one");
            let skin = |what| read_from(file, 0, Some("Skin"), what);
            let (points, bones, much, corners) = (skin("POSITION"), skin("JOINTS_0"), skin("WEIGHTS_0"), skin("indices"));
            let (binds, skull) = (frame.binds(), frame.skull().unwrap());
            for shut in [0.5, 0.8, 1.0] {
                let mut face = crate::world::faces::Face::new(1);
                face.whose = whose;
                face.shut_by(shut);
                let now = frame.carry(&still(frame.places), Default::default(), Some(&face.bones(&shapes, skull)));
                let go = |at: Vec3, on: &[f32; 4], much: &[f32; 4]| (0..4).map(|k| now[on[k] as usize].to_matrix().mul_mat4(&binds[on[k] as usize]).transform_point3(at) * much[k]).sum::<Vec3>();
                let moved: Vec<Vec3> = (0..points.len()).map(|i| go(Vec3::from_slice(&points[i]), &bones[i], &much[i])).collect();
                for side in 0..2 {
                    let mesh = &worn[side].mesh;
                    let ball = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                    assert!((width(ball) - frame.ball.unwrap()).abs() < 1e-5, "{who}: the ball is {} wide", width(ball));
                    let Some(VertexAttributeValues::Uint16x4(on)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) else { panic!() };
                    let turns = skull.middle[EYES[side]];
                    let near: Vec<[Vec3; 3]> = corners.chunks_exact(3).map(|t| [0, 1, 2].map(|k| moved[t[k][0] as usize])).filter(|t| t[0].distance(turns) < 0.030).collect();
                    let (mut through, mut bare) = (vec![], 0);
                    for p in ball.iter().map(|p| Vec3::from(*p)).filter(|p| p.z < turns.z && (*p - turns).xy().length() < 0.006) {
                        let at = go(p, &on[0].map(f32::from), &[1.0, 0.0, 0.0, 0.0]);
                        let (far, way) = ((at - turns).length(), (at - turns).normalize());
                        // The lining behind a lid may fold far into the ball, where nobody sees it: that covers nothing.
                        match near.iter().filter_map(|t| meets(turns, way, *t)).filter(|f| *f < 0.024 && *f > far - 0.005).reduce(f32::max) {
                            // The rim of a half shut lid is a corner, not a face: there a tenth of a millimetre is nothing.
                            Some(lid) if lid + 0.00015 < far => through.push((far - lid) * 1000.0),
                            None => bare += 1,
                            _ => {}
                        }
                    }
                    assert!(through.is_empty(), "{who}, eye {side}, {shut} shut: {} places come through, by up to {} mm", through.len(), through.iter().copied().fold(0.0, f32::max));
                    assert!(shut < 1.0 || bare == 0, "{who}, eye {side}: {bare} places are bare though it is shut");
                }
            }
        }
    }

    #[test]
    fn the_face_goes_with_the_head() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        let (skull, all) = frame.face.as_ref().expect("its json has a face");
        assert!(skull.shut.iter().all(|s| (-0.7..-0.3).contains(s)));
        // The eyes turn about the middle of the ball. Only its front is drawn, so the middle of that lies half a centimetre ahead.
        for (side, eye) in EYES.into_iter().enumerate() {
            let off = skull.middle[eye] - frame.sees.unwrap()[side];
            assert!(off.xy().length() < 0.001 && (0.004..0.007).contains(&off.z), "{off}");
        }
        let mut pose = still(frame.places);
        pose.turn[HEAD] = Quat::from_rotation_y(0.7);
        let shapes = crate::world::faces::Shapes::read().unwrap();
        let mut face = crate::world::faces::Face::new(1);
        for told in [false, true] {
            face.voice = Vec2::new(1.0, 0.5);
            (0..20).for_each(|_| face.step(0.016));
            let bones = face.bones(&shapes, skull);
            let now = frame.carry(&pose, [Hold::default(); 2], told.then_some(&bones));
            let head = now[frame.same[HEAD]];
            for (i, b) in all.iter().enumerate() {
                let rests = head.translation + head.rotation * (skull.middle[i] - frame.made[frame.same[HEAD]]);
                let off = now[*b].translation.distance(rests);
                assert!(if told { off < 0.03 } else { off < 1e-5 && now[*b].rotation.angle_between(head.rotation) < 1e-3 }, "{} {off}", NAMES[i]);
            }
        }
    }

    #[test]
    fn whoever_stands_stands_as_they_were_made_to() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        for (i, t) in frame.carry(&still(frame.places), [Hold::default(); 2], None).iter().enumerate().filter(|(i, _)| !frame.sides.iter().any(|s| s.fingers.contains(i))) {
            assert!(t.translation.distance(frame.rest[i]) < 0.012, "{} is {} off", frame.names[i], t.translation.distance(frame.rest[i]));
            assert!(t.scale == Vec3::ONE);
        }
    }

    #[test]
    fn one_shape_gives_way_to_the_next_and_none_is_missing() {
        let begin = [0.0, 3.0, 9.0, 25.0];
        for far in 0..400 {
            let at = far as f32 * 0.25;
            let seen: Vec<usize> = (0..4).filter(|i| drawn(&begin, *i).is_visible_at_all(at)).collect();
            assert!(!seen.is_empty() && seen.len() < 3, "{seen:?} at {at}");
        }
        assert!((0..3).all(|i| drawn(&begin, i).end_margin == drawn(&begin, i + 1).start_margin));
    }

    #[test]
    fn a_fist_closes_towards_the_palm_and_both_hands_alike() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        let tips = |grip: f32| {
            let now = frame.carry(&still(frame.places), [Hold { grip, flat: 1.0 - grip, ..default() }; 2], None);
            [0, 1].map(|i| [5, 8, 11, 14].map(|k| now[frame.sides[i].fingers[k]].translation.distance(now[frame.hand(i)].translation)))
        };
        let (open, closed) = (tips(0.0), tips(1.0));
        for i in 0..2 {
            for k in 0..4 {
                assert!(closed[i][k] < open[i][k] - 0.005, "hand {i} finger {k}: {} to {}", open[i][k], closed[i][k]);
            }
        }
        assert!((0..4).all(|k| (closed[0][k] - closed[1][k]).abs() < 0.004), "{closed:?}");
    }

    /// Note 156: it floated beside the back of a bent hand. Held and drawn back for a throw it lies in the palm of everybody, with all five
    /// fingers round it and the arm straight behind the hand.
    #[test]
    fn the_hop_glass_lies_in_the_palm_with_the_fingers_round_it() {
        use crate::world::hop;
        for (who, (_, _, said)) in WHOSE.iter().enumerate() {
            let frame = Frame::new(said, &like()).unwrap();
            for pulled in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let held = hop::held(pulled);
                let ball = frame.eyes + held.at;
                let (fingers, thumb) = (held.turn * Vec3::NEG_Z, held.turn * Vec3::Y);
                let mut pose = still(frame.places);
                let hand = ARMS[1][4];
                pose.at[hand] = frame.under_ball(1, ball, fingers, thumb);
                pose.turn[hand] = frame.hand_to(1, fingers, thumb);
                let now = frame.carry(&pose, [Hold::default(), Hold { bound: 1.0, ball: 1.0, ..default() }], None);
                let wrist = now[frame.hand(1)].translation;
                assert!(wrist.distance(pose.at[hand]) < 0.005, "{who} at {pulled}: the arm does not get there, {}", wrist.distance(pose.at[hand]));
                let arm = (wrist - now[frame.same[ARMS[1][3]]].translation).angle_between(fingers).to_degrees();
                assert!(arm < 45.0, "{who} at {pulled}: the wrist is bent by {arm}");
                let bones = frame.sides[1].fingers.map(|b| now[b].translation);
                // The last bone of each finger is a finger's half thickness off the glass, and they are not all on one side of it.
                for finger in 0..5 {
                    let off = bones[finger * 3 + 2].distance(ball) - hop::BALL;
                    assert!((0.010..0.032).contains(&off), "{who} at {pulled}: finger {finger} is {off} from the glass");
                }
                let (thumb, middle) = (bones[2] - ball, bones[8] - ball);
                assert!(thumb.angle_between(middle).to_degrees() > 60.0, "{who}: thumb and fingers on the same side");
            }
        }
    }

    #[test]
    fn fingers_that_close_up_lie_side_by_side_and_do_not_cross() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        // From the tip of each finger to the next: index, middle, ring, little.
        let tips = |close: f32| {
            let now = frame.carry(&still(frame.places), [Hold { flat: 0.7, grip: 0.14, close, ..default() }; 2], None);
            [0, 1].map(|i| [5, 8, 11].map(|k| now[frame.sides[i].fingers[k]].translation.distance(now[frame.sides[i].fingers[k + 3]].translation)))
        };
        let (fan, closed) = (tips(0.0), tips(1.0));
        println!("fan {fan:?}, closed {closed:?}");
        for i in 0..2 {
            assert!(closed[i].iter().sum::<f32>() < fan[i].iter().sum::<f32>() - 0.01, "hand {i}: {:?} to {:?}", fan[i], closed[i]);
            assert!(closed[i].iter().all(|d| *d > 0.013), "a finger is as thick as that: {:?}", closed[i]);
        }
    }

    #[test]
    fn half_a_bone_is_between_its_neighbours_and_nothing_flips() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        let mut was: Option<Vec<Transform>> = None;
        for step in 0..=170 {
            // Both arms from hanging to straight up, by way of ahead.
            let mut pose = still(frame.places);
            let turn = Quat::from_rotation_x((step as f32).to_radians());
            for arm in ARMS {
                for b in arm {
                    pose.at[b] = frame.places[arm[1]] + turn * (frame.places[b] - frame.places[arm[1]]);
                    pose.turn[b] = turn;
                }
            }
            let now = frame.carry(&pose, [Hold::default(), Hold { bound: 1.0, ..default() }], None);
            for (i, t) in now.iter().enumerate() {
                assert!(t.translation.is_finite() && t.rotation.is_normalized(), "{}", frame.names[i]);
                if let Some(was) = &was {
                    assert!(was[i].rotation.angle_between(t.rotation) < 0.12, "{} jumps at {step}: {}", frame.names[i], was[i].rotation.angle_between(t.rotation));
                    assert!(was[i].translation.distance(t.translation) < 0.03, "{} leaps at {step}", frame.names[i]);
                }
            }
            // The right hand holds on, the left one is free: its arm is no more bent than it was.
            assert!(now[frame.hand(1)].translation.distance(pose.at[ARMS[1][4]]) < 0.03, "the hand is lost at {step}: {}", now[frame.hand(1)].translation.distance(pose.at[ARMS[1][4]]));
            let bent = |at: &dyn Fn(usize) -> Vec3| (at(ARMS[0][3]) - at(ARMS[0][1])).angle_between(at(ARMS[0][4]) - at(ARMS[0][3])).to_degrees();
            let (is, was_bent) = (bent(&|b| now[frame.same[b]].translation), bent(&|b| pose.at[b]));
            assert!((is - was_bent).abs() < 4.0, "the free arm bends {is} instead of {was_bent} at {step}");
            was = Some(now);
        }
        // The shoulders have come up with them.
        let up = was.unwrap();
        for i in [frame.same[ARMS[0][1]], frame.same[ARMS[1][1]]] {
            assert!(up[i].translation.y > frame.rest[i].y + 0.02, "{}", up[i].translation.y - frame.rest[i].y);
        }
    }

    #[test]
    fn the_head_stays_where_the_eye_is_when_one_bows() {
        let frame = Frame::new(WHOSE[0].2, &like()).unwrap();
        let mut pose = still(frame.places);
        let bows = Quat::from_rotation_x(-1.2);
        pose.turn[CHEST] = bows;
        pose.at[HEAD] = pose.at[CHEST] + bows * (frame.places[HEAD] - frame.places[CHEST]);
        pose.turn[HEAD] = bows;
        assert!(frame.carry(&pose, [Hold::default(); 2], None)[frame.same[HEAD]].translation.distance(pose.at[HEAD]) < 1e-4);
    }
}
