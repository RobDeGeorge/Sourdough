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
use crate::switches::Switches;
use super::gloves::Wrists;
use super::loose::Hands;
use super::uses::{ARRIVES, For, Uses};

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
/// One stands so far before a door that swings away; and beside one that swings towards one, so far past its edge, and so far round
/// from the leaf, in radians. From there one steps back as it comes.
const BEFORE: f32 = 0.50;
const PAST: f32 = 0.15;
const ASIDE: f32 = 0.34;
/// A leaf stops when it would come nearer to somebody's middle than this.
const ROOM: f32 = BODY_RADIUS + 0.12;
/// To a handle out of reach one walks at this share of full speed, and for no longer than this: something is in the way then.
const STEPS: f32 = 0.45;
const PATIENCE: f32 = 1.2;
/// Nobody asks for a door from as far off as this.
const GONE: f32 = 3.0;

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
    /// Its handle, from the hinge as `far` is: the middle of the leaf there, and from that to the one on either side.
    grip: Option<[Vec3; 2]>,
    /// Seconds until it moves: the hand is still on its way.
    waits: f32,
    /// A hand is on it, on the side this says.
    held: Option<f32>,
    /// It was a hand that set it going: until it is there one makes way for it, though the hand has let go long since.
    led: bool,
    /// Somebody has asked for it from too far off, and is on the way to its handle, for so many seconds.
    comes: Option<f32>,
}

/// The latches `leaf` in blender/station.py makes, and the knob of the porch's door from blender/lib/tower_inside.py; outside that one
/// has none, and one pushes there.
fn grip(name: &str, far: Vec3) -> [Vec3; 2] {
    match name {
        PORCH => [Vec3::new(0.023, 0.97, -0.86), Vec3::X * 0.101],
        // This one is hung the other way round.
        "House_Door_Bath" => [Vec3::new(far.x - 0.073, 1.02, -0.021), Vec3::Z * 0.069],
        _ => [Vec3::new(far.x - 0.065, 1.02, 0.021), Vec3::Z * 0.069],
    }
}

impl Door {
    /// The middle of the leaf as it hangs now, from its hinge.
    pub(super) fn middle(&self, hinge: Vec3) -> Vec3 {
        hinge + self.leaf(self.now) * 0.5 + Vec3::Y * HIGH
    }


    /// One set down by code, shut: how it stands then, how far it opens, in degrees, and its far edge from the hinge.
    pub(super) fn hung(shut: Quat, opens: f32, far: Vec3) -> Self {
        Self { shut, opens, far, porch: false, now: 0.0, wanted: false, grip: None, waits: 0.0, held: None, led: false, comes: None }
    }

    /// Open, or on its way: one sees through.
    pub(super) fn ajar(&self) -> bool {
        self.wanted || self.now > 0.0
    }

    fn turned(&self, now: f32) -> Quat {
        // Slow to start and slow to stop.
        self.shut * Quat::from_rotation_y((self.opens * now * now * (3.0 - 2.0 * now)).to_radians())
    }

    /// The side of it somebody is on, and where its handle is there.
    fn side(&self, hinge: Vec3, body: Vec3) -> f32 {
        self.grip.map_or(1.0, |[_, out]| if (body - hinge).dot(self.turned(self.now) * out) < 0.0 { -1.0 } else { 1.0 })
    }

    fn handle(&self, hinge: Vec3, side: f32) -> Option<Vec3> {
        self.grip.map(|[mid, out]| hinge + self.turned(self.now) * (mid + out * side))
    }

    /// Where one stands to open or shut it from this side, on the level: before the handle, or, if it swings towards one, by its
    /// far edge.
    fn stand(&self, hinge: Vec3, side: f32) -> Option<Vec3> {
        let [mid, out] = self.grip?;
        let out = (self.turned(self.now) * out * side).with_y(0.0).normalize_or_zero();
        let leaf = self.leaf(self.now).with_y(0.0);
        let next = (self.now + if self.wanted { -0.3 } else { 0.3 }).clamp(0.0, 1.0);
        let towards = (self.leaf(next).with_y(0.0) - leaf).dot(out) > 0.0;
        let to = if towards { (leaf.normalize_or_zero() * ASIDE.cos() + out * ASIDE.sin()) * (leaf.length() + PAST) } else { (self.turned(self.now) * mid).with_y(0.0) + out * BEFORE };
        Some(hinge + to)
    }

    /// Whether one would go through the opening on the way there: nobody is shut out of the room they are in.
    fn through(&self, hinge: Vec3, body: Vec3, to: Vec3) -> bool {
        self.grip.is_some_and(|[_, out]| {
            let out = self.turned(0.0) * out;
            (body - hinge).dot(out) * (to - hinge).dot(out) <= 0.0
        })
    }

    /// Which way one steps back from the leaf as it comes: straight from the hinge, till it passes.
    fn gives_way(&self, hinge: Vec3, body: Vec3) -> Option<Vec3> {
        let goal = if self.wanted { 1.0 } else { 0.0 };
        let was = off(body, hinge, self.leaf(self.now));
        // All the way there, or it is past one before one has looked.
        let will = (1..=6).map(|n| off(body, hinge, self.leaf(self.now + (goal - self.now).clamp(-0.05 * n as f32, 0.05 * n as f32)))).fold(f32::MAX, f32::min);
        (will < ROOM + 0.03 && will < was).then(|| (body - hinge).with_y(0.0).normalize_or_zero())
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
            .init_resource::<Uses>()
            .add_observer(hang)
            .add_systems(Update, (open.after(super::seats::Choosing).before(Noticing), lead).chain().in_set(crate::state::Playing))
            .add_systems(PreUpdate, come.after(super::ship::Tapping).in_set(crate::state::Playing))
            .add_systems(FixedUpdate, swing.after(crate::player::MoveSystems).in_set(crate::state::Playing));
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
            commands.entity(thing).insert(Door { shut, opens: door.opens, far: door.leaf, porch: door.name == PORCH, now, wanted: door.starts_open, grip: Some(grip(door.name, door.leaf)), waits: 0.0, held: None, led: false, comes: None });
        }
    }
}

/// Whoever asked for a door from too far off takes the step to it. Their own keys come first: then it moves by itself, as ever.
fn come(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    mode: Single<&MoveMode>,
    body: Single<&Motion>,
    mut doors: Query<(&mut Door, &Transform)>,
) {
    for (mut door, at) in &mut doors {
        if door.led && door.now == if door.wanted { 1.0 } else { 0.0 } {
            door.led = false;
        }
        if door.led && door.waits <= 0.0 && **mode == MoveMode::Walk && intent.travel == Vec3::ZERO && let Some(back) = door.gives_way(at.translation, body.pos) {
            let way = Quat::from_rotation_y(-intent.yaw) * back * STEPS;
            intent.travel = Vec3::new(way.x, 0.0, -way.z);
        }
        let Some(since) = door.comes else { continue };
        let to = door.stand(at.translation, door.side(at.translation, body.pos)).map(|to| (to - body.pos).with_y(0.0));
        // Carried off meanwhile, through a portal or home to bed: that door is no longer one's business.
        if to.is_some_and(|to| to.length() > GONE) || (body.pos - at.translation).length() > GONE + 2.0 {
            door.comes = None;
            continue;
        }
        let Some(to) = to.filter(|_| **mode == MoveMode::Walk && intent.travel == Vec3::ZERO && since < PATIENCE) else {
            door.comes = Some(f32::MAX);
            continue;
        };
        door.comes = Some(since + time.delta_secs());
        let way = Quat::from_rotation_y(-intent.yaw) * (to / 0.25).clamp_length_max(1.0) * STEPS;
        intent.travel = Vec3::new(way.x, 0.0, -way.z);
    }
}

/// Whether one looks at a door within reach, and more at it than at that seat: then E is for the door.
pub(super) fn rather_than(eye: &Transform, seat: Vec3, doors: impl Iterator<Item = Vec3>) -> bool {
    let straight = |at: Vec3| (at - eye.translation).normalize_or_zero().dot(*eye.forward());
    doors.filter(|at| at.distance(eye.translation) < REACH).any(|at| straight(at) > 0.80 && straight(at) > straight(seat))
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
    (switches, wrists, mut uses, carried): (Res<Switches>, Res<Wrists>, ResMut<Uses>, Res<Hands>),
) {
    // Out of one's own eyes the wrists of what one carries are not known: then no hand is free.
    let free = wrists.0.map(|w| w.is_none() && (carried.0.is_none() || wrists.0.iter().any(Option::is_some)));
    let mut taken = None;
    for (mut door, at) in &mut doors {
        let Some(since) = door.comes else { continue };
        let hinge = at.translation;
        let side = door.side(hinge, eye.translation);
        let takes = since < PATIENCE && door.handle(hinge, side).is_some_and(|at| uses.take(at, eye.translation, intent.yaw, free));
        if takes || since >= PATIENCE {
            door.wanted = !door.wanted;
            door.comes = None;
            (door.waits, door.held, door.led) = if takes { (ARRIVES, Some(side), true) } else { (0.0, None, false) };
            taken = takes.then_some(hinge).or(taken);
            if !takes {
                ui.write(super::hearing::happens(&eye, "creak", hinge + door.leaf(door.now) * 0.3 + Vec3::Y * HIGH, 0.3, 7.0));
            }
        }
    }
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
                (far < REACH).then_some((far, at.translation, door))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, hinge, mut door)) = near {
            let side = door.side(hinge, eye.translation);
            let still = door.now == if door.wanted { 1.0 } else { 0.0 };
            // With a hand free, one goes to a handle that is out of reach.
            let far = switches.on("hands_doors") && still && free.contains(&true) && door.handle(hinge, side).is_some_and(|at| !uses.near(at, eye.translation, intent.yaw, free));
            let far = far && door.stand(hinge, side).is_some_and(|to| !door.through(hinge, eye.translation, to));
            if intent.interact && door.comes.is_none() && far {
                door.comes = Some(0.0);
            } else if intent.interact && door.comes.is_none() {
                door.wanted = !door.wanted;
                let takes = switches.on("hands_doors")
                    && door.handle(hinge, side).is_some_and(|at| uses.take(at, eye.translation, intent.yaw, free));
                (door.waits, door.held, door.led) = if takes { (ARRIVES, Some(side), true) } else { (0.0, None, false) };
                taken = takes.then_some(hinge).or(taken);
                if !takes {
                    ui.write(super::hearing::happens(&eye, "creak", hinge + door.leaf(door.now) * 0.3 + Vec3::Y * HIGH, 0.3, 7.0));
                }
            }
            state = Some(if door.wanted { "open" } else { "shut" });
            claimed.0 = true;
        }
    }
    // The hand is on this one now, and no longer on another.
    if let Some(hinge) = taken {
        doors.iter_mut().filter(|(d, at)| d.held.is_some() && at.translation != hinge).for_each(|(mut d, _)| d.held = None);
    }
    if *told != state {
        *told = state;
        ui.write(ToUi::Door { state });
    }
}

/// The hand goes with the handle it has hold of.
fn lead(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    mode: Single<&MoveMode>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Door>)>,
    mut uses: ResMut<Uses>,
    mut doors: Query<(&mut Door, &Transform)>,
) {
    let mut by_the_hand = false;
    for (mut door, at) in &mut doors {
        let Some(side) = door.held else { continue };
        let there = door.now == if door.wanted { 1.0 } else { 0.0 };
        // Another door may have been taken meanwhile: one hand has one handle.
        if by_the_hand || there || !uses.holds(For::Door) || **mode != MoveMode::Walk {
            door.held = None;
            continue;
        }
        by_the_hand = true;
        if let Some(handle) = door.handle(at.translation, side) {
            uses.follow(For::Door, [Some(handle); 2]);
        }
    }
    if !by_the_hand {
        uses.let_go(For::Door);
    }
    uses.step(eye.translation, intent.yaw, time.delta_secs());
}

fn swing(time: Res<Time>, body: Single<&Motion>, mut ajar: ResMut<Ajar>, mut doors: Query<(&mut Door, &mut Transform), Without<PlayerCamera>>, ear: Single<&Transform, With<PlayerCamera>>, mut ui: MessageWriter<ToUi>) {
    ajar.0 = doors.iter().any(|(d, _)| d.porch && (d.wanted || d.now > 0.0));
    for (mut door, mut at) in &mut doors {
        let goal = if door.wanted { 1.0 } else { 0.0 };
        if door.now == goal {
            continue;
        }
        if door.waits > 0.0 {
            door.waits -= time.delta_secs();
            if door.waits <= 0.0 {
                ui.write(super::hearing::happens(&ear, "creak", at.translation + door.leaf(door.now) * 0.3 + Vec3::Y * HIGH, 0.3, 7.0));
            }
            continue;
        }
        let step = time.delta_secs() / TAKES;
        let next = door.now + (goal - door.now).clamp(-step, step);
        let hinge = at.translation;
        let (was, will) = (off(body.pos, hinge, door.leaf(door.now)), off(body.pos, hinge, door.leaf(next)));
        let level = (body.pos.y - hinge.y - HIGH).abs() < 1.8;
        if level && will < ROOM && will < was {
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

    /// Just inside the front door, with a bench at one's side: who looks at the door means the door, who looks at the bench the bench.
    #[test]
    fn a_bench_beside_a_door_leaves_it_to_whoever_looks_at_it() {
        let (eye, door, seat) = (Vec3::new(17.35, 8.42, 30.45), Vec3::new(17.5, 7.9, 29.3), Vec3::new(18.5, 7.26, 31.0));
        let looks = |at: Vec3| Transform::from_translation(eye).looking_at(at, Vec3::Y);
        assert!(rather_than(&looks(door), seat, [door].into_iter()));
        assert!(!rather_than(&looks(seat), seat, [door].into_iter()));
        assert!(!rather_than(&looks(door), seat, [door + Vec3::NEG_Z * 2.0].into_iter()), "too far off");
        assert!(!rather_than(&looks(door), seat, std::iter::empty()));
    }

    #[test]
    fn a_leaf_swings_from_its_hinge() {
        let door = Door { shut: Quat::IDENTITY, opens: 90.0, far: Vec3::NEG_Z, porch: true, now: 0.0, wanted: false, grip: None, waits: 0.0, held: None, led: false, comes: None };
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
            let door = Door { shut, opens: hung.opens, far: hung.leaf, porch: false, now: 1.0, wanted: true, grip: None, waits: 0.0, held: None, led: false, comes: None };
            let middle = Vec2::from(hinge) + door.leaf(0.0).xz() * 0.5;
            assert!(middle.distance(Vec2::from(opening)) < 0.06, "{name} shuts at {middle}");
            assert!(door.leaf(1.0).angle_between(door.leaf(0.0)) > 1.5, "{name}");
        }
    }

    /// Where one goes to open or shut a door, a hand reaches its handle, and the leaf does not stop against one.
    #[test]
    fn from_where_one_goes_one_reaches_the_handle_and_steps_back_as_it_comes() {
        for hung in &DOORS {
            for (now, wanted) in [(0.0, false), (1.0, true)] {
                for side in [-1.0, 1.0] {
                    let door = Door { grip: Some(grip(hung.name, hung.leaf)), now, wanted, ..Door::hung(Quat::from_rotation_y(0.7), hung.opens, hung.leaf) };
                    let stands = door.stand(Vec3::ZERO, side).unwrap();
                    assert_eq!(door.side(Vec3::ZERO, stands), side, "{} {now}: on the other side", hung.name);
                    let handle = door.handle(Vec3::ZERO, side).unwrap();
                    let eye = stands + Vec3::Y * 1.62;
                    let to = handle - eye;
                    let yaw = (-to.x).atan2(-to.z);
                    assert!(Uses::default().near(handle, eye, yaw, [true; 2]), "{} {now} {side}: out of reach, {:.2} m", hung.name, to.with_y(0.0).length());
                    // It opens or shuts all the way, while one steps back at a walk.
                    let (mut door, mut body, goal) = (Door { wanted: !wanted, ..door }, stands, 1.0 - now);
                    for _ in 0..150 {
                        if let Some(back) = door.gives_way(Vec3::ZERO, body) {
                            body += back * 1.5 / 60.0;
                        }
                        let next = door.now + (goal - door.now).clamp(-1.0 / 60.0 / TAKES, 1.0 / 60.0 / TAKES);
                        let (was, will) = (off(body, Vec3::ZERO, door.leaf(door.now)), off(body, Vec3::ZERO, door.leaf(next)));
                        if will >= ROOM || will >= was {
                            door.now = next;
                        }
                    }
                    assert_eq!(door.now, goal, "{} {side}: it stopped against one", hung.name);
                    assert!(body.distance(stands) < 0.6, "{} {side}: driven back {:.2} m", hung.name, body.distance(stands));
                }
            }
        }
    }

    /// Whoever takes the handle on the way to where one stands best is inside the swing; the hand lets go, and still they make way.
    #[test]
    fn a_door_taken_in_passing_opens_all_the_way() {
        for hung in &DOORS {
            for side in [-1.0, 1.0] {
                for from in 0..40 {
                    let mut door = Door { grip: Some(grip(hung.name, hung.leaf)), ..Door::hung(Quat::from_rotation_y(0.7), hung.opens, hung.leaf) };
                    let out = (door.turned(0.0) * door.grip.unwrap()[1] * side).with_y(0.0).normalize();
                    let mut body = door.leaf(0.0) * (0.2 + 0.25 * (from % 5) as f32) + out * (0.5 + 0.15 * (from / 5) as f32);
                    let to = door.stand(Vec3::ZERO, side).unwrap();
                    for _ in 0..72 {
                        let handle = door.handle(Vec3::ZERO, side).unwrap();
                        let eye = body + Vec3::Y * 1.62;
                        let yaw = (-(handle - eye).x).atan2(-(handle - eye).z);
                        if Uses::default().near(handle, eye, yaw, [true; 2]) {
                            break;
                        }
                        body += ((to - body).with_y(0.0) / 0.25).clamp_length_max(1.0) * 1.5 / 60.0;
                    }
                    door.wanted = true;
                    for _ in 0..200 {
                        if let Some(back) = door.gives_way(Vec3::ZERO, body) {
                            body += back * 1.5 / 60.0;
                        }
                        let next = (door.now + 1.0 / 60.0 / TAKES).min(1.0);
                        let (was, will) = (off(body, Vec3::ZERO, door.leaf(door.now)), off(body, Vec3::ZERO, door.leaf(next)));
                        if will >= ROOM || will >= was {
                            door.now = next;
                        }
                    }
                    assert_eq!(door.now, 1.0, "{} {side} from {from}: it stopped against one at {body}", hung.name);
                }
            }
        }
    }

    /// Whoever shuts a door that stands open in the next room stays in their own; from in there one goes to it.
    #[test]
    fn nobody_is_led_through_the_opening_to_shut_a_door() {
        for hung in &DOORS {
            let door = Door { grip: Some(grip(hung.name, hung.leaf)), now: 1.0, wanted: true, ..Door::hung(Quat::from_rotation_y(0.7), hung.opens, hung.leaf) };
            let out = (door.turned(0.0) * door.grip.unwrap()[1]).with_y(0.0).normalize();
            let room = door.leaf(1.0).dot(out).signum();
            for (way, led) in [(room, false), (-room, true)] {
                let body = door.leaf(0.0) * 0.5 + out * way * 0.75;
                let to = door.stand(Vec3::ZERO, door.side(Vec3::ZERO, body)).unwrap();
                assert_eq!(door.through(Vec3::ZERO, body, to), led, "{}: from {body} to {to}", hung.name);
            }
        }
    }

    /// Both handles of every door are near its far edge, one on either side of the leaf, and one takes the one on one's own side.
    #[test]
    fn one_takes_the_handle_on_ones_own_side() {
        for hung in &DOORS {
            let door = Door { grip: Some(grip(hung.name, hung.leaf)), ..Door::hung(Quat::from_rotation_y(0.7), hung.opens, hung.leaf) };
            for now in [0.0, 0.5, 1.0] {
                let door = Door { now, ..Door { grip: door.grip, ..Door::hung(door.shut, door.opens, door.far) } };
                let edge = door.leaf(now);
                for way in [-1.0, 1.0] {
                    let body = edge * 0.8 + edge.cross(Vec3::Y).normalize() * 0.7 * way + Vec3::Y;
                    let at = door.handle(Vec3::ZERO, door.side(Vec3::ZERO, body)).unwrap();
                    assert!((at - edge).xz().length() < 0.20, "{}: {at} at a leaf to {edge}", hung.name);
                    assert!((at - edge * (at.dot(edge) / edge.length_squared())).with_y(0.0).dot(body) > 0.03, "{}: on the other side", hung.name);
                }
            }
        }
    }
}
