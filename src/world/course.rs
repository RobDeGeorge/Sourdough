//! The course in the clearing (note 60): vault, low trunk, two walls, a deck to climb, a gap, and a slide.
//! What is solid are the plain shapes below; what is seen is `assets/things/course.glb` from blender/course.py,
//! whose pieces go by the same names and stand where these do.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;

use super::course_time;
use super::course_lap;
use super::origin::Origin;
use super::painted::Painted;
use super::yard;
use crate::world::layers::Layer;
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

const MODEL: &str = "things/course.glb";
/// Every piece of the model lies along +X; this turns that to the runner's way, in radians.
const TURN: f32 = 190.3 * std::f32::consts::PI / 180.0;
/// Where the bell hangs, from the foot of its post.
const BELL: Vec3 = Vec3::new(0.0, 1.945, 0.47);
/// From further off only what is big is drawn, in metres.
const SMALL: f32 = 120.0;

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
    fn made(&self) -> (Collider, Transform) {
        let line = self.to - self.from;
        let middle = (self.from + self.to) * 0.5;
        match self.shape {
            Shape::Trunk(r) => (Collider::cylinder(r, line.length()), Transform::from_translation(middle).with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize()))),
            Shape::Post(high, r) => (Collider::cylinder(r, high + BURIED), Transform::from_translation(self.from + Vec3::Y * (high - BURIED) * 0.5)),
            Shape::Block { wide, from, to } => {
                let level = line.with_y(0.0);
                let turn = Quat::from_rotation_y((-level.z).atan2(level.x));
                (Collider::cuboid(level.length(), to - from, wide), Transform::from_translation(middle.with_y((from + to) * 0.5)).with_rotation(turn))
            }
            Shape::Round(r) => (Collider::sphere(r), Transform::from_translation(self.from)),
        }
    }
}

/// Where a piece of the model stands: on the ground at the first end of its shape.
fn stands(name: &str) -> Option<Transform> {
    let (of, off) = match name {
        "Course_Rope" => ("Course_Start_1", Vec3::ZERO),
        "Course_Bell" => ("Course_Bell_Post", BELL),
        _ => (name, Vec3::ZERO),
    };
    let bit = BITS.iter().find(|b| b.name == of)?;
    // A trunk's own height is its middle's: the ground is where its first post stands.
    let foot = match bit.shape {
        Shape::Trunk(_) => BITS.iter().find(|b| b.name.strip_prefix(of) == Some("_Post_1"))?.from.y,
        _ => bit.from.y,
    };
    let turn = Quat::from_rotation_y(TURN);
    Some(Transform::from_translation(bit.from.with_y(foot) + turn * off).with_rotation(turn))
}

/// The walls and the decks can be seen from the hill.
fn big(name: &str) -> bool {
    name.starts_with("Course_Wall") || name.starts_with("Course_Deck") || name == "Course_Rock"
}

/// The fastest anybody can land here: off the top of any piece with a jump and a second one, down to the foot of any other that
/// can be reached meanwhile at a run. Metres a second, for `player/harm.rs`: the course must hurt nobody, however it is built.
#[cfg(test)]
pub fn hardest_landing() -> f32 {
    const FALLS: f32 = 14.5;
    const RUN: f32 = 8.4;
    let jumps = [5.4, crate::player::moves::MovesRecipe::default().second];
    let top = |b: &Bit| match b.shape {
        Shape::Trunk(r) | Shape::Round(r) => b.from.y.max(b.to.y) + r,
        Shape::Post(high, _) => b.from.y + high,
        Shape::Block { to, .. } => to,
    };
    // A trunk's own height is not the ground's; its posts say that.
    let feet = BITS.iter().filter(|b| !matches!(b.shape, Shape::Trunk(_))).flat_map(|b| [b.from, b.to]);
    let more: f32 = jumps.iter().map(|v| v * v / (2.0 * FALLS)).sum();
    let lands = |from: &Bit, to: Vec3| {
        let down = (top(from) + more - to.y).max(0.0);
        let time = jumps.iter().sum::<f32>() / FALLS + (2.0 * down / FALLS).sqrt();
        let far = [from.from, from.to].iter().map(|p| p.xz().distance(to.xz())).fold(f32::MAX, f32::min);
        if far < RUN * time + 2.0 { (2.0 * FALLS * down).sqrt() } else { 0.0 }
    };
    feet.flat_map(|to| BITS.iter().map(move |from| lands(from, to))).fold(course_lap::hardest_landing(), f32::max)
}

pub struct CoursePlugin;

impl Plugin for CoursePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Model>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Model>.and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Model(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("course") {
        commands.insert_resource(Model(assets.load(MODEL)));
    }
}

fn set_up(
    mut commands: Commands,
    model: Res<Model>,
    (assets, area, origin, switches): (Res<AssetServer>, Res<CurrentArea>, Res<Origin>, Res<Switches>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    mut painted: ResMut<Assets<Painted>>,
    (mut meshes, mut plain, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
) {
    if !assets.is_loaded_with_dependencies(&model.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&model.0) else { return };
    commands.remove_resource::<Model>();
    let off = origin.here(IVec2::ZERO);
    let whole = commands.spawn(((InArea, Layer::Things), Name::new("Course"), Switch::new("course"), Transform::from_xyz(off.x, 0.0, off.y), Visibility::default())).id();
    // The bell of the lap hangs beside the start and not at the foot of the slope.
    let lap = switches.on("course_lap");
    let home = |name: &str| (lap && matches!(name, "Course_Bell_Post" | "Course_Bell")).then(|| {
        let turn = Quat::from_rotation_arc(Vec3::X, course_lap::HOME.way());
        let off = if name == "Course_Bell" { BELL } else { Vec3::ZERO };
        Transform::from_translation(course_lap::BELL + turn * off).with_rotation(turn)
    });
    let track = course_time::Track::new(lap);
    for bit in &BITS {
        let (solid, mut place) = bit.made();
        if let Some(foot) = home(bit.name) {
            place.translation += foot.translation - bit.from;
        }
        commands.spawn((Name::new(bit.name), place, RigidBody::Static, solid, ChildOf(whole)));
    }
    let paints = yard::paints(MODEL, gltf, &assets, &plain, &mut painted, &area);
    let mut count = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        if &*node.name == "Course_Board" {
            // One frame for each of the two boards, if there is a clock.
            for place in course_time::frames(&track).into_iter().filter(|_| switches.on("course_time")) {
                for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                    let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                    commands.spawn((Name::new("Course_Board"), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), place, VisibilityRange::abrupt(0.0, SMALL), ChildOf(whole)));
                }
            }
            continue;
        }
        let Some(place) = home(&node.name).or_else(|| stands(&node.name)) else {
            warn!("course: nobody knows where {} stands", node.name);
            continue;
        };
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), place, ChildOf(whole))).id();
            if node.name == "Course_Bell" {
                commands.entity(piece).insert(course_time::Swings::new(place.rotation));
            }
            if !big(&node.name) {
                commands.entity(piece).insert(VisibilityRange::abrupt(0.0, SMALL));
            }
        }
        count += 1;
    }
    if switches.on("course_time") {
        course_time::stand(&mut commands, track, whole, &area, &mut meshes, &mut plain, &mut painted, &mut images);
    }
    if switches.on("course_climbs") {
        super::climbs::stand(&mut commands, whole, &area, &mut meshes, &mut painted);
    }
    if lap && switches.on("zip_lines") {
        super::climbs::stretch(&mut commands, whole, &area, &mut meshes, &mut painted);
    }
    let more = if lap { course_lap::stand(&mut commands, whole, &area, &mut meshes, &mut painted) } else { 0 };
    info!("course: {} solid shapes, {count} pieces of the model, {more} of the lap", BITS.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runner's way, on the level.
    const WAY: Vec3 = Vec3::new(-0.9839, 0.0, 0.1789);

    /// The lowest and the highest of it, as it stands.
    fn heights(name: &str) -> (f32, f32) {
        let (solid, at) = BITS.iter().find(|b| b.name == name).unwrap().made();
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
                let turned = b.made().1.rotation * Vec3::X;
                assert!(turned.dot(line) > 0.999, "{}: {turned}", b.name);
            }
        }
    }

    #[test]
    fn the_model_goes_the_runners_way() {
        assert!((Quat::from_rotation_y(TURN) * Vec3::X).dot(WAY) > 0.9999);
        assert_eq!(stands("Course_Slide").unwrap().translation, Vec3::new(-113.82, 7.93, 71.10));
        assert_eq!(stands("Course_Vault").unwrap().translation.y, 12.21);
        assert!(stands("Course_Bell").is_some() && stands("Course_Rope").is_some() && stands("Something").is_none());
    }
}
