//! The cave in the hill (note 41). The land leaves a hole for it (`hole` in its plan), and this
//! sets the rock down behind it: walls, roof and floor, made by blender/cave.py, solid as they are.
//! It wears the ground's own paint, and its corners say how much daylight reaches them.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::brook::{self, BrookMaterial, Ponds, Still};
use super::hearing::heard;
use super::{Splash, collision, glow_worms, pseudo_rand};
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::real_space::Sounded;
use super::seats::Seat;
use super::tiles::{Land, Plan, Raw};
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/cave.glb";
/// The part with the mouth; the others are seen only from inside.
const MOUTH: &str = "Cave_0";
/// The part that comes out behind the waterfall (note 67), with the face of the cliff round it.
const BACK: &str = "Cave_3";
/// Where that is, to the side of the mouth.
const BACK_AT: f32 = 14.5;
/// Metres from the mouth that cover the farthest corner of the cave, and some.
const INSIDE: f32 = 60.0;
const SEEN: f32 = 500.0;
/// The black pool in the last room, written by blender/cave.py, seen from the mouth's sill too.
const POOL: &str = include_str!("../../assets/things/cave_pool.json");
/// What lies in it, from the same file: stones, round stones to step over, and the ashes of an old fire.
const STONES: &str = "Stones";
const COBBLES: &str = "Cobbles";
const ASHES: &str = "Ashes";
/// The flat stone by the fire, seen from the mouth's sill: `SOLID` in blender/cave.py. One looks out from it.
const SEAT: Vec3 = Vec3::new(-1.0, 0.45, -15.4);

pub struct CavePlugin;

impl Plugin for CavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, drip.run_if(in_state(AppState::Playing)))
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

/// Where the cave is, on the whole of it: how far in somebody is says how little of the outside they hear.
#[derive(Component)]
pub(super) struct Hollow {
    /// The middle of the pool, from the middle of the mouth's sill.
    pool: Vec3,
}

impl Hollow {
    /// Whether somebody there can see anything of the inside: in it, or just before one of its two mouths.
    pub(super) fn holds(p: Vec3) -> bool {
        (-INSIDE..4.0).contains(&p.z) && (-25.0..BACK_AT + 4.0).contains(&p.x) && (-6.0..7.0).contains(&p.y)
    }

    /// How much rock is all round somebody there, 0 to 1. In the passage too, up to its way out behind the fall.
    pub(super) fn rock(p: Vec3) -> f32 {
        if !Self::holds(p) || p.y > 5.5 {
            return 0.0;
        }
        ((-p.z - 0.5) / 6.0).min((BACK_AT + 1.0 - p.x) / 4.0).clamp(0.0, 1.0)
    }

    /// 0 outside, 1 from ten metres in. `p` from the middle of the mouth's sill; the hill is towards less z.
    pub(super) fn inside(p: Vec3) -> f32 {
        let deep = ((-p.z - 0.5) / 9.5).clamp(0.0, 1.0);
        // Not on the hill above it, nor beside it.
        let within = p.z > -INSIDE && p.x > -25.0 && (-6.0..5.5).contains(&p.y);
        // Towards the way out behind the fall one hears that again.
        let deep = deep.min(((BACK_AT - p.x) / 9.0).clamp(0.0, 1.0));
        if within { deep * deep * (3.0 - 2.0 * deep) } else { 0.0 }
    }
}

/// Now and then a drop falls from the roof into the black pool, and the rock answers. Never evenly.
fn drip(time: Res<Time>, switches: Res<Switches>, caves: Query<(&Hollow, &Transform)>, ear: Single<&Transform, (With<PlayerCamera>, Without<Hollow>)>, mut due: Local<f32>, mut count: Local<u32>, mut splashes: MessageWriter<Splash>, mut seen: MessageWriter<Sounded>, mut ui: MessageWriter<ToUi>) {
    *due -= time.delta_secs();
    if *due > 0.0 {
        return;
    }
    *count = count.wrapping_add(1);
    let luck = |n: u32| pseudo_rand(count.wrapping_mul(31).wrapping_add(n));
    // Two close together, then nothing for a while.
    *due = if luck(0) < 0.25 { 0.25 + 0.5 * luck(1) } else { 1.8 + 6.5 * luck(1) * luck(1) };
    let Ok((hollow, at)) = caves.single() else { return };
    if Hollow::inside(ear.translation - at.translation) <= 0.0 && !(switches.on("place_sounds") && Hollow::rock(ear.translation - at.translation) > 0.3) {
        return;
    }
    let mut place = at.translation + hollow.pool + Vec3::new(luck(2) - 0.5, 0.0, luck(3) - 0.5) * 3.0;
    // The passage is wet as well, and too far from the pool: there one falls somewhere near.
    let passage = switches.on("place_sounds") && place.distance(ear.translation) > 13.0;
    if passage {
        let (turn, far) = (luck(2) * std::f32::consts::TAU, 1.5 + 5.0 * luck(3));
        place = ear.translation + Vec3::new(turn.cos() * far, -1.5, turn.sin() * far);
    }
    let (gain, way) = heard(&ear, place, 14.0);
    seen.write(Sounded { what: "drip", at: place, loud: 0.45 + 0.55 * luck(4) });
    ui.write(ToUi::Sound { what: "drip", gain: gain * (0.45 + 0.55 * luck(4)), way });
    if !passage && place.distance(ear.translation) < 20.0 {
        splashes.write(Splash { at: place, strength: 0.05 });
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("cave") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

/// The middle of the mouth, on its sill, seen from the hole in the ground: the hill is towards less z.
fn mouth([west, _, east, front]: [f32; 4]) -> Vec2 {
    Vec2::new((west + east) * 0.5, front)
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    (assets, gltfs, shapes): (Res<AssetServer>, Res<Assets<Gltf>>, Res<Assets<GltfMesh>>),
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (area, mut painted): (Res<CurrentArea>, ResMut<Assets<Painted>>),
    (mut waters, mut sheets, mut ponds): (ResMut<Assets<BrookMaterial>>, ResMut<Assets<Mesh>>, ResMut<Ponds>),
    (switches, mut looks): (Res<Switches>, ResMut<Assets<StandardMaterial>>),
) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(hole) = plan.hole else {
        commands.remove_resource::<Coming>();
        return;
    };
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let at = mouth(hole);
    // The landing is level: the height a little before the mouth is that of its sill.
    let (Some(gltf), Some(sill)) = (gltfs.get(&coming.0), land.spot(plan, &raws, at + Vec2::Y * 2.0)) else { return };
    let here = origin.here(IVec2::ZERO) + at;
    let whole = commands.spawn((InArea, Name::new("Cave"), super::rain::Shelter(Vec3::new(-14.0, -6.0, -40.0), Vec3::new(14.0, 4.5, -1.5)), Switch::new("cave"), Transform::from_xyz(here.x, sill.high, here.y), Visibility::default())).id();
    // Their corners say how much light gets there, where the ground's paint would put sand, turf and rock.
    let mut own = |extension| painted.add(Painted { base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() }, extension });
    let (stone, ash) = (own(PaintedLight::wet_stone(&area)), own(PaintedLight::new(&area, Kind::Plain)));
    commands.spawn((Seat { wide: 1.1, reach: 1.5 }, Transform::from_translation(SEAT).with_rotation(Quat::from_rotation_y(PI)), ChildOf(whole)));
    // One swims in it as in the ponds outside, so those have to know where it is, in the axes of the land.
    match serde_json::from_str::<Still>(POOL) {
        Ok(pool) => {
            let sheet = (Mesh3d(sheets.add(brook::dark(&pool))), MeshMaterial3d(waters.add(BrookMaterial::new(&area))), NotShadowCaster);
            commands.spawn((sheet, Transform::from_translation(pool.middle), VisibilityRange::abrupt(0.0, INSIDE), ChildOf(whole)));
            commands.entity(whole).insert(Hollow { pool: pool.middle });
            ponds.set_dark(pool.moved(Vec3::new(at.x, sill.high, at.y)));
        }
        Err(e) => error!("cave_pool.json: {e}"),
    }
    let mut faces = 0;
    for (name, shape) in &gltf.named_meshes {
        for part in shapes.get(shape).into_iter().flat_map(|s| &s.primitives) {
            let Some(mesh) = sheets.get(&part.mesh) else { continue };
            let outside = [MOUTH, BACK].contains(&&**name);
            let out = if outside { SEEN } else { INSIDE };
            let paint = match &**name {
                STONES | COBBLES => &stone,
                ASHES => &ash,
                _ => &land.paint,
            };
            let mut piece = commands.spawn((Name::new(name.to_string()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), VisibilityRange::abrupt(0.0, out), ChildOf(whole)));
            if !outside {
                piece.insert(NotShadowCaster);
            }
            if ![COBBLES, ASHES].contains(&&**name)
                && let Some(shell) = collision::collider(None, mesh)
            {
                piece.insert((RigidBody::Static, shell));
            }
            faces += mesh.indices().map_or(0, |i| i.len() / 3);
        }
    }
    if switches.on("glow_worms") {
        let r = &area.recipes.glow_worms;
        let rock = gltf.named_meshes.iter().filter(|(name, _)| name.starts_with("Cave_")).filter_map(|(_, shape)| shapes.get(shape)).flat_map(|s| &s.primitives);
        let planned = glow_worms::plan(rock.filter_map(|part| sheets.get(&part.mesh)), r);
        glow_worms::hang(&mut commands, whole, planned, &mut sheets, &mut looks, r);
    }
    info!("cave: its mouth is at {:.1} {:.1}, {:.1} m high, {faces} triangles", at.x, at.y, sill.high);
    commands.remove_resource::<Coming>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hill_above_is_not_the_cave() {
        assert_eq!(Hollow::inside(Vec3::new(0.0, 1.7, 2.0)), 0.0);
        assert!(Hollow::inside(Vec3::new(1.0, 1.7, -5.0)) > 0.2 && Hollow::inside(Vec3::new(-5.0, 0.0, -40.0)) == 1.0);
        assert_eq!(Hollow::inside(Vec3::new(0.0, 14.0, -20.0)), 0.0);
        // Nor is the pool under the waterfall, and in the passage behind it one hears it come.
        assert_eq!(Hollow::inside(Vec3::new(18.0, 0.4, -41.0)), 0.0);
        assert!((0.1..0.9).contains(&Hollow::inside(Vec3::new(10.0, 0.4, -42.0))));
    }

    #[test]
    fn the_rock_answers_in_the_passage_and_not_outside() {
        assert!(Hollow::rock(Vec3::new(-5.0, 0.0, -40.0)) == 1.0 && Hollow::rock(Vec3::new(8.0, 0.4, -42.0)) == 1.0);
        for outside in [Vec3::new(0.0, 1.7, 2.0), Vec3::new(18.0, 0.4, -41.0), Vec3::new(0.0, 14.0, -20.0)] {
            assert_eq!(Hollow::rock(outside), 0.0, "{outside}");
        }
    }

    #[test]
    fn the_pool_lies_in_the_last_room() {
        let pool: Still = serde_json::from_str(POOL).unwrap();
        assert!(pool.middle.y < -2.0 && pool.middle.z < -35.0 && pool.middle.z > -46.0, "{:?}", pool.middle);
        let moved = pool.moved(Vec3::new(-16.0, 4.3, 190.0));
        assert!(moved.holds(moved.middle.xz(), 0.0) && !moved.holds(moved.middle.xz() + Vec2::Y * 9.0, 0.0));
    }

    #[test]
    fn the_mouth_is_at_the_front_of_the_hole() {
        assert_eq!(mouth([-17.5, 189.0, -14.5, 190.0]), Vec2::new(-16.0, 190.0));
    }
}
