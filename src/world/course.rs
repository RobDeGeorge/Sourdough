//! The course in the clearing (note 60), of plain blocks for now: what stands where is from docs/plans/course.txt
//! on work/jr-tent. Vault, low trunk, two walls, a deck to climb, a gap, and a slide downhill.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::origin::Origin;
use super::painted::{Painted, dressed};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A trunk from one point to the other, so thick from its middle.
    Trunk(f32),
    /// Upright from the ground there, so high, and so thick from its middle.
    Post(f32, f32),
    /// Along the line, so wide across, from the first height up to the second.
    Block { wide: f32, from: f32, to: f32 },
    /// A boulder half in the ground.
    Round(f32),
}

const WOOD: Color = Color::srgb(0.42, 0.29, 0.18);
const ROCK: Color = Color::srgb(0.42, 0.41, 0.39);

struct Bit {
    name: &'static str,
    from: Vec3,
    to: Vec3,
    shape: Shape,
}

const fn bit(name: &'static str, from: [f32; 3], to: [f32; 3], shape: Shape) -> Bit {
    Bit { name, from: Vec3::from_array(from), to: Vec3::from_array(to), shape }
}

const fn one(name: &'static str, at: [f32; 3], shape: Shape) -> Bit {
    bit(name, at, at, shape)
}

/// x, height, z. A trunk's heights are its own middle's: the ground there and what is to be above or below it.
const BITS: [Bit; 25] = [
    one("Course_Start_1", [-63.72, 12.42, 61.52], Shape::Post(2.6, 0.12)),
    one("Course_Start_2", [-64.28, 12.74, 58.48], Shape::Post(2.6, 0.12)),
    bit("Course_Vault", [-68.63, 12.91, 62.47], [-69.21, 12.91, 59.32], Shape::Trunk(0.22)),
    one("Course_Vault_Post_1", [-68.70, 12.21, 62.07], Shape::Post(0.55, 0.10)),
    one("Course_Vault_Post_2", [-69.14, 12.21, 59.72], Shape::Post(0.55, 0.10)),
    bit("Course_Low", [-72.57, 13.64, 63.18], [-73.14, 13.64, 60.04], Shape::Trunk(0.18)),
    one("Course_Low_Post_1", [-72.57, 12.21, 63.18], Shape::Post(1.35, 0.10)),
    one("Course_Low_Post_2", [-73.14, 12.21, 60.04], Shape::Post(1.35, 0.10)),
    bit("Course_Wall_Right", [-76.12, 12.21, 60.42], [-82.02, 12.21, 61.50], Shape::Block { wide: 0.5, from: 11.9, to: 15.61 }),
    bit("Course_Wall_Left", [-79.92, 12.21, 64.67], [-86.32, 12.21, 65.84], Shape::Block { wide: 0.5, from: 11.9, to: 15.61 }),
    one("Course_Boulder_1", [-77.68, 12.21, 63.00], Shape::Round(0.45)),
    one("Course_Boulder_2", [-79.81, 12.21, 62.47], Shape::Round(0.50)),
    one("Course_Boulder_3", [-81.83, 12.21, 63.65], Shape::Round(0.40)),
    one("Course_Boulder_4", [-83.77, 12.21, 63.09], Shape::Round(0.50)),
    one("Course_Boulder_5", [-85.39, 12.21, 64.19], Shape::Round(0.42)),
    bit("Course_Deck_1", [-89.09, 12.21, 64.56], [-92.04, 12.21, 65.10], Shape::Block { wide: 3.4, from: 11.7, to: 14.81 }),
    // Three steps up to the deck, for whoever does not climb.
    bit("Course_Step_1", [-87.20, 12.21, 61.79], [-88.00, 12.21, 61.93], Shape::Block { wide: 1.0, from: 11.9, to: 12.86 }),
    bit("Course_Step_2", [-88.00, 12.21, 61.93], [-88.80, 12.21, 62.08], Shape::Block { wide: 1.0, from: 11.9, to: 13.51 }),
    bit("Course_Step_3", [-88.80, 12.21, 62.08], [-89.90, 12.21, 62.28], Shape::Block { wide: 1.0, from: 11.9, to: 14.16 }),
    one("Course_Rock", [-88.32, 12.21, 67.67], Shape::Post(2.6, 0.8)),
    bit("Course_Deck_2", [-96.47, 11.89, 65.90], [-98.93, 11.27, 66.35], Shape::Block { wide: 3.4, from: 10.4, to: 14.41 }),
    // Beyond where one lands who runs off the deck, and who jumps off it. It leans a little, as the ground does.
    bit("Course_Slide", [-113.82, 9.42, 71.10], [-114.54, 9.06, 67.16], Shape::Trunk(0.20)),
    one("Course_Slide_Post_1", [-113.82, 7.93, 71.10], Shape::Post(1.49, 0.10)),
    one("Course_Slide_Post_2", [-114.54, 7.44, 67.16], Shape::Post(1.62, 0.10)),
    one("Course_Bell_Post", [-120.08, 7.60, 70.20], Shape::Post(2.2, 0.08)),
];

/// How deep posts go into the ground.
const BURIED: f32 = 0.3;

impl Bit {
    fn made(&self) -> (Mesh, Collider, Transform, Color) {
        let line = self.to - self.from;
        let middle = (self.from + self.to) * 0.5;
        match self.shape {
            Shape::Trunk(r) => (
                Cylinder::new(r, line.length()).mesh().resolution(18).into(),
                Collider::cylinder(r, line.length()),
                Transform::from_translation(middle).with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize())),
                WOOD,
            ),
            Shape::Post(high, r) => {
                let (tall, at) = (high + BURIED, self.from + Vec3::Y * (high - BURIED) * 0.5);
                (Cylinder::new(r, tall).mesh().resolution(18).into(), Collider::cylinder(r, tall), Transform::from_translation(at), if r > 0.5 { ROCK } else { WOOD })
            }
            Shape::Block { wide, from, to } => {
                let level = line.with_y(0.0);
                let size = Vec3::new(level.length(), to - from, wide);
                let turn = Quat::from_rotation_y((-level.z).atan2(level.x));
                (
                    Cuboid::from_size(size).into(),
                    Collider::cuboid(size.x, size.y, size.z),
                    Transform::from_translation(middle.with_y((from + to) * 0.5)).with_rotation(turn),
                    if wide < 0.6 { ROCK } else { WOOD },
                )
            }
            Shape::Round(r) => (Sphere::new(r).into(), Collider::sphere(r), Transform::from_translation(self.from), ROCK),
        }
    }
}

pub struct CoursePlugin;

impl Plugin for CoursePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), set_up);
    }
}

fn set_up(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, origin: Res<Origin>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    if !area.def.tiles || !switches.on("course") {
        return;
    }
    let off = origin.here(IVec2::ZERO);
    let [wood, rock] = [WOOD, ROCK].map(|base_color| painted.add(dressed("Course", StandardMaterial { base_color, perceptual_roughness: 0.9, ..default() }, &area)));
    for bit in &BITS {
        let (mesh, solid, mut place, color) = bit.made();
        place.translation += Vec3::new(off.x, 0.0, off.y);
        let paint = if color == WOOD { &wood } else { &rock };
        commands.spawn((InArea, Name::new(bit.name), Switch::new("course"), Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), place, RigidBody::Static, solid));
    }
    info!("course: {} pieces stand", BITS.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runner's way, on the level.
    const WAY: Vec3 = Vec3::new(-0.9839, 0.0, 0.1789);

    /// The lowest and the highest of it, as it stands.
    fn heights(name: &str) -> (f32, f32) {
        let (_, solid, at, _) = BITS.iter().find(|b| b.name == name).unwrap().made();
        let around = solid.aabb(at.translation, at.rotation, 0.0);
        (around.min.y as f32, around.max.y as f32)
    }

    #[test]
    fn it_stands_as_it_was_drawn() {
        assert!((heights("Course_Vault").1 - 12.21 - 0.92).abs() < 0.01);
        assert!((heights("Course_Low").0 - 12.21 - 1.25).abs() < 0.01, "room to slide");
        assert!((heights("Course_Deck_1").1 - 14.81).abs() < 0.01 && (heights("Course_Deck_2").1 - 14.41).abs() < 0.01);
        assert!((heights("Course_Wall_Left").1 - 12.21 - 3.4).abs() < 0.01);
    }

    #[test]
    fn what_goes_along_goes_the_runners_way_and_trunks_lie_across() {
        for b in &BITS {
            let line = (b.to - b.from).with_y(0.0).normalize_or_zero();
            match b.shape {
                Shape::Block { .. } => assert!(line.dot(WAY) > 0.999, "{}: {line}", b.name),
                Shape::Trunk(_) => assert!(line.dot(WAY).abs() < 0.02, "{}: {line}", b.name),
                _ => {}
            }
            if let Shape::Block { .. } = b.shape {
                let turned = b.made().2.rotation * Vec3::X;
                assert!(turned.dot(line) > 0.999, "{}: {turned}", b.name);
            }
        }
    }
}
