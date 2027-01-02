//! A small lamp worn on the chest: F with empty hands, or L. It shines the way one looks, is told how
//! far off that is and opens or closes to suit, so that a wall close by is not burnt white and the back
//! of a cave still shows. No shadows: it sits so near the eye that one would hardly see them.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use super::day::Now;
use super::loose::Hands;
use super::ship::Aboard;
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::{Player, PlayerCamera, PlayerIntent};
use crate::player::outside::StepsOut;

/// What it gives where it lands, in lux, straight ahead; and at one's feet. The moons give up to 2700, and beside them
/// it has to show; the ship's lamp gives 1800 standing and 11000 in the air.
const LANDS: f32 = 4500.0;
const FEET: f32 = 750.0;
/// It ends here, in metres; and grows no stronger for what is further off than this.
const REACH: f32 = 26.0;
const FAR: f32 = 11.0;
const NEAR: f32 = 1.6;
/// Radians off the middle: full, and none.
const CONE: [f32; 2] = [0.16, 0.56];
/// From the eye: a little to the right, down on the chest.
const WORN: Vec3 = Vec3::new(0.13, -0.24, -0.05);

/// Off when the game starts.
#[derive(Resource, Default)]
pub struct Worn {
    pub on: bool,
    /// Whoever has found it needs no more telling.
    used: bool,
    /// How far off that is which one looks at, eased.
    away: f32,
    /// Where the eye was.
    was: Vec3,
}

#[derive(Component)]
struct Ahead;

#[derive(Component)]
struct Spill;

pub struct WornLampPlugin;

impl Plugin for WornLampPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Worn>()
            .add_systems(Startup, make)
            .add_systems(Update, (switch, tell).in_set(crate::state::Playing))
            .add_systems(PostUpdate, shine.before(StepsOut).before(TransformSystems::Propagate));
    }
}

fn make(mut commands: Commands) {
    let color = Color::linear_rgb(1.0, 0.78, 0.50);
    commands.spawn((
        Ahead,
        SpotLight { color, intensity: 0.0, range: REACH, inner_angle: CONE[0], outer_angle: CONE[1], shadow_maps_enabled: false, ..default() },
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.spawn((Spill, PointLight { color, intensity: 4.0 * PI * FEET * 1.4 * 1.4, range: 5.0, shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
}

fn switch(intent: Res<PlayerIntent>, aboard: Res<Aboard>, hands: Res<Hands>, mut worn: ResMut<Worn>, mut ui: MessageWriter<ToUi>) {
    // At the ship's controls the same keys are for her lamp: `by_hand` in ship_lights.rs.
    if aboard.seated() {
        return;
    }
    if intent.light || intent.throw && hands.0.is_none() {
        worn.on = !worn.on;
        worn.used = true;
        ui.write(ToUi::Switched { what: "lamp_click", on: worn.on });
    }
}

/// What stands still, but not one's own body: the eye is inside it, and every ray would end there at once.
fn around(body: &Query<Entity, With<Player>>) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(body.iter())
}

/// So strong that it lands as wanted at that distance.
fn strength(away: f32) -> f32 {
    4.0 * PI * LANDS * away.clamp(NEAR, FAR).powi(2)
}

#[allow(clippy::type_complexity)]
fn shine(
    time: Res<Time>,
    mut worn: ResMut<Worn>,
    aboard: Res<Aboard>,
    space: SpatialQuery,
    eye: Option<Single<&Transform, With<PlayerCamera>>>,
    body: Query<Entity, With<Player>>,
    ahead: Single<(&mut Transform, &mut SpotLight, &mut Visibility), (With<Ahead>, Without<PlayerCamera>)>,
    spill: Single<(&mut Transform, &mut Visibility), (With<Spill>, Without<Ahead>, Without<PlayerCamera>)>,
) {
    let (mut at, mut light, mut shown) = ahead.into_inner();
    let (mut low, mut low_shown) = spill.into_inner();
    // It waits while one flies, and is as it was on getting out.
    let on = worn.on && !aboard.seated();
    let see = if on && eye.is_some() { Visibility::Visible } else { Visibility::Hidden };
    let fresh = shown.set_if_neq(see);
    low_shown.set_if_neq(see);
    let Some(eye) = eye.filter(|_| on) else { return };
    let dt = time.delta_secs();
    let hit = space.cast_ray(eye.translation, eye.forward(), REACH, true, &around(&body));
    let away = hit.map_or(REACH, |h| h.distance);
    // Put somewhere else at once, or while the clock stands still for a picture, there is nothing to follow slowly.
    let jumped = worn.was.distance(eye.translation) > 2.0 || dt <= 0.0;
    worn.was = eye.translation;
    let ease = |rate: f32| if fresh || jumped { 1.0 } else { 1.0 - (-dt * rate).exp() };
    worn.away += (away - worn.away) * ease(6.0);
    light.intensity = strength(worn.away);
    // It follows the look a moment late, as a thing one wears does.
    let turn = at.rotation.slerp(eye.rotation, ease(16.0));
    *at = Transform::from_translation(eye.transform_point(WORN)).with_rotation(turn);
    low.translation = eye.translation - Vec3::Y * 0.5 + eye.forward().with_y(0.0) * 0.4;
}

/// Tells the screen while it is dark round whoever has not found the lamp yet.
fn tell(
    time: Res<Time<Real>>,
    worn: Res<Worn>,
    now: Option<Res<Now>>,
    area: Option<Res<CurrentArea>>,
    space: SpatialQuery,
    eye: Single<&Transform, With<PlayerCamera>>,
    body: Query<Entity, With<Player>>,
    mut ui: MessageWriter<ToUi>,
    mut wait: Local<f32>,
    mut said: Local<Option<&'static str>>,
    mut was: Local<bool>,
) {
    // Dusk and daylight at once, the rays that look for a cave twice a second.
    let night = now.is_some_and(|n| n.lamps[0] > 0.6);
    let turned = std::mem::replace(&mut *was, night) != night;
    *wait -= time.delta_secs();
    if *wait > 0.0 && !worn.is_changed() && !turned {
        return;
    }
    *wait = 0.5;
    let house = area.is_some_and(|a| a.room_at(eye.translation).is_some());
    // Rock on every side and overhead: a cave.
    let shut_in = || {
        let solid = around(&body);
        let sides = (0..6).map(|i| (Vec2::from_angle(i as f32 * PI / 3.0) * 0.9).extend(0.7).xzy());
        sides.chain([Vec3::Y]).all(|way| Dir3::new(way).is_ok_and(|way| space.cast_ray(eye.translation, way, 40.0, true, &solid).is_some()))
    };
    let state = (!worn.used && !house && (night || shut_in())).then_some("dark");
    if *said != state {
        *said = state;
        ui.write(ToUi::Worn { state });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_close_by_is_not_burnt_and_the_far_end_shows() {
        let lands = |away: f32| strength(away) / (4.0 * PI * away * away);
        assert!((lands(3.0) - LANDS).abs() < 1.0 && (lands(FAR) - LANDS).abs() < 1.0);
        assert!(lands(0.8) < LANDS * 4.1);
        assert!(lands(20.0) > LANDS * 0.25);
    }
}
