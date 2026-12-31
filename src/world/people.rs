//! People, standing about being alive. Somebody called "X" in Blender is three
//! objects: "X_Keeper" (or any "X_..." body), "X_Head", turning about the neck,
//! and "X_Lids", which show for a blink. See blender/people.py.
//! "X_Keeper_Far" and "X_Head_Far", if they are there, are plainer copies: drawn
//! instead of the others from some way off, and near by still what throws the shadow.

use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::lights::SHADOW_ONLY;
use super::pseudo_rand;
use crate::interaction::Somebody;
use crate::player::PlayerCamera;
use crate::state::AppState;

/// Notices company this near, and has lost interest this far away.
const NOTICE: f32 = 6.5;
const FORGET: f32 = 8.5;
/// As far as a neck goes, in radians.
const TURN: f32 = 1.05;
const NOD: f32 = 0.35;

/// From here on somebody is drawn plainer; and how much nearer before it changes back.
const PLAINER: f32 = 9.0;
const SLACK: f32 = 1.0;

/// A piece of somebody that is drawn only near by, or only from further off.
#[derive(Component)]
struct Drawn {
    of: Entity,
    far: bool,
}

#[derive(Component)]
struct Person {
    head: Entity,
    lids: Entity,
    /// How they were left standing, and the neck seen from the feet.
    home: Transform,
    neck: Vec3,
    /// Now: turn of the body, then turn and nod of the head.
    body: f32,
    look: Vec2,
    watching: bool,
    plain: bool,
    next_blink: f32,
    seed: u32,
}

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(meet).add_systems(Update, (live, plainer).chain().run_if(in_state(AppState::Playing)));
    }
}

fn meet(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    named: Query<(&Name, &Transform)>,
    drawn: Query<(), With<Mesh3d>>,
) {
    let all: Vec<_> = children
        .iter_descendants(ready.entity)
        .filter_map(|e| named.get(e).ok().map(|(n, t)| (e, n.as_str(), *t)))
        .collect();
    for (head, name, at) in &all {
        let Some(who) = name.strip_suffix("_Head") else { continue };
        let lids = all.iter().find(|(_, n, _)| n.strip_suffix("_Lids") == Some(who));
        let body = all.iter().find(|(_, n, _)| *n == format!("{who}_Keeper"));
        let (Some((lids, ..)), Some((body, _, home))) = (lids, body) else {
            warn!("{who} has a head but no body or eyelids");
            continue;
        };
        commands.entity(*lids).insert(Visibility::Hidden);
        let far = |what: &str| all.iter().find(|(_, n, _)| *n == format!("{who}_{what}_Far")).map(|(e, ..)| *e);
        if let (Some(far_body), Some(far_head)) = (far("Keeper"), far("Head")) {
            for (whole, plain) in [(*body, far_body), (*head, far_head)] {
                for piece in children.iter_descendants(whole).filter(|e| drawn.contains(*e)) {
                    commands.entity(piece).insert((Drawn { of: *body, far: false }, NotShadowCaster));
                }
                for piece in children.iter_descendants(plain).filter(|e| drawn.contains(*e)) {
                    commands.entity(piece).insert((Drawn { of: *body, far: true }, SHADOW_ONLY));
                }
                commands.entity(plain).insert((Transform::IDENTITY, ChildOf(whole)));
            }
        }
        if *who == *"Mara" {
            // With the switch `new_bones` she lives, where this one stands.
            commands.spawn((Name::new("Mara_Alive"), crate::area::InArea, *home, Visibility::default(), super::islanders::Islander { who: "mara", does: super::islanders::Does::Warms(super::islanders::ROUND_A_MUG), instead: vec![*body, *head, *lids] }));
        }
        commands.entity(*body).insert((Somebody, Person {
            head: *head,
            lids: *lids,
            home: *home,
            neck: home.to_matrix().inverse().transform_point3(at.translation),
            body: 0.0,
            look: Vec2::ZERO,
            watching: false,
            plain: false,
            next_blink: 2.0,
            seed: 1,
        }));
    }
}

/// The full shape near by, the plain one from further off.
fn plainer(
    eye: Single<&GlobalTransform, With<PlayerCamera>>,
    mut people: Query<(Entity, &GlobalTransform, &mut Person)>,
    mut pieces: Query<(&Drawn, &mut Visibility, Option<&mut RenderLayers>)>,
) {
    for (body, at, mut one) in &mut people {
        let plain = eye.translation().distance(at.translation()) > if one.plain { PLAINER - SLACK } else { PLAINER };
        if plain == one.plain {
            continue;
        }
        one.plain = plain;
        for (piece, mut shown, layers) in pieces.iter_mut().filter(|(p, ..)| p.of == body) {
            if !piece.far {
                *shown = if plain { Visibility::Hidden } else { Visibility::Inherited };
            } else if let Some(mut layers) = layers {
                // Others add layers of their own, for lamps: leave those.
                let now = std::mem::take(&mut *layers);
                *layers = if plain { now.with(0) } else { now.without(0) };
            }
        }
    }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn live(
    time: Res<Time>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Person>)>,
    mut people: Query<(&mut Person, &mut Transform)>,
    mut parts: Query<&mut Transform, (Without<Person>, Without<PlayerCamera>)>,
    mut shown: Query<&mut Visibility>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    for (mut one, mut at) in &mut people {
        let one = &mut *one;
        let neck = one.home.transform_point(one.neck);
        let to = eye.translation - neck;
        let far = to.length();
        one.watching = far < if one.watching { FORGET } else { NOTICE };

        // In their own frame they face -Z, which is Blender's +Y.
        let ahead = one.home.rotation.inverse() * to;
        let bearing = (-ahead.x).atan2(-ahead.z);
        let want = if one.watching {
            Vec2::new(wrap(bearing - one.body), ((eye.translation.y - neck.y - 0.12) / far.max(0.3)).asin())
        } else {
            // Nobody about: look at the sea, then at something else.
            let r = |i: u32| pseudo_rand((t / 5.5) as u32 * 7 + i) - 0.5;
            Vec2::new(r(0) * 1.1, r(1) * 0.22)
        };
        // Feet follow only when the neck has gone as far as it likes.
        let past = want.x - want.x.clamp(-TURN * 0.75, TURN * 0.75);
        let turn_to = if one.watching { one.body + past } else { 0.0 };
        one.body += wrap(turn_to - one.body) * (1.0 - (-1.6 * dt).exp());
        let held = Vec2::new(want.x.clamp(-TURN, TURN), want.y.clamp(-NOD, NOD));
        one.look = one.look.lerp(held, 1.0 - (-if one.watching { 4.0 } else { 2.0 } * dt).exp());

        // Breath lifts the chest a little; weight shifts from foot to foot.
        let breath = (t * 1.35).sin();
        let lean = (t * 0.31).sin() * 0.010;
        at.rotation = one.home.rotation * Quat::from_rotation_y(one.body) * Quat::from_rotation_z(lean);
        at.scale = one.home.scale * Vec3::new(1.0 + breath * 0.0035, 1.0 + breath * 0.0022, 1.0 + breath * 0.0065);
        at.translation = one.home.translation;
        let neck_now = at.transform_point(one.neck);
        let facing = at.rotation * Quat::from_euler(EulerRot::YXZ, one.look.x, one.look.y, one.look.x * -0.06);
        for part in [one.head, one.lids] {
            if let Ok(mut p) = parts.get_mut(part) {
                p.translation = neck_now;
                p.rotation = facing;
            }
        }

        one.next_blink -= dt;
        if one.next_blink < 0.0 {
            one.seed += 1;
            // Now and then twice in a row.
            one.next_blink = if pseudo_rand(one.seed) < 0.18 { 0.32 } else { 2.0 + pseudo_rand(one.seed * 3) * 4.0 };
        }
        if let Ok(mut lids) = shown.get_mut(one.lids) {
            lids.set_if_neq(if one.next_blink < 0.13 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}
