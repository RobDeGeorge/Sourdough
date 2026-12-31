//! The great crystal in the hall of the laboratory (note 130): to look at, for now. Its shape is from `blender/crystal.py`, the stone is
//! drawn by `crystal.wesl`. No lamp of the engine burns in it: what it throws on floor, walls and robots is a sum in `air.wesl`,
//! `gem_light`, which has its place too (`GEM`). Switch `crystal`.

use std::sync::atomic::Ordering;

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::lab::{CRYSTAL, Lab};
use super::painted::Painted;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};
use crate::world::layers::Layer;

const FILE: &str = "things/crystal.glb";
/// Where the owner looked when they asked for it, in the hall's own axes.
const STANDS: Vec3 = Vec3::new(-2.05, 0.0, 4.4);
/// From so far it is no longer drawn, nor moved.
const SEEN: f32 = 45.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct StoneMaterial {
    /// x: how bright its depth is; y: how large it is against the great one.
    #[uniform(0)]
    made: Vec4,
    #[uniform(100)]
    air: Air,
}

impl Material for StoneMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/crystal.wesl".into()
    }
}

/// How a part of it moves; `rest` is where it hangs.
#[derive(Component, Clone, Copy)]
struct Floats {
    rest: Transform,
    how: How,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Heart,
    /// About an axis of its own, so fast.
    Ring(f32),
    /// Round the stone and about itself; no two alike.
    Splinter(f32),
}

impl How {
    fn of(name: &str) -> Option<Self> {
        let number = |rest: &str| rest.parse::<f32>().ok();
        match name {
            "Crystal_Heart" => Some(Self::Heart),
            "Crystal_Ring_1" => Some(Self::Ring(0.21)),
            "Crystal_Ring_2" => Some(Self::Ring(-0.34)),
            _ => number(name.strip_prefix("Crystal_Splinter_")?).map(Self::Splinter),
        }
    }
}

impl Floats {
    fn at(&self, t: f32) -> Transform {
        let mut at = self.rest;
        match self.how {
            How::Heart => {
                at.rotation = Quat::from_rotation_y(t * 0.10) * at.rotation;
                at.translation.y += 0.022 * (t * 0.62).sin();
            }
            How::Ring(pace) => {
                // It leans, and the way it leans goes round.
                at.rotation = Quat::from_rotation_y(t * pace * 0.35) * at.rotation * Quat::from_rotation_y(t * pace);
                at.translation.y += 0.012 * (t * 0.62 - 0.6).sin();
            }
            How::Splinter(n) => {
                at.translation = Quat::from_rotation_y(t * (0.030 + 0.004 * (n * 2.7).sin())) * at.translation + Vec3::Y * 0.03 * (t * (0.35 + 0.02 * n) + n * 1.9).sin();
                at.rotation = Quat::from_axis_angle(Vec3::new((n * 1.3).sin(), 1.0, (n * 2.1).cos()).normalize(), t * 0.16 + n) * at.rotation;
            }
        }
        at
    }
}

/// How brightly it glows at a time, and how loudly it hums: `gem_breath` in air.wesl, the same sum.
pub(super) fn breath(t: f32) -> f32 {
    let s = 0.5 + 0.5 * (t * 0.62).sin();
    0.42 + 0.58 * s * s * (3.0 - 2.0 * s)
}

pub struct CrystalPlugin;

impl Plugin for CrystalPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<StoneMaterial>::default())
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| {
                commands.remove_resource::<Coming>();
                CRYSTAL.store(false, Ordering::Relaxed);
            })
            .add_systems(OnEnter(AppState::Building), |mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, switches: Res<Switches>| {
                if area.def.tiles && switches.on("crystal") && switches.on("lab") {
                    commands.insert_resource(Coming(assets.load(FILE)));
                }
            })
            .add_systems(Update, (set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)), hour.run_if(resource_exists::<CurrentArea>), floats.run_if(in_state(AppState::Playing))));
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// Stands in the hall as soon as that and its own file are there.
fn set_up(
    mut commands: Commands,
    (coming, assets): (Res<Coming>, Res<AssetServer>),
    lab: Query<&Transform, With<Lab>>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut painted, looks, mut stones): (ResMut<Assets<Painted>>, Res<Assets<StandardMaterial>>, ResMut<Assets<StoneMaterial>>),
) {
    let Ok(lab) = lab.single() else { return };
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    // The foot one steps on; and what nobody walks through, though the stone hangs in the air.
    let solid = Collider::compound(vec![(Vec3::Y * 0.06, Quat::IDENTITY, Collider::cylinder(0.655, 0.12)), (Vec3::Y * 1.10, Quat::IDENTITY, Collider::cylinder(0.57, 2.20))]);
    let whole = commands.spawn(((InArea, Layer::Things), Name::new("Crystal"), Switch::new("crystal"), *lab * Transform::from_translation(STANDS), Visibility::default(), RigidBody::Static, solid)).id();
    commands.entity(whole).insert(super::hearing::Hum { what: "crystal", at: Vec3::Y * 1.35, reach: 1.2, loud: 1.0 });
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let Some(shape) = node.mesh.as_ref().and_then(|m| shapes.get(m)) else { continue };
        let how = How::of(&node.name);
        let size = if matches!(how, Some(How::Splinter(_))) { 0.16 } else { 1.0 };
        for part in &shape.primitives {
            let Some((kind, paint)) = part.material.as_ref().and_then(|m| Some((gltf.named_materials.iter().find(|(_, its)| *its == m)?.0, paints.get(&m.id())?))) else { continue };
            let mut piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), node.transform, VisibilityRange::abrupt(0.0, SEEN), ChildOf(whole)));
            if &**kind == "Crystal" {
                let made = Vec4::new(if size < 1.0 { 0.8 } else { 1.0 }, size, 0.0, 0.0);
                piece.insert((MeshMaterial3d(stones.add(StoneMaterial { made, air: Air::of(&area) })), NotShadowCaster));
            } else {
                piece.insert(MeshMaterial3d(paint.clone()));
            }
            if let Some(how) = how {
                piece.insert((Floats { rest: node.transform, how }, NotShadowCaster));
            }
        }
    }
    CRYSTAL.store(true, Ordering::Relaxed);
}

/// The haze between it and the eye goes by the hour.
fn hour(area: Res<CurrentArea>, now: Option<Res<Now>>, mut stones: ResMut<Assets<StoneMaterial>>, fresh: Query<(), Added<MeshMaterial3d<StoneMaterial>>>) {
    let Some(now) = now.filter(|n| !stones.is_empty() && (n.is_changed() || !fresh.is_empty())) else { return };
    let air = Air::at(&area, &now);
    for (_, stone) in stones.iter_mut() {
        stone.air.turn_to(&air);
    }
}

fn floats(time: Res<Time>, switches: Res<Switches>, eye: Single<&GlobalTransform, With<PlayerCamera>>, whole: Query<&GlobalTransform, With<Children>>, mut parts: Query<(&Floats, &ChildOf, &mut Transform)>) {
    if !switches.on("crystal") {
        return;
    }
    let t = time.elapsed_secs_wrapped();
    for (floats, whole_is, mut at) in &mut parts {
        if whole.get(whole_is.parent()).is_ok_and(|w| w.translation().distance_squared(eye.translation()) < SEEN * SEEN) {
            *at = floats.at(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::lab::INSIDE;

    /// `GEM` in air.wesl counts from the middle between `INSIDE`, and from the height at which the stone hangs.
    #[test]
    fn its_light_comes_from_where_it_hangs() {
        let gem = STANDS + Vec3::Y * 1.42 - (INSIDE.0 + INSIDE.1) * 0.5;
        let said = include_str!("../../assets/shaders/air.wesl").lines().find_map(|l| l.strip_prefix("const GEM: vec3<f32> = vec3<f32>(")).unwrap();
        let said: Vec<f32> = said.trim_end_matches(");").split(',').map(|n| n.trim().parse().unwrap()).collect();
        assert!((gem - Vec3::from_slice(&said)).length() < 0.02, "{gem} {said:?}");
    }

    #[test]
    fn no_splinter_leaves_its_place_and_nothing_jumps() {
        let rest = Transform::from_xyz(0.5, 1.4, 0.0);
        for how in [How::Heart, How::Ring(0.3), How::Splinter(4.0)] {
            let floats = Floats { rest, how };
            for i in 0..2000 {
                let (a, b) = (floats.at(i as f32 * 0.5), floats.at(i as f32 * 0.5 + 0.01));
                assert!((a.translation.y - 1.4).abs() < 0.05 && (a.translation.xz().length() - 0.5).abs() < 0.01, "{how:?}");
                assert!(a.translation.distance(b.translation) < 0.002 && a.rotation.angle_between(b.rotation) < 0.02, "{how:?}");
            }
        }
    }

    #[test]
    fn its_parts_are_known_by_name() {
        assert_eq!(How::of("Crystal_Splinter_11"), Some(How::Splinter(11.0)));
        assert_eq!(How::of("Crystal_Holder"), None);
    }
}
