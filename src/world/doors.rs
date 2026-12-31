//! Doors that open with E. Each is an object of its own with its origin on the
//! hinge, left standing open in Blender. The one of the porch starts shut; those of
//! the house stay open until somebody shuts them, for the light in there was worked
//! out with them open. A door waits for whoever stands in its way.

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::area::CurrentArea;
use crate::interaction::{Claimed, Noticing, Somebody, faces_somebody};
use crate::messages::ToUi;
use crate::player::motion::{BODY_RADIUS, Motion};
use crate::player::{MoveMode, PlayerCamera, PlayerIntent};
use crate::state::AppState;

struct Hung {
    name: &'static str,
    /// How far it has been turned open in the scene, in degrees.
    opens: f32,
    /// From its hinge to its far edge, as it lies in its own file.
    leaf: Vec3,
    starts_open: bool,
}

const PORCH: &str = "Porch_Door";
/// Those of the house: `build_doors` in blender/station.py.
const DOORS: [Hung; 5] = [
    Hung { name: PORCH, opens: 97.0, leaf: Vec3::new(0.0, 0.0, -0.975), starts_open: false },
    Hung { name: "House_Door_Front", opens: 95.0, leaf: Vec3::new(0.94, 0.0, 0.0), starts_open: true },
    Hung { name: "House_Door_Bath", opens: -90.0, leaf: Vec3::new(0.89, 0.0, 0.0), starts_open: true },
    Hung { name: "House_Door_Mara", opens: 90.0, leaf: Vec3::new(0.89, 0.0, 0.0), starts_open: true },
    Hung { name: "House_Door_Visitor", opens: 90.0, leaf: Vec3::new(0.91, 0.0, 0.0), starts_open: true },
];
/// From the eye to the middle of the leaf.
const REACH: f32 = 1.9;
const HIGH: f32 = 1.1;
/// Seconds to swing.
const TAKES: f32 = 1.1;

/// Whether the door of the porch stands open, or a little: then one sees up the tower's stair.
#[derive(Resource, Default)]
pub struct Ajar(pub bool);

pub fn is_door(name: &str) -> bool {
    DOORS.iter().any(|d| d.name == name)
}

#[derive(Component)]
pub(super) struct Door {
    shut: Quat,
    opens: f32,
    far: Vec3,
    porch: bool,
    /// 0 shut, 1 open.
    now: f32,
    wanted: bool,
}

impl Door {
    /// One set down by code, shut: how it stands then, how far it opens, in degrees, and its far edge from the hinge.
    pub(super) fn hung(shut: Quat, opens: f32, far: Vec3) -> Self {
        Self { shut, opens, far, porch: false, now: 0.0, wanted: false }
    }

    /// Open, or on its way: one sees through.
    pub(super) fn ajar(&self) -> bool {
        self.wanted || self.now > 0.0
    }

    fn turned(&self, now: f32) -> Quat {
        // Slow to start and slow to stop.
        self.shut * Quat::from_rotation_y((self.opens * now * now * (3.0 - 2.0 * now)).to_radians())
    }

    /// From the hinge to the far edge.
    fn leaf(&self, now: f32) -> Vec3 {
        self.turned(now) * self.far
    }
}

/// How far, on the level, `p` is from the line out of `hinge` along `leaf`.
fn off(p: Vec3, hinge: Vec3, leaf: Vec3) -> f32 {
    let (p, leaf) = ((p - hinge).xz(), leaf.xz());
    p.distance(leaf * (p.dot(leaf) / leaf.length_squared().max(1e-6)).clamp(0.0, 1.0))
}

pub struct DoorsPlugin;

impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ajar>()
            .add_observer(hang)
            .add_systems(Update, open.after(super::seats::Choosing).before(Noticing).run_if(in_state(AppState::Playing)))
            .add_systems(FixedUpdate, swing.after(crate::player::MoveSystems).run_if(in_state(AppState::Playing)));
    }
}

fn hang(ready: On<WorldInstanceReady>, mut commands: Commands, children: Query<&Children>, mut named: Query<(&Name, &mut Transform)>) {
    for thing in children.iter_descendants(ready.entity) {
        let Ok((name, mut at)) = named.get_mut(thing) else { continue };
        if let Some(door) = DOORS.iter().find(|d| d.name == name.as_str()) {
            let shut = at.rotation * Quat::from_rotation_y(-door.opens.to_radians());
            if !door.starts_open {
                at.rotation = shut;
            }
            let now = door.starts_open as u8 as f32;
            commands.entity(thing).insert(Door { shut, opens: door.opens, far: door.leaf, porch: door.name == PORCH, now, wanted: door.starts_open });
        }
    }
}

fn open(
    intent: Res<PlayerIntent>,
    mut claimed: ResMut<Claimed>,
    mode: Single<&MoveMode>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Door>)>,
    area: Res<CurrentArea>,
    people: Query<&GlobalTransform, With<Somebody>>,
    mut doors: Query<(&mut Door, &Transform)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let mut state = None;
    // Mara stands beside the door: whoever looks at them wants to talk.
    if !claimed.0 && **mode == MoveMode::Walk && !faces_somebody(&area, &eye, &people) {
        let near = doors
            .iter_mut()
            .filter_map(|(door, at)| {
                // The leaf itself, or the opening it belongs in.
                let far = [door.now, 0.0].map(|n| {
                    let to = at.translation + door.leaf(n) * 0.5 + Vec3::Y * HIGH - eye.translation;
                    let sees = to.with_y(0.0).normalize_or_zero().dot(eye.forward().with_y(0.0).normalize_or_zero()) > 0.6;
                    if sees || to.xz().length() < 0.5 { to.length() } else { f32::MAX }
                });
                let far = far[0].min(far[1]);
                (far < REACH).then_some((far, at.translation + door.leaf(door.now) * 0.3 + Vec3::Y * HIGH, door))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, hinge, mut door)) = near {
            if intent.interact {
                door.wanted = !door.wanted;
                ui.write(super::hearing::happens(&eye, "creak", hinge, 0.3, 7.0));
            }
            state = Some(if door.wanted { "open" } else { "shut" });
            claimed.0 = true;
        }
    }
    if *told != state {
        *told = state;
        ui.write(ToUi::Door { state });
    }
}

fn swing(time: Res<Time>, body: Single<&Motion>, mut ajar: ResMut<Ajar>, mut doors: Query<(&mut Door, &mut Transform), Without<PlayerCamera>>, ear: Single<&Transform, With<PlayerCamera>>, mut ui: MessageWriter<ToUi>) {
    ajar.0 = doors.iter().any(|(d, _)| d.porch && (d.wanted || d.now > 0.0));
    for (mut door, mut at) in &mut doors {
        let goal = if door.wanted { 1.0 } else { 0.0 };
        if door.now == goal {
            continue;
        }
        let step = time.delta_secs() / TAKES;
        let next = door.now + (goal - door.now).clamp(-step, step);
        let hinge = at.translation;
        let (was, will) = (off(body.pos, hinge, door.leaf(door.now)), off(body.pos, hinge, door.leaf(next)));
        let level = (body.pos.y - hinge.y - HIGH).abs() < 1.8;
        if level && will < BODY_RADIUS + 0.12 && will < was {
            continue;
        }
        door.now = next;
        at.rotation = door.turned(next);
        if next == 0.0 {
            ui.write(super::hearing::happens(&ear, "door_shut", hinge + door.leaf(0.0) * 0.5 + Vec3::Y * HIGH, 0.5, 7.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaf_swings_from_its_hinge() {
        let door = Door { shut: Quat::IDENTITY, opens: 90.0, far: Vec3::NEG_Z, porch: true, now: 0.0, wanted: false };
        assert!(door.leaf(0.0).distance(Vec3::NEG_Z) < 1e-4);
        assert!(door.leaf(1.0).distance(Vec3::NEG_X) < 1e-4);
        assert!((off(Vec3::new(0.5, 9.0, -0.5), Vec3::ZERO, door.leaf(0.0)) - 0.5).abs() < 1e-4);
        assert!((off(Vec3::new(0.0, 0.0, -3.0), Vec3::ZERO, door.leaf(0.0)) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn the_doors_of_the_house_shut_across_their_openings() {
        // Hinge and turn as they stand in the scene, and the middle of each opening in the wall.
        for (name, hinge, turn, opening) in [
            ("House_Door_Front", [17.942, 29.496], [-0.636078, 0.771624], [17.47, 29.55]),
            ("House_Door_Bath", [19.512, 34.148], [-0.669131, 0.743145], [19.96, 34.10]),
            ("House_Door_Mara", [19.671, 32.784], [0.743145, 0.669131], [20.12, 32.73]),
            ("House_Door_Visitor", [21.532, 32.799], [0.052336, 0.998630], [21.58, 33.26]),
        ] {
            let hung = DOORS.iter().find(|d| d.name == name).unwrap();
            let shut = Quat::from_xyzw(0.0, turn[0], 0.0, turn[1]) * Quat::from_rotation_y(-hung.opens.to_radians());
            let door = Door { shut, opens: hung.opens, far: hung.leaf, porch: false, now: 1.0, wanted: true };
            let middle = Vec2::from(hinge) + door.leaf(0.0).xz() * 0.5;
            assert!(middle.distance(Vec2::from(opening)) < 0.06, "{name} shuts at {middle}");
            assert!(door.leaf(1.0).angle_between(door.leaf(0.0)) > 1.5, "{name}");
        }
    }
}
