//! The old fisherman who sits on the deck of his boat (`fishing_boat.rs`) and mends a net. `assets/things/fisherman.glb`:
//! body, net, head and shut eyelids, the last two with their origin in the neck, and plainer twins called `_Far`. He
//! breathes, blinks, and bends over his work; now and then he looks at the sea, and up at whoever comes near.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::lights::FIRELIT;
use super::painted::Painted;
use super::{pseudo_rand, yard};
use crate::area::CurrentArea;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/fisherman.glb";
/// Between his boots' heels and his box, on her deck; he looks aft, at the heap of net.
const SITS: Vec3 = Vec3::new(0.27, 0.795, 1.95);
/// Metres from which his plainer twin is drawn, and from which nothing is.
const PLAIN: f32 = 9.0;
const GONE: f32 = 260.0;
/// How near one has to be to be looked at, and how far away he goes back to work.
const NOTICE: f32 = 6.0;
const FORGET: f32 = 8.0;
/// How far his head goes round, up from the work, and down.
const TURN: f32 = 1.15;
const UP: f32 = 0.62;
const DOWN: f32 = 0.10;

pub struct FishermanPlugin;

impl Plugin for FishermanPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, (sit_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)), live.run_if(in_state(AppState::Playing))));
    }
}

/// Whoever has a deck he may sit on.
#[derive(Component)]
pub struct HisBoat;

#[derive(Resource)]
struct Coming(Handle<Gltf>);

#[derive(Component)]
struct Fisherman {
    body: Entity,
    head: Entity,
    lids: Entity,
    neck: Vec3,
    look: Vec2,
    watching: bool,
    next_blink: f32,
    seed: u32,
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("fishing_boat") && switches.on("fisherman") {
        commands.insert_resource(Coming(assets.load(MODEL)));
    }
}

fn sit_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    boat: Query<Entity, With<HisBoat>>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    looks: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Ok(boat) = boat.single() else { return };
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let whole = Transform::from_translation(SITS).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
    let him = commands.spawn((Name::new("Fisherman"), Switch::new("fisherman"), whole, Visibility::default(), ChildOf(boat))).id();
    // One bumps into him and his box, not into the net.
    commands.spawn((Name::new("Solid_Fisherman"), Collider::cuboid(0.46, 1.22, 0.62), Transform::from_xyz(0.0, 0.61, -0.12), ChildOf(him)));
    let mut group = |name: &str, at: Transform| commands.spawn((Name::new(name.to_string()), at, Visibility::default(), ChildOf(him))).id();
    let named = |name: &str| gltf.named_nodes.get(name).and_then(|n| nodes.get(n));
    let Some(neck) = named("Fisher_Head").map(|n| n.transform.translation) else {
        warn!("{MODEL}: he has no head");
        return;
    };
    let (body, head, lids) = (group("Fisher_Body", Transform::IDENTITY), group("Fisher_Neck", Transform::from_translation(neck)), group("Fisher_Eyelids", Transform::from_translation(neck)));
    commands.entity(lids).insert(Visibility::Hidden);
    for (name, on) in [("Fisher_Keeper", body), ("Fisher_Net", him), ("Fisher_Head", head), ("Fisher_Lids", lids)] {
        for (name, near) in [(name.to_string(), true), (format!("{name}_Far"), false)] {
            let Some(node) = named(&name) else { continue };
            let seen = if near { VisibilityRange::abrupt(0.0, PLAIN) } else { VisibilityRange::abrupt(PLAIN, GONE) };
            for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                let mut piece = commands.spawn((Name::new(name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::IDENTITY, seen.clone(), FIRELIT.with(0), ChildOf(on)));
                // Threads throw no shadow worth its price, and lids lie on the eyes.
                if on == him || on == lids {
                    piece.insert(NotShadowCaster);
                }
            }
        }
    }
    commands.entity(him).insert(Fisherman { body, head, lids, neck, look: Vec2::ZERO, watching: false, next_blink: 2.0, seed: 5 });
    info!("fisherman: he sits on his boat");
}

/// Where he looks when nobody is near: mostly at his hands, now and then at the sea. Aside, and up from the work.
fn idles(t: f32) -> Vec2 {
    let r = |i: u32| pseudo_rand((t / 4.5) as u32 * 11 + i);
    if r(0) < 0.22 { Vec2::new((r(1) - 0.5) * 1.6, 0.36) } else { Vec2::new((r(1) - 0.5) * 0.22, (r(2) - 0.6) * 0.10) }
}

/// Aside and up to whoever's eyes are there, seen from his neck in his own frame: -z is ahead.
fn towards(to: Vec3) -> Vec2 {
    let flat = to.xz().length().max(0.2);
    // The face is modelled bent over the work, by this much.
    Vec2::new((-to.x).atan2(-to.z), (to.y - 0.12).atan2(flat) + 0.30)
}

fn live(
    time: Res<Time>,
    eye: Single<&GlobalTransform, With<PlayerCamera>>,
    mut people: Query<(&mut Fisherman, &GlobalTransform)>,
    mut parts: Query<&mut Transform>,
    mut shown: Query<&mut Visibility>,
) {
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs().min(0.1));
    for (mut one, at) in &mut people {
        let one = &mut *one;
        let to = at.affine().inverse().transform_point3(eye.translation()) - one.neck;
        if to.length() > 40.0 {
            continue;
        }
        let want = towards(to);
        // He does not look over his shoulder.
        one.watching = to.length() < if one.watching { FORGET } else { NOTICE } && want.x.abs() < TURN * 1.6;
        let want = if one.watching { want } else { idles(t) };
        let held = Vec2::new(want.x.clamp(-TURN, TURN), want.y.clamp(-DOWN, UP));
        one.look = one.look.lerp(held, 1.0 - (-if one.watching { 3.2 } else { 1.8 } * dt).exp());
        let breath = (t * 1.2).sin();
        if let Ok(mut body) = parts.get_mut(one.body) {
            body.scale = Vec3::new(1.0 + breath * 0.0025, 1.0 + breath * 0.0018, 1.0 + breath * 0.0050);
        }
        // Small nods as the needle goes in and out.
        let nod = if one.watching { 0.0 } else { (t * 2.1).sin().max(0.0) * 0.018 };
        let facing = Quat::from_euler(EulerRot::YXZ, one.look.x, one.look.y - nod, one.look.x * -0.08);
        for part in [one.head, one.lids] {
            if let Ok(mut p) = parts.get_mut(part) {
                p.translation = one.neck * Vec3::new(1.0, 1.0 + breath * 0.0018, 1.0);
                p.rotation = facing;
            }
        }
        one.next_blink -= dt;
        if one.next_blink < 0.0 {
            one.seed += 1;
            one.next_blink = 2.2 + pseudo_rand(one.seed * 3) * 4.0;
        }
        if let Ok(mut lids) = shown.get_mut(one.lids) {
            lids.set_if_neq(if one.next_blink < 0.13 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_looks_up_at_whoever_stands_before_him() {
        let ahead = towards(Vec3::new(0.0, 0.5, -2.0));
        assert!(ahead.x.abs() < 1e-4 && ahead.y > 0.3, "{ahead}");
        // His left is -x when he looks along -z, and turning left is a positive turn.
        assert!(towards(Vec3::new(-1.0, 0.0, -1.0)).x > 0.7);
    }

    #[test]
    fn he_mostly_works_and_sometimes_looks_at_the_sea() {
        let up = (0..2000).filter(|i| idles(*i as f32 * 4.5).y > 0.3).count();
        assert!((250..700).contains(&up), "{up} of 2000");
    }
}
