//! The course as a lap (note 151): from the bottom of the slope on between the pines, through a hollow trunk, up steps of rock, over a
//! beam, down a slide, over a gap for the second jump, along two walls, over trunks in a rhythm, up a wall, and to the bell
//! beside the start. Plain blocks for now, behind the switch `course_lap`; what is seen is what is solid.
//! Each part has a frame of its own: so far along the runner's way, and so far to the right of it.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::course_time::Gate;
use super::painted::{Painted, dressed};
use crate::area::CurrentArea;

/// Where the bell's post stands and which way the last stretch goes.
pub const BELL: Vec3 = Vec3::new(-66.0, 12.21, 70.5);
pub const HOME: Frame = Frame::new([-84.6, 81.0], [0.8708, -0.4916]);
/// The second board, seen by whoever comes down that stretch.
pub const BOARD: Vec3 = Vec3::new(-64.4, 12.21, 73.2);

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    from: Vec2,
    way: Vec2,
}

impl Frame {
    const fn new(from: [f32; 2], way: [f32; 2]) -> Self {
        Self { from: Vec2::from_array(from), way: Vec2::from_array(way) }
    }

    pub fn way(&self) -> Vec3 {
        Vec3::new(self.way.x, 0.0, self.way.y).normalize()
    }

    fn at(&self, along: f32, right: f32) -> Vec2 {
        let way = self.way.normalize();
        self.from + way * along + Vec2::new(-way.y, way.x) * right
    }

    fn up(&self, along: f32, right: f32, y: f32) -> Vec3 {
        let at = self.at(along, right);
        Vec3::new(at.x, y, at.y)
    }

    /// To be crossed there, from so far left to so far right, with the feet between these heights.
    fn gate(&self, along: f32, right: [f32; 2], feet: [f32; 2]) -> Gate {
        Gate { from: self.at(along, right[0]), to: self.at(along, right[1]), feet }
    }
}

const LOG: Frame = Frame::new([-144.6, 81.2], [0.8275, 0.5615]);
const STEPS: Frame = Frame::new([-136.5, 87.2], [0.7461, 0.6658]);
const BEAM: Frame = Frame::new([-129.4, 93.4], [0.9918, 0.1280]);
const BRANCH: Frame = Frame::new([-105.5, 102.3], [0.7479, -0.6638]);
const GAP: Frame = Frame::new([-97.5, 98.4], [0.9766, -0.2148]);
const WALLS: Frame = Frame::new([-78.0, 90.8], [0.9630, -0.2696]);
const FIVE: Frame = Frame::new([-67.5, 83.0], [-1.0, 0.0]);
/// The clearing is level.
const LEVEL: f32 = 12.21;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Wood,
    Rock,
    Rope,
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Box(Vec3),
    /// Its radius and how long it is, along its own y.
    Round(f32, f32),
    Ball(f32),
}

#[derive(Clone, Debug)]
struct Piece {
    name: &'static str,
    of: Of,
    shape: Shape,
    at: Transform,
    /// Paint on something else that is solid, and nothing one can touch.
    paint: bool,
}

impl Piece {
    fn solid(&self) -> Collider {
        match self.shape {
            Shape::Box(s) => Collider::cuboid(s.x, s.y, s.z),
            Shape::Round(r, long) => Collider::cylinder(r, long),
            Shape::Ball(r) => Collider::sphere(r),
        }
    }

    fn mesh(&self) -> Mesh {
        match self.shape {
            Shape::Box(s) => Cuboid::from_size(s).into(),
            Shape::Round(r, long) => Cylinder::new(r, long).into(),
            Shape::Ball(r) => Sphere::new(r).into(),
        }
    }
}

/// Upright on all sides: from here to there along, from left to right, from the lower height to the upper.
fn block(name: &'static str, of: Of, f: Frame, along: [f32; 2], right: [f32; 2], high: [f32; 2]) -> Piece {
    let middle = f.up((along[0] + along[1]) * 0.5, (right[0] + right[1]) * 0.5, (high[0] + high[1]) * 0.5);
    let size = Vec3::new(along[1] - along[0], high[1] - high[0], right[1] - right[0]);
    Piece { name, of, shape: Shape::Box(size), paint: false, at: Transform::from_translation(middle).with_rotation(Quat::from_rotation_arc(Vec3::X, f.way())) }
}

/// A board whose top goes from one height to another.
fn board(name: &'static str, of: Of, f: Frame, along: [f32; 2], right: [f32; 2], top: [f32; 2], thick: f32) -> Piece {
    let middle = (right[0] + right[1]) * 0.5;
    let (from, to) = (f.up(along[0], middle, top[0]), f.up(along[1], middle, top[1]));
    let level = Quat::from_rotation_arc(Vec3::X, f.way());
    let turn = level * Quat::from_rotation_z((top[1] - top[0]).atan2(along[1] - along[0]));
    let at = Transform::from_translation((from + to) * 0.5 - turn * Vec3::Y * thick * 0.5).with_rotation(turn);
    Piece { name, of, shape: Shape::Box(Vec3::new(from.distance(to), thick, right[1] - right[0])), at, paint: false }
}

/// A trunk across the way, its middle at one height on the left and another on the right.
fn trunk(name: &'static str, f: Frame, along: f32, right: [f32; 2], middle: [f32; 2], r: f32) -> Piece {
    let (from, to) = (f.up(along, right[0], middle[0]), f.up(along, right[1], middle[1]));
    let at = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize()));
    Piece { name, of: Of::Wood, shape: Shape::Round(r, from.distance(to)), at, paint: false }
}

fn post(name: &'static str, of: Of, at: Vec3, high: f32, r: f32) -> Piece {
    const BURIED: f32 = 0.3;
    Piece { name, of, shape: Shape::Round(r, high + BURIED), paint: false, at: Transform::from_translation(at + Vec3::Y * (high - BURIED) * 0.5) }
}

/// Two posts with rope round their heads, one on each side of the way: where it turns.
fn turning(all: &mut Vec<Piece>, left: Vec3, right: Vec3) {
    for at in [left, right] {
        all.push(post("Lap_Mark", Of::Wood, at, 2.2, 0.09));
        all.push(Piece { name: "Lap_Mark_Rope", of: Of::Rope, shape: Shape::Round(0.12, 0.35), paint: false, at: Transform::from_translation(at + Vec3::Y * 1.85) });
    }
}

fn pieces() -> Vec<Piece> {
    use Of::{Rock, Rope, Wood};
    let mut all = vec![
        // Four metres to crawl; the land rises by 0.6 m meanwhile. Banks on both sides, or one would run past; and two
        // boards inside that leave room first on the right and then on the left, or one would slide straight through.
        block("Lap_Log_Left", Wood, LOG, [1.0, 5.0], [-0.95, -0.75], [7.2, 9.35]),
        block("Lap_Log_Right", Wood, LOG, [1.0, 5.0], [0.75, 0.95], [7.2, 9.35]),
        board("Lap_Log_Roof", Wood, LOG, [1.0, 5.0], [-0.95, 0.95], [9.05, 9.65], 0.2),
        block("Lap_Log_Knot_1", Wood, LOG, [1.7, 1.9], [-0.75, -0.02], [7.2, 9.1]),
        block("Lap_Log_Knot_2", Wood, LOG, [3.6, 3.8], [0.02, 0.75], [7.2, 9.4]),
        block("Lap_Bank_Left", Rock, LOG, [2.0, 4.0], [-4.0, -0.95], [6.9, 9.9]),
        block("Lap_Bank_Right", Rock, LOG, [2.0, 4.0], [0.95, 4.0], [6.9, 9.9]),
        // Up to the first with a jump; from there one hangs from the second, and only to the right of its boulder one gets up.
        block("Lap_Step_1", Rock, STEPS, [2.0, 4.0], [-2.6, 0.5], [8.2, 10.5]),
        block("Lap_Step_2", Rock, STEPS, [4.0, 8.7], [-2.6, 4.4], [8.2, 13.0]),
        block("Lap_Step_Boulder", Rock, STEPS, [4.35, 5.5], [-2.6, 2.6], [13.0, 14.3]),
        // What the hands hold on to, and the post where it ends.
        Piece { paint: true, ..block("Lap_Step_Edge", Rope, STEPS, [3.98, 4.08], [-2.6, 4.4], [12.86, 13.02]) },
        post("Lap_Step_Post", Wood, STEPS.up(4.5, 4.1, 13.0), 1.6, 0.09),
        Piece { paint: true, ..post("Lap_Step_Post_Rope", Rope, STEPS.up(4.5, 4.1, 14.3), 0.25, 0.12) },
        block("Lap_Beam", Wood, BEAM, [-1.0, 12.6], [-0.2, 0.2], [12.42, 12.7]),
        post("Lap_Beam_Post_1", Wood, BEAM.up(4.0, 0.0, 10.26), 2.15, 0.12),
        post("Lap_Beam_Post_2", Wood, BEAM.up(8.0, 0.0, 10.86), 1.55, 0.12),
        post("Lap_Beam_Post_3", Wood, BEAM.up(12.0, 0.0, 11.14), 1.27, 0.12),
        // 1.25 m of room under it at the lowest: the slope leans to the left.
        trunk("Lap_Branch", BRANCH, 6.0, [-2.2, 2.2], [13.25, 14.35], 0.17),
        post("Lap_Branch_Post_1", Wood, BRANCH.up(6.0, -2.2, 11.85), 1.4, 0.10),
        post("Lap_Branch_Post_2", Wood, BRANCH.up(6.0, 2.2, 12.90), 1.45, 0.10),
        // Ten metres: one jump and the hands do not get there, two jumps do.
        board("Lap_Ramp", Wood, GAP, [0.2, 4.5], [-1.5, 1.5], [12.45, 14.10], 0.2),
        block("Lap_Ramp_Foot", Wood, GAP, [3.7, 4.4], [-1.3, 1.3], [11.6, 13.6]),
        block("Lap_Landing", Wood, GAP, [14.5, 17.0], [-1.9, 1.0], [11.2, 13.60]),
        // As the walls of the first part, the other way round.
        block("Lap_Wall_Left", Rock, WALLS, [1.0, 7.0], [-1.85, -1.35], [11.8, 15.61]),
        block("Lap_Wall_Right", Rock, WALLS, [5.0, 11.5], [1.35, 1.85], [11.8, 15.61]),
        block("Lap_Ledge", Wood, WALLS, [13.0, 15.5], [-1.7, 1.7], [11.8, 14.81]),
        // Over, over, up, and two leaps.
        trunk("Lap_Five_1", FIVE, 1.5, [-1.6, 1.6], [LEVEL + 0.72; 2], 0.20),
        trunk("Lap_Five_2", FIVE, 5.0, [-1.6, 1.6], [LEVEL + 0.72; 2], 0.20),
        block("Lap_Five_3", Wood, FIVE, [8.0, 9.8], [-1.6, 1.6], [11.9, LEVEL + 1.10]),
        trunk("Lap_Five_4", FIVE, 12.6, [-1.6, 1.6], [LEVEL + 0.35; 2], 0.22),
        trunk("Lap_Five_5", FIVE, 15.2, [-1.6, 1.6], [LEVEL + 0.35; 2], 0.22),
        block("Lap_Wall", Wood, HOME, [3.2, 4.2], [-1.8, 1.8], [11.9, 14.81]),
    ];
    for (along, right, r) in [(2.4, 0.3, 0.45), (4.4, -0.5, 0.50), (6.4, 0.6, 0.42), (8.4, -0.1, 0.50), (10.2, 0.5, 0.42)] {
        all.push(Piece { name: "Lap_Boulder", of: Rock, shape: Shape::Ball(r), paint: false, at: Transform::from_translation(WALLS.up(along, right, LEVEL)) });
    }
    // Between the pines there is nothing else to run to.
    turning(&mut all, Vec3::new(-121.2, 7.59, 73.1), Vec3::new(-121.8, 7.38, 69.9));
    turning(&mut all, Vec3::new(-128.0, 7.2, 73.4), Vec3::new(-128.3, 6.9, 70.6));
    turning(&mut all, Vec3::new(-134.2, 6.69, 72.0), Vec3::new(-134.6, 6.26, 69.0));
    turning(&mut all, Vec3::new(-140.2, 6.45, 72.0), Vec3::new(-141.6, 6.10, 68.2));
    turning(&mut all, Vec3::new(-143.4, 6.93, 75.0), Vec3::new(-139.6, 6.82, 74.3));
    turning(&mut all, Vec3::new(-107.4, 14.30, 104.2), Vec3::new(-104.2, 12.75, 100.2));
    // Feet for the trunks.
    for (along, high) in [(1.5, 0.55), (5.0, 0.55), (12.6, 0.16), (15.2, 0.16)] {
        all.extend([-1.35, 1.35].map(|right| post("Lap_Five_Post", Wood, FIVE.up(along, right, LEVEL), high, 0.10)));
    }
    // The bell hangs in a gate that shows from the last wall against the sky.
    for right in [-1.5, 1.5] {
        let foot = BELL + Vec3::new(-HOME.way().z, 0.0, HOME.way().x) * right;
        all.push(post("Lap_Home_Post", Wood, foot, 3.6, 0.12));
        for high in [1.2, 2.2, 3.2] {
            all.push(Piece { name: "Lap_Home_Rope", of: Rope, shape: Shape::Round(0.15, 0.45), at: Transform::from_translation(foot + Vec3::Y * high), paint: true });
        }
    }
    let across = Vec3::new(-HOME.way().z, 0.0, HOME.way().x);
    let turn = Quat::from_rotation_arc(Vec3::Y, across);
    all.push(Piece { name: "Lap_Home_Beam", of: Rope, shape: Shape::Round(0.14, 3.6), at: Transform::from_translation(BELL + Vec3::Y * 3.6).with_rotation(turn), paint: false });
    turning(&mut all, Vec3::new(-83.6, LEVEL, 80.9), Vec3::new(-86.6, LEVEL, 82.6));
    all
}

/// What has to be passed beyond the first part, in no order.
pub fn gates() -> Vec<Gate> {
    const ANY: f32 = 1000.0;
    vec![
        // In the trunk and not on it.
        LOG.gate(3.0, [-0.75, 0.75], [0.0, 8.7]),
        STEPS.gate(7.0, [-2.6, 4.4], [12.8, ANY]),
        BEAM.gate(9.0, [-0.6, 0.6], [12.4, ANY]),
        BRANCH.gate(6.0, [-2.2, 2.2], [0.0, 13.3]),
        // Eight metres out: higher than one jump is there.
        GAP.gate(12.5, [-3.0, 3.0], [12.9, ANY]),
        // Close along the second wall, off the ground.
        WALLS.gate(8.5, [0.4, 1.35], [LEVEL + 0.35, ANY]),
        WALLS.gate(14.2, [-1.7, 1.7], [14.6, ANY]),
        FIVE.gate(5.0, [-1.6, 1.6], [LEVEL + 0.6, ANY]),
        FIVE.gate(8.9, [-1.6, 1.6], [LEVEL + 0.9, ANY]),
        HOME.gate(3.7, [-1.8, 1.8], [14.6, ANY]),
    ]
}

pub fn stand(commands: &mut Commands, whole: Entity, area: &CurrentArea, meshes: &mut Assets<Mesh>, painted: &mut Assets<Painted>) -> usize {
    let mut paint = |name: &str, r: f32, g: f32, b: f32| {
        painted.add(dressed(name, StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: 0.9, ..default() }, area))
    };
    let (wood, rock, rope) = (paint("Lap_Wood", 0.20, 0.115, 0.06), paint("Lap_Rock", 0.16, 0.155, 0.145), paint("Lap_Rope", 0.50, 0.17, 0.07));
    let all = pieces();
    for piece in &all {
        let paint = match piece.of {
            Of::Wood => &wood,
            Of::Rock => &rock,
            Of::Rope => &rope,
        };
        let mut spawned = commands.spawn((Name::new(piece.name), Mesh3d(meshes.add(piece.mesh())), MeshMaterial3d(paint.clone()), piece.at, VisibilityRange::abrupt(0.0, 160.0), ChildOf(whole)));
        if !piece.paint {
            spawned.insert((RigidBody::Static, piece.solid()));
        }
    }
    all.len()
}

/// The fastest anybody can land here: off the highest top, with both jumps, on to the lowest ground beside it.
#[cfg(test)]
pub fn hardest_landing() -> f32 {
    const FALLS: f32 = 14.5;
    let up: f32 = [5.4, crate::player::moves::MovesRecipe::default().second].iter().map(|v| v * v / (2.0 * FALLS)).sum();
    // The boulder on the second step, over the foot of the steps; and the walls, over the clearing.
    [(14.3, 8.5), (15.61, LEVEL)].iter().map(|(top, foot)| (2.0 * FALLS * (top + up - foot)).sqrt()).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::moves::MovesRecipe;

    fn extent(name: &str) -> (Vec3, Vec3) {
        let all = pieces();
        let piece = all.iter().find(|p| p.name == name).unwrap();
        let around = piece.solid().aabb(piece.at.translation, piece.at.rotation, 0.0);
        (Vec3::new(around.min.x as f32, around.min.y as f32, around.min.z as f32), Vec3::new(around.max.x as f32, around.max.y as f32, around.max.z as f32))
    }

    #[test]
    fn each_part_asks_for_its_own_movement() {
        let r = MovesRecipe::default();
        let step = |a: &str, b: &str| extent(b).1.y - extent(a).1.y;
        // From the first step the hands find the edge of the second only in a leap, and the feet are then free.
        let up = step("Lap_Step_1", "Lap_Step_2");
        assert!(up > r.hands + 0.1 && up < r.hands + 1.0, "{up}");
        // One jump and the hands fall short of the landing, two jumps reach it.
        let (jump, falls, run) = (r.jump, r.gravity, r.run);
        let end = |name: &str, side: f32| {
            let p = pieces().into_iter().find(|p| p.name == name).unwrap();
            let Shape::Box(size) = p.shape else { panic!("{name}") };
            (p.at.translation + p.at.rotation * Vec3::X * size.x * 0.5 * side).dot(GAP.way())
        };
        let gap = end("Lap_Landing", -1.0) - end("Lap_Ramp", 1.0);
        let once = jump / falls + (2.0 * (jump * jump / (2.0 * falls) + r.hands + 0.5) / falls).sqrt();
        let twice = (jump + r.second) / falls + (2.0 * ((jump * jump + r.second * r.second) / (2.0 * falls) + 0.5) / falls).sqrt();
        assert!(once * run + 0.4 < gap && twice * run > gap, "{gap}: {} and {}", once * run, twice * run);
        assert!(extent("Lap_Five_1").1.y - LEVEL < r.vault && extent("Lap_Wall").1.y - LEVEL > r.reach);
    }

    #[test]
    fn a_trunk_lies_across_and_a_board_rises_the_runners_way() {
        for p in pieces().iter().filter(|p| p.name.starts_with("Lap_Five_") && matches!(p.shape, Shape::Round(..))) {
            assert!((p.at.rotation * Vec3::Y).dot(FIVE.way()).abs() < 1e-3);
        }
        let ramp = pieces().into_iter().find(|p| p.name == "Lap_Ramp").unwrap();
        let along = ramp.at.rotation * Vec3::X;
        assert!(along.y > 0.2 && along.x > 0.8, "{along}");
        for gate in gates() {
            assert!(gate.from.distance(gate.to) > 0.5 && gate.feet[0] < gate.feet[1]);
        }
    }
}
