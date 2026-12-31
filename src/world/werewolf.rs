//! The werewolf, grey and starved, two metres tall. By night he stands at the edge of the woods and watches, follows
//! at a distance, and is gone when somebody comes near. He only frightens: he touches nobody.
//! The model is `assets/things/werewolf.glb`, one skin on bones, and brings its gaits along: `stand`, `stalk` on two
//! legs, `four` on hands and feet. What is heard of him is in `prowl.rs`. Where trees and ground are he asks each time
//! anew, for both can be moved while the game runs.

use avian3d::prelude::*;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::Gltf;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::transform::TransformSystems;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

use super::cellar::Den;
use super::day::Now;
use super::grove::Growing;
use super::origin::{Origin, Shifted};
use super::prowl::{Howl, Mood, Prowl};
use super::pseudo_rand;
use super::tiles::{Land, Plan, Raw};
use super::timber::Timber;
use super::water::Sea;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

const FILE: &str = "things/werewolf.glb";
/// The last three are one: down on hands and feet, his weight on the left, on the right, and thrown forward with the snarl. Each is one
/// breath long and beats with the one that is heard; `crouch.py` beside the model wrote them.
/// `lope` and `gallop` are his run at five and at nine metres a second: `blender/werewolf/gait.py` wrote them, feet first.
const GAITS: [&str; 7] = ["stand", "stalk", "lope", "gallop", "crouch_l", "crouch_r", "crouch_out"];
/// Metres to a round of each gait, as its feet go in the model.
const STRIDE: [f32; 2] = [f32::MAX, 0.78];

/// Nearer than this and he is off.
const NEAR: f32 = 18.0;
/// He watches from between these.
const CLOSE: f32 = 26.0;
const WIDE: f32 = 48.0;
/// Whoever is further off is followed.
const FOLLOW: f32 = 50.0;
/// As far as trees are looked for.
const WOODS: f32 = 62.0;
/// Whoever is so far off does not see him go.
const LOST: f32 = 100.0;
/// Seconds of the first night before he may show himself.
const FIRST: f32 = 50.0;
/// Up to his eyes.
const HEAD: f32 = 1.65;
/// Metres a second: walking, following, and away.
const STALKS: f32 = 0.7;
const RUNS: f32 = 5.0;
const FLEES: f32 = 9.0;

/// His eyes by the bone of his head, whose y runs along the snout. `eyes.py` beside the model reads them from the file.
const EYES: [Vec3; 2] = [Vec3::new(-0.039, 0.1378, 0.0450), Vec3::new(0.039, 0.1378, 0.0450)];
/// They stand out of the lids by so much, are so large at least, and never smaller on the screen than this share of the way.
const SHINES: (f32, f32) = (0.011, 0.0068);
/// However far off, an eye is no smaller than so many pixels from its middle to its rim, and that far from the middle of his face.
const PIXELS: (f32, f32) = (1.15, 1.9);

/// A trunk: where it comes out of the ground, and half its thickness.
#[derive(Clone, Copy, Debug)]
struct Trunk {
    at: Vec2,
    wide: f32,
}

trait Woods {
    /// How high dry ground is there.
    fn ground(&self, at: Vec2) -> Option<f32>;
    /// Whether nothing solid lies between two points, trunks apart.
    fn open(&self, from: Vec3, to: Vec3) -> bool;
    /// The highest he could stand on there, rocks and all, but nothing above `from`.
    fn top(&self, at: Vec2, _from: f32) -> Option<f32> {
        self.ground(at)
    }
    /// Whether there is room for all of him, with his feet there: on hands and feet along where he looks, bow up by `tips`, or upright.
    fn fits(&self, _feet: Vec3, _faces: f32, _tips: f32, _low: bool) -> bool {
        true
    }
}

/// His body for what is solid. Running: from haunch to snout, how high, how thick. Upright: how thick, from the knee to the ears.
const RUNNING: ([f32; 2], f32, f32) = ([-0.60, 0.75], 0.80, 0.30);
const UPRIGHT: (f32, [f32; 2]) = (0.32, [0.55, 1.85]);
/// Rocks he steps on as he goes, and those he leaps up.
const STEPS: f32 = 0.45;
const LEAPS: f32 = 1.5;

/// Who he watches.
#[derive(Clone, Copy)]
struct Prey {
    eye: Vec3,
    looks: Vec3,
    /// Level, towards the moon that lights the night.
    moon: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    /// Nowhere. So many seconds yet.
    Away(f32),
    Watches,
    Goes(Vec2),
    /// Out of sight, in a hurry or not.
    Leaves(bool),
    /// By day, in the cellar.
    Dens(Lair),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lair {
    Sits,
    /// Up and round to whoever comes; so many seconds yet.
    Wakes(f32),
    /// To which of `WAY_OUT`.
    Flees(usize),
    /// At the end of it he stays on hands and feet, for the rock is too low to stand, and watches whoever comes, until nobody is
    /// down there who could see him go.
    Hides,
}

/// Where he lies in the cellar and how he gets away, from the middle of the tower's floor: the empties `Wolf_*` of the model.
/// The last is deep in the cleft, where no light comes. One can crouch in after him (note 111).
const WAY_OUT: [Vec3; 6] = [
    Vec3::new(3.0, -3.64, 6.3),
    Vec3::new(0.8, -3.64, 7.3),
    Vec3::new(-0.2, -3.64, 7.6),
    Vec3::new(-0.6, -3.64, 8.4),
    Vec3::new(-0.9, -3.64, 9.6),
    Vec3::new(-3.4, -3.64, 10.7),
];
/// Who comes so near down there, or looks at him for so long, wakes him.
const WAKES: (f32, f32) = (3.6, 1.6);
/// Seconds until he is back, once nobody is there.
const BACK: f32 = 150.0;

#[derive(Debug)]
struct He {
    does: Does,
    at: Vec3,
    /// Radians about y; 0 looks to -z.
    faces: f32,
    prowl: Prowl,
    speed: f32,
    /// Seconds that he is there, was looked at in all and just now, sees nobody, and gets no further.
    here: f32,
    seen: f32,
    stared: f32,
    blind: f32,
    stuck: f32,
    /// Seconds he has been leaving, and in which nobody had him in view.
    off: f32,
    unseen: f32,
    howls: f32,
    dice: u32,
    /// On which side he last went round something: he does not dither before a rock.
    side: f32,
    /// Leaping: from where, to where, how far through it, and how many seconds it takes.
    leap: Option<(Vec3, Vec3, f32, f32)>,
    /// Seconds he stays upright yet, for want of room to turn on hands and feet.
    narrow: f32,
    /// Where he was, and how long ago.
    mark: (Vec2, f32),
    /// In a corner he feels his way along the wall: since where, and how far he has turned to it in all.
    hugs: Option<(Vec2, f32)>,
    /// Running through a curve he leans into it, radians, left for more.
    banks: f32,
}

fn ahead(faces: f32) -> Vec2 {
    Vec2::new(-faces.sin(), -faces.cos())
}

/// Metres to a round of his run. Heglund & Taylor 1988, mouse to horse: a galloping animal of a hundred kilograms takes little more
/// than two strides a second at any pace, and gets faster by longer ones.
fn stride(speed: f32) -> f32 {
    2.36 + (4.0 - 2.36) * gallops(speed)
}

/// How much of his run is the gallop, the rest being the lope.
fn gallops(speed: f32) -> f32 {
    ((speed - RUNS) / (FLEES - RUNS)).clamp(0.0, 1.0)
}

fn facing(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}

/// A leap from one place to a higher one: well up before the edge.
fn arc(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let up = if to.y > from.y { 1.0 - (1.0 - t) * (1.0 - t) } else { t * t };
    from.lerp(to, t).with_y(from.y + (to.y - from.y) * up + 1.4 * t * (1.0 - t))
}

/// How far the ground tips him there, head up.
fn tips(woods: &impl Woods, feet: Vec3, faces: f32) -> f32 {
    let way = ahead(faces) * 0.7;
    match (woods.top(feet.xz() + way, feet.y + STEPS), woods.top(feet.xz() - way, feet.y + STEPS)) {
        (Some(a), Some(b)) => ((a - b).clamp(-1.0, 1.0) / 1.4).atan(),
        _ => 0.0,
    }
}

/// Whether a trunk stands across the way between two points.
fn trunk_between(trunks: &[Trunk], from: Vec2, to: Vec2) -> bool {
    let way = to - from;
    let long = way.length_squared().max(1e-6);
    trunks.iter().any(|t| {
        let share = ((t.at - from).dot(way) / long).clamp(0.0, 1.0);
        (from + way * share).distance(t.at) < t.wide
    })
}

/// Whether one point is seen from another over the lie of the land and between the trunks.
fn sees(woods: &impl Woods, trunks: &[Trunk], from: Vec3, to: Vec3) -> bool {
    let over = |k: i32| {
        let p = from.lerp(to, k as f32 / 12.0);
        woods.ground(p.xz()).is_none_or(|g| g < p.y)
    };
    !trunk_between(trunks, from.xz(), to.xz()) && (1..12).all(over) && woods.open(from, to)
}

impl He {
    fn new(wait: f32) -> Self {
        Self { does: Does::Away(wait), at: Vec3::ZERO, faces: 0.0, prowl: Prowl::default(), speed: 0.0, here: 0.0, seen: 0.0, stared: 0.0, blind: 0.0, stuck: 0.0, off: 0.0, unseen: 0.0, howls: 150.0, dice: 5, side: 1.0, leap: None, narrow: 0.0, mark: (Vec2::ZERO, 0.0), hugs: None, banks: 0.0 }
    }

    fn there(&self) -> bool {
        !matches!(self.does, Does::Away(_))
    }

    fn luck(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        pseudo_rand(self.dice.wrapping_mul(6151))
    }

    fn away(&mut self) {
        self.does = Does::Away(110.0 + 190.0 * self.luck());
        self.howls = self.howls.max(18.0 + 14.0 * self.luck());
    }

    /// Whether anything of him can be seen from there. In doubt, yes.
    fn shows(&self, woods: &impl Woods, trunks: &[Trunk], prey: &Prey) -> bool {
        let to = self.at - prey.eye;
        if to.length() > LOST {
            return false;
        }
        // What is behind one's back.
        if to.normalize_or(Vec3::Y).dot(prey.looks) < 0.3 {
            return false;
        }
        let side = to.xz().normalize_or(Vec2::X).perp() * 0.6;
        [(Vec2::ZERO, 1.9), (Vec2::ZERO, 0.9), (side, 1.2), (-side, 1.2)].iter().any(|(off, high)| sees(woods, trunks, prey.eye, self.at + Vec3::new(off.x, *high, off.y)))
    }

    /// Beside a trunk among others, from where he sees them. `hidden`: and where they do not see him come.
    fn post(&mut self, woods: &impl Woods, trunks: &[Trunk], prey: &Prey, hidden: bool) -> Option<Vec2> {
        let eye = prey.eye.xz();
        let mut best: Option<(f32, Vec2)> = None;
        for trunk in trunks {
            let off = trunk.at - eye;
            let far = off.length();
            if !(CLOSE + 2.0..WIDE).contains(&far) || trunks.iter().filter(|t| t.at.distance(trunk.at) < 14.0).count() < 3 {
                continue;
            }
            let way = off / far;
            if hidden && way.dot(prey.looks.xz().normalize_or(Vec2::X)) > 0.25 {
                continue;
            }
            // On the side the moon shines on, mostly: on the other he stands in the shadow of his own tree.
            let lit = if way.perp().dot(prey.moon) < 0.0 { -1.0 } else { 1.0 };
            let side = if self.luck() < 0.9 { lit } else { -lit };
            let at = trunk.at + way.perp() * side * (trunk.wide + 0.8) - way * 0.7;
            let Some(foot) = woods.ground(at) else { continue };
            let level = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| woods.ground(at + *d).is_some_and(|g| (g - foot).abs() < 0.7));
            // Not in a rock, nor under one.
            let bare = woods.top(at, foot + 6.0).is_some_and(|top| top - foot < 0.3) && woods.fits(Vec3::new(at.x, foot, at.y), 0.0, 0.0, false);
            if !level || !bare || trunks.iter().any(|t| t.at.distance(at) < t.wide + 0.35) {
                continue;
            }
            // At the edge, so few trunks before him; not too far, and seldom the same.
            let before = trunks.iter().filter(|t| (t.at - at).dot(way) < 0.0 && t.at.distance(at) < 14.0).count() as f32;
            // In the moonlight, or nobody would see more of him than his eyes.
            let shade = f32::from(trunk_between(trunks, at + prey.moon * 0.5, at + prey.moon * 22.0));
            // And with nothing dark close behind him, or his outline is lost in it.
            let lost = f32::from(trunk_between(trunks, at + way * 0.5, at + way * 16.0));
            let score = shade * 14.0 + lost * 7.0 + before * 3.0 + (far - 33.0).abs() * 0.25 + self.at.xz().distance(at) * if hidden { 0.0 } else { 0.15 } + 6.0 * self.luck();
            if best.is_none_or(|b| score < b.0) && sees(woods, trunks, Vec3::new(at.x, foot + HEAD, at.y), prey.eye) {
                best = Some((score, at));
            }
        }
        best.map(|b| b.1)
    }

    /// One moment. `night`: whether he may be here at all. Says whence he howls, if he does.
    fn step(&mut self, woods: &impl Woods, trunks: &[Trunk], prey: &Prey, night: bool, dt: f32) -> Option<Vec3> {
        let mut howl = None;
        if night {
            self.howls -= dt;
        }
        if let Does::Away(wait) = &mut self.does {
            *wait -= dt;
            let due = *wait < 0.0;
            if self.howls < 0.0 {
                self.howls = 240.0 + 200.0 * self.luck();
                let way = Vec2::from_angle(self.luck() * std::f32::consts::TAU) * 170.0;
                howl = Some(prey.eye + Vec3::new(way.x, 8.0, way.y));
            }
            if !night || !due {
                return howl;
            }
            let Some(at) = self.post(woods, trunks, prey, true) else {
                self.does = Does::Away(3.0);
                return howl;
            };
            let Some(high) = woods.ground(at) else { return howl };
            self.at = Vec3::new(at.x, high, at.y);
            self.faces = facing(prey.eye.xz() - at);
            (self.here, self.seen, self.stared, self.blind, self.stuck, self.speed, self.off, self.unseen) = default();
            self.prowl.mood = Mood::Stands;
            self.does = Does::Watches;
            return howl;
        }
        self.here += dt;
        self.freed(woods);
        let (to, far) = ((prey.eye - self.at).xz(), self.at.distance(prey.eye));
        let shows = self.shows(woods, trunks, prey);
        let looked = shows && (self.at + Vec3::Y - prey.eye).normalize_or(Vec3::Y).dot(prey.looks) > 0.86;
        self.stared = if looked { self.stared + dt } else { 0.0 };
        self.seen += if looked { dt } else { 0.0 };
        self.unseen = if shows { 0.0 } else { self.unseen + dt };
        let leaves = matches!(self.does, Does::Leaves(_));
        if far < NEAR {
            self.does = Does::Leaves(true);
        } else if !leaves && (!night || self.seen > 45.0 || self.here > 420.0) {
            self.does = Does::Leaves(false);
        }
        let (mut want, mut speed, mut look) = (None, 0.0, to);
        match self.does {
            Does::Away(_) | Does::Dens(_) => {}
            Does::Watches => {
                self.blind = if far > FOLLOW || !sees(woods, trunks, self.at + Vec3::Y * HEAD, prey.eye) { self.blind + dt } else { 0.0 };
                if self.blind > 3.0 {
                    self.blind = 0.0;
                    match self.post(woods, trunks, prey, false) {
                        Some(at) => self.does = Does::Goes(at),
                        None if !shows && self.here > 20.0 => self.away(),
                        None => {}
                    }
                }
            }
            Does::Goes(at) => {
                let left = at - self.at.xz();
                let long = left.length();
                let hurry = long > 13.0 || (self.prowl.mood == Mood::Runs && long > 5.0);
                if long < 0.35 || self.stuck > 2.0 || (at - prey.eye.xz()).length() < CLOSE - 4.0 {
                    self.does = Does::Watches;
                } else if hurry {
                    (want, speed) = (Some(left / long), RUNS);
                } else if self.stared < 0.7 || self.stared > 7.0 {
                    // Caught on the way he stands still, as if he were a tree.
                    (want, speed) = (Some(left / long), STALKS);
                }
                // Round them, not past them.
                if let Some(way) = &mut want
                    && far < CLOSE
                {
                    let off = -to.normalize_or(Vec2::X);
                    *way = (*way - off * way.dot(off).min(0.0) + off * 0.3).normalize_or(off);
                }
            }
            Does::Leaves(hurry) => {
                self.off += dt;
                // Not behind the first tree: he is to be heard and seen running, and then he is gone.
                // With the sea or a cliff at his back he cannot get away, or only runs to and fro along it: then as soon as nobody has looked for a while, however near.
                if !shows && (far > 38.0 || self.off > 9.0 && far > 24.0 || (self.stuck > 2.0 || self.off > 20.0) && self.unseen > 2.5) {
                    self.away();
                    return howl;
                }
                let hurry = hurry || self.prowl.mood == Mood::Runs;
                (want, speed) = (Some(-to.normalize_or(Vec2::X)), if hurry { FLEES } else { STALKS * 1.3 });
                if self.stuck > 2.0 {
                    self.does = Does::Leaves(true);
                }
            }
        }
        let was = self.at;
        let mut upright = false;
        self.narrow -= dt;
        // Running and yet not getting anywhere, he is in a corner: along the wall and out of it.
        self.mark.1 += dt;
        if want.is_none() || speed < 2.0 || self.mark.0.distance(self.at.xz()) > 1.6 {
            self.mark = (self.at.xz(), 0.0);
        } else if self.mark.1 > 1.1 {
            if self.hugs.is_some() {
                self.side = -self.side;
            }
            (self.mark.1, self.hugs) = (0.0, Some((self.at.xz(), 0.0)));
        }
        // Past it, or once round it, he goes his own way again.
        if let (Some((since, turned)), Some(way)) = (self.hugs, want)
            && ((self.at.xz() - since).dot(way) > 0.8 || turned > 4.5)
        {
            self.hugs = None;
        }
        if let Some((from, to, t, long)) = self.leap {
            // In the air nothing turns him.
            let t = (t + dt / long).min(1.0);
            self.at = arc(from, to, t);
            self.leap = (t < 1.0).then_some((from, to, t, long));
            want = Some((to - from).xz().normalize_or(ahead(self.faces)));
            look = ahead(self.faces);
            speed = speed.max(RUNS);
        } else if let Some(way) = want
            && let Some(way) = self.round(woods, trunks, way)
        {
            // Too narrow to run in: up on his feet, and slower.
            upright = speed > 2.0 && (self.narrow > 0.0 || !self.has_room(woods, self.faces, true));
            if upright {
                speed = 2.0;
            }
            look = way;
            self.speed += (speed - self.speed).clamp(-9.0 * dt, 7.0 * dt);
            // He goes where he faces, so his feet do not slide sideways.
            let aside = ahead(self.faces).dot(way).max(0.0);
            let next = self.at.xz() + ahead(self.faces).lerp(way, 0.5).normalize_or(way) * self.speed * aside * dt;
            self.goes(woods, next - self.at.xz(), way, dt);
        } else {
            self.speed = 0.0;
        }
        self.prowl.aloft = self.leap.is_some();
        let went = self.at.xz().distance(was.xz());
        self.stuck = if want.is_some() && went < 0.1 * dt { self.stuck + dt } else { 0.0 };
        let mood = match (want.is_some(), speed > 2.0 && !upright) {
            (false, _) => Mood::Stands,
            (_, false) => Mood::Stalks,
            _ => Mood::Runs,
        };
        // Under a ledge there is no room to stand up: he stays on hands and feet. And he gets down only where there is room for that.
        let mood = match mood {
            Mood::Stands | Mood::Stalks if self.prowl.mood == Mood::Runs && !self.has_room(woods, self.faces, false) && self.has_room(woods, self.faces, true) => Mood::Runs,
            Mood::Runs if self.prowl.mood != Mood::Runs && self.leap.is_none() && !self.has_room(woods, self.faces, true) => Mood::Stalks,
            mood => mood,
        };
        if mood != self.prowl.mood {
            self.prowl.mood = mood;
        }
        self.prowl.rounds += went / if mood == Mood::Runs { stride(self.speed) } else { STRIDE[(mood as usize).min(1)] };
        // He turns as he goes; watching, only when they have gone well round him.
        let by = (facing(look) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let turn = match mood {
            Mood::Stands if by.abs() < 0.06 => 0.0,
            Mood::Stands => 0.9,
            Mood::Stalks => 1.8,
            Mood::Runs | Mood::Crouches => 4.5,
        };
        if let Some((_, turned)) = &mut self.hugs {
            *turned -= by.clamp(-turn * dt, turn * dt) * self.side;
        }
        let turned = self.faces + by.clamp(-turn * dt, turn * dt);
        let into = if mood == Mood::Runs && self.leap.is_none() { (by.clamp(-turn * dt, turn * dt) / dt * self.speed * 0.012).clamp(-0.2, 0.2) } else { 0.0 };
        self.banks += (into - self.banks) * (1.0 - (-7.0 * dt).exp());
        // Running he is long: he does not swing his haunches into a rock.
        if mood != Mood::Runs || self.has_room(woods, turned, true) || !self.has_room(woods, self.faces, true) {
            self.faces = turned;
        } else if by.abs() > 0.15 && self.has_room(woods, turned, false) {
            // No room to swing round: up on his feet, and round like that.
            self.narrow = 0.7;
        }
        // Wherever this has brought him, down from a leap too: too narrow for hands and feet, he gets up.
        if self.leap.is_none() && self.prowl.mood == Mood::Runs && !self.has_room(woods, self.faces, true) && self.has_room(woods, self.faces, false) {
            (self.prowl.mood, self.narrow) = (Mood::Stalks, 0.7);
        }
        howl
    }

    fn has_room(&self, woods: &impl Woods, faces: f32, low: bool) -> bool {
        woods.fits(self.at, faces, tips(woods, self.at, faces), low)
    }

    /// Wherever he has got to, he is not in anything: out of it by the shortest way.
    fn freed(&mut self, woods: &impl Woods) {
        if self.leap.is_some() || self.has_room(woods, self.faces, self.prowl.mood == Mood::Runs) {
            return;
        }
        let free = (1..=16).flat_map(|r| (0..12).map(move |a| Vec2::from_angle(a as f32 * std::f32::consts::TAU / 12.0) * r as f32 * 0.25)).find_map(|off| {
            let to = self.at.xz() + off;
            let high = woods.top(to, self.at.y + LEAPS)?;
            let to = Vec3::new(to.x, high, to.y);
            woods.fits(to, self.faces, 0.0, false).then_some(to)
        });
        if let Some(free) = free {
            self.at = free;
        }
    }

    /// One step, along whatever stands in his way, or up onto it.
    fn goes(&mut self, woods: &impl Woods, by: Vec2, way: Vec2, dt: f32) {
        let low = self.prowl.mood == Mood::Runs && self.has_room(woods, self.faces, true);
        let s = self.side;
        for a in [0.0, 0.35 * s, -0.35 * s, 0.7 * s, -0.7 * s, 1.1 * s, -1.1 * s] {
            let to = self.at.xz() + Vec2::from_angle(a).rotate(by) * a.cos();
            let Some(high) = woods.top(to, self.at.y + STEPS) else { continue };
            let to = Vec3::new(to.x, high, to.y);
            if woods.fits(to, self.faces, tips(woods, to, self.faces), low) {
                // Over an edge he rises and falls quickly, but does not jump from one height to the other.
                let rise = (high - self.at.y).clamp(-8.0 * dt - by.length() * 2.0, 6.0 * dt + by.length() * 2.0);
                self.at = to.with_y(self.at.y + rise);
                return;
            }
            // Not before he looks that way.
            if a == 0.0 && ahead(self.faces).dot(way) > 0.8 && let Some(leap) = self.leaps(woods, way) {
                self.leap = Some(leap);
                return;
            }
        }
    }

    /// Up onto a rock before him or down from one, if there is room for him all the way and on it.
    fn leaps(&self, woods: &impl Woods, way: Vec2) -> Option<(Vec3, Vec3, f32, f32)> {
        [1.4, 1.9, 2.4].into_iter().find_map(|far| {
            let to = self.at.xz() + way * far;
            let high = woods.top(to, self.at.y + LEAPS)?;
            let to = Vec3::new(to.x, high, to.y);
            let faces = facing(way);
            ((high - self.at.y).abs() > STEPS && high > self.at.y - 2.0 * LEAPS && woods.fits(to, faces, tips(woods, to, faces), false)
                && [0.25, 0.5, 0.75].iter().all(|t| woods.fits(arc(self.at, to, *t), faces, 0.0, false)))
            .then_some((self.at, to, 0.0, far / 5.5))
        })
    }

    /// By day he lies in the cellar, back to the wall. `prey` is seen from `middle`, `there` is whether somebody is down there with him.
    fn dens(&mut self, middle: Vec3, eye: Vec3, looks: Vec3, there: bool, dt: f32) {
        let Does::Dens(lair) = self.does else { return };
        let to = eye - self.at;
        let far = to.length();
        let mut turn = 2.2;
        let mut look = to.xz();
        match lair {
            Lair::Sits => {
                self.prowl.mood = Mood::Stands;
                let looked = there && (self.at + Vec3::Y * 1.2 - eye).normalize_or(Vec3::Y).dot(looks) > 0.90;
                self.stared = if looked { self.stared + dt } else { 0.0 };
                if there && (far < WAKES.0 || self.stared > WAKES.1) {
                    self.does = Does::Dens(Lair::Wakes(1.5));
                }
                // Side on, his head round to whoever comes: two eyes in the dark.
                look = Vec2::from_angle(0.85).rotate(to.xz());
                turn = 0.5;
            }
            Lair::Wakes(left) => {
                self.does = Does::Dens(if left < dt || far < 1.9 { Lair::Flees(1) } else { Lair::Wakes(left - dt) });
            }
            Lair::Flees(next) => {
                self.prowl.mood = Mood::Runs;
                let Some(goal) = WAY_OUT.get(next) else {
                    self.speed = 0.0;
                    self.does = Does::Dens(Lair::Hides);
                    return;
                };
                let mut way = (middle + goal - self.at).xz();
                let long = way.length();
                if long < 0.45 {
                    self.does = Does::Dens(Lair::Flees(next + 1));
                }
                // Past whoever stands in the way, not through them.
                let off = -to.xz();
                if off.length() < 1.5 && next < 4 {
                    way = way.normalize_or(Vec2::Y) + off.normalize_or(Vec2::X) * (1.5 - off.length()) * 1.4;
                }
                let way = way.normalize_or(Vec2::Y);
                self.speed += (6.2 - self.speed).clamp(-9.0 * dt, 11.0 * dt);
                let went = self.speed * dt;
                let on = self.at.xz() + way * went;
                self.at = Vec3::new(on.x, middle.y + goal.y, on.y);
                self.prowl.rounds += went / stride(self.speed);
                (look, turn) = (way, 7.0);
            }
            Lair::Hides => {
                // His hands stay where they are; he turns on them, slowly.
                (self.prowl.mood, turn) = (Mood::Crouches, 1.0);
            }
        }
        let by = (facing(look) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.faces += by.clamp(-turn * dt, turn * dt);
    }

    /// The way he means, or the next one that is free, for all of him.
    fn round(&mut self, woods: &impl Woods, trunks: &[Trunk], want: Vec2) -> Option<Vec2> {
        let (from, s) = (self.at.xz(), self.side);
        let free = |way: &Vec2| {
            let way = *way;
            let clear = trunks.iter().all(|t| {
                let on = (t.at - from).dot(way).clamp(0.0, 1.8);
                // Already beside it, he may well go on, only not into it.
                (from + way * on).distance(t.at) > t.wide + 0.3 || (t.at - from).dot(way) < 0.0
            });
            let dry = woods.ground(from + way * 1.8).is_some_and(|g| (g - self.at.y).abs() < 2.0);
            let (mut high, faces) = (self.at.y, facing(way));
            let mut room = || {
                [0.5, 1.0, 1.5, 1.9].iter().all(|on| {
                    let to = from + way * *on;
                    let Some(top) = woods.top(to, high + STEPS) else { return false };
                    high = top;
                    woods.fits(Vec3::new(to.x, top, to.y), faces, 0.0, false)
                })
            };
            clear && dry && (room() || self.leaps(woods, way).is_some())
        };
        if self.hugs.is_some() {
            // As close along the wall as he can, from where it is round to where he came from.
            let on = ahead(self.faces);
            return [1.2, 0.8, 0.4, 0.0, -0.4, -0.8, -1.2, -1.6, -2.1, -2.6, -3.1].into_iter().map(|a| Vec2::from_angle(-a * s).rotate(on)).find(free);
        }
        let a = [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6, 2.1, -2.1].into_iter().map(|a| a * s).find(|a| free(&Vec2::from_angle(*a).rotate(want)))?;
        if a != 0.0 {
            self.side = a.signum();
        }
        Some(Vec2::from_angle(a).rotate(want))
    }
}

/// Where he is wanted for a picture, and in which moment of which gait.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Call {
    /// Where his feet are; the ground itself says how high, unless it is far from there.
    pub at: [f32; 3],
    /// Degrees; 0 looks to -z.
    #[serde(default)]
    pub faces: f32,
    #[serde(default = "standing")]
    pub gait: String,
    /// How far through it, 0 to 1.
    #[serde(default)]
    pub share: f32,
    /// Not held still: from here he runs away, as he does when one has come too near.
    #[serde(default)]
    pub flees: bool,
}

fn standing() -> String {
    "stand".into()
}

#[derive(Resource, Default)]
pub struct Called(pub Option<Call>);

/// Where he is and how high one stands, for a film of him.
#[derive(SystemParam)]
pub struct Whereabouts<'w> {
    wolf: Option<Res<'w, Wolf>>,
    land: Option<Res<'w, Land>>,
    plans: Res<'w, Assets<Plan>>,
    raws: Res<'w, Assets<Raw>>,
    origin: Res<'w, Origin>,
}

impl Whereabouts<'_> {
    pub fn now(&self) -> Option<Vec3> {
        self.wolf.as_ref().filter(|w| w.he.there()).map(|w| w.he.at)
    }

    pub fn standing(&self, at: Vec3) -> Vec3 {
        let spot = self.land.as_ref().and_then(|land| land.spot(self.plans.get(&land.plan)?, &self.raws, at.xz() + self.origin.patterns()));
        spot.map_or(at, |s| at.with_y(s.high + crate::player::EYE_HEIGHT))
    }
}

#[derive(Resource)]
struct Wolf {
    file: Handle<Gltf>,
    he: He,
    trunks: Vec<Trunk>,
    /// Seconds until trees are looked for again.
    look: f32,
    /// Pictures he has been drawn in under the ground, so that nothing waits for him when he comes.
    warm: u32,
    /// For a film: he has been told to run.
    runs: bool,
    /// Seconds until he may lie in the cellar again.
    rest: f32,
    /// How much of each `Mood` there is in him.
    share: [f32; 4],
    time: f32,
    combed: bool,
    /// Called for a picture down in the cellar.
    low: bool,
}

#[derive(Component)]
struct Werewolf;

/// What an animal's eye throws back at night to whoever it looks at. It lights nothing.
#[derive(Component)]
struct Shine;

#[derive(Component)]
struct Head;

/// On the thing that plays his gaits: which of them is which, and how long.
#[derive(Component)]
struct Gaits([(AnimationNodeIndex, f32); 7]);

pub struct WerewolfPlugin;

impl Plugin for WerewolfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Called>()
            .add_observer(whole)
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Wolf>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(PostUpdate, look.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate).run_if(resource_exists::<Wolf>.and_then(in_state(AppState::Playing))))
            .add_systems(Update, (come, comb, live, bulk, pose, shine).chain().run_if(resource_exists::<Wolf>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing))));
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.id != "island_cove" || !switches.on("werewolf") {
        return;
    }
    commands.insert_resource(Wolf { file: assets.load(FILE), he: He::new(FIRST), trunks: vec![], look: 0.0, warm: 0, rest: 0.0, share: [1.0, 0.0, 0.0, 0.0], time: 0.0, combed: false, low: false, runs: false });
}

/// Seconds until he may come for the first time. Pictures and walks of others are not disturbed; one that wants him says so.
fn first() -> Option<f32> {
    let said = std::env::var("MINDTIDE_WEREWOLF").ok().and_then(|s| s.parse().ok());
    said.or((!cfg!(feature = "autotest")).then_some(FIRST))
}

fn come(mut commands: Commands, wolf: Res<Wolf>, gltfs: Res<Assets<Gltf>>, here: Query<(), With<Werewolf>>) {
    if here.is_empty()
        && let Some(scene) = gltfs.get(&wolf.file).and_then(|gltf| gltf.scenes.first())
    {
        commands.spawn(((InArea, Layer::Animals), Name::new("Werewolf"), Werewolf, WorldAssetRoot(scene.clone()), Transform::from_xyz(0.0, -400.0, 0.0), Visibility::Hidden));
    }
}

/// Seen from further off than an arm's length a strand is thinner than a dot of the screen, and his fur sparkles. So his
/// pictures get smaller copies of themselves, once, in which the holes between the strands take as much room as before.
fn comb(mut wolf: ResMut<Wolf>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    if wolf.combed || !assets.is_loaded_with_dependencies(&wolf.file) {
        return;
    }
    wolf.combed = true;
    let his: Vec<_> = images.ids().filter(|id| assets.get_path(*id).is_some_and(|p| p.path() == std::path::Path::new(FILE))).collect();
    for id in his {
        let Some(mut image) = images.get_mut(id) else { continue };
        let (wide, high) = (image.width() as usize, image.height() as usize);
        let plain = matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm);
        let Some(data) = image.data.as_mut().filter(|d| plain && d.len() == wide * high * 4) else {
            warn!("a picture of the werewolf stays without smaller copies");
            continue;
        };
        let levels = smaller(data, wide, high);
        image.texture_descriptor.mip_level_count = levels;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    }
}

/// Adds each picture at half the size behind the one before, down to a single dot, and says how many there are.
fn smaller(data: &mut Vec<u8>, mut wide: usize, mut high: usize) -> u32 {
    let mut last: Vec<[f32; 4]> = data.chunks_exact(4).map(|p| [0, 1, 2, 3].map(|k| p[k] as f32 / 255.0)).collect();
    let cover = last.iter().filter(|p| p[3] > 0.5).count() as f32 / last.len() as f32;
    let mut levels = 1;
    while wide > 1 || high > 1 {
        let (w, h) = ((wide / 2).max(1), (high / 2).max(1));
        let mut next = vec![[0.0; 4]; w * h];
        for (i, to) in next.iter_mut().enumerate() {
            let (x, y) = (i % w * 2, i / w * 2);
            let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| last[y.min(high - 1) * wide + x.min(wide - 1)]);
            let alpha: f32 = four.iter().map(|p| p[3]).sum();
            // What cannot be seen lends no colour. Squares, for light is added and not its numbers.
            let much = |p: &[f32; 4]| if alpha > 0.0 { p[3] / alpha } else { 0.25 };
            for k in 0..3 {
                to[k] = four.iter().map(|p| p[k] * p[k] * much(p)).sum::<f32>().sqrt();
            }
            to[3] = alpha / 4.0;
        }
        let mut alphas: Vec<f32> = next.iter().map(|p| p[3]).collect();
        alphas.sort_by(f32::total_cmp);
        let edge = alphas[(((1.0 - cover) * alphas.len() as f32) as usize).min(alphas.len() - 1)].max(0.05);
        let more = if cover < 0.999 { 0.5 / edge } else { 1.0 };
        data.extend(next.iter().flat_map(|p| [p[0], p[1], p[2], p[3] * more].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)));
        (last, wide, high, levels) = (next, w, h, levels + 1);
    }
    levels
}

/// Limbs reach out of the box of the shape at rest, so what is out of view cannot be told by it.
fn whole(ready: On<WorldInstanceReady>, wolves: Query<(), With<Werewolf>>, children: Query<&Children>, shapes: Query<(), With<Mesh3d>>, mut commands: Commands) {
    if wolves.contains(ready.entity) {
        for part in children.iter_descendants(ready.entity).filter(|e| shapes.contains(*e)) {
            commands.entity(part).insert(NoFrustumCulling);
        }
    }
}

struct Around<'a, 'w, 's> {
    land: Option<(&'a Land, &'a Plan, &'a Assets<Raw>)>,
    off: Vec2,
    level: f32,
    space: &'a SpatialQuery<'w, 's>,
    solid: &'a SpatialQueryFilter,
}

impl Woods for Around<'_, '_, '_> {
    fn ground(&self, at: Vec2) -> Option<f32> {
        let (land, plan, raws) = self.land?;
        Some(land.spot(plan, raws, at + self.off)?.high).filter(|high| *high > self.level + 0.4)
    }

    fn open(&self, from: Vec3, to: Vec3) -> bool {
        let Ok((way, far)) = Dir3::new_and_length(to - from) else { return true };
        self.space.cast_ray(from, way, far, true, self.solid).is_none()
    }

    fn top(&self, at: Vec2, from: f32) -> Option<f32> {
        let land = self.ground(at)?;
        if from <= land {
            return Some(land);
        }
        let rock = self.space.cast_ray(Vec3::new(at.x, from, at.y), Dir3::NEG_Y, from - land, true, self.solid).map(|h| from - h.distance);
        Some(rock.map_or(land, |r| r.max(land)))
    }

    fn fits(&self, feet: Vec3, faces: f32, tips: f32, low: bool) -> bool {
        let (shape, at, turn) = if low {
            let ([aft, fore], high, thick) = RUNNING;
            let turn = Quat::from_rotation_y(faces) * Quat::from_rotation_x(tips);
            let middle = feet + Vec3::Y * high + turn * Vec3::NEG_Z * (aft + fore) * 0.5;
            (Collider::capsule(thick, fore - aft), middle, turn * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
        } else {
            let (thick, [knee, ears]) = UPRIGHT;
            (Collider::capsule(thick, ears - knee - 2.0 * thick), feet + Vec3::Y * (knee + ears) * 0.5, Quat::IDENTITY)
        };
        self.space.shape_intersections(&shape, at, turn, self.solid).is_empty()
    }
}

/// What of him is solid while he hides: on hands and feet, from haunch to throat.
#[derive(Component)]
struct Bulk;

const GIRTH: f32 = 0.27;
/// From haunch to throat, along where he looks, and how high.
const LONG: [f32; 2] = [-0.55, 0.62];
const BACK_HIGH: f32 = 0.62;

/// Whether he is solid to somebody there, seen from him along the ground. `out` is the way out of the cleft. Only to whoever has
/// that way free behind them: he never shuts anybody in. And he does not become solid round somebody.
fn bars(them: Vec2, faces: Vec2, out: Vec2, already: bool) -> bool {
    let off = them.distance(faces * them.dot(faces).clamp(LONG[0], LONG[1]));
    them.dot(out) > 0.3 && off > if already { 0.2 } else { GIRTH + 0.45 }
}

fn bulk(wolf: Res<Wolf>, switches: Res<Switches>, them: Single<&Transform, (With<Player>, Without<Bulk>)>, mut own: Query<(Entity, &mut Transform), With<Bulk>>, mut commands: Commands) {
    let he = &wolf.he;
    let ahead = Quat::from_rotation_y(he.faces) * Vec3::NEG_Z;
    let out = (WAY_OUT[4] - WAY_OUT[5]).xz().normalize();
    let is = own.single_mut();
    let wants = switches.on("werewolf") && he.does == Does::Dens(Lair::Hides) && bars((them.translation - he.at).xz(), ahead.xz(), out, is.is_ok());
    let at = Transform::from_translation(he.at + ahead * (LONG[0] + LONG[1]) * 0.5 + Vec3::Y * BACK_HIGH).with_rotation(Quat::from_rotation_y(he.faces) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    match (is, wants) {
        (Ok((_, mut now)), true) => {
            now.set_if_neq(at);
        }
        (Ok((it, _)), false) => commands.entity(it).despawn(),
        (Err(_), true) => {
            commands.spawn((InArea, Bulk, Name::new("Werewolf_Bulk"), RigidBody::Kinematic, Collider::capsule(GIRTH, LONG[1] - LONG[0]), at));
        }
        (Err(_), false) => {}
    }
}

/// The trunks round a place, one ball of each at the height of a hip.
fn trunks(balls: impl Iterator<Item = Vec4>, woods: &impl Woods) -> Vec<Trunk> {
    let mut all: Vec<Trunk> = vec![];
    for ball in balls.filter(|b| b.w > 0.13) {
        let at = ball.xz();
        if !woods.ground(at).is_some_and(|g| (0.7..1.7).contains(&(ball.y - g))) {
            continue;
        }
        if let Some(same) = all.iter_mut().find(|t| t.at.distance(at) < t.wide.max(ball.w) + 0.3) {
            if ball.w > same.wide {
                *same = Trunk { at, wide: ball.w };
            }
        } else {
            all.push(Trunk { at, wide: ball.w });
        }
    }
    all
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn live(
    mut wolf: ResMut<Wolf>,
    called: Res<Called>,
    sea: Sea,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    (origin, area, now, den): (Res<Origin>, Res<CurrentArea>, Option<Res<Now>>, Res<Den>),
    space: SpatialQuery,
    time: Res<Time>,
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Query<Entity, With<Player>>),
    (grown, trees): (Option<Res<Growing>>, Query<(&Timber, &GlobalTransform)>),
    mut shifts: MessageReader<Shifted>,
    mut howls: MessageWriter<Howl>,
    here: Option<Single<(Entity, &mut Transform, &mut Visibility), (With<Werewolf>, Without<PlayerCamera>)>>,
    mut commands: Commands,
) {
    let _watch = super::survey::watch("werewolf");
    let wolf = &mut *wolf;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    wolf.he.at -= moved;
    wolf.trunks.iter_mut().for_each(|t| t.at -= moved.xz());
    if let Does::Goes(to) = &mut wolf.he.does {
        *to -= moved.xz();
    }
    let Some(here) = here else { return };
    let (me, mut at, mut shown) = here.into_inner();
    let dt = time.delta_secs().min(0.05);
    wolf.time += dt;
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(body.iter());
    let level = sea.level().or(area.def.water_level_y).unwrap_or(-1000.0);
    let woods = Around { land: land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?))), off: origin.patterns(), level, space: &space, solid: &solid };
    if let Some(call) = called.0.as_ref().filter(|c| c.flees) {
        // Not before he is built and can be drawn: called earlier, he would be gone before anybody saw him.
        if !wolf.runs && wolf.warm >= 30 {
            wolf.runs = true;
            wolf.he.at = Vec3::from(call.at);
            wolf.he.at.y = woods.ground(wolf.he.at.xz()).unwrap_or(call.at[1]);
            wolf.he.faces = call.faces.to_radians();
            (wolf.he.off, wolf.he.stuck, wolf.he.speed, wolf.look) = default();
            wolf.he.does = Does::Leaves(true);
        }
    } else if let Some(call) = &called.0 {
        wolf.runs = false;
        let place = Vec3::from(call.at);
        let below = den.at.is_some_and(|middle| super::cellar::holds(place + Vec3::Y * 0.5 - middle));
        wolf.low = below;
        let high = woods.ground(place.xz()).filter(|g| !below && (g - place.y).abs() < 20.0).unwrap_or(place.y);
        *at = Transform::from_translation(place.with_y(high)).with_rotation(Quat::from_rotation_y(call.faces.to_radians()));
        shown.set_if_neq(Visibility::Inherited);
        return;
    }
    wolf.runs &= called.0.is_some();
    wolf.low = false;
    // Under the ground before anybody's eyes: what draws him is built then, and not when he first shows himself.
    if wolf.warm < 30 {
        wolf.warm += 1;
        *at = Transform::from_translation(eye.translation - Vec3::Y * 30.0);
        shown.set_if_neq(if wolf.warm < 30 { Visibility::Inherited } else { Visibility::Hidden });
        return;
    }
    // Called for a picture and no longer wanted, he would otherwise stay in the next one.
    if !wolf.he.there() {
        shown.set_if_neq(Visibility::Hidden);
    }
    let Some(first) = first() else { return };
    if first < FIRST && wolf.he.here == 0.0 && let Does::Away(wait) = &mut wolf.he.does {
        *wait = wait.min(first);
    }
    let night = now.as_ref().is_some_and(|n| n.dark() > 0.95);
    // Neither indoors nor from the air, nor to somebody who swims.
    let outside = area.room_at(eye.translation).is_none() && woods.ground(eye.translation.xz()).is_some_and(|g| eye.translation.y - g < 4.0);
    if let Some(middle) = den.at {
        wolf.rest -= if den.visited { 0.0 } else { dt };
        let lies = matches!(wolf.he.does, Does::Dens(_));
        // He comes and goes there only while nobody sees it, not through the open hatch or a portal either.
        if !night && !wolf.he.there() && !den.visited && !den.looked_into && wolf.rest <= 0.0 {
            wolf.he.at = middle + WAY_OUT[0];
            wolf.he.faces = facing(Vec2::new(0.3, 1.0));
            (wolf.he.stared, wolf.he.speed, wolf.he.prowl.mood) = (0.0, 0.0, Mood::Stands);
            wolf.he.does = Does::Dens(Lair::Sits);
        } else if lies && night && !den.looked_into {
            wolf.he.away();
        } else if lies {
            wolf.he.dens(middle, eye.translation, *eye.forward(), den.visited, dt);
            // Not before one's eyes, nor through a portal that looks in.
            if wolf.he.does == Does::Dens(Lair::Hides) && !den.visited && !den.looked_into {
                wolf.he.away();
            }
            if !wolf.he.there() {
                wolf.rest = BACK;
            }
        }
        if let Does::Dens(lair) = wolf.he.does {
            *at = Transform::from_translation(wolf.he.at).with_rotation(Quat::from_rotation_y(wolf.he.faces));
            // Under a shut stone he is neither drawn nor heard.
            shown.set_if_neq(if den.looked_into { Visibility::Inherited } else { Visibility::Hidden });
            if den.looked_into {
                commands.entity(me).insert(wolf.he.prowl);
            } else {
                commands.entity(me).remove::<Prowl>();
            }
            #[cfg(feature = "autotest")]
            if den.looked_into && (wolf.time * 2.0) as i32 != ((wolf.time - dt) * 2.0) as i32 {
                println!("      werewolf: {lair:?} at {:.1}, {:.1} m off", wolf.he.at - middle, wolf.he.at.distance(eye.translation));
            }
            let _ = lair;
            return;
        }
    }
    if !night && !wolf.he.there() {
        commands.entity(me).remove::<Prowl>();
        return;
    }
    wolf.look -= dt;
    if wolf.look < 0.0 {
        wolf.look = 3.0;
        // From the middle between them, so that he has trees round him too.
        let round = if wolf.he.there() { eye.translation.lerp(wolf.he.at, 0.5) } else { eye.translation };
        let grown = grown.iter().flat_map(|g| g.wood(round, WOODS));
        let stood = trees.iter().filter(|(_, at)| at.translation().distance(round) < WOODS + 30.0).flat_map(|(t, at)| t.near(&at.compute_transform(), round, WOODS).collect::<Vec<_>>());
        wolf.trunks = trunks(grown.chain(stood), &woods);
    }
    let moon = now.as_ref().map_or(Vec2::X, |n| n.light.xz().normalize_or(Vec2::X));
    let prey = Prey { eye: eye.translation, looks: *eye.forward(), moon };
    let was = wolf.he.does;
    if (outside || wolf.he.there())
        && let Some(from) = wolf.he.step(&woods, &wolf.trunks, &prey, night, dt)
    {
        howls.write(Howl { at: from });
    }
    let he = &wolf.he;
    if std::mem::discriminant(&was) != std::mem::discriminant(&he.does) {
        debug!("werewolf: {:?} at {:.1}, {:.1} m off, {} trunks", he.does, he.at, he.at.distance(prey.eye), wolf.trunks.len());
        #[cfg(feature = "autotest")]
        println!("      werewolf: {:?} at {:.1}, {:.1} m off, {} trunks", he.does, he.at, he.at.distance(prey.eye), wolf.trunks.len());
    }
    shown.set_if_neq(if he.there() { Visibility::Inherited } else { Visibility::Hidden });
    if !he.there() {
        commands.entity(me).remove::<Prowl>();
        return;
    }
    commands.entity(me).insert(he.prowl);
    // On hands and feet he lies as the ground does; upright he stands straight.
    let lean = tips(&woods, he.at, he.faces) * wolf.share[2];
    *at = Transform::from_translation(he.at).with_rotation(Quat::from_rotation_y(he.faces) * Quat::from_rotation_x(lean) * Quat::from_rotation_z(he.banks));
}

/// His gaits run by the way he goes, one fading into the other. For a picture he is held in the moment asked for.
#[allow(clippy::type_complexity)]
fn pose(
    mut commands: Commands,
    mut wolf: ResMut<Wolf>,
    (called, throat): (Res<Called>, Res<super::prowl::Throat>),
    time: Res<Time>,
    (gltfs, clips): (Res<Assets<Gltf>>, Res<Assets<AnimationClip>>),
    mut graphs: ResMut<Assets<AnimationGraph>>,
    wolves: Query<Entity, With<Werewolf>>,
    (children, names): (Query<&Children>, Query<&Name>),
    mut players: Query<(&mut AnimationPlayer, Option<&Gaits>)>,
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let Some(who) = wolves.iter().flat_map(|w| children.iter_descendants(w)).find(|e| players.contains(*e)) else { return };
    let Ok((mut plays, gaits)) = players.get_mut(who) else { return };
    let Some(gaits) = gaits else {
        let Some(gltf) = gltfs.get(&wolf.file) else { return };
        let mut graph = AnimationGraph::new();
        let root = graph.root;
        let all = GAITS.map(|name| {
            let clip = gltf.named_animations.get(name)?;
            Some((graph.add_clip(clip.clone(), 1.0, root), clips.get(clip)?.duration()))
        });
        if all.iter().any(Option::is_none) {
            return;
        }
        let all = all.map(Option::unwrap_or_default);
        for (node, _) in all {
            plays.play(node).set_weight(0.0).pause();
        }
        if let Some(head) = wolves.iter().flat_map(|w| children.iter_descendants(w)).find(|e| names.get(*e).is_ok_and(|n| n.as_str() == "Head")) {
            let ball = meshes.add(Sphere::new(1.0).mesh().uv(10, 8));
            let look = looks.add(StandardMaterial { base_color: LinearRgba::rgb(5.0, 2.1, 0.25).into(), unlit: true, ..default() });
            commands.entity(head).insert(Head);
            for at in EYES {
                let at = Transform::from_translation(at + Vec3::Y * SHINES.0).with_scale(Vec3::splat(SHINES.1));
                commands.spawn((ChildOf(head), Shine, Mesh3d(ball.clone()), MeshMaterial3d(look.clone()), at, NotShadowCaster, NotShadowReceiver, NoFrustumCulling));
            }
        }
        commands.entity(who).insert((AnimationGraphHandle(graphs.add(graph)), Gaits(all)));
        return;
    };
    if called.0.is_none() && !wolf.he.there() {
        return;
    }
    let breath = (throat.breath / BREATH).min(0.9999);
    let on = wolf.he.prowl.rounds;
    let mut rounds = [wolf.time / 4.0, on, on, on, breath, breath, breath];
    let mut much = [0.0; 7];
    if let Some(call) = called.0.as_ref().filter(|c| !c.flees) {
        let which = GAITS.iter().position(|g| *g == call.gait).unwrap_or(0);
        rounds = [call.share.clamp(0.0, 0.9999); 7];
        much[which] = 1.0;
        let mood = [0, 1, 2, 2, 3, 3, 3][which];
        wolf.share = [0, 1, 2, 3].map(|i| f32::from(i == mood));
    } else {
        let (now, by) = (wolf.he.prowl.mood as usize, time.delta_secs() / 0.35);
        for (i, share) in wolf.share.iter_mut().enumerate() {
            *share = (*share + if i == now { by } else { -by }).clamp(0.0, 1.0);
        }
        let ([a, b, c, low], out, side) = (wolf.share, thrown(throat.snarl), leaning(wolf.time));
        let fast = gallops(wolf.he.speed);
        much = [a, b, c * (1.0 - fast), c * fast, low * (1.0 - out) * (1.0 - side), low * (1.0 - out) * side, low * out];
    }
    for ((node, long), (share, round)) in gaits.0.iter().zip(much.iter().zip(rounds)) {
        if let Some(plays) = plays.animation_mut(*node) {
            plays.set_weight(*share).seek_to(long * round.rem_euclid(1.0));
        }
    }
}

/// How far his head goes round after whoever he watches, radians.
const TURNS: f32 = 1.0;

/// So long are the clips of his crouch: one breath, in and out.
const BREATH: f32 = 3.0;

/// How far he is thrown forward, so many seconds after he began to snarl: out at once, and slowly back.
fn thrown(since: f32) -> f32 {
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    ease((since / 0.13).clamp(0.0, 1.0)) * (1.0 - ease(((since - 0.4) / 0.9).clamp(0.0, 1.0)))
}

/// On which side his weight is while he waits, 0 to 1: long on one, now and then over to the other.
fn leaning(time: f32) -> f32 {
    0.5 + 0.5 * (4.0 * (0.40 * time + 1.6 * (0.17 * time).sin()).sin()).tanh()
}

/// Standing or stalking he keeps his eyes on them, whatever his body does.
fn look(wolf: Res<Wolf>, eye: Single<&Transform, (With<PlayerCamera>, Without<Head>)>, bones: Query<&GlobalTransform>, mut heads: Query<(&ChildOf, &mut Transform), With<Head>>) {
    // On all fours he looks where he runs; but not where he hides.
    let much = wolf.share[0] + 0.75 * wolf.share[1] + 0.8 * wolf.share[3];
    for (on, mut head) in &mut heads {
        let Ok(neck) = bones.get(on.parent()) else { continue };
        let is = neck.rotation() * head.rotation * Vec3::Y;
        let to = (eye.translation - neck.transform_point(head.translation)).normalize_or(is);
        let by = Quat::from_rotation_arc(is, to);
        let (axis, angle) = by.to_axis_angle();
        let by = Quat::from_axis_angle(axis, angle.min(TURNS) * much);
        let turned = neck.rotation().inverse() * by * neck.rotation() * head.rotation;
        head.rotation = turned.normalize();
    }
}

/// How much an eye throws back to somebody, by how straight it looks at them.
fn glint(straight: f32) -> f32 {
    ((straight - 0.62) / 0.25).clamp(0.0, 1.0)
}

fn shine(wolf: Res<Wolf>, now: Option<Res<Now>>, eye: Single<(&Transform, &Camera, &Projection), (With<PlayerCamera>, Without<Shine>)>, bones: Query<&GlobalTransform>, mut shines: Query<(&ChildOf, &mut Transform), With<Shine>>) {
    // Fog swallows them as it does the rest of him: `haze` in weather.rs.
    let (mut dark, mut thick) = now.map_or((0.0, 0.0), |n| (n.dark(), 0.042 * n.weather.fog * n.weather.fog));
    // In the cellar it is always night, and never foggy.
    if wolf.low || matches!(wolf.he.does, Does::Dens(_)) {
        (dark, thick) = (1.0, 0.0);
    }
    let (eye, camera, lens) = *eye;
    let lens = if let Projection::Perspective(lens) = lens { lens.fov } else { 1.0 };
    let pixel = 2.0 * (lens / 2.0).tan() / camera.physical_viewport_size().map_or(1080.0, |s| s.y.max(1) as f32);
    // Now and then he blinks.
    let open = f32::from(wolf.time.rem_euclid(5.3) > 0.14 && (wolf.time + 1.9).rem_euclid(8.7) > 0.12);
    for (on, mut at) in &mut shines {
        let Ok(head) = bones.get(on.parent()) else { continue };
        let to = eye.translation - head.translation();
        let much = glint((head.rotation() * Vec3::Y).dot(to.normalize_or(Vec3::Y))) * dark * open * (-thick * to.length()).exp();
        let far = to.length() * pixel;
        let size = Vec3::splat(SHINES.1.max(far * PIXELS.0) * much);
        let aside = EYES[1].x.max(far * PIXELS.1).min(0.09).copysign(at.translation.x);
        if at.scale != size || at.translation.x != aside {
            at.scale = size;
            at.translation.x = aside;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope with a wood on its north half.
    struct Slope;

    impl Woods for Slope {
        fn ground(&self, at: Vec2) -> Option<f32> {
            Some(10.0 + at.x * 0.05)
        }
        fn open(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
    }

    fn wood() -> Vec<Trunk> {
        (0..160).map(|i| Trunk { at: Vec2::new((i / 16) as f32 * 7.0 + 3.0 * pseudo_rand(i) + 20.0, (i % 16) as f32 * 7.0 - 56.0 + 3.0 * pseudo_rand(i + 900)), wide: 0.4 }).collect()
    }

    #[test]
    fn down_there_he_lies_still_until_one_comes_near_and_then_gets_away() {
        let middle = Vec3::new(17.0, 6.5, 15.0);
        let mut he = He::new(0.0);
        (he.at, he.does) = (middle + WAY_OUT[0], Does::Dens(Lair::Sits));
        // At the foot of the ladder, looking elsewhere, one is let be.
        let foot = middle + Vec3::new(0.0, -2.0, 0.4);
        for _ in 0..600 {
            he.dens(middle, foot, Vec3::NEG_X, true, 1.0 / 60.0);
        }
        assert_eq!(he.does, Does::Dens(Lair::Sits));
        // Somebody right in his way: he gets by, and never comes nearer than an arm's length.
        let near = middle + Vec3::new(1.2, -2.0, 6.0);
        let mut least = f32::MAX;
        for i in 0..900 {
            let was = he.at;
            he.dens(middle, near, Vec3::NEG_X, true, 1.0 / 60.0);
            assert!(he.there(), "he vanishes before one's eyes");
            if he.does == Does::Dens(Lair::Hides) {
                assert!(i > 90, "he does not get there at once");
                assert!((he.at - middle - WAY_OUT[5]).length() < 1.0);
                assert!(least > 0.8, "{least}");
                // Whoever crawls in after him finds him there, still and watching.
                let (at, after) = (he.at, middle + Vec3::new(-1.3, -2.6, 9.8));
                for _ in 0..600 {
                    he.dens(middle, after, Vec3::NEG_X, true, 1.0 / 60.0);
                }
                assert_eq!((he.at, he.does), (at, Does::Dens(Lair::Hides)));
                assert_eq!(he.prowl.mood, Mood::Crouches);
                let by = (facing((after - at).xz()) - he.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                assert!(by.abs() < 0.1, "{by}");
                return;
            }
            assert!(he.at.distance(was) < 0.15);
            least = least.min((he.at - near).xz().length());
        }
        panic!("he never got away: {:?} {}", he.does, he.at - middle);
    }

    /// What of werewolf.glb says how he moves, as the game reads it.
    struct Model {
        told: serde_json::Value,
        bytes: Vec<u8>,
    }

    impl Model {
        fn read() -> Self {
            let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(FILE)).unwrap();
            let long = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
            Self { told: serde_json::from_slice(&raw[20..20 + long]).unwrap(), bytes: raw[28 + long..].to_vec() }
        }

        fn numbers(&self, which: &serde_json::Value) -> Vec<Vec<f32>> {
            let number = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
            let of = &self.told["accessors"][number(which)];
            let view = &self.told["bufferViews"][number(&of["bufferView"])];
            let many = match of["type"].as_str().unwrap() {
                "SCALAR" => 1,
                "VEC3" => 3,
                "VEC4" => 4,
                _ => 16,
            };
            let kind = number(&of["componentType"]);
            let wide = match kind {
                5126 | 5125 => 4,
                5123 => 2,
                _ => 1,
            };
            let (from, step) = (number(&view["byteOffset"]) + number(&of["byteOffset"]), number(&view["byteStride"]).max(0));
            let step = if step == 0 { many * wide } else { step };
            let one = |at: usize| {
                let b = &self.bytes[at..at + wide];
                if kind == 5126 { f32::from_le_bytes(b.try_into().unwrap()) } else { b.iter().rev().fold(0u32, |n, b| n * 256 + *b as u32) as f32 }
            };
            (0..number(&of["count"])).map(|i| (0..many).map(|k| one(from + i * step + k * wide)).collect()).collect()
        }

        /// Every node as it stands when these clips are mixed, so far into them.
        fn stands(&self, mix: &[(&str, f32)], share: f32) -> Vec<Transform> {
            let list = |v: &serde_json::Value| v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>());
            let nodes = self.told["nodes"].as_array().unwrap();
            let mut own: Vec<Transform> = nodes
                .iter()
                .map(|n| Transform {
                    translation: list(&n["translation"]).map_or(Vec3::ZERO, |v| Vec3::from_slice(&v)),
                    rotation: list(&n["rotation"]).map_or(Quat::IDENTITY, |v| Quat::from_slice(&v)),
                    scale: list(&n["scale"]).map_or(Vec3::ONE, |v| Vec3::from_slice(&v)),
                })
                .collect();
            let mut all = 0.0;
            for (name, much) in mix {
                all += much;
                let part = much / all;
                let clip = self.told["animations"].as_array().unwrap().iter().find(|a| a["name"] == *name).unwrap();
                for channel in clip["channels"].as_array().unwrap() {
                    let sampler = &clip["samplers"][channel["sampler"].as_u64().unwrap() as usize];
                    let (times, values) = (self.numbers(&sampler["input"]), self.numbers(&sampler["output"]));
                    let at = share * times.last().unwrap()[0];
                    let k = times.iter().rposition(|t| t[0] <= at).unwrap_or(0).min(times.len().saturating_sub(2));
                    let next = (k + 1).min(times.len() - 1);
                    let on = ((at - times[k][0]) / (times[next][0] - times[k][0]).max(1e-6)).clamp(0.0, 1.0);
                    let it = &mut own[channel["target"]["node"].as_u64().unwrap() as usize];
                    let three = || Vec3::from_slice(&values[k]).lerp(Vec3::from_slice(&values[next]), on);
                    match channel["target"]["path"].as_str().unwrap() {
                        "translation" => it.translation = it.translation.lerp(three(), part),
                        "scale" => it.scale = it.scale.lerp(three(), part),
                        _ => it.rotation = it.rotation.slerp(Quat::from_slice(&values[k]).slerp(Quat::from_slice(&values[next]), on), part),
                    }
                }
            }
            let mut whole = vec![None; own.len()];
            fn down(i: usize, on: Transform, nodes: &[serde_json::Value], own: &[Transform], whole: &mut [Option<Transform>]) {
                let here = on * own[i];
                whole[i] = Some(here);
                for c in nodes[i]["children"].as_array().into_iter().flatten() {
                    down(c.as_u64().unwrap() as usize, here, nodes, own, whole);
                }
            }
            for root in self.told["scenes"][0]["nodes"].as_array().unwrap() {
                down(root.as_u64().unwrap() as usize, Transform::IDENTITY, nodes, &own, &mut whole);
            }
            whole.into_iter().map(Option::unwrap_or_default).collect()
        }

        /// The lowest point of one of his parts.
        fn lowest(&self, part: &str, stands: &[Transform]) -> Vec3 {
            let node = self.told["nodes"].as_array().unwrap().iter().find(|n| n["name"] == part).unwrap();
            let skin = &self.told["skins"][node["skin"].as_u64().unwrap() as usize];
            let binds = self.numbers(&skin["inverseBindMatrices"]);
            let bones: Vec<Mat4> = skin["joints"].as_array().unwrap().iter().zip(&binds).map(|(j, b)| stands[j.as_u64().unwrap() as usize].to_matrix() * Mat4::from_cols_slice(b)).collect();
            let mut low = Vec3::MAX;
            for p in self.told["meshes"][node["mesh"].as_u64().unwrap() as usize]["primitives"].as_array().unwrap() {
                let of = |kind: &str| self.numbers(&p["attributes"][kind]);
                for ((at, on), much) in of("POSITION").iter().zip(of("JOINTS_0")).zip(of("WEIGHTS_0")) {
                    let all: f32 = much.iter().sum();
                    let at = on.iter().zip(&much).map(|(j, w)| bones[*j as usize].transform_point3(Vec3::from_slice(at)) * *w / all).sum::<Vec3>();
                    low = if at.y < low.y { at } else { low };
                }
            }
            low
        }
    }

    #[test]
    fn where_he_crouches_hands_and_feet_are_on_the_floor_and_stay_there() {
        let model = Model::read();
        let parts = ["Wolf_handL", "Wolf_handR", "Wolf_footL", "Wolf_footR"];
        let rest = model.stands(&[("crouch_l", 1.0)], 0.0);
        let first = parts.map(|p| model.lowest(p, &rest));
        let head = |stands: &[Transform]| {
            let i = model.told["nodes"].as_array().unwrap().iter().position(|n| n["name"] == "Head").unwrap();
            stands[i].translation
        };
        for mix in [vec![("crouch_l", 1.0)], vec![("crouch_r", 1.0)], vec![("crouch_out", 1.0)], vec![("crouch_l", 0.5), ("crouch_r", 0.5)], vec![("crouch_r", 0.5), ("crouch_out", 0.5)]] {
            for share in [0.0, 0.3, 0.6] {
                let stands = model.stands(&mix, share);
                for (part, was) in parts.iter().zip(first) {
                    let is = model.lowest(part, &stands);
                    assert!(is.y.abs() < 0.03, "{part} is {:.3} m off the floor, {mix:?} at {share}", is.y);
                    assert!((is - was).xz().length() < 0.05, "{part} slides from {was} to {is}, {mix:?} at {share}");
                }
            }
        }
        // One sees him breathe, and the snarl throws him forward.
        let (full, out) = (model.stands(&[("crouch_l", 1.0)], 0.33), model.stands(&[("crouch_out", 1.0)], 0.0));
        assert!(head(&full).y - head(&rest).y > 0.02, "{}", head(&full).y - head(&rest).y);
        assert!(head(&rest).z - head(&out).z > 0.12, "{}", head(&rest).z - head(&out).z);
        assert!(thrown(0.0) == 0.0 && thrown(0.2) == 1.0 && thrown(1.4) == 0.0 && thrown(99.0) == 0.0);
        let (least, most) = (0..6000).map(|i| leaning(i as f32 * 0.1)).fold((1.0_f32, 0.0_f32), |(l, m), x| (l.min(x), m.max(x)));
        assert!(least < 0.02 && most > 0.98);
    }

    /// Note 129. The feet of his run stand still on the ground while they bear him: gait.py says when each does.
    #[test]
    fn running_his_feet_do_not_slide_and_all_four_leave_the_ground() {
        let model = Model::read();
        let node = |name: &str| model.told["nodes"].as_array().unwrap().iter().position(|n| n["name"] == name).unwrap();
        let feet = ["Toes_L", "Toes_R", "Fingers_R", "Fingers_L"];
        for (gait, long, from, stays) in [("lope", 2.36, [0.0, 0.14, 0.45, 0.60], [0.37, 0.37, 0.31, 0.30]), ("gallop", 4.0, [0.0, 0.105, 0.52, 0.645], [0.235, 0.235, 0.18, 0.18])] {
            let (mut worst, mut free) = (0f32, 0);
            for i in 0..72 {
                let share = (i as f32 + 0.5) / 72.0;
                let stands = model.stands(&[(gait, 1.0)], share);
                let next = model.stands(&[(gait, 1.0)], share + 0.4 / 72.0);
                let mut bears = false;
                for (k, foot) in feet.iter().enumerate() {
                    let through = (share - from[k]).rem_euclid(1.0);
                    let ground = if k < 2 { 0.044 } else { 0.09 };
                    if through > 0.02 && through < stays[k] - 0.02 {
                        bears = true;
                        let (a, b) = (stands[node(foot)].translation, next[node(foot)].translation);
                        assert!((a.y - ground).abs() < 0.045, "{gait} {foot} at {share}: {} high", a.y);
                        // He goes to -z: what stands still slips back under him.
                        worst = worst.max(((b.z - a.z) / (0.4 / 72.0 * long) - 1.0).abs());
                    } else if through > stays[k] + 0.02 && through < 0.98 {
                        assert!(stands[node(foot)].translation.y > ground - 0.01, "{gait} {foot} at {share} is in the ground");
                    }
                }
                free += u32::from(!bears);
            }
            assert!(worst < 0.35, "{gait}: a foot slides by {worst} of his pace");
            assert!(free > 3, "{gait}: never off the ground");
        }
        assert!((9.0 / stride(9.0) - 2.25).abs() < 0.05 && (5.0 / stride(5.0) - 2.12).abs() < 0.05);
    }

    #[test]
    fn he_is_solid_in_the_hollow_but_shuts_nobody_in() {
        let out = (WAY_OUT[4] - WAY_OUT[5]).xz().normalize();
        // Whoever comes in is held off, from the first and all the way up to him.
        assert!(bars(out * 1.5, out, out, false) && bars(out * 1.2, out, out, true));
        // Whoever was there before him, behind or beside him, gets out through him.
        for them in [-out * 0.9, -out * 0.2, out.perp() * 0.5, -out.perp() * 0.5, Vec2::ZERO] {
            assert!(!bars(them, out, out, false) && !bars(them, out, out, true), "{them}");
        }
        // Nor does he grow solid round somebody who is where he comes to.
        assert!(!bars(out * 0.5, out, out, false));
    }

    fn prey(x: f32, z: f32, looks: Vec3) -> Prey {
        Prey { eye: Vec3::new(x, 11.7 + x * 0.05, z), looks, moon: Vec2::NEG_X }
    }

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn he_comes_behind_ones_back_watches_and_flees() {
        let (woods, trunks) = (Slope, wood());
        let mut he = He::new(1.0);
        let off = prey(-5.0, 0.0, Vec3::NEG_X);
        for _ in 0..600 {
            he.step(&woods, &trunks, &off, true, DT);
        }
        assert_eq!(he.does, Does::Watches);
        let far = he.at.distance(off.eye);
        assert!((CLOSE..WIDE + 2.0).contains(&far), "{far}");
        assert!(ahead(he.faces).dot((off.eye - he.at).xz().normalize()) > 0.99);
        // They walk up to him.
        let (mut least, mut eye) = (f32::MAX, off.eye);
        for _ in 0..1800 {
            let way = (he.at - eye).with_y(0.0).normalize_or(Vec3::X);
            eye += way * 4.0 * DT;
            he.step(&woods, &trunks, &Prey { eye, looks: way, moon: Vec2::NEG_X }, true, DT);
            if !he.there() {
                break;
            }
            least = least.min(he.at.distance(eye));
        }
        assert!(!he.there(), "{he:?}");
        assert!(least > NEAR - 3.0, "came as near as {least}");
    }

    #[test]
    fn he_follows_and_never_comes_near_nor_through_a_tree() {
        let (woods, trunks) = (Slope, wood());
        let mut he = He::new(1.0);
        let (mut went, mut was, mut runs) = (0.0, None::<Vec3>, false);
        for i in 0..60 * 100 {
            // Along the edge of the wood, away from him, looking ahead.
            let z = -50.0 + 1.4 * i as f32 * DT;
            let there = he.there();
            he.step(&woods, &trunks, &prey(-5.0, z.min(50.0), Vec3::Z), true, DT);
            if he.there() && there {
                went += was.map_or(0.0, |w: Vec3| w.distance(he.at));
                assert!(was.is_none_or(|w| w.distance(he.at) < 0.3), "jumped at {i}");
                assert!(he.at.distance(prey(-5.0, z.min(50.0), Vec3::Z).eye) > NEAR);
                assert!(trunks.iter().all(|t| t.at.distance(he.at.xz()) > t.wide), "in a trunk at {i}");
                runs |= he.prowl.mood == Mood::Runs;
            }
            was = he.there().then_some(he.at);
        }
        assert!(went > 8.0 && runs, "went {went}");
    }

    /// Level land with rocks on it: each its middle, half its size, and how high it hangs over the ground.
    struct Rocks(Vec<(Vec2, Vec2, [f32; 2])>);

    impl Rocks {
        /// Whether a ball reaches into one of them.
        fn hits(&self, p: Vec3, thick: f32) -> bool {
            self.0.iter().any(|(at, half, [low, high])| {
                let off = Vec3::new(((p.x - at.x).abs() - half.x).max(0.0), (low - p.y).max(p.y - high).max(0.0), ((p.z - at.y).abs() - half.y).max(0.0));
                off.length() < thick
            })
        }
    }

    impl Woods for Rocks {
        fn ground(&self, _: Vec2) -> Option<f32> {
            Some(0.0)
        }
        fn open(&self, from: Vec3, to: Vec3) -> bool {
            (0..=40).all(|i| !self.hits(from.lerp(to, i as f32 / 40.0), 0.01))
        }
        fn top(&self, at: Vec2, from: f32) -> Option<f32> {
            let on = |(m, half, _): &&(Vec2, Vec2, [f32; 2])| (at - *m).abs().cmple(*half).all();
            Some(self.0.iter().filter(on).map(|r| r.2[1]).filter(|top| *top <= from).fold(0.0, f32::max))
        }
        fn fits(&self, feet: Vec3, faces: f32, tips: f32, low: bool) -> bool {
            let turn = Quat::from_rotation_y(faces) * Quat::from_rotation_x(tips);
            (0..=8).map(|i| i as f32 / 8.0).all(|t| {
                if low {
                    let ([aft, fore], high, thick) = RUNNING;
                    !self.hits(feet + Vec3::Y * high + turn * Vec3::NEG_Z * aft.lerp(fore, t), thick)
                } else {
                    let (thick, [knee, ears]) = UPRIGHT;
                    !self.hits(feet + Vec3::Y * (knee + thick).lerp(ears - thick, t), thick)
                }
            })
        }
    }

    /// Note 129: he stood with his body in the ledge.
    #[test]
    fn he_is_never_in_a_rock_wherever_he_starts_and_gets_away_from_it() {
        // A ledge that hangs over, boulders, a wall with a corner in it, a step he can leap on.
        let rocks = Rocks(vec![
            (Vec2::new(0.0, 0.0), Vec2::new(4.0, 2.0), [1.1, 2.6]),
            (Vec2::new(7.0, 1.0), Vec2::new(1.2, 1.4), [-1.0, 2.4]),
            (Vec2::new(4.0, 7.0), Vec2::new(1.0, 1.0), [-1.0, 3.0]),
            (Vec2::new(-6.0, 5.0), Vec2::new(0.4, 5.0), [-1.0, 4.0]),
            (Vec2::new(-3.0, 9.6), Vec2::new(3.0, 0.4), [-1.0, 4.0]),
            (Vec2::new(12.0, -2.0), Vec2::new(3.0, 3.0), [-1.0, 1.1]),
        ]);
        let (mut away, mut leapt, mut starts) = (0, 0, 0);
        for i in 0..240u32 {
            let start = Vec2::new(-9.0 + 26.0 * pseudo_rand(i * 3), -7.0 + 20.0 * pseudo_rand(i * 3 + 1));
            let from = Vec2::from_angle(pseudo_rand(i * 3 + 2) * std::f32::consts::TAU);
            let mut he = He::new(0.0);
            (he.at, he.does, he.faces) = (Vec3::new(start.x, 0.0, start.y), Does::Leaves(true), pseudo_rand(i + 5000) * 6.0);
            let eye = he.at + Vec3::new(from.x, 0.0, from.y) * 9.0 + Vec3::Y * 1.7;
            let mut was = None::<Vec3>;
            starts += 1;
            for tick in 0..60 * 9 {
                he.step(&rocks, &[], &Prey { eye, looks: (he.at - eye).normalize_or(Vec3::X), moon: Vec2::X }, true, DT);
                assert!(he.leap.is_some() || he.has_room(&rocks, he.faces, he.prowl.mood == Mood::Runs), "start {i}, tick {tick}: {:?} in a rock at {}", he.prowl.mood, he.at);
                // The first tick may take him out of the rock he was put into.
                assert!(tick < 2 || was.is_none_or(|w| w.distance(he.at) < 0.35), "start {i}, tick {tick}: jumped from {was:?} to {}", he.at);
                leapt += u32::from(he.leap.is_some_and(|l| l.2 == 0.0));
                was = Some(he.at);
            }
            away += u32::from(he.at.distance(eye) > 25.0);
            if he.at.distance(eye) <= 25.0 { println!("STUCK {i} from {start} eye {:.1} {:.1} at {:.1} {:?} speed {:.1} side {}", eye.x, eye.z, he.at, he.prowl.mood, he.speed, he.side); }
        }
        assert!(away * 100 >= starts * 95, "only {away} of {starts} got away");
        assert!(leapt > 0, "never leapt");
    }

    #[test]
    fn he_goes_with_the_night_and_is_never_seen_to_vanish() {
        let (woods, trunks) = (Slope, wood());
        let mut he = He::new(0.0);
        he.step(&woods, &trunks, &prey(-5.0, 0.0, Vec3::NEG_X), false, DT);
        assert!(!he.there(), "by day");
        he.step(&woods, &trunks, &prey(-5.0, 0.0, Vec3::NEG_X), true, DT);
        assert!(he.there());
        for _ in 0..60 * 240 {
            let eye = prey(-5.0, 0.0, Vec3::X);
            let look = Prey { looks: (he.at - eye.eye).normalize(), ..eye };
            let shown = he.shows(&woods, &trunks, &look);
            let at = he.at;
            he.step(&woods, &trunks, &look, false, DT);
            if !he.there() {
                assert!(!shown || at.distance(eye.eye) > 40.0, "vanished in plain sight, {:.0} m off", at.distance(eye.eye));
                return;
            }
        }
        panic!("still there: {he:?}");
    }

    /// Dry land only so far; then the sea.
    struct Point;

    impl Woods for Point {
        fn ground(&self, at: Vec2) -> Option<f32> {
            (at.length() < 1.2).then_some(10.0)
        }
        fn open(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
    }

    #[test]
    fn cornered_by_the_sea_he_goes_as_soon_as_nobody_looks() {
        let mut he = He::new(0.0);
        (he.at, he.does) = (Vec3::Y * 10.0, Does::Leaves(true));
        let eye = Vec3::new(-10.0, 11.7, 0.0);
        let looking = Prey { eye, looks: Vec3::X, moon: Vec2::X };
        for _ in 0..60 * 20 {
            he.step(&Point, &[], &looking, true, DT);
        }
        assert!(he.there(), "vanished in plain sight");
        assert!(he.at.xz().length() < 1.2, "in the sea: {}", he.at);
        for _ in 0..60 * 4 {
            he.step(&Point, &[], &Prey { looks: Vec3::NEG_X, ..looking }, true, DT);
        }
        assert!(!he.there(), "{he:?}");
    }

    #[test]
    fn small_copies_of_his_fur_are_as_thick_as_the_large_one() {
        // Strands two dots wide, with holes of six between them.
        let mut data: Vec<u8> = (0..64 * 64).flat_map(|i| [120, 120, 120, if i % 8 < 2 { 255 } else { 0 }]).collect();
        assert_eq!(smaller(&mut data, 64, 64), 7);
        assert_eq!(data.len(), 4 * (64 * 64 + 32 * 32 + 16 * 16 + 8 * 8 + 4 * 4 + 2 * 2 + 1));
        let half = &data[64 * 64 * 4..][..32 * 32 * 4];
        let cover = half.chunks_exact(4).filter(|p| p[3] >= 127).count() as f32 / 1024.0;
        assert!((0.2..0.35).contains(&cover), "{cover}");
        assert!(half.chunks_exact(4).filter(|p| p[3] > 0).all(|p| p[0].abs_diff(120) < 2));
    }

    #[test]
    fn a_picture_can_call_him_with_no_more_than_a_place() {
        let call: Call = serde_json::from_str(r#"{ "at": [1, 2, 3] }"#).unwrap();
        assert_eq!(call, Call { at: [1.0, 2.0, 3.0], faces: 0.0, gait: "stand".into(), share: 0.0, flees: false });
    }
}
