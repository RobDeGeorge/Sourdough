//! What the console asks of the things lying about: bring one here, or put
//! everything back where it began.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::boat::Cargo;
use super::burning::Burning;
use super::loose::{Hands, Loose};
use crate::messages::{ToGame, ToUi};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;

/// Things nearer than this are here already, so the next one is fetched.
const HERE: f32 = 4.5;

pub struct OrdersPlugin;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Orders>()
            .add_systems(OnEnter(AppState::Building), |mut orders: ResMut<Orders>| orders.0.clear())
            .add_systems(Update, listen.run_if(in_state(AppState::Playing)))
            .add_systems(FixedUpdate, (bring, tidy).run_if(in_state(AppState::Playing)));
    }
}

enum Order {
    Bring(String),
    Tidy,
}

/// Bodies are moved on the fixed tick, which not every frame has: orders wait here.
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

/// Is a thing by this name in the scene what the player means by `what`?
fn is_a(name: &str, what: &str) -> bool {
    let name = name.to_lowercase();
    match what {
        "" => false,
        "float" => ["prop_green", "prop_amber", "prop_blue"].iter().any(|n| name.starts_with(n)),
        what => name.contains(what),
    }
}

type Free = (Without<Burning>, Without<Cargo>);

/// Avian keeps its own account of where a body is, and it may overrule the
/// `Transform`: change both. Done as a command, since looking for room reads
/// the positions of everything. It starts out falling, or a thing that had lain
/// still for long would doze off again in mid-air.
fn put(commands: &mut Commands, body: Entity, to: Transform) {
    commands
        .entity(body)
        .insert((to, Position(to.translation), Rotation(to.rotation), LinearVelocity(Vec3::NEG_Y), AngularVelocity::ZERO, SleepTimer(0.0)))
        .remove::<Sleeping>();
}

fn bring(
    mut commands: Commands,
    mut orders: ResMut<Orders>,
    hands: Res<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    player: Single<Entity, With<Player>>,
    space: SpatialQuery,
    things: Query<(Entity, &Name, &Loose, &Transform), Free>,
    mut ui: MessageWriter<ToUi>,
) {
    // One to a tick, so that each finds the last already in its place.
    let Some(at) = orders.0.iter().position(|o| matches!(o, Order::Bring(_))) else { return };
    let Order::Bring(what) = orders.0.remove(at) else { return };
    let eye = camera.translation;
    let far = |t: &Transform| t.translation.distance(eye);
    let chosen = things
        .iter()
        .filter(|(e, name, ..)| is_a(name, &what) && hands.0 != Some(*e))
        .map(|(e, _, _, t)| (far(t) < HERE, far(t), e))
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let Some((_, _, chosen)) = chosen else {
        ui.write(ToUi::Answer { text: format!("There is no {what} free to bring."), ok: false });
        return;
    };
    let Ok((_, _, thing, now)) = things.get(chosen) else { return };

    // In front, short of any wall, and above whatever is there already.
    let half = thing.half();
    let ahead = camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let solid = SpatialQueryFilter::default().with_excluded_entities([chosen]);
    // The eye is inside the player's own body, which is no wall.
    let walls = SpatialQueryFilter::default().with_excluded_entities([chosen, *player]);
    let room = half.with_y(0.0).length() + 0.1;
    let want = 2.2 + room;
    let clear = Dir3::new(ahead).ok().and_then(|d| space.cast_ray(eye, d, want + room, true, &walls)).map_or(want, |h| (h.distance - room).max(0.0));
    let shape = Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0);
    let turn = thing.home.rotation;
    let spot = (0..12)
        .map(|i| eye + ahead * clear + Vec3::Y * (0.35 * i as f32 - 0.3))
        .find(|p| space.shape_intersections(&shape, *p, turn, &solid).is_empty())
        .unwrap_or(eye + ahead * clear + Vec3::Y * 2.0);
    put(&mut commands, chosen, Transform { translation: spot - turn * thing.middle(), rotation: turn, scale: now.scale });
    ui.write(ToUi::Answer { text: format!("Here is a {what}."), ok: true });
}

fn tidy(
    mut commands: Commands,
    mut orders: ResMut<Orders>,
    hands: Res<Hands>,
    things: Query<(Entity, &Loose, &Transform), Free>,
    mut ui: MessageWriter<ToUi>,
) {
    let before = orders.0.len();
    orders.0.retain(|o| !matches!(o, Order::Tidy));
    if orders.0.len() == before {
        return;
    }
    let mut moved = 0;
    for (entity, thing, now) in &things {
        if hands.0 == Some(entity) || now.translation.distance(thing.home.translation) < 0.25 {
            continue;
        }
        put(&mut commands, entity, thing.home);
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
    use super::is_a;

    #[test]
    fn things_go_by_plain_names() {
        assert!(is_a("Dock_Barrel_1", "barrel") && is_a("Prop_crate2_1", "crate") && is_a("stick_4_519", "stick"));
        assert!(is_a("Prop_amber_4", "float") && is_a("Prop_amber_4", "amber"));
        assert!(!is_a("Prop_crate2_1", "float") && !is_a("Dock_Barrel_1", ""));
    }
}
