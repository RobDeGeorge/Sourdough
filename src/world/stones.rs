//! Stones to throw. They fall, bounce and roll as stones do, splash into the
//! sea, and skip off it when thrown flat and fast.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::painted::{Kind, Painted, PaintedLight};
use super::{Splash, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::LOOSE;
use crate::player::{PlayerCamera, PlayerIntent};
use crate::state::AppState;

const THROW_SPEED: f32 = 13.0;
/// The oldest is quietly taken away when there are more than this.
const MOST: usize = 24;

#[derive(Component)]
pub struct Stone {
    thrown: u32,
    under: bool,
}

#[derive(Resource)]
pub struct Pebbles {
    mesh: Handle<Mesh>,
    look: Handle<Painted>,
    thrown: u32,
}

pub struct StonesPlugin;

impl Plugin for StonesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), gather)
            .add_systems(Update, throw.run_if(in_state(AppState::Playing)))
            .add_systems(FixedUpdate, meet_water.run_if(in_state(AppState::Playing)));
    }
}

fn gather(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
) {
    let [r, g, b] = area.def.look.rock;
    commands.insert_resource(Pebbles {
        mesh: meshes.add(Sphere::new(0.05).mesh().ico(2).unwrap()),
        look: painted.add(Painted {
            base: StandardMaterial {
                base_color: Color::linear_rgb(r * 0.7, g * 0.7, b * 0.7),
                perceptual_roughness: 0.8,
                fog_enabled: false,
                ..default()
            },
            extension: PaintedLight::new(&area, Kind::Plain),
        }),
        thrown: 0,
    });
}

pub fn throw(
    mut commands: Commands,
    intent: Res<PlayerIntent>,
    hands: Res<super::loose::Hands>,
    camera: Query<&Transform, With<PlayerCamera>>,
    pebbles: Option<ResMut<Pebbles>>,
    stones: Query<(Entity, &Stone)>,
) {
    if !intent.pebble || hands.0.is_some() {
        return;
    }
    let (Some(mut pebbles), Ok(view)) = (pebbles, camera.single()) else { return };
    pebbles.thrown += 1;
    let r = |i: u32| pseudo_rand(pebbles.thrown * 13 + i);
    let hand = view.translation + view.forward() * 0.55 + view.right() * 0.22 - view.up() * 0.18;
    commands.spawn((
        (InArea, Layer::Rocks),
        Stone { thrown: pebbles.thrown, under: false },
        Mesh3d(pebbles.mesh.clone()),
        MeshMaterial3d(pebbles.look.clone()),
        // Flat, as a good skimming stone is, and no two alike.
        Transform::from_translation(hand).with_scale(Vec3::new(1.0 + r(0) * 0.5, 0.5 + r(1) * 0.3, 0.9 + r(2) * 0.4)),
        RigidBody::Dynamic,
        Collider::sphere(0.05),
        CollisionLayers::new(LOOSE, LayerMask::ALL),
        Friction::new(0.7),
        Restitution::new(0.35),
        LinearVelocity(view.forward() * THROW_SPEED + Vec3::Y * 1.2),
        AngularVelocity(Vec3::Y * 14.0),
        AngularDamping(1.5),
    ));
    if stones.iter().len() >= MOST
        && let Some((oldest, _)) = stones.iter().min_by_key(|(_, s)| s.thrown)
    {
        commands.entity(oldest).despawn();
    }
}

fn meet_water(
    water: super::water::Sea,
    mut stones: Query<(&Transform, &mut Stone, &mut LinearVelocity)>,
    mut splashes: MessageWriter<Splash>,
    time: Res<Time>,
) {
    for (at, mut stone, mut vel) in &mut stones {
        let p = at.translation;
        let Some((_, sea)) = water.here(p) else { continue };
        let below = p.y < sea;
        if below && !stone.under && vel.y < -0.2 {
            let flat = vel.xz().length();
            let strength = (vel.length() * 0.11).min(1.4);
            splashes.write(Splash { at: p.with_y(sea), strength });
            // Fast and shallow: the water throws it back up.
            if flat > 5.0 && -vel.y < flat * 0.42 {
                vel.y = -vel.y * 0.72;
                vel.x *= 0.78;
                vel.z *= 0.78;
                continue;
            }
        }
        stone.under = below;
        if below {
            // Water is thick, and carries some of the weight.
            let hold = (-3.2 * time.delta_secs()).exp();
            vel.0 *= hold;
            vel.y += 3.5 * time.delta_secs();
        }
    }
}
