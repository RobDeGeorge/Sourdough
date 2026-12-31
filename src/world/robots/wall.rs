//! The lever on the laboratory's wall beside the bays (note 128): pulled down, the robots fight back; up again, they are peaceful
//! until struck. The same as "Robots Fight Back" on the Dev page, whichever was last. Switch `robots_shoot`.

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::shoots::Rising;
use crate::area::CurrentArea;
use crate::interaction::{Claimed, Noticing};
use crate::messages::ToUi;
use crate::player::{MoveMode, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, switched_on};
use crate::world::hearing::happens;
use crate::world::in_hand;
use crate::world::lab::Lab;
use crate::world::painted::{Kind, Painted};

/// On the bare wall between the bays and the lockers, as the laboratory counts; it looks along +x.
const PLACE: Vec3 = Vec3::new(-5.985, 1.28, 0.36);
/// From the eye.
const REACH: f32 = 1.8;
/// Radians the lever stands up and hangs down from straight out, and seconds from one to the other.
const LEANS: f32 = 0.95;
const TAKES: f32 = 0.22;
/// Drawn only from so near: it is small, and most of the island has a wall between.
const SEEN: f32 = 14.0;

/// `down`: 0 up, 1 down.
#[derive(Component, Default)]
struct Lever {
    down: f32,
}

/// The eye over it, green or red.
#[derive(Component)]
struct Eye([Handle<StandardMaterial>; 2]);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (put_up, pull.after(crate::world::seats::Choosing).before(Noticing), swing).chain().run_if(in_state(AppState::Playing)).run_if(switched_on("robots_shoot")));
}

fn lean(down: f32) -> Quat {
    let s = down * down * (3.0 - 2.0 * down);
    Quat::from_rotation_z(LEANS * (1.0 - 2.0 * s))
}

fn put_up(
    mut commands: Commands,
    area: Res<CurrentArea>,
    labs: Query<Entity, With<Lab>>,
    there: Query<(), With<Lever>>,
    (mut meshes, mut painted, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, ResMut<Assets<StandardMaterial>>),
) {
    let (Ok(lab), true) = (labs.single(), there.is_empty()) else { return };
    let mut paint = |rgb, rough, metal| painted.add(in_hand::paint(&area, Kind::Plain, rgb, rough, metal));
    let (iron, steel, red) = (paint([0.030, 0.032, 0.035], 0.55, 0.3), paint([0.42, 0.43, 0.44], 0.35, 0.9), paint([0.42, 0.030, 0.018], 0.45, 0.0));
    let eyes = [LinearRgba::rgb(0.10, 1.0, 0.35), LinearRgba::rgb(1.0, 0.10, 0.045)]
        .map(|c| looks.add(StandardMaterial { base_color: Color::BLACK, emissive: c * 2.2, emissive_exposure_weight: 0.0, ..default() }));
    let mut at = |mesh: Mesh, paint: &Handle<Painted>, at: Transform| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(0.0, SEEN), NotShadowCaster);
    let along = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    let plate = at(Cuboid::new(0.024, 0.34, 0.17).into(), &iron, Transform::from_xyz(0.012, 0.0, 0.0));
    let cheeks = [-0.030, 0.030].map(|z| at(Cuboid::new(0.050, 0.13, 0.012).into(), &steel, Transform::from_xyz(0.046, -0.02, z)));
    let rod = at(Cylinder::new(0.0085, 0.17).into(), &steel, Transform::from_xyz(0.085, 0.0, 0.0).with_rotation(along));
    let grip = at(Capsule3d::new(0.017, 0.055).into(), &red, Transform::from_xyz(0.185, 0.0, 0.0).with_rotation(along));
    let eye = Mesh3d(meshes.add(Sphere::new(0.016)));
    commands
        .spawn((Name::new("Robots_Lever_Plate"), Switch::new("robots_shoot"), Transform::from_translation(PLACE), Visibility::default(), ChildOf(lab)))
        .with_children(|on| {
            on.spawn(plate);
            for cheek in cheeks {
                on.spawn(cheek);
            }
            on.spawn((eye, MeshMaterial3d(eyes[0].clone()), Transform::from_xyz(0.026, 0.125, 0.0), VisibilityRange::abrupt(0.0, SEEN), NotShadowCaster, Eye(eyes)));
            on.spawn((Lever::default(), Transform::from_xyz(0.045, -0.02, 0.0).with_rotation(lean(0.0)), Visibility::default())).with_children(|on| {
                on.spawn(rod);
                on.spawn(grip);
            });
        });
}

/// Whether one stands before it and looks at it.
fn reaches(eye: Vec3, looks: Vec3, lever: Vec3) -> bool {
    let to = lever - eye;
    to.length() < REACH && looks.dot(to.normalize_or_zero()) > 0.88
}

fn pull(
    mut intent: ResMut<PlayerIntent>,
    mut claimed: ResMut<Claimed>,
    mode: Single<&MoveMode>,
    eye: Single<&Transform, With<PlayerCamera>>,
    levers: Query<&GlobalTransform, With<Lever>>,
    mut rising: ResMut<Rising>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let near = levers.iter().map(|l| l.translation()).find(|l| reaches(eye.translation, *eye.forward(), *l));
    let mut state = None;
    if let (Some(lever), MoveMode::Walk, false) = (near, **mode, claimed.0) {
        claimed.0 = true;
        if std::mem::take(&mut intent.interact) {
            rising.0 = !rising.0;
            ui.write(happens(&eye, "joint", lever, 0.9, 9.0));
        }
        state = Some(if rising.0 { "robots_fight" } else { "robots_rest" });
    }
    if *told != state {
        *told = state;
        ui.write(ToUi::Door { state });
    }
}

/// It follows whatever last set it, the Dev page too.
fn swing(time: Res<Time>, rising: Res<Rising>, mut levers: Query<(&mut Lever, &mut Transform)>, mut eyes: Query<(&Eye, &mut MeshMaterial3d<StandardMaterial>)>) {
    let goal = if rising.0 { 1.0 } else { 0.0 };
    for (mut lever, mut at) in levers.iter_mut().filter(|(l, _)| l.down != goal) {
        let step = time.delta_secs() / TAKES;
        lever.down += (goal - lever.down).clamp(-step, step);
        at.rotation = lean(lever.down);
    }
    for (eye, mut paint) in &mut eyes {
        let want = &eye.0[rising.0 as usize];
        if paint.0 != *want {
            paint.0 = want.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_up_in_peace_and_hangs_down_when_they_fight() {
        let tip = |down| lean(down) * Vec3::X;
        assert!(tip(0.0).y > 0.7 && tip(1.0).y < -0.7 && tip(0.5).x > 0.99);
    }

    #[test]
    fn one_has_to_stand_before_it_and_look() {
        let eye = PLACE + Vec3::new(1.2, 0.4, 0.0);
        let to = (PLACE - eye).normalize();
        assert!(reaches(eye, to, PLACE));
        assert!(!reaches(eye, -to, PLACE) && !reaches(eye, Vec3::Z, PLACE) && !reaches(eye + Vec3::X * 2.0, to, PLACE));
    }

    #[test]
    fn it_is_on_the_wall_of_the_hall() {
        let (low, high) = crate::world::lab::INSIDE;
        assert!((PLACE.x - low.x).abs() < 0.03 && PLACE.z > low.z && PLACE.z < high.z);
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        for mut one in [Box::new(IntoSystem::into_system(put_up)) as Box<dyn System<In = (), Out = ()>>, Box::new(IntoSystem::into_system(pull)), Box::new(IntoSystem::into_system(swing))] {
            one.initialize(&mut world);
        }
    }
}
