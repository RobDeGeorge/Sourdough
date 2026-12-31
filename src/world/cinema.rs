//! The cinema in the rock (note 145): where its door stands, and where the land is left out for it.
//! The room behind the door is not built yet.

use bevy::prelude::*;

/// The middle of the door's sill, on its floor, and which way one goes in, in the world's x and z.
/// The face of the rock rises there from 2.2 to 4.6 m within a metre, 3 m wide.
const DOOR: Vec3 = Vec3::new(-175.2, 1.2, -13.3);
const IN: Vec2 = Vec2::new(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
/// The land is left out so far before the sill and behind it, and so far to each side. The frame of rock covers the edge,
/// which goes in steps as wide as the ground's.
const CUT: [f32; 3] = [0.6, 2.2, 1.3];

/// Whether the land is left out here for the door.
pub(super) fn mouth(at: Vec2) -> bool {
    let to = at - DOOR.xz();
    (-CUT[0]..CUT[1]).contains(&to.dot(IN)) && to.dot(IN.perp()).abs() < CUT[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouth_lies_along_the_way_in_and_not_square_to_the_map() {
        let at = |along: f32, aside: f32| mouth(DOOR.xz() + IN * along + IN.perp() * aside);
        assert!(at(0.0, 0.0) && at(2.0, 1.2) && at(2.0, -1.2) && at(-0.5, 0.0));
        assert!(!at(2.4, 0.0) && !at(-0.8, 0.0) && !at(1.0, 1.4) && !at(1.0, -1.4));
    }
}
