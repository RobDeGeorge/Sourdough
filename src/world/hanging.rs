//! Things that hang: lanterns on hooks. Each is a pendulum in the wind, and
//! its flame and its light swing with it. Tagged `hang` in Blender, with the
//! object's origin at the hook.

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::wind::wind_at;
use crate::area::CurrentArea;
use crate::player::PlayerCamera;
use crate::state::AppState;

/// A flame or a light that belongs to the lamp at this place.
#[derive(Component)]
pub struct OfLamp(pub Vec3);

#[derive(Component)]
struct Hanging {
    home: Transform,
    /// How far the bottom has swung out, in metres, and how fast.
    out: Vec2,
    speed: Vec2,
}

/// Hook to the middle of the weight.
const LONG: f32 = 0.45;
/// Someone this close, sideways, bumps it.
const BUMP: f32 = 0.42;

pub struct HangingPlugin;

impl Plugin for HangingPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(hang_up).add_systems(Update, swing.run_if(in_state(AppState::Playing)));
    }
}

fn hang_up(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    area: Res<CurrentArea>,
    children: Query<&Children>,
    named: Query<(&Name, &Transform)>,
) {
    for thing in children.iter_descendants(ready.entity) {
        let Ok((name, at)) = named.get(thing) else { continue };
        if area.layout.hangs.iter().any(|h| h == name.as_str()) {
            commands.entity(thing).insert(Hanging { home: *at, out: Vec2::ZERO, speed: Vec2::ZERO });
        }
    }
}

fn swing(
    time: Res<Time>,
    eye: Query<&Transform, (With<PlayerCamera>, Without<Hanging>, Without<OfLamp>)>,
    mut hung: Query<(&mut Hanging, &mut Transform), Without<OfLamp>>,
    mut lit: Query<(&OfLamp, &mut Transform), Without<Hanging>>,
) {
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs().min(0.03));
    let eye = eye.single().ok().map(|e| e.translation);
    for (mut thing, mut at) in &mut hung {
        let thing = &mut *thing;
        let hook = thing.home.translation;
        let weight = hook - Vec3::Y * LONG;
        let mut push = wind_at(weight, t).xz() * 1.1;
        if let Some(eye) = eye {
            let away = weight.xz() + thing.out - eye.xz();
            let head = eye.y + 0.15;
            if away.length() < BUMP && head > weight.y - 0.25 && head < hook.y + 0.4 {
                push += away.normalize_or(Vec2::X) * (BUMP - away.length()) * 60.0;
            }
        }
        thing.speed += (push - thing.out * (9.8 / LONG) - thing.speed * 0.55) * dt;
        thing.out = (thing.out + thing.speed * dt).clamp_length_max(LONG * 0.8);

        let down = Vec3::new(thing.out.x, -LONG, thing.out.y).normalize();
        let tilt = Quat::from_rotation_arc(Vec3::NEG_Y, down);
        at.rotation = tilt * thing.home.rotation;
        for (lamp, mut place) in &mut lit {
            let hangs = lamp.0 - hook;
            if hangs.xz().length() < 0.1 && hangs.y < 0.0 && hangs.y > -0.8 {
                place.translation = hook + tilt * hangs;
            }
        }
    }
}
