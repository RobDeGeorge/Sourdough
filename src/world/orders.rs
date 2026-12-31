//! What the console asks of the things lying about: bring one here, or put
//! everything back where it began.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::boat::{Aboard, Boat, Cargo};
use super::burning::Burning;
use super::loose::{Hands, Loose};
use crate::messages::{ToGame, ToUi};
use crate::player::motion::BODY_RADIUS;
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;

/// Things nearer than this are here already, so the next one is fetched.
const HERE: f32 = 4.5;

pub struct OrdersPlugin;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Orders>()
            .add_systems(OnEnter(AppState::Building), |mut orders: ResMut<Orders>| orders.0.clear())
            .add_systems(OnEnter(AppState::Playing), take_stock)
            .add_systems(Update, listen.in_set(crate::state::Playing))
            .add_systems(FixedUpdate, (bring, tidy).chain().in_set(crate::state::Playing));
    }
}

enum Order {
    Bring(String),
    Tidy,
}

/// First asked, first done, and one to a tick. Bodies are moved on the fixed tick, which not every frame has: orders wait here.
#[derive(Resource, Default)]
struct Orders(Vec<Order>);

fn listen(mut asked: MessageReader<ToGame>, mut orders: ResMut<Orders>) {
    for ask in asked.read() {
        match ask {
            ToGame::Bring { what } => orders.0.push(Order::Bring(what.to_lowercase())),
            ToGame::TidyUp => orders.0.push(Order::Tidy),
            _ => {}
        }
    }
}

/// What the player may call things, and how their names begin in the scene.
const KINDS: [(&str, &[&str]); 9] = [
    ("crate", &["prop_crate"]),
    ("barrel", &["dock_barrel", "porch_barrel", "prop_barrel"]),
    ("bucket", &["prop_bucket"]),
    ("lantern", &["prop_lantern"]),
    ("stick", &["stick_"]),
    ("float", &["prop_green", "prop_amber", "prop_blue"]),
    ("amber float", &["prop_amber"]),
    ("green float", &["prop_green"]),
    ("blue float", &["prop_blue"]),
];

/// Is a thing by this name in the scene what the player means by `what`?
pub(super) fn is_a(name: &str, what: &str) -> bool {
    let name = name.to_lowercase();
    KINDS.iter().any(|(kind, starts)| *kind == what && starts.iter().any(|s| name.starts_with(s)))
}

/// Whether it is from the cellar (`cellar.rs`): whoever asks for a crate does not want that emptied, so those are brought last.
fn below(name: &str) -> bool {
    name.ends_with("_Cellar")
}

/// The one to bring of these, each with its name and how far off it is: not from the cellar if there is another, nor one that lies
/// here already; of the rest the nearest.
fn choose<'a, T>(all: impl Iterator<Item = (&'a str, f32, T)>) -> Option<T> {
    all.map(|(name, far, thing)| ((below(name), far < HERE), far, thing)).min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|c| c.2)
}

/// Tell the console what there is here to bring.
fn take_stock(things: Query<&Name, With<Loose>>, mut ui: MessageWriter<ToUi>) {
    let names = KINDS.iter().map(|(kind, _)| *kind).filter(|kind| things.iter().any(|n| is_a(n, kind))).collect();
    ui.write(ToUi::Things { names });
}

pub(super) type Free = (Without<Burning>, Without<Cargo>);

/// Avian keeps its own account of where a body is, and it may overrule the
/// `Transform`: change both. Done as a command, since looking for room reads
/// the positions of everything.
pub(super) fn put(commands: &mut Commands, body: Entity, to: Transform, vel: Vec3) {
    commands
        .entity(body)
        .insert((to, Position(to.translation), Rotation(to.rotation), LinearVelocity(vel), AngularVelocity::ZERO, SleepTimer(0.0)))
        .remove::<Sleeping>();
}

fn bring(
    mut commands: Commands,
    mut orders: ResMut<Orders>,
    hands: Res<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    player: Single<Entity, With<Player>>,
    space: SpatialQuery,
    mut things: Query<(Entity, &Name, &mut Loose, &Transform), Free>,
    mut ui: MessageWriter<ToUi>,
) {
    // One to a tick, so that each finds the last already in its place.
    let Some(Order::Bring(what)) = orders.0.first() else { return };
    let what = what.clone();
    orders.0.remove(0);
    let eye = camera.translation;
    let far = |t: &Transform| t.translation.distance(eye);
    let chosen = choose(things.iter().filter(|(e, name, ..)| is_a(name, &what) && hands.0 != Some(*e)).map(|(e, name, _, t)| (name.as_str(), far(t), e)));
    let Some(chosen) = chosen else {
        ui.write(ToUi::Answer { text: format!("There is no {what} free to bring."), ok: false });
        return;
    };
    let Ok((_, _, mut thing, now)) = things.get_mut(chosen) else { return };
    thing.taken();

    // In front, short of any wall, and above whatever is there already. No room
    // there without it landing on their head? Then to one side, or behind.
    let half = thing.half();
    let ahead = camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let solid = SpatialQueryFilter::default().with_excluded_entities([chosen]);
    // The eye is inside the player's own body, which is no wall.
    let walls = SpatialQueryFilter::default().with_excluded_entities([chosen, *player]);
    let blocked = |way: Vec3| {
        let far = way.length();
        Dir3::new(way).ok().and_then(|d| space.cast_ray(eye, d, far, true, &walls)).map(|h| h.distance)
    };
    let room = half.with_y(0.0).length() + 0.1;
    let want = 2.2 + room;
    let shape = Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0);
    let turn = thing.home.rotation;
    let spot = [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, 2.6, -2.6, 3.1].into_iter().find_map(|aside: f32| {
        let way = Quat::from_rotation_y(aside) * ahead;
        let clear = blocked(way * (want + room)).map_or(want, |d| d - room);
        if clear < room + BODY_RADIUS + 0.1 {
            return None;
        }
        (0..12)
            .map(|i| way * clear + Vec3::Y * (0.35 * i as f32 - 0.3))
            .find(|off| space.shape_intersections(&shape, eye + *off, turn, &solid).is_empty() && blocked(*off).is_none())
            .map(|off| eye + off)
    });
    let a = if what.starts_with('a') { "an" } else { "a" };
    let Some(spot) = spot else {
        ui.write(ToUi::Answer { text: format!("There is no room for {a} {what} here."), ok: false });
        return;
    };
    // It starts out falling, or a thing that had lain still for long would
    // doze off again in mid-air.
    put(&mut commands, chosen, Transform { translation: spot - turn * thing.middle(), rotation: turn, scale: now.scale }, Vec3::NEG_Y);
    ui.write(ToUi::Answer { text: format!("Here is {a} {what}."), ok: true });
}

fn tidy(
    mut commands: Commands,
    mut orders: ResMut<Orders>,
    hands: Res<Hands>,
    aboard: Res<Aboard>,
    mut boats: Query<(Entity, &mut Boat)>,
    mut things: Query<(Entity, &Loose, &Transform, Option<&mut Burning>, Has<Cargo>)>,
    mut ui: MessageWriter<ToUi>,
) {
    let Some(Order::Tidy) = orders.0.first() else { return };
    orders.0.remove(0);
    let mut moved = 0;
    for (entity, mut boat) in &mut boats {
        // Not from under whoever is rowing it.
        if aboard.0 != Some(entity) && boat.go_home() {
            moved += 1;
        }
    }
    for (entity, thing, now, burning, cargo) in &mut things {
        let home = thing.home;
        let there = thing.at_home(now);
        if hands.0 == Some(entity) || (there && burning.is_none() && !cargo) {
            continue;
        }
        if let Some(mut burning) = burning {
            burning.undo(&mut commands, entity);
        }
        if cargo {
            commands.entity(entity).remove::<Cargo>().insert(RigidBody::Dynamic);
        }
        put(&mut commands, entity, home, Vec3::ZERO);
        moved += 1;
    }
    let text = match moved {
        0 => "Everything is where it belongs.".to_string(),
        1 => "Put one thing back.".to_string(),
        n => format!("Put {n} things back."),
    };
    ui.write(ToUi::Answer { text, ok: true });
}

#[cfg(test)]
mod tests {
    use super::{HERE, choose, is_a};

    /// Nearer or not, the cellar's own come last (next45: the tent's walk asked for a crate and got one of those).
    #[test]
    fn nobody_empties_the_cellar_by_asking_for_a_crate() {
        let (near, far) = (HERE + 5.0, HERE + 90.0);
        assert_eq!(choose([("Prop_crate1_0_Cellar", near, 1), ("Prop_crate2_10", far, 2), ("Prop_crate2_1", far + 1.0, 3)].into_iter()), Some(2));
        assert_eq!(choose([("Prop_crate1_0_Cellar", near, 1), ("Prop_crate2_10", HERE * 0.5, 2)].into_iter()), Some(2));
        assert_eq!(choose([("Prop_crate2_1", HERE * 0.5, 1), ("Prop_crate2_10", far, 2)].into_iter()), Some(2));
        assert_eq!(choose([("Prop_crate1_0_Cellar", near, 1)].into_iter()), Some(1));
    }

    #[test]
    fn things_go_by_plain_names() {
        assert!(is_a("Dock_Barrel_1", "barrel") && is_a("Prop_crate2_1", "crate") && is_a("stick_4_519", "stick"));
        assert!(is_a("Prop_amber_4", "float") && is_a("Prop_amber_4", "amber float") && !is_a("Prop_blue_5", "amber float"));
        assert!(!is_a("Prop_crate2_1", "float") && !is_a("Dock_Barrel_1", ""));
    }
}
