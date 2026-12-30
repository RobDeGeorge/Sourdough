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
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

const FILE: &str = "things/werewolf.glb";
const GAITS: [&str; 3] = ["stand", "stalk", "four"];
/// Metres to a round of each gait, as its feet go in the model.
const STRIDE: [f32; 3] = [f32::MAX, 0.78, 2.88];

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
}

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
    /// After them, to bite: only when a game asks for it.
    Hunts,
}

/// What a game asks of him: `src/game`. Without it he only watches, as ever.
#[derive(Resource, Default)]
pub struct Hunt {
    /// He is after the player.
    pub on: bool,
    /// Nothing moves: a panel is open.
    pub still: bool,
    /// They are by the fire or under a roof: he keeps off.
    pub safe: bool,
    /// Somebody's lamp is on him: he hardly dares.
    pub dazzled: bool,
    /// Metres a second at full run.
    pub pace: f32,
    /// Seconds he stays away once he has given up.
    pub respite: f32,
    /// He was struck: he stands dazed for so long.
    pub dazed: f32,
    /// He has had enough.
    pub driven: bool,
    /// Seconds until he can bite again.
    wait: f32,
    /// Whether he was after them a moment ago.
    began: bool,
    /// He is on the hunt just now.
    pub near: bool,
}

/// Down a bank so high he leaps in a hunt.
const LEAPS: f32 = 6.5;

/// He has bitten.
#[derive(Message, Clone, Copy, Debug)]
pub struct Bite;

/// As near as he comes to bite, and seconds between two bites.
const BITES: (f32, f32) = (1.9, 1.7);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lair {
    Sits,
    /// Up and round to whoever comes; so many seconds yet.
    Wakes(f32),
    /// To which of `WAY_OUT`.
    Flees(usize),
}

/// Where he lies in the cellar and how he gets away, from the middle of the tower's floor: the empties `Wolf_*` of the model.
/// The last is deep in the cleft, where no light comes and nobody gets in.
const WAY_OUT: [Vec3; 6] = [
    Vec3::new(3.0, -3.64, 6.3),
    Vec3::new(0.8, -3.64, 7.3),
    Vec3::new(-0.2, -3.64, 7.6),
    Vec3::new(-0.6, -3.64, 8.4),
    Vec3::new(-0.9, -3.64, 9.6),
    Vec3::new(-1.8, -3.64, 10.6),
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
}

fn ahead(faces: f32) -> Vec2 {
    Vec2::new(-faces.sin(), -faces.cos())
}

fn facing(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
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
        Self { does: Does::Away(wait), at: Vec3::ZERO, faces: 0.0, prowl: Prowl::default(), speed: 0.0, here: 0.0, seen: 0.0, stared: 0.0, blind: 0.0, stuck: 0.0, off: 0.0, unseen: 0.0, howls: 150.0, dice: 5 }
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
            if !level || trunks.iter().any(|t| t.at.distance(at) < t.wide + 0.35) {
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
            Does::Away(_) | Does::Dens(_) | Does::Hunts => {}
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
        if let Some(way) = want
            && let Some(way) = self.round(woods, trunks, way, 2.0)
        {
            look = way;
            self.speed += (speed - self.speed).clamp(-9.0 * dt, 7.0 * dt);
            // He goes where he faces, so his feet do not slide sideways.
            let aside = ahead(self.faces).dot(way).max(0.0);
            let next = self.at.xz() + ahead(self.faces).lerp(way, 0.5).normalize_or(way) * self.speed * aside * dt;
            if let Some(high) = woods.ground(next) {
                self.at = Vec3::new(next.x, high, next.y);
            }
        } else {
            self.speed = 0.0;
        }
        let went = self.at.xz().distance(was.xz());
        self.stuck = if want.is_some() && went < 0.1 * dt { self.stuck + dt } else { 0.0 };
        let mood = match (want.is_some(), speed > 2.0) {
            (false, _) => Mood::Stands,
            (_, false) => Mood::Stalks,
            _ => Mood::Runs,
        };
        if mood != self.prowl.mood {
            self.prowl.mood = mood;
        }
        self.prowl.rounds += went / STRIDE[mood as usize];
        // He turns as he goes; watching, only when they have gone well round him.
        let by = (facing(look) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let turn = match mood {
            Mood::Stands if by.abs() < 0.06 => 0.0,
            Mood::Stands => 0.9,
            Mood::Stalks => 1.8,
            Mood::Runs => 4.5,
        };
        self.faces += by.clamp(-turn * dt, turn * dt);
        howl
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
                    self.away();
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
                self.prowl.rounds += went / STRIDE[Mood::Runs as usize];
                (look, turn) = (way, 7.0);
            }
        }
        let by = (facing(look) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.faces += by.clamp(-turn * dt, turn * dt);
    }

    /// Out of the dark behind their back, wherever they are: a hunt needs no trees. Whether he found a place.
    fn ambush(&mut self, woods: &impl Woods, trunks: &[Trunk], prey: &Prey) -> bool {
        let back = -prey.looks.xz().normalize_or(Vec2::X);
        for k in 0..12 {
            // Straight behind first, and then ever further round to either side.
            let turn = (k / 2) as f32 * 0.32 * if k % 2 == 0 { 1.0 } else { -1.0 };
            let at = prey.eye.xz() + Vec2::from_angle(turn).rotate(back) * (30.0 + 14.0 * self.luck());
            let Some(high) = woods.ground(at) else { continue };
            if (high - prey.eye.y).abs() > 14.0 || trunks.iter().any(|t| t.at.distance(at) < t.wide + 0.6) {
                continue;
            }
            self.at = Vec3::new(at.x, high, at.y);
            if self.shows(woods, trunks, prey) {
                continue;
            }
            self.faces = facing(prey.eye.xz() - at);
            (self.here, self.seen, self.stared, self.blind, self.stuck, self.speed, self.off, self.unseen) = default();
            self.does = Does::Hunts;
            return true;
        }
        false
    }

    /// One moment of a hunt. Whether he bites.
    fn hunts(&mut self, woods: &impl Woods, trunks: &[Trunk], prey: &Prey, hunt: &mut Hunt, dt: f32) -> bool {
        let to = (prey.eye - self.at).xz();
        let far = to.length();
        hunt.wait -= dt;
        hunt.dazed = (hunt.dazed - dt).max(0.0);
        self.here += dt;
        if std::mem::take(&mut hunt.driven) || hunt.safe {
            (self.does, self.off, self.unseen) = (Does::Leaves(true), 0.0, 0.0);
            return false;
        }
        let bites = far < BITES.0 && hunt.wait <= 0.0 && hunt.dazed <= 0.0;
        if bites {
            hunt.wait = BITES.1;
        }
        // After a bite he circles off, and then comes again.
        let off = hunt.wait > BITES.1 * 0.45;
        let speed = if hunt.dazed > 0.0 || far < BITES.0 * 0.8 && !off { 0.0 } else if hunt.dazzled { hunt.pace * 0.3 } else { hunt.pace };
        let want = to.normalize_or(Vec2::X);
        let want = if off { Vec2::from_angle(1.9).rotate(want) } else { want };
        let was = self.at.xz();
        if speed > 0.0 && let Some(way) = self.round(woods, trunks, want, LEAPS) {
            self.speed += (speed - self.speed).clamp(-14.0 * dt, 9.0 * dt);
            let next = was + way * self.speed * dt;
            if let Some(high) = woods.ground(next) {
                // Down a bank he falls, and is not at its foot at once.
                self.at = Vec3::new(next.x, high.max(self.at.y - 9.0 * dt), next.y);
            }
        } else {
            self.speed = 0.0;
        }
        let went = self.at.xz().distance(was);
        self.stuck = if speed > 0.0 && went < 0.1 * dt { self.stuck + dt } else { 0.0 };
        // Nowhere to go from here: he tries from elsewhere.
        if self.stuck > 6.0 || far > LOST {
            self.does = Does::Away(4.0);
        }
        self.prowl.mood = if speed == 0.0 { Mood::Stands } else if self.speed > 2.4 { Mood::Runs } else { Mood::Stalks };
        self.prowl.rounds += went / STRIDE[self.prowl.mood as usize];
        let look = if went > 0.0 && !off { self.at.xz() - was } else { to };
        let by = (facing(look) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.faces += by.clamp(-7.0 * dt, 7.0 * dt);
        bites
    }

    /// The way he means, or the next one that is free. `leaps`: how far down he goes in one bound.
    fn round(&self, woods: &impl Woods, trunks: &[Trunk], way: Vec2, leaps: f32) -> Option<Vec2> {
        let from = self.at.xz();
        [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6].into_iter().map(|a| Vec2::from_angle(a).rotate(way)).find(|way| {
            let next = from + way * 1.8;
            let clear = trunks.iter().all(|t| {
                let on = (t.at - from).dot(*way).clamp(0.0, 1.8);
                // Already beside it, he may well go on, only not into it.
                (from + way * on).distance(t.at) > t.wide + 0.3 || (t.at - from).dot(*way) < 0.0
            });
            let up = |p: Vec2| woods.ground(p).map(|g| g - self.at.y);
            clear && up(next).is_some_and(|by| by < 2.0 && by > -leaps) && up(from + way * 0.6).is_some() && woods.open(self.at + Vec3::Y * 0.9, Vec3::new(next.x, self.at.y + 0.9 + up(next).unwrap_or(0.0).max(0.0), next.y))
        })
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
    /// Seconds until he may lie in the cellar again.
    rest: f32,
    share: [f32; 3],
    time: f32,
    combed: bool,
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
struct Gaits([(AnimationNodeIndex, f32); 3]);

pub struct WerewolfPlugin;

impl Plugin for WerewolfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Called>()
            .init_resource::<Hunt>()
            .add_message::<Bite>()
            .add_observer(whole)
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Wolf>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(PostUpdate, look.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate).run_if(resource_exists::<Wolf>.and_then(in_state(AppState::Playing))))
            .add_systems(Update, (come, comb, live, pose, shine).chain().run_if(resource_exists::<Wolf>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing))));
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.id != "island_cove" || !switches.on("werewolf") {
        return;
    }
    commands.insert_resource(Wolf { file: assets.load(FILE), he: He::new(FIRST), trunks: vec![], look: 0.0, warm: 0, rest: 0.0, share: [1.0, 0.0, 0.0], time: 0.0, combed: false });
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
        commands.spawn((InArea, Name::new("Werewolf"), Werewolf, WorldAssetRoot(scene.clone()), Transform::from_xyz(0.0, -400.0, 0.0), Visibility::Hidden));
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
    (mut howls, mut bitten): (MessageWriter<Howl>, MessageWriter<Bite>),
    mut hunt: ResMut<Hunt>,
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
        if called.is_changed() {
            wolf.he.at = Vec3::from(call.at);
            wolf.he.at.y = woods.ground(wolf.he.at.xz()).unwrap_or(call.at[1]);
            wolf.he.faces = call.faces.to_radians();
            (wolf.he.off, wolf.he.stuck, wolf.he.speed, wolf.look) = default();
            wolf.he.does = Does::Leaves(true);
        }
    } else if let Some(call) = &called.0 {
        let place = Vec3::from(call.at);
        let high = woods.ground(place.xz()).filter(|g| (g - place.y).abs() < 20.0).unwrap_or(place.y);
        *at = Transform::from_translation(place.with_y(high)).with_rotation(Quat::from_rotation_y(call.faces.to_radians()));
        shown.set_if_neq(Visibility::Inherited);
        return;
    }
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
        // He comes and goes there only while nobody sees it: from the hatch one does not see so far in.
        if !night && !wolf.he.there() && !den.visited && wolf.rest <= 0.0 {
            wolf.he.at = middle + WAY_OUT[0];
            wolf.he.faces = facing(Vec2::new(0.3, 1.0));
            (wolf.he.stared, wolf.he.speed, wolf.he.prowl.mood) = (0.0, 0.0, Mood::Stands);
            wolf.he.does = Does::Dens(Lair::Sits);
        } else if lies && night && !den.looked_into {
            wolf.he.away();
        } else if lies {
            wolf.he.dens(middle, eye.translation, *eye.forward(), den.visited, dt);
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
    if hunt.still {
        return;
    }
    if hunt.on {
        // When it begins he is not far.
        if !std::mem::replace(&mut hunt.began, true) && let Does::Away(wait) = &mut wolf.he.does {
            *wait = wait.min(6.0);
        }
        match wolf.he.does {
            // Not for minutes, as he else would.
            Does::Away(wait) if wait > hunt.respite => wolf.he.does = Does::Away(hunt.respite),
            Does::Away(wait) if wait <= dt * 2.0 && outside && !hunt.safe => {
                let Wolf { he, trunks, .. } = &mut *wolf;
                if he.ambush(&woods, trunks, &prey) {
                    howls.write(Howl { at: he.at });
                }
            }
            // He shows himself for a moment before he comes.
            Does::Watches | Does::Goes(_) if wolf.he.here > 2.5 && !hunt.safe => {
                wolf.he.does = Does::Hunts;
                howls.write(Howl { at: wolf.he.at });
            }
            _ => {}
        }
    } else if wolf.he.does == Does::Hunts {
        wolf.he.does = Does::Leaves(true);
    }
    hunt.began &= hunt.on;
    hunt.near = wolf.he.does == Does::Hunts;
    if hunt.near {
        if wolf.he.hunts(&woods, &wolf.trunks, &prey, &mut hunt, dt) {
            bitten.write(Bite);
        }
    } else if (outside || wolf.he.there())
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
    let way = ahead(he.faces) * 0.7;
    let lean = match (woods.ground(he.at.xz() + way), woods.ground(he.at.xz() - way)) {
        (Some(a), Some(b)) => ((a - b) / 1.4).atan() * wolf.share[2],
        _ => 0.0,
    };
    *at = Transform::from_translation(he.at).with_rotation(Quat::from_rotation_y(he.faces) * Quat::from_rotation_x(lean));
}

/// His gaits run by the way he goes, one fading into the other. For a picture he is held in the moment asked for.
#[allow(clippy::type_complexity)]
fn pose(
    mut commands: Commands,
    mut wolf: ResMut<Wolf>,
    called: Res<Called>,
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
        let [Some(a), Some(b), Some(c)] = all else { return };
        for (node, _) in [a, b, c] {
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
        commands.entity(who).insert((AnimationGraphHandle(graphs.add(graph)), Gaits([a, b, c])));
        return;
    };
    if called.0.is_none() && !wolf.he.there() {
        return;
    }
    let mut shares = [wolf.time / 4.0, wolf.he.prowl.rounds, wolf.he.prowl.rounds];
    if let Some(call) = called.0.as_ref().filter(|c| !c.flees) {
        let which = GAITS.iter().position(|g| *g == call.gait).unwrap_or(0);
        shares = [call.share.clamp(0.0, 0.9999); 3];
        wolf.share = [0, 1, 2].map(|i| f32::from(i == which));
    } else {
        let (now, by) = (wolf.he.prowl.mood as usize, time.delta_secs() / 0.35);
        for (i, share) in wolf.share.iter_mut().enumerate() {
            *share = (*share + if i == now { by } else { -by }).clamp(0.0, 1.0);
        }
    }
    for ((node, long), (share, round)) in gaits.0.iter().zip(wolf.share.iter().zip(shares)) {
        if let Some(plays) = plays.animation_mut(*node) {
            plays.set_weight(*share).seek_to(long * round.rem_euclid(1.0));
        }
    }
}

/// How far his head goes round after whoever he watches, radians.
const TURNS: f32 = 1.0;

/// Standing or stalking he keeps his eyes on them, whatever his body does.
fn look(wolf: Res<Wolf>, eye: Single<&Transform, (With<PlayerCamera>, Without<Head>)>, bones: Query<&GlobalTransform>, mut heads: Query<(&ChildOf, &mut Transform), With<Head>>) {
    let much = wolf.share[0] + 0.75 * wolf.share[1];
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
    if matches!(wolf.he.does, Does::Dens(_)) {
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
            if !he.there() {
                assert!(i > 90, "he does not vanish at once");
                assert!((was - middle - WAY_OUT[5]).length() < 1.0);
                assert!(least > 0.8, "{least}");
                return;
            }
            assert!(he.at.distance(was) < 0.15);
            least = least.min((he.at - near).xz().length());
        }
        panic!("he never got away: {:?} {}", he.does, he.at - middle);
    }

    fn prey(x: f32, z: f32, looks: Vec3) -> Prey {
        Prey { eye: Vec3::new(x, 11.7 + x * 0.05, z), looks, moon: Vec2::NEG_X }
    }

    const DT: f32 = 1.0 / 60.0;

    /// Level ground with a bank five metres high right across it.
    struct Bank;

    impl Woods for Bank {
        fn ground(&self, at: Vec2) -> Option<f32> {
            Some(if at.x > 10.0 { 6.5 } else { 1.5 })
        }
        fn open(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
    }

    #[test]
    fn in_a_hunt_a_bank_does_not_stop_him() {
        let mut he = He::new(0.0);
        (he.at, he.does) = (Vec3::new(30.0, 6.5, 0.0), Does::Hunts);
        let below = Prey { eye: Vec3::new(0.0, 3.2, 0.0), looks: Vec3::NEG_X, moon: Vec2::NEG_X };
        let mut hunt = Hunt { on: true, pace: 6.0, ..default() };
        let mut bites = 0;
        for _ in 0..600 {
            let was = he.at;
            bites += he.hunts(&Bank, &[], &below, &mut hunt, DT) as u32;
            assert!(he.at.distance(was) < 0.3, "he falls and does not vanish");
        }
        assert!(bites > 0);
    }

    #[test]
    fn a_hunt_needs_no_trees_and_ends_at_the_fire() {
        let mut he = He::new(0.0);
        let open = prey(0.0, 0.0, Vec3::NEG_X);
        assert!(he.ambush(&Slope, &[], &open));
        assert!((25.0..50.0).contains(&he.at.distance(open.eye)) && !he.shows(&Slope, &[], &open));
        let mut hunt = Hunt { on: true, pace: 6.0, ..default() };
        let bites = (0..900).filter(|_| he.hunts(&Slope, &[], &open, &mut hunt, DT)).count();
        assert!((2..8).contains(&bites), "{bites} in fifteen seconds");
        // Struck, he stands; by the fire he gives up.
        hunt.dazed = 1.0;
        assert!((0..50).all(|_| !he.hunts(&Slope, &[], &open, &mut hunt, DT)));
        hunt.safe = true;
        assert!(!he.hunts(&Slope, &[], &open, &mut hunt, DT));
        assert_eq!(he.does, Does::Leaves(true));
    }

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
