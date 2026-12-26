//! Numbers get coarse far from zero: a hundred kilometres out, a step is nearly
//! a centimetre, and everything trembles. So over land in tiles the middle of
//! the numbers comes along: when the player is far from it, it moves to them,
//! and everything there is moves back by as much. Nothing is seen to move.
//!
//! "World" is where something really is, in whole metres and a rest; "here" is
//! what `Transform` and `Motion` hold. `Origin` is the way from one to the other.

use bevy::prelude::*;

use crate::area::{CurrentArea, InArea};
use crate::player::Player;
use crate::player::motion::Motion;

/// The middle moves in steps of this many metres: whole patches of land.
pub const STEP: i32 = 512;
/// It moves when the player is further from it than this, one way or the other.
/// More than half a step, or somebody pacing over a line would move it each time.
const FAR: f32 = 400.0;

/// Where the zero of `Transform` is in the world, x and z.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin(pub IVec2);

/// Plants, waves and whatever else has a pattern take their place from numbers
/// that begin again every so many metres: small enough to be exact, and the
/// same whenever and from wherever anybody comes. Round the middle of the world
/// they are the world's own.
pub const AGAIN: i32 = 4096;

/// A place in the world, in the numbers patterns are made with.
pub fn frame(world: IVec2) -> Vec2 {
    let half = IVec2::splat(AGAIN / 2);
    ((world + half).rem_euclid(half * 2) - half).as_vec2()
}

impl Origin {
    /// What to add to a place that is here, for the numbers of patterns:
    /// `origin` in air.wesl, and the sums that must agree with the shaders.
    pub fn patterns(self) -> Vec2 {
        frame(self.0)
    }

    /// From a place in the world, in whole metres, to here.
    pub fn here(self, world: IVec2) -> Vec2 {
        (world - self.0).as_vec2()
    }

    /// Which square of the world, this wide, holds a place that is here. The
    /// sum is done in whole numbers, so it is right however far out.
    pub fn square(self, here: Vec2, wide: i32) -> IVec2 {
        let whole = here.floor().as_ivec2();
        (self.0 + whole).div_euclid(IVec2::splat(wide))
    }

    /// How far the middle should move for somebody here; nothing if it is near enough.
    pub fn due(here: Vec2) -> IVec2 {
        if here.abs().max_element() <= FAR {
            return IVec2::ZERO;
        }
        (here / STEP as f32).round().as_ivec2() * STEP
    }
}

/// The middle has moved; whoever keeps places of their own takes this off them.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shifted(pub Vec3);

pub struct OriginPlugin;

impl Plugin for OriginPlugin {
    fn build(&self, app: &mut App) {
        // Between frames, when nobody is halfway through a sum with a place in it.
        app.init_resource::<Origin>().add_message::<Shifted>().add_systems(First, shift.run_if(resource_exists::<CurrentArea>));
    }
}

fn shift(
    mut origin: ResMut<Origin>,
    mut area: ResMut<CurrentArea>,
    mut player: Query<(&mut Motion, &mut Player)>,
    mut things: Query<&mut Transform, (With<InArea>, Without<ChildOf>)>,
    mut tell: MessageWriter<Shifted>,
) {
    // What is set into the land counts its places from the middle. It can only
    // move once such a scene comes and goes with the player.
    if !area.def.tiles || area.def.own_ground.is_some() {
        return;
    }
    let Ok((mut motion, mut body)) = player.single_mut() else { return };
    let by = Origin::due(motion.pos.xz());
    if by == IVec2::ZERO {
        return;
    }
    origin.0 += by;
    let off = Vec3::new(by.x as f32, 0.0, by.y as f32);
    motion.pos -= off;
    body.shift(off);
    for mut at in &mut things {
        at.translation -= off;
    }
    let edges = &mut area.layout.bounds;
    (edges.min_x, edges.max_x) = (edges.min_x - off.x, edges.max_x - off.x);
    (edges.min_z, edges.max_z) = (edges.min_z - off.z, edges.max_z - off.z);
    area.spawn.pos = (Vec3::from(area.spawn.pos) - off).into();
    tell.write(Shifted(off));
    info!("the middle of the numbers is now at {} {}", origin.0.x, origin.0.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_until_you_are_far_and_then_you_are_near() {
        assert_eq!(Origin::due(Vec2::new(399.0, -399.0)), IVec2::ZERO);
        for at in [Vec2::new(401.0, 3.0), Vec2::new(-700.0, 1900.0), Vec2::new(12.0, -5000.0)] {
            let left = at - Origin::due(at).as_vec2();
            assert!(left.abs().max_element() <= STEP as f32 / 2.0, "{at} leaves {left}");
        }
    }

    #[test]
    fn patterns_are_the_worlds_own_near_the_middle() {
        assert_eq!(frame(IVec2::new(-512, 1024)), Vec2::new(-512.0, 1024.0));
        // What is drawn here, and what is baked for its square, get the same.
        let (origin, square) = (Origin(IVec2::new(10_240, -9_728)), IVec2::new(10_368, -9_984));
        assert_eq!(origin.here(square) + origin.patterns(), frame(square));
    }

    #[test]
    fn pacing_over_the_line_moves_it_once() {
        let mut here = Vec2::new(401.0, 0.0);
        here -= Origin::due(here).as_vec2();
        // Straight back again: 200 m and more before it would move back.
        here.x -= 150.0;
        assert_eq!(Origin::due(here), IVec2::ZERO);
    }

    #[test]
    fn squares_are_right_a_thousand_kilometres_out() {
        let far = Origin(IVec2::new(1_000_000 / STEP * STEP, -(1_000_000 / STEP) * STEP));
        let corner = far.square(Vec2::ZERO, 32);
        // A hair to either side of the edge between two squares.
        assert_eq!(far.square(Vec2::new(-0.001, 0.0), 32), corner - IVec2::X);
        assert_eq!(far.square(Vec2::new(31.999, 0.0), 32), corner);
        assert_eq!(far.square(Vec2::new(32.0, 0.0), 32), corner + IVec2::X);
        assert_eq!(far.here(corner * 32), Vec2::ZERO);
    }

    #[test]
    fn moving_the_middle_moves_nothing_in_the_world() {
        let (at, mut origin) = (Vec2::new(700.25, -1234.5), Origin::default());
        let square = origin.square(at, 32);
        let by = Origin::due(at);
        origin.0 += by;
        assert_eq!(origin.square(at - by.as_vec2(), 32), square);
    }
}
