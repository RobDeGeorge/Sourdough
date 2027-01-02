//! The gloved hands round whatever one holds: `assets/things/hands.glb` (claude, `models/hands`).
//! Each hand in the file has the origin and the axes of its own thing, `Hand_R_Sword` those of the sword,
//! so it hangs on that without a number of its own, and swings, kicks and sways along with it.
//! Round a straight grip the hand turns, so that the arm always comes from where one's own elbow is.

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::in_hand::{Carried, Holds, Place, free, pieces};
use super::loose::{Grasp, Hands, Loose, on_the_hook};
use super::painted::Painted;
use crate::world::layers::Layer;
use crate::player::moves::Moves;
use crate::player::outside::Outside;
use crate::player::{MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/hands.glb";
/// The right elbow, as the eye sees it.
const ELBOW: Vec3 = Vec3::new(0.34, -0.58, 0.12);

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// What there is to put on, by the name it has in the file.
#[derive(Resource)]
struct Pairs(Vec<(String, Handle<Mesh>, Handle<Painted>, Transform)>);

/// It has been given its hands.
#[derive(Component)]
struct Gloved;

/// The hands of one thing: seen only while one holds that.
#[derive(Component)]
struct Glove {
    /// Which way its arm goes round the grip, as it was made; none for a gun, which is not round.
    arm: Option<f32>,
    /// How far it is turned now.
    turned: f32,
}

/// The sleeve that came with a glove. Whoever has arms of their own (`body.rs`) goes without.
#[derive(Component)]
struct Sleeve;

/// A piece of the left hand on a gun: it takes hold when the gun is nearly up, and lets go first.
#[derive(Component)]
struct Second(Vec3);
/// Where that hand is till then, from its grip, as the eye sees it.
const AWAY: Vec3 = Vec3::new(-0.20, -0.45, 0.05);
/// Where the left hand hangs, as the eye sees it: from there it takes hold of what comes round the body, no further than its arm is long.
const HANGS: Vec3 = Vec3::new(-0.25, -0.80, -0.06);
const REACHES: f32 = 0.50;

fn takes_hold(grip: Vec3, shoulder: Vec3, away: f32) -> Vec3 {
    shoulder + (HANGS.lerp(grip, 1.0 - away) - shoulder).clamp_length_max(REACHES + (1.0 - away) * 0.15)
}

/// A piece of the open hand beside the spell book: it holds nothing, so it goes with the eye and not with the book. Its origin
/// is where the flame hovers.
#[derive(Component)]
struct Open(Transform);

/// Where a glove ends, as the glove was made, and whether it is the right hand's.
#[derive(Component)]
struct Cuff {
    ends: Vec3,
    right: bool,
}

/// Where the wrists of the hands are that hold something now, left and right, in the world; and whether it is one's own hand that
/// closes round it, for there is no glove made for the thing. Last: a ball in the right palm, turned as the hand is (`hop::held`).
#[derive(Resource, Default)]
pub(super) struct Wrists(pub [Option<Vec3>; 2], pub [bool; 2], pub Option<Transform>);

/// So far the left arm and the right one go into their gloves: ending at the edge, the wrist was bare between the two. The right one lies
/// at an angle to its glove, which came through the sleeve when it went in further.
const COVERS: [f32; 2] = [0.035, 0.012];

/// The end of a glove that its sleeve comes out of.
fn cuff(glove: &Mesh, sleeve: &Mesh, right: bool) -> Option<Vec3> {
    let points = |m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3().map(|all| all.iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>());
    let (glove, sleeve) = (points(glove)?, points(sleeve)?);
    let mid = |all: &[Vec3]| all.iter().sum::<Vec3>() / all.len().max(1) as f32;
    let way = (mid(&sleeve) - mid(&glove)).normalize_or_zero();
    let most = glove.iter().map(|p| p.dot(way)).fold(f32::MIN, f32::max);
    Some(mid(&glove.into_iter().filter(|p| p.dot(way) > most - 0.015).collect::<Vec<_>>()) - way * COVERS[right as usize])
}

/// Which way round the grip something lies, seen along it.
fn round(at: Vec3) -> f32 {
    at.x.atan2(at.z)
}

/// The shorter way from one direction to another.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// How far the hand is to be turned round the grip of `tool` for its arm to point to the elbow, all as the eye sees it.
/// None while the grip itself points there: then every way is as good.
fn wants(tool: &Transform, arm: f32, elbow: Vec3) -> Option<f32> {
    let to = tool.rotation.inverse() * (elbow - tool.translation);
    (to.xz().length() > 0.12).then(|| turn(arm, round(to)))
}

/// Where the far end of the arm is, from the grip.
fn far_end<'a>(meshes: impl Iterator<Item = &'a Mesh>) -> Vec3 {
    let points: Vec<Vec3> = meshes.filter_map(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).flatten().map(|p| Vec3::from(*p)).collect();
    let most = points.iter().map(|p| p.length()).fold(0.0, f32::max);
    let far: Vec<Vec3> = points.into_iter().filter(|p| p.length() > most * 0.85).collect();
    far.iter().sum::<Vec3>() / far.len().max(1) as f32
}

/// The hands are where they are this picture.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Wears;

pub struct GlovesPlugin;

impl Plugin for GlovesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<super::apart::Apart>().init_resource::<Wrists>().add_systems(OnEnter(AppState::Building), send_for).add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)),
                (super::apart::keep, put_on.run_if(resource_exists::<Pairs>), second, open, (show, lifts).chain().in_set(Wears), sleeves).chain().after(Holds).in_set(crate::state::Playing),
            ),
        );
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Coming>();
    commands.remove_resource::<Pairs>();
    if area.def.tiles && switches.on("gloves") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    commands.insert_resource(Pairs(pieces(gltf, &paints, &nodes, &shapes)));
}

/// The right hand while the left one has the book.
const OPEN: &str = "Hand_R_Spell_Open";

/// `Hand_R_Portal_Gun` holds the `Portal_Gun`. The laser rifle's are called after a rifle.
fn holds(hand: &str, thing: &str) -> bool {
    let thing = if thing == "Laser_Rifle" { "Rifle" } else { thing };
    ["Hand_R_", "Hand_L_"].iter().any(|side| hand.strip_prefix(side) == Some(thing)) || (hand, thing) == (OPEN, "Spell_Book")
}

/// The sword and the guns come in their own time, so each gets its hands when it is there.
fn put_on(mut commands: Commands, pairs: Res<Pairs>, meshes: Res<Assets<Mesh>>, bare: Query<(Entity, &Carried), Without<Gloved>>) {
    for (thing, carried) in &bare {
        commands.entity(thing).insert(Gloved);
        let own: Vec<_> = pairs.0.iter().filter(|p| holds(&p.0, carried.name)).collect();
        let arm = matches!(carried.name, "Sword" | "Axe" | "Hammer").then(|| round(far_end(own.iter().filter_map(|p| meshes.get(&p.1)))));
        // Called after the thing, so that `merge.rs` leaves them alone as it does the rest of it.
        let hands = commands
            .spawn(((InArea, Layer::People), Glove { arm, turned: 0.0 }, Name::new(format!("{}_Gloves", carried.name)), Switch::new("gloves"), Transform::default(), Visibility::Hidden, ChildOf(thing)))
            .id();
        let mut before: Option<&(String, Handle<Mesh>, Handle<Painted>, Transform)> = None;
        for piece in own {
            let (name, shape, paint, at) = piece;
            let mut part = commands.spawn((Name::new(format!("{}_Glove", carried.name)), Mesh3d(shape.clone()), MeshMaterial3d(paint.clone()), *at, NotShadowCaster, ChildOf(hands)));
            if name.starts_with("Hand_L_") {
                part.insert(Second(at.translation));
            }
            if name == OPEN {
                part.insert(Open(*at));
            }
            // First the glove, then its sleeve: `models/hands`.
            if let Some(glove) = before.filter(|b| b.0 == *name) {
                part.insert(Sleeve);
                if let Some(ends) = meshes.get(&glove.1).zip(meshes.get(shape)).and_then(|(g, s)| cuff(g, s, name.starts_with("Hand_R_"))) {
                    part.insert(Cuff { ends, right: name.starts_with("Hand_R_") });
                }
            }
            before = Some(piece);
        }
    }
}

fn second(
    camera: Single<&Transform, (With<PlayerCamera>, Without<Second>)>,
    things: Query<(&Carried, &Transform), Without<Second>>,
    gloves: Query<&ChildOf, With<Glove>>,
    mut pieces: Query<(&ChildOf, &Second, &mut Transform, &mut Visibility)>,
    (on, apart): (Res<super::holster::OnBody>, Res<super::apart::Apart>),
) {
    let lets_go = apart.lets_go(camera.forward().y);
    for (of, second, mut at, mut seen) in &mut pieces {
        let Some((thing, tool)) = gloves.get(of.parent()).ok().and_then(|g| things.get(g.parent()).ok()).filter(|(t, _)| t.place == Place::Hand) else { continue };
        let away = thing.draw.lets_go().max(lets_go);
        seen.set_if_neq(if thing.draw.reaches_out() || on.reaches { Visibility::Hidden } else { Visibility::Inherited });
        let to = if away > 0.0 && thing.draw.goes_round() {
            let back = camera.rotation.inverse();
            let shoulder = on.shoulder(camera.rotation) * Vec3::new(-1.0, 1.0, 1.0);
            let there = takes_hold(back * (tool.translation + tool.rotation * second.0 - camera.translation), shoulder, away);
            tool.rotation.inverse() * (camera.translation + camera.rotation * there - tool.translation)
        } else {
            second.0 + tool.rotation.inverse() * (camera.rotation * AWAY) * away
        };
        if at.translation != to {
            at.translation = to;
        }
    }
}

/// It comes up from below when the book is there, and goes first.
fn open(
    camera: Single<&Transform, (With<PlayerCamera>, Without<Open>)>,
    things: Query<(&Carried, &Transform), Without<Open>>,
    gloves: Query<(&ChildOf, &Transform), (With<Glove>, Without<Open>)>,
    mut pieces: Query<(&ChildOf, &Open, &mut Transform)>,
    (casting, apart): (Res<super::spells::Casting>, Res<super::apart::Apart>),
) {
    for (of, open, mut at) in &mut pieces {
        let Ok((thing, hands)) = gloves.get(of.parent()) else { continue };
        let Some((thing, tool)) = things.get(thing.parent()).ok().filter(|(t, _)| t.place == Place::Hand) else { continue };
        let eye = Transform { translation: camera.translation + camera.rotation * apart.palm_before(), ..**camera };
        *at = beside(&eye, &(*tool * *hands), thing.draw.lets_go(), casting.0) * open.0;
    }
}

/// Where the open hand is, as `grip` sees it, so that it stays where it is for the eye whatever the book does.
/// `casts`: what it does for a spell.
fn beside(eye: &Transform, grip: &Transform, away: f32, casts: Transform) -> Transform {
    let there = Transform::from_translation(super::spells::PALM + Vec3::new(0.10, -0.45, 0.05) * away) * casts;
    Transform::from_matrix(grip.to_matrix().inverse() * (*eye * there).to_matrix())
}

/// Nothing is held while one sits or rides: the arms are needed for the bar and the oars, and went to a tool nobody saw (note 154).
fn show(
    time: Res<Time>,
    mode: Single<&MoveMode, With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Glove>)>,
    things: Query<(&Carried, &Transform), Without<Glove>>,
    mut hands: Query<(&ChildOf, &mut Glove, &mut Transform, &mut Visibility)>,
    cuffs: Query<(&ChildOf, &Cuff, &Transform), (Without<Glove>, Without<Carried>, Without<PlayerCamera>)>,
    (mut wrists, on): (ResMut<Wrists>, Res<super::holster::OnBody>),
) {
    let free = free(**mode);
    for (of, mut glove, mut at, mut seen) in &mut hands {
        let held = things.get(of.parent()).ok().filter(|(t, _)| free && t.place == Place::Hand);
        let was = *seen;
        seen.set_if_neq(if held.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((thing, tool)) = held else { continue };
        let back = camera.rotation.inverse();
        let tool = Transform { translation: back * (tool.translation - camera.translation), rotation: back * tool.rotation, scale: Vec3::ONE };
        // On its way to a thing on its peg, or back from there, the hand is by itself.
        let off = thing.draw.hand().map_or(Vec3::ZERO, |hand| tool.rotation.inverse() * (hand - tool.translation));
        if at.translation != off {
            at.translation = off;
        }
        let Some(arm) = glove.arm else { continue };
        // Behind the back or at the hip the elbow is elsewhere than before the eye.
        let hand = thing.draw.hand().unwrap_or(tool.translation);
        let elbow = ELBOW.lerp(super::holds::elbow(hand, on.shoulder(camera.rotation)), thing.draw.home());
        if let Some(to) = wants(&Transform { translation: hand, ..tool }, arm, elbow) {
            // At once when it is taken up, else quickly: a hand does not jump.
            let k = if was == Visibility::Hidden { 1.0 } else { 1.0 - (-35.0 * time.delta_secs()).exp() };
            glove.turned += turn(glove.turned, to) * k;
            at.rotation = Quat::from_rotation_y(glove.turned);
        }
    }
    *wrists = Wrists::default();
    for (of, cuff, at) in &cuffs {
        let Ok((thing, _, hands, seen)) = hands.get(of.parent()) else { continue };
        let Ok((held, tool)) = things.get(thing.parent()) else { continue };
        if *seen != Visibility::Hidden && (cuff.right || !held.draw.one_handed()) {
            wrists.1[0] |= !cuff.right && (held.draw.reaches_out() || on.reaches);
            wrists.0[cuff.right as usize] = Some(tool.transform_point(hands.transform_point(at.transform_point(cuff.ends))));
        }
    }
    // No hand has been made for the glass: one's own is round it. Where its wrist is the body knows best, by its own hand; this is for one without fingers.
    if let Some((thing, glass)) = things.iter().find(|(t, _)| free && t.name == super::hop::NAME && t.place == Place::Hand) {
        // On its way to the pouch the hand is ahead of it.
        let glass = &Transform { translation: thing.draw.hand().map_or(glass.translation, |hand| camera.transform_point(hand)), ..*glass };
        *wrists = Wrists([wrists.0[0], Some(glass.translation + camera.rotation * Vec3::new(0.01, -0.075, 0.075))], [false, true], Some(*glass));
    }
}

/// Seen from outside the arms go to what is carried without a glove: a milkshake, the lantern, a crate. Out of one's own eyes nothing
/// of it is seen, as before.
fn lifts(
    (outside, switches, hands): (Res<Outside>, Res<Switches>, Res<Hands>),
    intent: Res<PlayerIntent>,
    things: Query<(&Loose, Option<&Grasp>, &Transform)>,
    moves: Option<Single<&Moves>>,
    mut wrists: ResMut<Wrists>,
) {
    if outside.off == 0.0 || !switches.on("arms_lift") || wrists.0 != [None; 2] {
        return;
    }
    let Some((thing, grasp, at)) = hands.0.and_then(|h| things.get(h).ok()) else { return };
    if on_the_hook(moves.as_deref().copied(), grasp, &switches) {
        return;
    }
    let to = thing.wrists(at, grasp.copied().unwrap_or_default(), intent.look(), switches.on("carries_low"));
    *wrists = Wrists(to, to.map(|w| w.is_some()), None);
}

/// With arms of one's own the gloves need no sleeves.
fn sleeves(body: Option<Res<super::body::Shown>>, switches: Res<crate::switches::Switches>, mut sleeves: Query<&mut Visibility, With<Sleeve>>) {
    // Until one's own arms can be drawn there are none, rather than somebody else's.
    let own = switches.on("own_body") && body.is_some_and(|b| b.arms || !b.whole);
    for mut seen in &mut sleeves {
        seen.set_if_neq(if own { Visibility::Hidden } else { Visibility::Inherited });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_one_can_hold_has_a_hand_in_the_file() {
        let file = std::fs::read(format!("assets/{FILE}")).unwrap();
        let long = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let model: serde_json::Value = serde_json::from_slice(&file[20..20 + long]).unwrap();
        let names: Vec<&str> = model["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).collect();
        for (thing, hands) in [("Sword", 1), ("Axe", 1), ("Hammer", 1), ("Portal_Gun", 2), ("Laser_Rifle", 2)] {
            assert_eq!(names.iter().filter(|n| holds(n, thing)).count(), hands, "{thing}: {names:?}");
        }
    }

    /// The left glove came off its arm and hung in the air while the rifle was still behind the back (film of 1 January 2027).
    #[test]
    fn the_left_hand_never_reaches_further_than_its_arm() {
        let shoulder = super::super::holds::SHOULDER * Vec3::new(-1.0, 1.0, 1.0);
        for away in (1..=20).map(|i| i as f32 / 20.0) {
            for grip in [Vec3::new(0.2, -1.0, 0.3), Vec3::new(0.3, 0.2, 0.4), Vec3::new(0.05, -0.15, -0.55)] {
                assert!(takes_hold(grip, shoulder, away).distance(shoulder) < 0.66, "{grip} {away}");
            }
        }
        let grip = Vec3::new(0.0, -0.2, -0.45);
        assert!(takes_hold(grip, shoulder, 0.0).distance(grip) < 1e-4);
        let rifle = super::super::holds::of("Laser_Rifle").unwrap();
        let mut draw = super::super::draw::Draw::default();
        draw.come_round(&super::super::draw::manner("Laser_Rifle"), rifle, HANGS);
        assert!(draw.one_handed() && draw.reaches_out());
        assert!(!super::super::draw::Draw::default().reaches_out());
    }

    /// Note 154: with the portal gun drawn on to the Skimmer, and both arms went up to where it would have been. On foot they still do.
    #[test]
    fn whoever_sits_or_rides_has_their_hands_for_that() {
        use bevy::ecs::system::RunSystemOnce;
        for (thing, sides) in [("Portal_Gun", [true, true]), ("Sword", [false, true]), (super::super::hop::NAME, [false, true])] {
            let mut world = World::new();
            world.init_resource::<Time>();
            world.init_resource::<Wrists>();
            world.init_resource::<super::super::holster::OnBody>();
            let player = world.spawn((Player::default(), MoveMode::Walk)).id();
            world.spawn((PlayerCamera::default(), Transform::from_xyz(4.0, 9.0, 2.0)));
            let mut carried = Carried::new(thing, 3, None);
            carried.place = Place::Hand;
            let tool = world.spawn((carried, Transform::from_xyz(4.2, 8.8, 1.5))).id();
            if thing != super::super::hop::NAME {
                let gloves = world.spawn((Glove { arm: None, turned: 0.0 }, Transform::default(), Visibility::Hidden, ChildOf(tool))).id();
                for (right, there) in [false, true].into_iter().zip(sides) {
                    if there {
                        world.spawn((Cuff { ends: Vec3::Z * 0.1, right }, Transform::default(), ChildOf(gloves)));
                    }
                }
            }
            for (mode, holds) in [(MoveMode::Walk, true), (MoveMode::Ride, false), (MoveMode::Row, false), (MoveMode::Sit, false), (MoveMode::Barrel, false), (MoveMode::Walk, true)] {
                *world.get_mut::<MoveMode>(player).unwrap() = mode;
                world.run_system_once(show).unwrap();
                let wrists = world.resource::<Wrists>();
                assert_eq!(wrists.0.map(|w| w.is_some()), sides.map(|s| s && holds), "{thing}, {mode:?}");
                assert!(holds || !wrists.1[1], "{thing}, {mode:?}: a hand closed round nothing");
            }
        }
    }

    #[test]
    fn the_open_hand_stays_before_the_eye_while_the_book_sways() {
        let eye = Transform::from_xyz(3.0, 9.0, -120.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 1.1, -0.4, 0.0));
        for sway in [0.0, 0.3] {
            let book = eye * Transform::from_xyz(-0.26, -0.22 + sway, -0.6).with_rotation(Quat::from_rotation_z(sway));
            let hand = book * beside(&eye, &book, 0.0, Transform::IDENTITY);
            let seen = eye.to_matrix().inverse().transform_point3(hand.translation);
            assert!(seen.distance(super::super::spells::PALM) < 1e-3, "{seen}");
            assert!(hand.rotation.angle_between(eye.rotation) < 1e-2);
        }
        assert!(holds(OPEN, "Spell_Book") && !holds(OPEN, "Sword"));
    }

    /// Through every blow the arm comes from below and behind, never from ahead, and the hand does not spin.
    #[test]
    fn the_arm_comes_from_ones_own_side() {
        use super::super::swing::{AXE, HAMMER, SWORD, Swing, Told};
        // As `models/hands` has it. A cut takes an eighth of a second, so the hand turns fast in it.
        let far = Vec3::new(0.10, -0.20, 0.255);
        for heft in [SWORD, AXE, HAMMER] {
            for held in [1, 90] {
                let (mut swing, mut turned) = (Swing::default(), None::<f32>);
                for i in 0..400 {
                    swing.step(&heft, Told { pressed: i == 0, held: i < held, ..default() }, 1.0 / 60.0);
                    let pose = swing.pose();
                    let tool = Transform { translation: pose.at, rotation: pose.turn, scale: Vec3::ONE };
                    let to = wants(&tool, round(far), ELBOW);
                    let now = match (turned, to) {
                        (None, to) => to.unwrap_or(0.0),
                        (Some(was), Some(to)) => was + turn(was, to) * (1.0 - (-35.0_f32 / 60.0).exp()),
                        (Some(was), None) => was,
                    };
                    if let Some(was) = turned {
                        assert!(turn(was, now).abs() < 1.5, "{i}: it spins from {was} to {now}");
                    }
                    turned = Some(now);
                    let elbow = tool.transform_point(Quat::from_rotation_y(now) * far);
                    let way = (elbow - pose.at).normalize().dot((ELBOW - pose.at).normalize());
                    assert!(way > 0.35, "{i}: the arm goes {:.2?} from {:.2?}, by {way:.2}", elbow - pose.at, pose.at);
                }
            }
        }
    }

    /// Not even at the widest view, with the arm stretched out, does one see where the sleeve ends.
    #[test]
    fn the_end_of_the_sleeve_is_never_in_the_picture() {
        use super::super::in_hand::REACHES_OUT;
        use super::super::swing::{AXE, HAMMER, SWORD, Swing, Told};
        let file = std::fs::read(format!("assets/{FILE}")).unwrap();
        let long = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let model: serde_json::Value = serde_json::from_slice(&file[20..20 + long]).unwrap();
        let points = |name: &str| -> Vec<Vec3> {
            let node = model["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap();
            let parts = model["meshes"][node["mesh"].as_u64().unwrap() as usize]["primitives"].as_array().unwrap();
            let mut all = vec![];
            for part in parts {
                let of = &model["accessors"][part["attributes"]["POSITION"].as_u64().unwrap() as usize];
                let view = &model["bufferViews"][of["bufferView"].as_u64().unwrap() as usize];
                let from = 28 + long + (view["byteOffset"].as_u64().unwrap_or(0) + of["byteOffset"].as_u64().unwrap_or(0)) as usize;
                let number = |at: usize| f32::from_le_bytes(file[at..at + 4].try_into().unwrap());
                all.extend((0..of["count"].as_u64().unwrap() as usize).map(|i| Vec3::new(number(from + i * 12), number(from + i * 12 + 4), number(from + i * 12 + 8))));
            }
            all
        };
        // 95 degrees up and down, the most the settings allow.
        let (up, side) = (47.5_f32.to_radians().tan(), 47.5_f32.to_radians().tan() * 16.0 / 9.0);
        for (hand, heft) in [("Hand_R_Sword", SWORD), ("Hand_R_Axe", AXE), ("Hand_R_Hammer", HAMMER)] {
            let points = points(hand);
            let most = points.iter().map(|p| p.length()).fold(0.0, f32::max);
            let arm = {
                let far: Vec<Vec3> = points.iter().copied().filter(|p| p.length() > most * 0.85).collect();
                round(far.iter().sum::<Vec3>() / far.len() as f32)
            };
            let end: Vec<Vec3> = points.iter().copied().filter(|p| p.length() > most * 0.97).collect();
            for held in [1, 30, 90] {
                let mut swing = Swing::default();
                for i in 0..200 {
                    swing.step(&heft, Told { pressed: i == 0 || i == 45, held: i < held, ..default() }, 1.0 / 60.0);
                    let pose = swing.pose();
                    let out = if swing.striking() { REACHES_OUT } else { 0.0 };
                    let tool = Transform { translation: pose.at - Vec3::Z * out, rotation: pose.turn, scale: Vec3::ONE };
                    let Some(turned) = wants(&tool, arm, ELBOW) else { continue };
                    let seen = end.iter().map(|p| tool.transform_point(Quat::from_rotation_y(turned) * *p)).filter(|p| p.z < -0.02 && p.y.abs() < -p.z * up && p.x.abs() < -p.z * side).count();
                    assert_eq!(seen, 0, "{hand}, held for {held}, step {i}: of {} points", end.len());
                }
            }
        }
    }
}
