//! What a film (`film.rs`) asks of those who play in it, one picture at a time: robots that act instead of standing
//! about, the ship on a way laid down beforehand, the great light turned by hand. Nobody asks while somebody plays.

use bevy::prelude::*;

use super::flight::Craft;

/// Parts of a robot, as in `robots.rs`.
pub const PARTS: usize = 21;

#[derive(Resource, Default)]
pub struct Stage {
    /// How many robots of its own the film wants, whether they are in this shot or not.
    pub wanted: usize,
    pub actors: Vec<Actor>,
    pub ship: Option<Craft>,
    /// Which way the great light points, radians.
    pub beacon: Option<f32>,
}

/// Where a robot is and how it holds itself, all of it seen from between its feet, looking to -z.
#[derive(Clone, Debug)]
pub struct Actor {
    pub stands: Transform,
    /// Each part turned on its joint, on top of what looking and breathing do.
    pub bends: [Vec3; PARTS],
    /// The hips pushed aside.
    pub off: Vec3,
    /// Left and right foot away from where they stand, and the toes up, radians.
    pub feet: [(Vec3, f32); 2],
    /// Where a hand is wanted, and how much.
    pub reach: [Option<(Vec3, f32)>; 2],
    /// What its eyes follow, in the world, and how much.
    pub looks: Option<(Vec3, f32)>,
    /// 0 out, 1 as always, more flares up.
    pub fire: f32,
    /// Parts that go their own way for a while.
    pub free: Vec<(usize, Transform)>,
    /// Struck off this picture, with this push, in the world.
    pub lose: Vec<(usize, Vec3)>,
    /// All that lies about may come back now.
    pub mends: bool,
    /// Its feet find the ground by themselves.
    pub grounded: bool,
}

impl Actor {
    /// Under the ground, out of everybody's sight.
    pub fn away() -> Self {
        Self {
            stands: Transform::from_xyz(0.0, -300.0, 0.0),
            bends: [Vec3::ZERO; PARTS],
            off: Vec3::ZERO,
            feet: [(Vec3::ZERO, 0.0); 2],
            reach: [None; 2],
            looks: None,
            fire: 1.0,
            free: vec![],
            lose: vec![],
            mends: false,
            grounded: false,
        }
    }
}
