//! What a ladder and a rope to climb look like and sound like; how one climbs them is `player/climb.rs` and `player/moves.rs`.
//! And the first two of them, beside the second deck of the course and no part of its lap (switch `course_climbs`).

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::painted::{Painted, dressed};
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::climb::Climb;
use crate::player::motion::Motion;
use crate::player::moves::Moves;

/// Between the rails of a ladder, from rung to rung, and from hand to hand on a rope.
const WIDE: f32 = 0.44;
const RUNG: f32 = 0.28;
const GRIP: f32 = 0.18;

/// The right-hand side of the second deck, level along the runner's way, and out from it; its top and the ground there.
const SIDE: Vec3 = Vec3::new(-98.0, 0.0, 64.45);
const WAY: Vec3 = Vec3::new(-0.9839, 0.0, 0.1789);
const OUT: Vec3 = Vec3::new(-0.1789, 0.0, -0.9839);
const DECK: f32 = 14.41;
const GROUND: f32 = 11.3;
/// So far along the ladder and the rope are, and so far out from the deck the rope hangs: too far for the hands.
const AT: [f32; 2] = [-0.65, 0.70];
const HANGS: f32 = 1.75;
const BEAM: f32 = 16.9;

pub struct ClimbsPlugin;

impl Plugin for ClimbsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sounds.in_set(crate::state::Playing));
    }
}

fn side(at: f32, out: f32, y: f32) -> Vec3 {
    (SIDE + WAY * at + OUT * out).with_y(y)
}

/// A round stick from one place to the other.
fn stick(from: Vec3, to: Vec3, r: f32, round: u32) -> Mesh {
    let line = to - from;
    Cylinder::new(r, line.length()).mesh().resolution(round).build().transformed_by(Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize())))
}

fn together(parts: impl IntoIterator<Item = Mesh>) -> Mesh {
    parts.into_iter().reduce(|mut all, one| {
        all.merge(&one).expect("all of them are cylinders");
        all
    }).expect("nothing to put together")
}

/// Rails that go on past the top, and rungs, the last of them a hand below it.
pub fn ladder(on: &Climb) -> Mesh {
    let across = on.into.cross(Vec3::Y) * WIDE * 0.5;
    let up = (on.top - on.foot).normalize();
    let many = ((on.top - on.foot).length() / on.rung) as usize;
    let rails = [-1.0, 1.0].map(|s| stick(on.foot - up * 0.15 + across * s, on.top + across * s, 0.034, 10));
    let rungs = (1..many).map(|i| {
        let at = on.foot + up * on.rung * i as f32;
        stick(at - across * 1.08, at + across * 1.08, 0.019, 8)
    });
    together(rails.into_iter().chain(rungs))
}

/// Three strands laid round one another, in one smooth skin: one has it right before one's eyes. A knot at the lower end.
pub fn rope(on: &Climb) -> Mesh {
    const LAY: f32 = 0.14;
    const R: f32 = 0.011;
    /// From the middle of the rope to the middle of a strand.
    const OFF: f32 = R * 1.1;
    const ROUND: usize = 24;
    const RINGS: f32 = 8.0;
    let high = on.top.y - on.foot.y;
    let rings = (high / LAY * RINGS) as usize;
    let third = std::f32::consts::TAU / 3.0;
    let at = |angle: f32, y: f32| {
        // Off the middle of the strand one sees there.
        let off = (angle + third * 0.5).rem_euclid(third) - third * 0.5;
        let r = OFF * off.cos() + (R * R - (OFF * off.sin()).powi(2)).max(0.0).sqrt();
        let a = angle + y / LAY * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    let (mut places, mut normals, mut uvs, mut faces) = (vec![], vec![], vec![], vec![]);
    for ring in 0..=rings {
        for i in 0..=ROUND {
            let (angle, y) = (std::f32::consts::TAU * i as f32 / ROUND as f32, high * ring as f32 / rings as f32);
            let round = at(angle + 0.02, y) - at(angle - 0.02, y);
            let up = at(angle, y + 0.0005) - at(angle, y - 0.0005);
            places.push((on.foot + at(angle, y)).to_array());
            normals.push(up.cross(round).normalize_or(Vec3::X).to_array());
            uvs.push([i as f32 / ROUND as f32, y / LAY]);
            if ring < rings && i < ROUND {
                let (here, over) = ((ring * (ROUND + 1) + i) as u32, ((ring + 1) * (ROUND + 1) + i) as u32);
                faces.extend([here, over, here + 1, here + 1, over, over + 1]);
            }
        }
    }
    let skin = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(bevy::mesh::Indices::U32(faces));
    together([skin, Sphere::new(0.045).mesh().uv(10, 8).transformed_by(Transform::from_translation(on.foot))].into_iter())
}

fn both() -> [Climb; 2] {
    [
        Climb { foot: side(AT[0], 0.13, GROUND), top: side(AT[0], 0.13, DECK), into: -OUT, rung: RUNG },
        Climb { foot: side(AT[1], HANGS, GROUND + 0.7), top: side(AT[1], HANGS, BEAM), into: Vec3::ZERO, rung: GRIP },
    ]
}

/// What the rope hangs from: a post beyond it, deep in the slope, an arm towards the deck, and a brace. Nothing stands between the rope and the deck.
fn frame() -> [(Vec3, Vec3, f32); 3] {
    let post = HANGS + 1.0;
    [
        (side(AT[1], post, GROUND - 2.0), side(AT[1], post, BEAM + 0.15), 0.11),
        (side(AT[1], post + 0.25, BEAM), side(AT[1], HANGS - 0.30, BEAM), 0.085),
        (side(AT[1], post, BEAM - 0.75), side(AT[1], HANGS + 0.25, BEAM), 0.055),
    ]
}

/// `whole` is the course; its own space is the world's without the way the world has been shifted.
pub fn stand(commands: &mut Commands, whole: Entity, area: &CurrentArea, meshes: &mut Assets<Mesh>, painted: &mut Assets<Painted>) {
    let mut paint = |name: &str, r: f32, g: f32, b: f32| {
        painted.add(dressed(name, StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: 0.9, ..default() }, area))
    };
    let (wood, cord) = (paint("Climb_Wood", 0.20, 0.115, 0.06), paint("Climb_Rope", 0.33, 0.255, 0.155));
    let far = || VisibilityRange::abrupt(0.0, 120.0);
    let [up, hangs] = both();
    commands.spawn((Name::new("Climb_Ladder"), up, Mesh3d(meshes.add(ladder(&up))), MeshMaterial3d(wood.clone()), Transform::default(), far(), ChildOf(whole)));
    commands.spawn((Name::new("Climb_Rope"), hangs, Mesh3d(meshes.add(rope(&hangs))), MeshMaterial3d(cord), Transform::default(), far(), ChildOf(whole)));
    for (from, to, r) in frame() {
        let line = to - from;
        let place = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize()));
        let mesh = meshes.add(Cylinder::new(r, line.length()));
        commands.spawn((Name::new("Climb_Frame"), Mesh3d(mesh), MeshMaterial3d(wood.clone()), place, RigidBody::Static, Collider::cylinder(r, line.length()), far(), ChildOf(whole)));
    }
}

/// A rung under each step, and the hands on a rope.
fn sounds(me: Single<(&Motion, &Moves)>, mut ui: MessageWriter<ToUi>, mut last: Local<Option<i32>>) {
    let (motion, moves) = *me;
    let now = moves.climbing().map(|(on, _)| (on, ((motion.feet().y - on.foot.y) / (on.rung * if on.rope() { 2.0 } else { 1.0 })).round() as i32));
    if let Some((on, step)) = now && *last != Some(step) {
        let (what, gain) = if on.rope() { ("step_grass", 0.35) } else { ("step_wood", 0.5) };
        ui.write(ToUi::Sound { what, gain, way: [0.0, -1.0, 0.0] });
    }
    *last = now.map(|(_, step)| step);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::moves::MovesRecipe;

    #[test]
    fn the_ladder_ends_at_the_deck_and_the_rope_hangs_too_far_from_it_for_the_hands() {
        let [up, hangs] = both();
        assert!(!up.rope() && hangs.rope());
        assert_eq!(up.top.y, DECK);
        assert!((up.into + OUT).length() < 1e-3);
        // Whoever is as high on it as one gets can jump on to the deck.
        assert!(hangs.top.y - MovesRecipe::default().hands > DECK - 0.1);
        // Nobody who climbs the one is in the way of the other.
        assert!(up.top.with_y(0.0).distance(hangs.top.with_y(0.0)) > 1.5);
        assert!(ladder(&up).count_vertices() < 2500 && rope(&hangs).count_vertices() < 12000);
        // Its skin looks outwards everywhere, and is as thick as a hand can hold.
        let mesh = rope(&hangs);
        let (Some(places), Some(normals)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()), mesh.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|n| n.as_float3())) else { panic!() };
        for (p, n) in places.iter().zip(normals).filter(|(p, _)| p[1] > hangs.foot.y + 0.1) {
            let out = (Vec3::from(*p) - hangs.foot).with_y(0.0);
            assert!((0.009..0.024).contains(&out.length()) && Vec3::from(*n).dot(out) > 0.0, "{p:?} {n:?}");
        }
    }
}
