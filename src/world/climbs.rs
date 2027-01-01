//! What a ladder and a rope to climb look like and sound like; how one climbs them is `player/climb.rs` and `player/moves.rs`.
//! And the first two of them, beside the second deck of the course and no part of its lap (switch `course_climbs`).

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::painted::{Painted, dressed};
use super::postures;
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::climb::{Cable, Climb};
use crate::player::motion::Motion;
use crate::player::moves::Moves;
use crate::player::{CameraSystems, PlayerCamera};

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
        app.add_systems(Update, (sounds, whirrs, handle.after(CameraSystems)).in_set(crate::state::Playing));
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

/// The cable over the five trunks of the lap (switch `zip_lines`): from above the ledge behind the last two walls down to beyond the
/// turning. Who takes it passes the same gates as on foot.
pub const ZIP: Cable = Cable([Vec3::new(-62.6, 17.55, 85.9), Vec3::new(-88.5, 14.95, 80.7)]);

/// The middle of the beam at each end. The lower one is beyond the cable and above it: whoever lets go there flies on under it, and
/// must not get it between the hands, for they take hold of any edge they can reach.
fn beams() -> [Vec3; 2] {
    [ZIP.0[0], ZIP.0[1] + ZIP.along().with_y(0.0) * 0.5 + Vec3::Y * 1.3]
}

/// A gate at each end that holds it, wide enough to run through: two posts and a beam on them.
fn holders() -> [(Vec3, Vec3, f32); 6] {
    const HALF: f32 = 1.35;
    const FLOOR: f32 = 12.21;
    let across = ZIP.along().cross(Vec3::Y).normalize();
    let [[a, b, c], [d, e, f]] = beams().map(|end| {
        let foot = |s: f32| (end + across * HALF * s).with_y(FLOOR - 0.6);
        let head = |s: f32| end + across * HALF * s + Vec3::Y * 0.22;
        let beam = across * (HALF + 0.22);
        [(foot(-1.0), head(-1.0), 0.11), (foot(1.0), head(1.0), 0.11), (end - beam, end + beam, 0.09)]
    });
    [a, b, c, d, e, f]
}

/// As `stand`, for the cable.
pub fn stretch(commands: &mut Commands, whole: Entity, area: &CurrentArea, meshes: &mut Assets<Mesh>, painted: &mut Assets<Painted>) {
    let mut paint = |name: &str, r: f32, g: f32, b: f32, rough: f32, metallic: f32| {
        painted.add(dressed(name, StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: rough, metallic, ..default() }, area))
    };
    let (wood, wire) = (paint("Climb_Wood", 0.20, 0.115, 0.06, 0.9, 0.0), paint("Zip_Wire", 0.10, 0.10, 0.105, 0.45, 0.8));
    let red = paint("Trial_Red", 0.9, 0.02, 0.02, 0.6, 0.0);
    let far = || VisibilityRange::abrupt(0.0, 160.0);
    // From its lower end two short ones go on up to the beam.
    let across = ZIP.along().cross(Vec3::Y).normalize() * 0.4;
    let wires = together([stick(ZIP.0[0], ZIP.0[1], 0.012, 8), stick(ZIP.0[1], beams()[1] - across, 0.009, 8), stick(ZIP.0[1], beams()[1] + across, 0.009, 8), stick(ZIP.0[1] - ZIP.along() * 0.05, ZIP.0[1] + ZIP.along() * 0.03, 0.03, 10)]);
    commands.spawn((Name::new("Zip_Wire"), ZIP, Mesh3d(meshes.add(wires)), MeshMaterial3d(wire), Transform::default(), far(), ChildOf(whole)));
    // `Alone`: drawn as one with the posts it would stay with them.
    let handle = (Name::new("Zip_Handle"), Grip::default(), super::merge::Alone, Mesh3d(meshes.add(bar())), MeshMaterial3d(red), Transform::from_translation(ZIP.0[0]), VisibilityRange::abrupt(0.0, 60.0));
    commands.spawn((handle, ChildOf(whole)));
    for (from, to, r) in holders() {
        let line = to - from;
        let place = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize()));
        commands.spawn((Name::new("Zip_Frame"), Mesh3d(meshes.add(Cylinder::new(r, line.length()))), MeshMaterial3d(wood.clone()), place, RigidBody::Static, Collider::cylinder(r, line.length()), far(), ChildOf(whole)));
    }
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

/// The wooden bar one holds on to under the cable: how far along it hangs now. With nobody on it, it runs back to the upper end.
#[derive(Component, Default)]
struct Grip(f32);

/// Where the handle waits, before the end, and how fast it runs back there and into the hands, in metres a second.
const WAITS: f32 = 1.2;
const BACK: f32 = 7.0;
const COMES: f32 = 60.0;

/// The bar along x, `BAR` below the wire, and a loop from it over the wheel that runs on it.
fn bar() -> Mesh {
    let over = Vec3::Y * postures::BAR;
    together([
        stick(Vec3::X * -0.18, Vec3::X * 0.18, 0.015, 12),
        stick(Vec3::X * -0.06, over - Vec3::X * 0.012, 0.007, 8),
        stick(Vec3::X * 0.06, over + Vec3::X * 0.012, 0.007, 8),
        stick(over - Vec3::X * 0.014, over + Vec3::X * 0.014, 0.028, 14),
    ])
}

/// The handle goes where the hands are, as `postures::bar` says for both.
fn handle(time: Res<Time>, me: Single<&Moves>, camera: Single<&Transform, (With<PlayerCamera>, Without<Grip>)>, mut all: Query<(&mut Grip, &mut Transform, &ChildOf)>, wholes: Query<&GlobalTransform>) {
    let held = me.gliding();
    for (mut handle, mut place, whole) in &mut all {
        let shifted = wholes.get(whole.parent()).map_or(Vec3::ZERO, |w| w.translation());
        let ([a, b], along) = (ZIP.0, ZIP.along());
        let high = if a.y > b.y { WAITS } else { ZIP.long() - WAITS };
        let (to, fast, quick) = held.map_or((high, 0.0, BACK), |(on, fast)| ((postures::bar(on.0[0], on.0[1], fast, camera.translation).translation - shifted - a).dot(along), fast, COMES));
        let far = handle.0 + (to - handle.0).clamp(-quick * time.delta_secs(), quick * time.delta_secs());
        let new = if let Some((on, _)) = held && (far - to).abs() < 1e-3 {
            let bar = postures::bar(on.0[0], on.0[1], fast, camera.translation);
            bar.with_translation(bar.translation - shifted)
        } else {
            postures::bar(a, b, 0.0, a + along * (far - postures::bar_ahead(0.0)))
        };
        handle.0 = far;
        place.set_if_neq(new);
    }
}

/// The wheel on the wire, in pieces that overlap; and the catch as the hands get hold of it.
fn whirrs(time: Res<Time>, me: Single<&Moves>, mut ui: MessageWriter<ToUi>, mut due: Local<Option<f32>>) {
    /// Seconds from one piece to the next, shorter than `wire` in synth.rs lasts.
    const PIECE: f32 = 0.18;
    let Some((_, fast)) = me.gliding() else {
        *due = None;
        return;
    };
    let way = [0.0, 1.0, 0.0];
    if due.is_none() {
        ui.write(ToUi::Sound { what: "rung", gain: 0.5, way });
    }
    let left = due.unwrap_or(0.0) - time.delta_secs();
    *due = Some(if left <= 0.0 {
        ui.write(ToUi::Sound { what: "wire", gain: (fast.abs() / 13.0).clamp(0.15, 1.0), way });
        PIECE
    } else {
        left
    });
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

    /// From the ledge it takes a jump to reach the cable, one clears everything below, and passes under the beam at its end.
    #[test]
    fn the_cable_leads_from_the_ledge_over_the_trunks() {
        let hands = MovesRecipe::default().hands;
        let feet = |x: f32| ZIP.at((x - ZIP.0[0].x) / ZIP.along().x).y - hands;
        assert!(feet(-65.0) > 14.81 + 0.4 && feet(-65.0) < 14.81 + 0.9, "{}", feet(-65.0));
        // The block in the middle of the trunks, and the last trunk.
        assert!(feet(-77.3) > 13.31 + 0.3 && feet(-82.9) > 12.78 + 0.2);
        // Not far to fall at the end, and the beam there is out of reach, with the jump one may still do.
        assert!((0.3..1.0).contains(&(feet(-88.0) - 12.21)));
        assert!(beams()[1].y - feet(-87.6) > MovesRecipe::default().reach + 1.1, "{}", beams()[1].y - feet(-87.6));
        // Where the gates of the lap are, it is between their sides.
        for (x, z) in [(-72.5, 83.0f32), (-76.4, 83.0)] {
            assert!((ZIP.at((x - ZIP.0[0].x) / ZIP.along().x).z - z).abs() < 1.3);
        }
    }
}
