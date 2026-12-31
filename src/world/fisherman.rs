//! Two people who are busy with something: the old fisherman who sits on the deck of his boat (`fishing_boat.rs`) and
//! mends a net, and the young sailor who stands by the rowing boat on the lagoon's sand and coils its rope.
//! `assets/things/fisherman.glb` and `sailor.glb`: body, what they hold, head and shut eyelids, the last two with their
//! origin in the neck, and plainer twins called `_Far`. They breathe, blink, and bend over their work; now and then they
//! look at the sea, and up at whoever comes near.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::islanders::{Does, Islander};
use super::lights::FIRELIT;
use super::painted::Painted;
use super::origin::Origin;
use super::tiles::{Land, Plan, Raw};
use super::{pseudo_rand, yard};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

/// He sits so high, and his hands are so at the net.
pub(super) const OLD_MAN: Does = Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)]);

/// One of them, and where.
struct Who {
    /// In assets/switches.json; written out as a call, for that is how the test there finds the names in use.
    switch: fn() -> Switch,
    on_now: fn(&Switches) -> bool,
    file: &'static str,
    /// What the nodes in the file are called, before the underscore, and what is held in the hands.
    named: &'static str,
    /// Whose head it is on the character page, and what they do there on the new bones.
    head: &'static str,
    does: Does,
    holds: &'static str,
    /// On the boat's deck, or on the land, x and z; and which way they face.
    at: Stands,
    turn: f32,
    /// What one bumps into: wide, high, deep, and how far behind the middle.
    solid: [f32; 4],
    /// How far the head is modelled bent over the work.
    bent: f32,
}

enum Stands {
    Aboard(Vec3),
    Ashore(Vec2),
}

const PEOPLE: [Who; 2] = [
    // Between his boots' heels and his box; he looks aft, at the heap of net. One bumps into him and his box, not into the net.
    Who {
        switch: || Switch::new("fisherman"),
        on_now: |switches| switches.on("fisherman") && switches.on("fishing_boat"),
        file: "things/fisherman.glb",
        named: "Fisher",
        head: "fisher",
        does: OLD_MAN,
        holds: "Net",
        at: Stands::Aboard(Vec3::new(0.27, 0.795, 1.95)),
        turn: PI,
        solid: [0.46, 1.22, 0.62, -0.12],
        bent: 0.30,
    },
    // By the bow of the boat that set_in.py pulls up there (BEACHED), the lagoon before her.
    Who {
        switch: || Switch::new("sailor"),
        on_now: |switches| switches.on("sailor"),
        file: "things/sailor.glb",
        named: "Sailor",
        head: "sailor",
        does: Does::Holds([Vec3::new(-0.125, 1.010, -0.165), Vec3::new(0.115, 1.130, -0.165)]),
        holds: "Rope",
        at: Stands::Ashore(Vec2::new(176.0, 100.9)),
        turn: PI - 0.36,
        solid: [0.44, 1.70, 0.34, 0.0],
        bent: 0.16,
    },
];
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

/// What one bumps into of whoever sits on the boat, in the boat's own frame.
#[cfg(test)]
pub(super) fn aboard() -> Vec<(Collider, Transform)> {
    PEOPLE
        .iter()
        .filter_map(|who| {
            let Stands::Aboard(at) = who.at else { return None };
            let [wide, high, deep, back] = who.solid;
            let whole = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(who.turn));
            Some((Collider::cuboid(wide, high, deep), whole * Transform::from_xyz(0.0, high / 2.0, back)))
        })
        .collect()
}

pub struct FishermanPlugin;

impl Plugin for FishermanPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, (settle.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)), live.run_if(in_state(AppState::Playing))));
    }
}

/// Whoever has a deck he may sit on.
#[derive(Component)]
pub struct HisBoat;

#[derive(Resource)]
struct Coming(Vec<(usize, Handle<Gltf>)>);

#[derive(Component)]
struct Busy {
    bent: f32,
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
    if area.def.tiles {
        commands.insert_resource(Coming(PEOPLE.iter().enumerate().filter(|(_, who)| (who.on_now)(&switches)).map(|(i, who)| (i, assets.load(who.file))).collect()));
    }
}

fn settle(
    mut commands: Commands,
    mut coming: ResMut<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    boat: Query<Entity, With<HisBoat>>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (looks, switches): (Res<Assets<StandardMaterial>>, Res<Switches>),
    mut painted: ResMut<Assets<Painted>>,
) {
    coming.0.retain(|(i, file)| {
        let who = &PEOPLE[*i];
        if !assets.is_loaded_with_dependencies(file) {
            return true;
        }
        let Some(gltf) = gltfs.get(file) else { return true };
        // The deck, or the ground there, may not have come yet.
        let (place, on) = match who.at {
            Stands::Aboard(at) => match boat.single() {
                Ok(boat) => (at, Some(boat)),
                Err(_) => return true,
            },
            Stands::Ashore(at) => {
                let Some(high) = plans.get(&land.plan).and_then(|plan| land.spot(plan, &raws, at)).map(|s| s.high) else { return true };
                let off = origin.here(IVec2::ZERO);
                (Vec3::new(at.x + off.x, high - 0.012, at.y + off.y), None)
            }
        };
        let paints = yard::paints(who.file, gltf, &assets, &looks, &mut painted, &area);
        let named = |part: &str, far: &str| gltf.named_nodes.get(format!("{}_{part}{far}", who.named).as_str()).and_then(|n| nodes.get(n));
        let Some(neck) = named("Head", "").map(|n| n.transform.translation) else {
            warn!("{}: no head", who.file);
            return false;
        };
        let whole = Transform::from_translation(place).with_rotation(Quat::from_rotation_y(who.turn));
        let one = commands.spawn(((InArea, Layer::People), Name::new(who.named), (who.switch)(), whole, Visibility::default())).id();
        let [wide, high, deep, back] = who.solid;
        let solid = commands.spawn((Name::new(format!("Solid_{}", who.named)), Collider::cuboid(wide, high, deep), Transform::from_xyz(0.0, high / 2.0, back), ChildOf(one))).id();
        match on {
            Some(boat) => commands.entity(one).insert(ChildOf(boat)),
            None => commands.entity(solid).insert(RigidBody::Static),
        };
        let mut group = |name: &str, at: Vec3| commands.spawn((Name::new(format!("{}_{name}", who.named)), Transform::from_translation(at), Visibility::default(), ChildOf(one))).id();
        let (body, head, lids) = (group("Body", Vec3::ZERO), group("Neck", neck), group("Eyelids", neck));
        commands.entity(lids).insert(Visibility::Hidden);
        // On the new bones he has other legs, and a net that lies on them (blender/people/bones/drape.py).
        let holds = if who.holds == "Net" && switches.on("new_bones") { "NetReal" } else { who.holds };
        for (part, on) in [("Keeper", body), (holds, one), ("Head", head), ("Lids", lids)] {
            for (far, seen) in [("", VisibilityRange::abrupt(0.0, PLAIN)), ("_Far", VisibilityRange::abrupt(PLAIN, GONE))] {
                let Some(node) = named(part, far) else { continue };
                for piece in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                    let Some(paint) = piece.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                    let mut drawn = commands.spawn((Name::new(format!("{}_{part}{far}", who.named)), Mesh3d(piece.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::IDENTITY, seen.clone(), FIRELIT.with(0), ChildOf(on)));
                    // Threads throw no shadow worth its price, and lids lie on the eyes.
                    if on == one || on == lids {
                        drawn.insert(NotShadowCaster);
                    }
                }
            }
        }
        let seed = 5 + *i as u32 * 40;
        // With the switch `new_bones` somebody lives there instead, with the same rope or net.
        commands.spawn((Name::new(format!("{}_Alive", who.named)), Transform::IDENTITY, Visibility::default(), ChildOf(one), Islander { who: who.head, does: who.does, instead: vec![body, head, lids] }));
        commands.entity(one).insert(Busy { bent: who.bent, body, head, lids, neck, look: Vec2::ZERO, watching: false, next_blink: 2.0, seed });
        info!("{} is there", who.named);
        false
    });
    if coming.0.is_empty() {
        commands.remove_resource::<Coming>();
    }
}

/// Where he looks when nobody is near: mostly at his hands, now and then at the sea. Aside, and up from the work.
fn idles(t: f32) -> Vec2 {
    let r = |i: u32| pseudo_rand((t / 4.5) as u32 * 11 + i);
    if r(0) < 0.22 { Vec2::new((r(1) - 0.5) * 1.6, 0.36) } else { Vec2::new((r(1) - 0.5) * 0.22, (r(2) - 0.6) * 0.10) }
}

/// Aside and up to whoever's eyes are there, seen from his neck in his own frame: -z is ahead.
fn towards(to: Vec3, bent: f32) -> Vec2 {
    let flat = to.xz().length().max(0.2);
    Vec2::new((-to.x).atan2(-to.z), (to.y - 0.12).atan2(flat) + bent)
}

fn live(
    time: Res<Time>,
    eye: Single<&GlobalTransform, With<PlayerCamera>>,
    mut people: Query<(&mut Busy, &GlobalTransform)>,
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
        let want = towards(to, one.bent);
        // He does not look over his shoulder.
        one.watching = to.length() < if one.watching { FORGET } else { NOTICE } && want.x.abs() < TURN * 1.6;
        let want = if one.watching { want } else { idles(t + one.bent * 90.0) };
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
        let ahead = towards(Vec3::new(0.0, 0.5, -2.0), 0.3);
        assert!(ahead.x.abs() < 1e-4 && ahead.y > 0.3, "{ahead}");
        // His left is -x when he looks along -z, and turning left is a positive turn.
        assert!(towards(Vec3::new(-1.0, 0.0, -1.0), 0.3).x > 0.7);
    }

    #[test]
    fn he_mostly_works_and_sometimes_looks_at_the_sea() {
        let up = (0..2000).filter(|i| idles(*i as f32 * 4.5).y > 0.3).count();
        assert!((250..700).contains(&up), "{up} of 2000");
    }
}
