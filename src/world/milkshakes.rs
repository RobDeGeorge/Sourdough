//! Milkshakes (note 143): what heals beyond the little that comes back by itself. One takes a glass like any loose thing (G), and a
//! click drinks it in a little over a second; the empty glass can be thrown, and breaks. After a while a new one stands where it was.
//! How much one heals is `Heals` in `health.rs`, on the thing itself: another game puts it on a bandage. Switch `milkshakes`.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMaterialName;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::hearing::happens;
use super::in_hand::paint;
use super::layers::Layer;
use super::loose::{Aabb3, Grasp, Hands, Loose, let_go};
use super::painted::{Kind, Painted};
use crate::area::{CurrentArea, InArea};
use crate::feel::Feel;
use crate::health::{Heal, Heals, Health};
use crate::messages::ToUi;
use crate::player::outside::Outside;
use crate::player::{Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::switched_on;

/// The root that it stands on, where from there, and which kind.
const PLACES: [(&str, Vec3, usize); 5] = [
    // On the kitchen table.
    ("Area", Vec3::new(15.60, 7.575, 35.72), 0),
    ("Area", Vec3::new(16.02, 7.575, 35.86), 1),
    ("Area", Vec3::new(16.12, 7.575, 36.08), 2),
    // At the end of the bench in the lab.
    ("Lab", Vec3::new(4.35, 0.94, 7.40), 1),
    // On the ground by the camp fire, beside the mug.
    ("Camp_Kettle", Vec3::new(-0.78, 0.08, -0.62), 2),
];
/// Vanilla, strawberry, chocolate.
const KINDS: [[f32; 3]; 3] = [[0.80, 0.68, 0.43], [0.76, 0.27, 0.31], [0.20, 0.085, 0.035]];
/// Seconds to drink one, and until there is a new one.
const DRINKS: f32 = 1.2;
const COMES: f32 = 240.0;
/// Metres from the eye at which nobody sees it go.
const AWAY: f32 = 12.0;
const SEEN: f32 = 18.0;
/// The glass: from the inside of its foot to the shake's top when it is full, and all of it.
const FOOT: f32 = 0.022;
const FULL: f32 = 0.128;
const TALL: f32 = 0.150;

#[derive(Component)]
struct Shake {
    place: usize,
    /// 1 is full.
    left: f32,
    drinking: bool,
    /// Since it is empty or in pieces.
    done: f32,
    glass: Entity,
    filling: Entity,
    /// Cream and cherry go first.
    top: Entity,
}

pub struct MilkshakesPlugin;

impl Plugin for MilkshakesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, drink, clear).run_if(in_state(AppState::Playing)).run_if(resource_exists::<CurrentArea>).run_if(switched_on("milkshakes")));
    }
}

/// Turned round Y: each step is a radius and a height.
fn turned(steps: &[(f32, f32)], round: usize) -> Mesh {
    let (mut points, mut normals, mut uvs) = (vec![], vec![], vec![]);
    for pair in steps.windows(2) {
        let [(r0, h0), (r1, h1)] = [pair[0], pair[1]];
        let out = Vec2::new(h1 - h0, r0 - r1).normalize_or(Vec2::X);
        for i in 0..round {
            let corner = |i: usize, r: f32, h: f32| {
                let turn = (i % round) as f32 / round as f32 * TAU;
                let side = Vec3::new(turn.cos(), 0.0, -turn.sin());
                (side * r + Vec3::Y * h, side * out.x + Vec3::Y * out.y, [i as f32 / round as f32, h])
            };
            let [a, b, c, d] = [corner(i, r0, h0), corner(i + 1, r0, h0), corner(i + 1, r1, h1), corner(i, r1, h1)];
            for three in [[a, b, c], [a, c, d]] {
                // At the axis two corners are one, and that is no triangle.
                if (three[1].0 - three[0].0).cross(three[2].0 - three[0].0).length_squared() < 1e-16 {
                    continue;
                }
                for (p, n, uv) in three {
                    points.push(p);
                    normals.push(n);
                    uvs.push(uv);
                }
            }
        }
    }
    // It breaks by its triangles, so they stay in memory.
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

fn glass() -> Mesh {
    turned(&[(0.0, 0.0), (0.034, 0.0), (0.035, 0.004), (0.015, 0.012), (0.016, 0.018), (0.027, 0.030), (0.033, 0.090), (0.042, TALL)], 28)
}

/// Its shape to the physics. One simple body, where the glass is: `let_go` puts it into a compound itself, and there is no compound in another.
fn solid() -> Collider {
    let ring = |r: f32, h: f32| (0..12).map(move |i| Vec3::new((i as f32 / 12.0 * TAU).cos() * r, h, (i as f32 / 12.0 * TAU).sin() * r));
    Collider::convex_hull(&ring(0.035, 0.0).chain(ring(0.042, TALL)).collect::<Vec<_>>()).expect("two rings make a body")
}

/// What every glass is made of, once.
struct Made {
    glass: (Handle<Mesh>, Aabb3, Handle<Painted>),
    shakes: [Handle<Painted>; 3],
    filling: Handle<Mesh>,
    cream: (Handle<Mesh>, Handle<Painted>),
    cherry: (Handle<Mesh>, Handle<Painted>),
    straw: (Handle<Mesh>, Handle<Painted>),
}

fn make(area: &CurrentArea, meshes: &mut Assets<Mesh>, painted: &mut Assets<Painted>) -> Made {
    let whole = glass();
    let bounds = Aabb3::of(&whole);
    let mut plain = |colour, rough| painted.add(paint(area, Kind::Plain, colour, rough, 0.0));
    Made {
        glass: (meshes.add(whole), bounds, plain([0.8; 3], 0.1)),
        shakes: KINDS.map(|k| plain(k, 0.55)),
        // From its own bottom up, so that it can sink.
        filling: meshes.add(turned(&[(0.0, 0.0), (0.021, 0.003), (0.031, 0.066), (0.037, FULL - FOOT), (0.0, FULL - FOOT)], 24)),
        cream: (meshes.add(turned(&[(0.037, 0.0), (0.040, 0.008), (0.034, 0.018), (0.031, 0.020), (0.029, 0.028), (0.020, 0.036), (0.017, 0.038), (0.012, 0.046), (0.0, 0.052)], 24)), plain([0.86, 0.82, 0.74], 0.6)),
        cherry: (meshes.add(Sphere::new(0.0105)), plain([0.45, 0.012, 0.018], 0.15)),
        straw: (meshes.add(Cylinder::new(0.0034, 0.20)), plain([0.72, 0.09, 0.10], 0.5)),
    }
}

fn stand(
    mut commands: Commands,
    area: Res<CurrentArea>,
    roots: Query<(&Name, &Transform), Without<ChildOf>>,
    there: Query<&Shake>,
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
    mut made: Local<Option<Made>>,
    mut next: Local<usize>,
) {
    // One place in a picture is looked at, so that this costs nothing.
    *next = (*next + 1) % PLACES.len();
    let (on, at, kind) = PLACES[*next];
    if there.iter().any(|s| s.place == *next) {
        return;
    }
    let Some((_, root)) = roots.iter().find(|(name, _)| name.as_str() == on) else { return };
    let made = made.get_or_insert_with(|| make(&area, &mut meshes, &mut painted));
    let place = Transform::from_translation(root.transform_point(at)).with_rotation(root.rotation);
    let seen = || VisibilityRange::abrupt(0.0, SEEN);
    let part = |commands: &mut Commands, mesh: &Handle<Mesh>, look: &Handle<Painted>, at: Transform, of: Entity| {
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), at, seen(), ChildOf(of))).id()
    };
    let thing = commands.spawn((InArea, Layer::Things, Name::new("Milkshake"), place, Visibility::default())).id();
    let glass = commands
        .spawn((Name::new("Milkshake_Glass"), GltfMaterialName("Glass_Clear".into()), Mesh3d(made.glass.0.clone()), MeshMaterial3d(made.glass.2.clone()), Transform::default(), seen(), ChildOf(thing)))
        .id();
    // All else hangs from the glass: what breaks is only that.
    let filling = part(&mut commands, &made.filling, &made.shakes[kind], Transform::from_xyz(0.0, FOOT, 0.0), glass);
    let top = part(&mut commands, &made.cream.0, &made.cream.1, Transform::from_xyz(0.0, FULL, 0.0), glass);
    part(&mut commands, &made.cherry.0, &made.cherry.1, Transform::from_xyz(0.004, 0.055, 0.0), top);
    let leans = Quat::from_rotation_z(-0.16);
    part(&mut commands, &made.straw.0, &made.straw.1, Transform::from_translation(Vec3::new(0.012, 0.125, 0.012)).with_rotation(leans), glass);
    let_go(&mut commands, thing, place, vec![(glass, solid(), made.glass.1)], 900.0);
    commands.entity(thing).insert((Shake { place: *next, left: 1.0, drinking: false, done: 0.0, glass, filling, top }, Heals(50.0), Grasp::default()));
}

/// How far the glass is raised and tilted after such a part of the drinking, 0 to 1.
fn raised(part: f32) -> f32 {
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    smooth(part / 0.25) * smooth((1.0 - part) / 0.2)
}

fn drink(
    time: Res<Time>,
    (feel, hands, outside): (Res<Feel>, Res<Hands>, Option<Res<Outside>>),
    mut intent: ResMut<PlayerIntent>,
    me: Single<(Entity, &Health), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut shakes: Query<(Entity, &mut Shake, &Heals, &Transform, Option<&mut Grasp>), Without<PlayerCamera>>,
    mut parts: Query<(&mut Transform, &mut Visibility), (Without<PlayerCamera>, Without<Shake>)>,
    (mut heal, mut ui): (MessageWriter<Heal>, MessageWriter<ToUi>),
) {
    let (on, health) = *me;
    for (thing, mut shake, heals, at, grasp) in &mut shakes {
        let held = hands.0 == Some(thing);
        if held && !shake.drinking && shake.left > 0.0 && health.left() < 1.0 && std::mem::take(&mut intent.use_hand) {
            shake.drinking = true;
            ui.write(happens(&camera, "slurp", at.translation, 1.0, 5.0));
        }
        if !shake.drinking {
            continue;
        }
        // Out of the hand it is as full as it was left.
        let part = (time.delta_secs() / DRINKS).min(shake.left);
        if held {
            shake.left -= part;
            heal.write(Heal { on, much: part * heals.0 * feel.get("health.shakes", 1.0) });
        }
        let ends = !held || shake.left <= 0.0;
        if ends {
            shake.drinking = false;
            if held {
                ui.write(happens(&camera, "drip", at.translation, 0.6, 8.0));
            }
        }
        let up = if ends { 0.0 } else { raised(1.0 - shake.left) };
        if let Ok((mut glass, _)) = parts.get_mut(shake.glass) {
            // Towards the mouth, seen from the thing, which is held upright and may be turned any way.
            let back = at.rotation.inverse();
            let axis = back * camera.right().as_vec3();
            let to_me = match outside.as_ref().is_some_and(|o| o.off > 0.0) {
                // Seen from outside it is in the hand already, and comes to the mouth.
                true => back * (camera.translation + camera.rotation * Vec3::new(0.0, -0.19, -0.30) - at.translation),
                false => back * (camera.back().as_vec3() * 0.42 + Vec3::Y * 0.14),
            };
            *glass = Transform::from_translation(to_me * up).with_rotation(Quat::from_axis_angle(axis.normalize_or(Vec3::X), 1.15 * up));
            if let Some(mut grasp) = grasp {
                // The hand goes along, round the middle of the glass.
                let middle = Vec3::Y * TALL * 0.5;
                grasp.at = glass.transform_point(middle) - middle;
            }
        }
        if let Ok((mut filling, mut seen)) = parts.get_mut(shake.filling) {
            filling.scale.y = shake.left.max(0.02);
            seen.set_if_neq(if shake.left > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Ok((mut top, mut seen)) = parts.get_mut(shake.top) {
            top.translation.y = FOOT + (FULL - FOOT) * shake.left;
            seen.set_if_neq(if shake.left > 0.7 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// What is empty or broken goes after a while, when nobody is near; `stand` puts a full one in its place.
fn clear(mut commands: Commands, time: Res<Time>, hands: Res<Hands>, camera: Single<&Transform, With<PlayerCamera>>, mut shakes: Query<(Entity, &mut Shake, &Transform, Has<Loose>)>) {
    for (thing, mut shake, at, whole) in &mut shakes {
        if whole && shake.left > 0.0 {
            continue;
        }
        shake.done += time.delta_secs();
        if shake.done > COMES && hands.0 != Some(thing) && at.translation.distance(camera.translation) > AWAY {
            commands.entity(thing).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health;

    #[test]
    fn the_glass_is_a_whole_shape_and_the_shake_stays_inside_it() {
        let glass = Aabb3::of(&glass());
        assert!((glass.size().y - TALL).abs() < 1e-5 && (glass.size().x - 0.084).abs() < 0.002, "{:?}", glass.size());
        assert!(FULL < TALL && raised(0.0) == 0.0 && raised(1.0) == 0.0 && raised(0.5) == 1.0);
    }

    /// As `stand` does it: the walks ended at once when the shape was a compound already (30 December).
    #[test]
    fn a_glass_set_down_stays_standing() {
        use crate::player::motion::tests::world;
        let mut app = world([]);
        let place = Transform::from_xyz(0.0, 0.015, 0.0);
        let thing = app.world_mut().spawn((place, Visibility::default())).id();
        let part = app.world_mut().spawn((Transform::default(), ChildOf(thing))).id();
        let_go(&mut app.world_mut().commands(), thing, place, vec![(part, solid(), Aabb3::of(&glass()))], 900.0);
        app.world_mut().flush();
        (0..200).for_each(|_| app.update());
        let at = app.world().get::<Transform>(thing).unwrap();
        assert!(at.translation.y.abs() < 0.03 && (at.rotation * Vec3::Y).y > 0.99, "{at:?}");
    }

    /// Somebody at a fifth, with a full glass in the hand, clicks.
    #[test]
    fn a_click_empties_it_and_heals_and_a_second_one_does_nothing() {
        let mut app = App::new();
        app.add_message::<Heal>().add_message::<health::Harm>().add_message::<health::Down>().add_message::<ToUi>();
        app.init_resource::<Feel>().init_resource::<Hands>().init_resource::<PlayerIntent>().init_resource::<Time>();
        app.add_systems(Update, (drink, health::live).chain());
        let me = app.world_mut().spawn((Player::default(), Health::default())).id();
        app.world_mut().spawn((PlayerCamera::default(), Transform::default()));
        let [glass, filling, top] = [(); 3].map(|_| app.world_mut().spawn((Transform::default(), Visibility::default())).id());
        let thing = app.world_mut().spawn((Transform::from_xyz(0.0, 0.0, -1.0), Heals(50.0), Shake { place: 0, left: 1.0, drinking: false, done: 0.0, glass, filling, top })).id();
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        let go = |app: &mut App, clicks: bool| {
            app.world_mut().resource_mut::<PlayerIntent>().use_hand = clicks;
            for _ in 0..60 {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(25));
                app.update();
            }
            (app.world().get::<Health>(me).unwrap().left(), app.world().get::<Shake>(thing).unwrap().left)
        };
        assert_eq!(go(&mut app, true), (1.0, 1.0), "whoever is well drinks nothing");
        app.world_mut().write_message(health::Harm { on: me, much: 80.0, kind: health::Kind::Trial, from: None });
        go(&mut app, false);
        let (well, left) = go(&mut app, true);
        assert!(left == 0.0 && well > 0.68 && well < 0.72, "{well} with {left} left");
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(stand).initialize(&mut world);
        _ = IntoSystem::into_system(drink).initialize(&mut world);
        _ = IntoSystem::into_system(clear).initialize(&mut world);
    }
}
