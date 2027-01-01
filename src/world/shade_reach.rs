//! Asks only those things about the shadow of sun and moon that could throw one into view.
//!
//! In every picture the engine asks each thing that throws a shadow whether it lies in the light's map, on an island of some
//! thousand things. Nearly all stand where they cannot matter for a long while yet. Those get the engine's own mark for throwing no
//! shadow, and it passes them over. Measured with the question left out altogether: 0.3 ms standing, about 1 ms on foot (1 January).
//!
//! What can matter is exact, and needs no guess about how long shadows get: shadows are shown as far as `CascadeShadowConfig` says.
//! Put a ball round the eye that holds all of that, and let it run towards the light as a tube. What does not touch the tube throws no
//! shadow on anything in it, be it a tower under a sun on the horizon. Some metres of room on top, because the things are
//! looked at in turns; after a jump all of them at once.
//!
//! In `assets/switches.json`: `shade_reach`.

use bevy::camera::primitives::{Aabb, CascadesFrusta};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::{CascadeShadowConfig, NotShadowCaster, SimulationLightSystems};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use super::lights::{FIRELIT, FarShade, LAMPLIT};
use crate::switches::Switches;

/// Marked from here, for the time being: it throws a shadow like any other. Whoever asks whether something throws one asks for this too.
#[derive(Component)]
pub struct Beyond;

/// In so many pictures each thing has had its turn. What moves is looked at in every one: it may be faster than any room allows for.
const TURNS: u32 = 12;
/// Metres of room round the tube. Nearer than the first it throws its shadow, farther than the second no more: so nobody who walks
/// along the line changes a thing in every picture.
const ROOM: [f32; 2] = [20.0, 30.0];
/// Whoever gets farther than this in one round of turns has all things looked at at once: the ship at full speed, a door to elsewhere.
const LEAP: f32 = 6.0;
/// The same for the light, in radians: sun and moon take turns.
const SWING: f32 = 0.005;

pub struct ShadeReachPlugin;

impl Plugin for ShadeReachPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(theirs).add_systems(
            PostUpdate,
            look_round
                .run_if(in_state(crate::state::AppState::Playing))
                .after(SimulationLightSystems::UpdateLightFrusta)
                .before(SimulationLightSystems::CheckLightVisibility),
        );
    }
}

/// An eye, and how far from it the last shadows are.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Ball {
    middle: Vec3,
    wide: f32,
}

/// Whether something this big can throw a shadow into the ball. `up` points to the light.
fn touches(ball: Ball, up: Vec3, middle: Vec3, size: f32, room: f32) -> bool {
    let off = middle - ball.middle;
    let (along, wide) = (off.dot(up), ball.wide + size + room);
    along > -wide && (off - up * along).length_squared() < wide * wide
}

/// What the last round of turns began with.
#[derive(Default)]
struct Round {
    turn: u32,
    balls: Vec<Ball>,
    ups: Vec<Vec3>,
}

impl Round {
    fn leapt(&self, balls: &[Ball], ups: &[Vec3]) -> bool {
        self.balls.len() != balls.len()
            || self.ups.len() != ups.len()
            || self.balls.iter().zip(balls).any(|(was, is)| was.middle.distance(is.middle) + (is.wide - was.wide).max(0.0) > LEAP)
            || self.ups.iter().zip(ups).any(|(was, is)| was.distance(*is) > SWING)
    }
}

/// All whose shadow may be left out. The fires and the lantern in the hand have layers of their own, and their own way of choosing.
type Throws = (With<Mesh3d>, Or<(Without<NotShadowCaster>, With<Beyond>)>, Without<FarShade>, Without<SkinnedMesh>, Without<NoFrustumCulling>);

#[allow(clippy::type_complexity)]
fn look_round(
    mut commands: Commands,
    switches: Option<Res<Switches>>,
    eyes: Query<(&GlobalTransform, &Projection)>,
    lights: Query<(&GlobalTransform, &DirectionalLight, &CascadeShadowConfig, &CascadesFrusta)>,
    things: Query<(Entity, Ref<GlobalTransform>, &Aabb, Option<&RenderLayers>, Has<Beyond>), Throws>,
    marked: Query<Entity, With<Beyond>>,
    mut round: Local<Round>,
) {
    let (mut balls, mut ups) = (vec![], vec![]);
    for (light, _, config, frusta) in lights.iter().filter(|l| l.1.shadow_maps_enabled) {
        ups.push(Vec3::from(light.back()));
        let far = config.bounds.last().copied().unwrap_or(0.0);
        for (at, projection) in frusta.frusta.keys().filter_map(|view| eyes.get(*view).ok()) {
            let wide = projection.get_frustum_corners(-config.minimum_distance, -far).iter().map(|c| c.length()).fold(0.0, f32::max);
            balls.push(Ball { middle: at.translation(), wide });
        }
    }
    // Without a light or an eye there is nothing to go by; switched off, all is as it was.
    if balls.is_empty() || switches.is_some_and(|switches| !switches.on("shade_reach")) {
        for thing in &marked {
            commands.entity(thing).try_remove::<(NotShadowCaster, Beyond)>();
        }
        *round = default();
        return;
    }
    // The eyes come in any order.
    balls.sort_by(|a, b| a.middle.x.total_cmp(&b.middle.x).then(a.middle.z.total_cmp(&b.middle.z)));
    let all = round.leapt(&balls, &ups);
    round.turn = (round.turn + 1) % TURNS;
    for (thing, at, bounds, layers, beyond) in &things {
        if !all && !at.is_changed() && thing.index_u32() % TURNS != round.turn {
            continue;
        }
        let by_fire = layers.is_some_and(|l| l.intersects(&FIRELIT.with(LAMPLIT)));
        let (middle, size) = (at.transform_point(bounds.center.into()), at.radius_vec3a(bounds.half_extents));
        let room = ROOM[beyond as usize ^ 1];
        let matters = by_fire || ups.iter().any(|up| balls.iter().any(|ball| touches(*ball, *up, middle, size, room)));
        if matters && beyond {
            commands.entity(thing).try_remove::<(NotShadowCaster, Beyond)>();
        } else if !matters && !beyond {
            // In this order, for `theirs`.
            commands.entity(thing).try_insert(NotShadowCaster).try_insert(Beyond);
        }
    }
    if all || round.turn == 0 {
        (round.balls, round.ups) = (balls, ups);
    }
}

/// Somebody else says that it throws no shadow, and that stands: here the mark comes before `Beyond`.
fn theirs(marked: On<Insert<NotShadowCaster>>, beyond: Query<(), With<Beyond>>, mut commands: Commands) {
    if beyond.contains(marked.entity) {
        commands.entity(marked.entity).try_remove::<Beyond>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::primitives::Frustum;
    use bevy::math::Vec3A;

    const WIDE: f32 = 45.0;

    #[test]
    fn a_low_sun_throws_far() {
        let ball = Ball { middle: Vec3::ZERO, wide: WIDE };
        let (noon, evening) = (Vec3::new(0.3, 1.0, 0.0).normalize(), Vec3::new(1.0, 0.045, 0.0).normalize());
        // The top of a tower 600 m towards the evening sun, 30 m up.
        let tower = Vec3::new(600.0, 30.0, 0.0);
        assert!(touches(ball, evening, tower, 5.0, 0.0) && !touches(ball, noon, tower, 5.0, 0.0));
        // The same on the side where the light goes to, and far to the side.
        assert!(!touches(ball, evening, -tower, 5.0, 0.0) && !touches(ball, evening, Vec3::new(600.0, 30.0, 90.0), 5.0, 0.0));
        // Whatever a ray towards the light meets on its way out of the ball has to be in the tube.
        for i in 0..400 {
            let turn = |k: f32| (i as f32 * k).sin();
            let from = Vec3::new(turn(1.7), turn(2.9), turn(4.3)).clamp_length_max(1.0) * WIDE;
            let up = Vec3::new(turn(0.7), turn(1.3).abs() + 0.045, turn(3.1)).normalize();
            assert!(touches(ball, up, from + up * (i as f32 * 5.0), 0.0, 0.01), "missed {from} towards {up}");
        }
    }

    #[test]
    fn only_what_may_matter_is_asked() {
        let mut app = App::new();
        app.add_observer(theirs).add_systems(Update, look_round);
        let eye = app.world_mut().spawn((GlobalTransform::default(), Projection::Perspective(PerspectiveProjection::default()))).id();
        let low = |way: Vec3| GlobalTransform::from(Transform::from_translation(way * 70.0).looking_at(Vec3::ZERO, Vec3::Y));
        let mut frusta = CascadesFrusta::default();
        frusta.frusta.insert(eye, vec![Frustum::default()]);
        let config = CascadeShadowConfig { bounds: vec![WIDE], overlap_proportion: 0.2, minimum_distance: 0.1 };
        let sun = app.world_mut().spawn((low(Vec3::new(0.3, 1.0, 0.0)), DirectionalLight { shadow_maps_enabled: true, ..default() }, config, frusta)).id();
        app.world_mut().entity_mut(sun).insert(low(Vec3::new(0.3, 1.0, 0.0)));
        let mut thing = |x: f32| app.world_mut().spawn((Mesh3d::default(), GlobalTransform::from_xyz(x, 10.0, 0.0), Aabb { center: Vec3A::ZERO, half_extents: Vec3A::ONE })).id();
        let (near, tower, behind, glass) = (thing(10.0), thing(400.0), thing(-400.0), thing(420.0));
        let throws = |app: &App, e: Entity| !app.world().entity(e).contains::<NotShadowCaster>();
        app.update();
        assert!(throws(&app, near) && !throws(&app, tower) && !throws(&app, behind));
        // Somebody else's word stays, also when it comes late.
        app.world_mut().entity_mut(glass).insert(NotShadowCaster);
        // Evening: at once, for the light has jumped.
        app.world_mut().entity_mut(sun).insert(low(Vec3::new(1.0, 0.045, 0.0)));
        app.update();
        assert!(throws(&app, near) && throws(&app, tower) && !throws(&app, behind) && !throws(&app, glass));
        // On foot towards the one behind: within a round of turns it has its shadow back, long before it matters.
        for step in 1..=330 {
            app.world_mut().entity_mut(eye).insert(GlobalTransform::from_xyz(-step as f32, 0.0, 0.0));
            app.update();
            let at = Vec3::new(-400.0, 10.0, 0.0);
            let ball = Ball { middle: Vec3::new(-step as f32, 0.0, 0.0), wide: WIDE };
            assert!(throws(&app, behind) || !touches(ball, Vec3::new(1.0, 0.045, 0.0).normalize(), at, 1.0, 0.0), "no shadow at step {step}");
        }
        assert!(throws(&app, behind));
        // Whatever comes flying has its shadow in the same picture, and loses it again as it goes.
        for (x, there) in [(-340.0, true), (300.0, true), (-900.0, false), (-340.0, true)] {
            app.world_mut().entity_mut(behind).insert(GlobalTransform::from_xyz(x, 10.0, 0.0));
            app.update();
            assert_eq!(throws(&app, behind), there, "at {x}");
        }
    }
}
