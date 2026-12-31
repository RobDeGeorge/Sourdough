//! A gust of wind from the hand of whoever reads it in the spell book (`spells.rs`): nothing flies, what stands before one is
//! flung away, a robot staggers, water sprays, and aimed at the ground close by it throws oneself up.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::ecs::system::SystemParamValidationError;
use bevy::prelude::*;

use super::layers::Layer;
use super::shots::{self, FALLS, Faces, glow_paint};
use super::water::Sea;
use super::{Dust, Splash, Spray, Struck, pseudo_rand};
use crate::area::InArea;
use crate::feel::Feel;
use crate::messages::ToUi;
use crate::player::{Player, PlayerCamera};
use crate::player::motion::{Motion, met_by_blows};
use crate::state::AppState;

/// So far it reaches, in metres, and so wide it is: the cosine of half its angle. Closer than `CLOSE` it catches everything.
const REACH: f32 = 6.0;
const WIDE: f32 = 0.80;
const CLOSE: f32 = 1.0;
/// Kilograms it flings at full speed; what is heavier goes slower.
const LIGHT: f32 = 45.0;
/// How high it throws oneself, in metres, from ground no further off than this.
const HIGH: f32 = 3.0;
const GROUND: f32 = 3.0;

/// From here, that way, so many times as strong as a click.
#[derive(Message, Clone, Copy)]
pub struct Gust {
    pub at: Vec3,
    pub way: Dir3,
    pub much: f32,
}

/// The wind pushes what stands on its own feet and is not flung: a robot's part, so hard, 0 to 2.
#[derive(Message, Clone, Copy)]
pub struct Shoved {
    pub body: Entity,
    pub push: Vec3,
}

/// What the wind is drawn with: long pale streaks and a few leaves for the blow, and the whirl of threads that waits in the hand.
#[derive(Resource)]
pub struct Air {
    sheet: Handle<Mesh>,
    streaks: Handle<StandardMaterial>,
    pub whirl: (Handle<Mesh>, Handle<StandardMaterial>),
    pub leaves: (Handle<Mesh>, Handle<StandardMaterial>),
}

fn sheets(points: Vec<Vec3>, uvs: Vec<[f32; 2]>) -> Mesh {
    let normals = points.chunks(3).flat_map(|p| [(p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y); 3]).collect::<Vec<_>>();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// Four threads that wind upwards about Y and widen, a hand high: bands so thin that they are lines.
fn whirl() -> Mesh {
    const STEPS: u32 = 28;
    let (mut points, mut uvs) = (vec![], vec![]);
    for thread in 0..4 {
        let own = pseudo_rand(thread * 31 + 3);
        let at = |i: u32| {
            let k = i as f32 / STEPS as f32;
            let turn = (thread as f32 / 4.0 + k * (1.1 + 0.5 * own)) * std::f32::consts::TAU;
            let out = 0.010 + (0.040 + 0.014 * own) * k.powf(0.8);
            (Vec3::new(turn.cos() * out, -0.060 + 0.125 * k, turn.sin() * out), k)
        };
        for i in 0..STEPS {
            let ((a, ka), (b, kb)) = (at(i), at(i + 1));
            // They come to a point at both ends.
            let [low, up] = [ka, kb].map(|k| Vec3::Y * 0.0048 * (4.0 * k * (1.0 - k)).max(0.0).powf(0.7));
            // The paint is brightest in its middle and nothing at its rim: across the band and along the thread.
            for (p, uv) in [(a - low, [ka, 0.0]), (b - up, [kb, 0.0]), (b + up, [kb, 1.0]), (a - low, [ka, 0.0]), (b + up, [kb, 1.0]), (a + low, [ka, 1.0])] {
                points.push(p);
                uvs.push(uv);
            }
        }
    }
    sheets(points, uvs)
}

/// Five small leaves caught in it, each folded along its middle.
fn leaves() -> Mesh {
    let mut points = vec![];
    for k in 0..5 {
        let r = |i: u32| pseudo_rand(k * 53 + i + 11);
        let turn = (k as f32 + 0.6 * r(0)) / 5.0 * std::f32::consts::TAU;
        let stands = Transform::from_xyz(turn.cos() * (0.030 + 0.028 * r(1)), -0.035 + 0.085 * r(2), turn.sin() * (0.030 + 0.028 * r(1)))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, r(3) * 6.0, r(4) * 2.0 - 1.0, r(5) * 6.0));
        let [stalk, tip, left, right] = [Vec3::new(0.0, -0.009, 0.0), Vec3::new(0.0, 0.011, 0.0), Vec3::new(-0.0045, 0.0, 0.002), Vec3::new(0.0045, 0.0, 0.002)].map(|p| stands.transform_point(p));
        points.extend([stalk, tip, left, stalk, right, tip]);
    }
    let uvs = vec![[0.5, 0.5]; points.len()];
    sheets(points, uvs)
}

/// A streak of it: from where, which way, seconds since it left, and which one of how many.
#[derive(Component)]
struct Streak {
    from: Vec3,
    way: Dir3,
    t: f32,
    nth: u32,
    much: f32,
}

/// How many there are to a gust, how long each is under way, and how far it gets.
const STREAKS: u32 = 7;
const LASTS: f32 = 0.42;

impl Streak {
    /// They wind about the way the gust goes and spread with it; thin at both ends of their time.
    fn now(&self) -> (Vec3, Quat, Vec3) {
        let r = |k: u32| pseudo_rand(self.nth * 131 + k);
        let k = ((self.t - 0.05 * r(0)) / LASTS).clamp(0.0, 1.0);
        let turn = (self.nth as f32 / STREAKS as f32 + k * 0.45) * std::f32::consts::TAU;
        let far = 0.3 + (REACH * 0.85 * (1.0 - (1.0 - k).powi(2))) * (0.75 + 0.25 * r(1));
        let out = (0.05 + 0.13 * far) * (0.5 + 0.7 * r(2));
        let side = self.way.any_orthonormal_vector();
        let at = self.from + *self.way * far + (side * turn.cos() + self.way.cross(side) * turn.sin()) * out;
        let thin = (k * std::f32::consts::PI).sin();
        (at, Quat::from_rotation_arc(Vec3::Y, *self.way), Vec3::new((0.05 + 0.02 * far) * thin, 0.7 + 0.9 * thin, 1.0) * self.much.sqrt())
    }
}

/// `face` turns each sheet to the eye, about the way its parent points.
fn stream(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Streak, &mut Transform, &Children), Without<Faces>>, mut sheets: Query<&mut Transform, With<Faces>>) {
    for (one, mut streak, mut at, sheet) in &mut all {
        streak.t += time.delta_secs();
        if streak.t > LASTS + 0.05 {
            commands.entity(one).despawn();
            continue;
        }
        let size;
        (at.translation, at.rotation, size) = streak.now();
        for each in sheet {
            if let Ok(mut each) = sheets.get_mut(*each) {
                each.scale = size;
            }
        }
    }
}

pub struct GustsPlugin;

impl Plugin for GustsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Gust>().add_message::<Shoved>().add_systems(Update, (blow, stream).chain().in_set(crate::state::Playing));
        app.add_systems(OnEnter(AppState::Building), |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>| {
            let streaks = images.add(super::spells::drawn(shots::tongues));
            let paint = StandardMaterial { emissive_texture: Some(streaks), ..glow_paint(&mut images, LinearRgba::rgb(0.75, 1.0, 0.88), 1_800.0) };
            let threads = glow_paint(&mut images, LinearRgba::rgb(0.62, 1.0, 0.80), 6_000.0);
            // A little light of their own: in the hand they are never quite dark.
            let leaf = StandardMaterial { base_color: Color::linear_rgb(0.16, 0.20, 0.05), emissive: LinearRgba::rgb(0.030, 0.042, 0.012), emissive_exposure_weight: 0.0, perceptual_roughness: 0.8, cull_mode: None, double_sided: true, ..default() };
            commands.insert_resource(Air {
                sheet: meshes.add(Rectangle::new(1.0, 1.0)),
                streaks: paints.add(paint),
                whirl: (meshes.add(whirl()), paints.add(threads)),
                leaves: (meshes.add(leaves()), paints.add(leaf)),
            });
        });
    }
}

/// How much of it reaches something that is so far from the hand: 0 beside it or beyond it.
fn part(off: Vec3, way: Vec3) -> f32 {
    let far = off.length();
    if far > REACH || far > CLOSE && off.dot(way) < WIDE * far { 0.0 } else { 1.0 - (far / REACH).powi(2) }
}

/// Metres a second up, for somebody who blows at the ground.
fn lifts(way: Vec3, ground: Option<f32>, much: f32) -> f32 {
    if way.y > -0.6 || ground.is_none_or(|far| far > GROUND) { 0.0 } else { (2.0 * FALLS * HIGH * much).sqrt() }
}

#[allow(clippy::type_complexity)]
fn blow(
    mut commands: Commands,
    mut gusts: MessageReader<Gust>,
    (feel, air): (Res<Feel>, Option<Res<Air>>),
    (space, sea): (SpatialQuery, Result<Sea, SystemParamValidationError>),
    bodies: Query<&ColliderOf>,
    player: Single<(Entity, &mut Motion), With<Player>>,
    mut things: Query<(Entity, &RigidBody, &GlobalTransform, &ComputedMass, &mut LinearVelocity, &mut AngularVelocity), Without<RigidBodyDisabled>>,
    (mut struck, mut shoved, mut dusts, mut wet, mut sprays): (MessageWriter<Struck>, MessageWriter<Shoved>, MessageWriter<Dust>, MessageWriter<Splash>, MessageWriter<Spray>),
    (ear, mut ui): (Option<Single<&Transform, With<PlayerCamera>>>, MessageWriter<ToUi>),
) {
    let (me, mut motion) = player.into_inner();
    let filter = met_by_blows(me);
    for gust in gusts.read() {
        let (at, way) = (gust.at, *gust.way);
        let fast = feel.get("spells.gust", 9.0) * gust.much;
        let whose = |hit: &RayHitData| bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
        for (one, kind, place, mass, mut speed, mut spin) in &mut things {
            let off = place.translation() - at;
            let much = part(off, way);
            if kind.is_static() || much <= 0.0 {
                continue;
            }
            // Not round a corner.
            let far = off.length();
            if let Ok(there) = Dir3::new(off)
                && space.cast_ray(at, there, far, true, &filter).is_some_and(|h| whose(&h) != one && h.distance < far - 0.6)
            {
                continue;
            }
            if kind.is_kinematic() {
                shoved.write(Shoved { body: one, push: way * much * gust.much });
                continue;
            }
            let goes = fast * much * (LIGHT / mass.value().max(0.1)).min(1.0);
            speed.0 += (off.normalize_or(way) + way).normalize_or(way) * goes + Vec3::Y * 0.35 * goes;
            spin.0 += way.cross(Vec3::Y) * -0.5 * goes;
            commands.entity(one).remove::<Sleeping>();
        }
        let ahead = space.cast_ray(at, gust.way, REACH, true, &filter);
        if let (Some(hit), Some(ear)) = (&ahead, &ear) {
            ui.write(super::hearing::happens(ear, "gust_hits", at + way * hit.distance, 0.5 * gust.much * part(way * hit.distance, way), 14.0));
        }
        if let Some(hit) = &ahead {
            struck.write(Struck { body: whose(hit), at: at + way * hit.distance, push: way * 1.1 * part(way * hit.distance, way) * gust.much });
        }
        let up = lifts(way, ahead.map(|h| h.distance), gust.much);
        if up > 0.0 {
            motion.vel.y = motion.vel.y.max(0.0).max(up);
            motion.vel -= way.with_y(0.0) * 4.0;
            motion.ground = None;
        }
        let far = ahead.map_or(REACH, |h| h.distance);
        for (nth, air) in (0..STREAKS).filter_map(|n| Some((n, air.as_ref()?))) {
            let streak = Streak { from: at, way: gust.way, t: 0.0, nth, much: gust.much };
            let (from, turned, size) = streak.now();
            let stands = Transform::from_translation(from).with_rotation(turned);
            // With its place in the world at once: `face` asks for it before the next picture.
            commands.spawn(((InArea, Layer::Things), Name::new("Gust"), streak, stands, GlobalTransform::from(stands), Visibility::default())).with_children(|on| {
                on.spawn((Faces::Along, Mesh3d(air.sheet.clone()), MeshMaterial3d(air.streaks.clone()), Transform::from_scale(size), NotShadowCaster));
                // Some carry leaves, flung wide.
                if nth % 3 == 0 {
                    let turned = Quat::from_rotation_y(nth as f32) * Quat::from_rotation_x(nth as f32 * 1.7);
                    on.spawn((Mesh3d(air.leaves.0.clone()), MeshMaterial3d(air.leaves.1.clone()), Transform::from_rotation(turned).with_scale(Vec3::splat(3.0)), NotShadowCaster));
                }
            });
        }
        // And what it lifts from where it strikes.
        dusts.write(Dust { at: at + way * (far - 0.2).max(0.5), push: way * fast * 0.35 + Vec3::Y * 0.6, wide: 0.9, puffs: if ahead.is_some() { 2 } else { 0 } });
        // Where it meets water before anything else.
        if way.y < -0.1
            && let Some(top) = sea.as_ref().ok().and_then(|sea| sea.surface(at + way * REACH))
            && (0.0..far).contains(&((at.y - top) / -way.y))
        {
            let there = at + way * ((at.y - top) / -way.y);
            wet.write(Splash { at: there, strength: 0.8 * gust.much });
            sprays.write(Spray { at: there + Vec3::Y * 0.05, push: way.with_y(0.0) * 3.0 + Vec3::Y * 2.2, drops: 44, wide: 0.9, mist: 0.12 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_what_is_before_the_hand_and_less_the_further_off() {
        let way = Vec3::X;
        assert_eq!((part(Vec3::X * -2.0, way), part(Vec3::Z * 3.0, way), part(Vec3::X * 7.0, way)), (0.0, 0.0, 0.0));
        assert!(part(Vec3::X, way) > part(Vec3::new(4.0, 0.0, 1.0), way) && part(Vec3::new(4.0, 0.0, 1.0), way) > 0.3);
        assert!(part(Vec3::Z * 0.5, way) > 0.9, "what is at one's feet goes too");
    }

    #[test]
    fn it_throws_one_up_only_from_the_ground() {
        let down = Vec3::new(0.3, -1.0, 0.0).normalize();
        let up = lifts(down, Some(1.7), 1.0);
        assert!((up * up / (2.0 * FALLS) - HIGH).abs() < 0.01, "{up}");
        assert_eq!((lifts(down, None, 1.0), lifts(down, Some(5.0), 1.0), lifts(Vec3::X, Some(1.0), 1.0)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_whirl_in_the_hand_is_a_hand_high() {
        for mesh in [whirl(), leaves()] {
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|v| v.as_float3()).unwrap();
            assert!(points.len() % 3 == 0 && points.iter().all(|p| Vec3::from(*p).is_finite() && p[0].hypot(p[2]) < 0.075 && p[1].abs() < 0.075));
        }
    }

    #[test]
    fn its_streaks_run_ahead_and_end_thin() {
        let at = |nth: u32, t: f32| Streak { from: Vec3::ZERO, way: Dir3::X, t, nth, much: 1.0 }.now();
        for nth in 0..STREAKS {
            assert!(at(nth, 0.1).0.x < at(nth, 0.3).0.x && at(nth, 0.3).0.x < REACH);
            assert!(at(nth, 0.2).2.x > 0.04 && at(nth, LASTS + 0.05).2.x < 1e-3);
        }
    }

    #[test]
    fn it_is_not_in_its_own_way() {
        _ = IntoSystem::into_system(stream).initialize(&mut World::new());
        _ = IntoSystem::into_system(blow).initialize(&mut World::new());
    }
}
