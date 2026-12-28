//! Things one holds and uses: a sword first (the owner's note 61), then the portal gun and the laser rifle (56, 57).
//! G takes one from its place and puts it back there, Z or the wheel puts it away and draws it, the left mouse button
//! uses it (held down: a heavy blow), the right one blocks. How it moves is in `swing.rs`; here is what it strikes.
//! Whoever wants to be struck reads `Struck`.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::hearing::heard;
use super::loose::{Hands, Loose};
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::swing::{Blow, Heft, SWORD, Sway, Swing, Told};
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use super::{Burst, Dust, Splash, pseudo_rand};
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::motion::{LOOSE, MOVABLE, Motion};
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const SWITCH: &str = "sword";
/// The post and the sword beside it, from the middle of the workshop's round.
const POST: Vec2 = Vec2::new(3.4, -3.0);
const RACK: Vec3 = Vec3::new(0.95, 0.0, 0.35);
const TALL: f32 = 1.75;
/// As far as one reaches for it.
const REACH: f32 = 2.3;
/// Where along the blade it is felt for what it meets.
const FEELS: [f32; 4] = [0.30, 0.52, 0.72, 0.95];

/// Something was struck by what somebody holds.
#[derive(Message, Debug, Clone, Copy)]
pub struct Struck {
    pub body: Entity,
    pub at: Vec3,
    /// Which way, and as long as it was hard: 1 is a quick cut with a sword.
    pub push: Vec3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Rack,
    Hand,
    Belt,
}

#[derive(Component)]
pub struct Tool {
    heft: Heft,
    place: Place,
    rack: Transform,
    swing: Swing,
    sway: Sway,
    /// Where the edge was a moment ago.
    edge: Option<[Vec3; 4]>,
    /// This blow has struck, or gone into water, already.
    done: bool,
    wet: bool,
    /// For a picture: it stays as it is.
    still: bool,
}

impl Tool {
    /// Held for a picture as in one moment of a blow: "held", "drawn", "cut", "heavy" or "block"; anything else: in its place.
    #[cfg(feature = "autotest")]
    pub fn show(&mut self, what: &str) {
        (self.swing, self.still, self.place) = (Swing::default(), true, if what == "rack" { Place::Rack } else { Place::Hand });
        let mut run = |told: Told, steps: u32| (0..steps).for_each(|_| self.swing.step(&self.heft, told, 1.0 / 120.0));
        let pressed = Told { pressed: true, held: true, ..default() };
        match what {
            "drawn" => { run(pressed, 1); run(Told { held: true, ..default() }, 16) }
            "cut" => { run(pressed, 1); run(default(), 23) }
            "heavy" => { run(pressed, 1); run(Told { held: true, ..default() }, 90) }
            "block" => run(Told { block: true, ..default() }, 40),
            _ => {}
        }
    }
}

#[derive(Component, Default)]
struct Post {
    lean: Vec2,
    speed: Vec2,
    struck: u32,
}

/// The part of it that shakes.
#[derive(Component)]
struct Shakes;

#[derive(Component)]
struct Straw {
    speed: Vec3,
    spin: Vec3,
    age: f32,
    lies: bool,
    floor: f32,
}

#[derive(Resource)]
struct Bundle {
    straw: Handle<Mesh>,
    look: Handle<Painted>,
}

pub struct InHandPlugin;

impl Plugin for InHandPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Struck>().add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)),
                take.before(super::stones::throw).run_if(in_state(AppState::Playing)),
                (wield, shake, fly).chain().after(CameraSystems).run_if(in_state(AppState::Playing)),
            ),
        );
    }
}

fn paint(area: &CurrentArea, kind: Kind, [r, g, b]: [f32; 3], rough: f32, metal: f32) -> Painted {
    Painted {
        base: StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: rough, metallic: metal, fog_enabled: false, ..default() },
        extension: PaintedLight::new(area, kind),
    }
}

/// A stand-in until there is one from Blender: a blade with a ridge that narrows to its point.
fn blade() -> Mesh {
    let mut at: Vec<Vec3> = vec![];
    let rows = [(0.10, 0.024), (0.40, 0.022), (0.72, 0.017), (0.82, 0.0)];
    for pair in rows.windows(2) {
        let ring = |(y, w): (f32, f32)| [Vec3::new(0.0, y, -w), Vec3::new(w * 0.16, y, 0.0), Vec3::new(0.0, y, w), Vec3::new(-w * 0.16, y, 0.0)];
        let (a, b) = (ring(pair[0]), ring(pair[1]));
        for k in 0..4 {
            let n = (k + 1) % 4;
            at.extend([a[k], b[n], a[n], a[k], b[k], b[n]]);
        }
    }
    // Sides turned so that they face outward, each flat.
    let mut up = vec![];
    for face in at.chunks_mut(3) {
        let middle = (face[0] + face[1] + face[2]) / 3.0;
        let mut n = (face[1] - face[0]).cross(face[2] - face[0]).normalize_or_zero();
        if n.dot(middle.with_y(0.0)) < 0.0 {
            face.swap(1, 2);
            n = -n;
        }
        up.extend([n; 3]);
    }
    let uv = at.iter().map(|p| [p.z, p.y]).collect::<Vec<_>>();
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// Stalks laid round the post and tied: `many` of them, between two heights.
fn sheaf(many: u32, low: f32, high: f32) -> Mesh {
    let mut all: Option<Mesh> = None;
    for i in 0..many {
        let r = |k: u32| pseudo_rand(i * 17 + k);
        let (turn, far) = (r(0) * std::f32::consts::TAU, 0.075 + 0.055 * r(1));
        let long = (high - low) * (0.80 + 0.35 * r(2));
        let place = Transform::from_translation(Vec3::new(turn.cos() * far, (low + high) / 2.0 + (r(3) - 0.5) * 0.10, turn.sin() * far))
            .with_rotation(Quat::from_euler(EulerRot::XYZ, (r(4) - 0.5) * 0.24, r(5) * 3.0, (r(6) - 0.5) * 0.24));
        let one = Cuboid::new(0.009, long, 0.005).mesh().build().transformed_by(place);
        match &mut all {
            Some(all) => all.merge(&one).expect("all stalks are alike"),
            None => all = Some(one),
        }
    }
    all.expect("some straw")
}

fn set_up(
    mut commands: Commands,
    there: Query<(), With<Tool>>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (area, switches): (Res<CurrentArea>, Res<Switches>),
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
) {
    if !there.is_empty() || !area.def.tiles || !switches.on(SWITCH) {
        return;
    }
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(middle) = plan.place("workshop") else { return };
    // Not before the ground there has come.
    let Some(ground) = land.spot(plan, &raws, middle + POST) else { return };
    let off = origin.here(IVec2::ZERO);
    let foot = Vec3::new(middle.x + POST.x + off.x, ground.high, middle.y + POST.y + off.y);

    let mut look = |kind, colour, rough, metal| painted.add(paint(&area, kind, colour, rough, metal));
    let (steel, brass) = (look(Kind::Plain, [0.52, 0.53, 0.55], 0.34, 0.9), look(Kind::Plain, [0.30, 0.20, 0.08], 0.45, 0.85));
    let (leather, wood) = (look(Kind::Plain, [0.045, 0.024, 0.013], 0.75, 0.0), look(Kind::Wood, [0.16, 0.11, 0.07], 0.85, 0.0));
    let (straw, rope) = (look(Kind::Plain, [0.40, 0.28, 0.10], 0.9, 0.0), look(Kind::Plain, [0.22, 0.16, 0.09], 0.95, 0.0));
    let mut mesh = |m: Mesh| meshes.add(m);

    let rack = Transform::from_translation(foot + RACK + Vec3::Y * 0.80).with_rotation(Quat::from_rotation_x(std::f32::consts::PI) * Quat::from_rotation_z(0.10));
    commands.spawn((InArea, Name::new("Rack_Post"), Switch::new(SWITCH), Transform::from_translation(foot + RACK + Vec3::new(0.10, 0.40, 0.0)), Mesh3d(mesh(Cuboid::new(0.09, 0.90, 0.09).into())), MeshMaterial3d(wood.clone()), RigidBody::Static, Collider::cuboid(0.09, 0.90, 0.09)));
    let sword = commands
        .spawn((
            InArea,
            Name::new("Sword"),
            Switch::new(SWITCH),
            Tool { heft: SWORD, place: Place::Rack, rack, swing: default(), sway: default(), edge: None, done: false, wet: false, still: false },
            rack,
            Visibility::default(),
        ))
        .id();
    for (shape, paint, at) in [
        (blade(), &steel, Transform::default()),
        (Cuboid::new(0.026, 0.020, 0.19).into(), &brass, Transform::from_xyz(0.0, 0.10, 0.0)),
        (Cylinder::new(0.0145, 0.18).into(), &leather, Transform::from_xyz(0.0, 0.0, 0.0)),
        (Sphere::new(0.024).into(), &brass, Transform::from_xyz(0.0, -0.105, 0.0)),
    ] {
        commands.spawn((Mesh3d(mesh(shape)), MeshMaterial3d(paint.clone()), at, NotShadowCaster, ChildOf(sword)));
    }

    let post = commands
        .spawn((InArea, Name::new("Practice_Post"), Switch::new(SWITCH), Post::default(), Transform::from_translation(foot), Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * TALL / 2.0, Quat::IDENTITY, Collider::cylinder(0.13, TALL))])))
        .id();
    let shaking = commands.spawn((Shakes, Transform::default(), Visibility::default(), ChildOf(post))).id();
    for (shape, paint, at) in [
        (Cylinder::new(0.075, TALL + 0.3).into(), &wood, Transform::from_xyz(0.0, TALL / 2.0 - 0.15, 0.0)),
        (sheaf(230, 0.62, 1.12), &straw, Transform::default()),
        (sheaf(200, 1.16, 1.60), &straw, Transform::default()),
        (Torus::new(0.115, 0.137).into(), &rope, Transform::from_xyz(0.0, 0.76, 0.0)),
        (Torus::new(0.115, 0.137).into(), &rope, Transform::from_xyz(0.0, 1.02, 0.0)),
        (Torus::new(0.112, 0.134).into(), &rope, Transform::from_xyz(0.0, 1.38, 0.0)),
    ] {
        commands.spawn((Mesh3d(mesh(shape)), MeshMaterial3d(paint.clone()), at, ChildOf(shaking)));
    }
    commands.insert_resource(Bundle { straw: mesh(Cuboid::new(0.007, 0.16, 0.004).into()), look: straw });
}

/// Taken from its place and put back there, put away and drawn.
fn take(
    mut intent: ResMut<PlayerIntent>,
    hands: Res<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut tools: Query<(&mut Tool, &mut Transform), Without<PlayerCamera>>,
) {
    for (mut tool, mut at) in &mut tools {
        let to = tool.rack.translation - camera.translation;
        let near = to.length() < REACH && camera.forward().dot(to.normalize_or_zero()) > 0.80;
        match tool.place {
            Place::Rack if intent.grab && hands.0.is_none() && near => {
                (tool.place, tool.swing, tool.edge) = (Place::Hand, Swing::default(), None);
                intent.grab = false;
            }
            Place::Hand if intent.grab && near => {
                tool.place = Place::Rack;
                *at = tool.rack;
                intent.grab = false;
            }
            // Two hands for a crate.
            Place::Hand if intent.next_tool || hands.0.is_some() => tool.place = Place::Belt,
            Place::Belt if intent.next_tool && hands.0.is_none() => (tool.place, tool.swing, tool.edge) = (Place::Hand, Swing::default(), None),
            _ => {}
        }
    }
}

fn wield(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    sea: Sea,
    bodies: Query<&ColliderOf>,
    mut tools: Query<(&mut Tool, &mut Transform, &mut Visibility), Without<PlayerCamera>>,
    (mut things, posts): (Query<(&mut Loose, Forces), Without<Tool>>, Query<(), With<Post>>),
    (mut struck, mut splashes, mut bursts, mut dusts, mut ui): (MessageWriter<Struck>, MessageWriter<Splash>, MessageWriter<Burst>, MessageWriter<Dust>, MessageWriter<ToUi>),
) {
    let (me, motion, mode) = *player;
    let free = matches!(mode, MoveMode::Walk | MoveMode::Fly);
    for (mut tool, mut at, mut seen) in &mut tools {
        let tool = &mut *tool;
        let shown = tool.place == Place::Rack || tool.place == Place::Hand && free;
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if tool.place != Place::Hand || !free {
            tool.edge = None;
            continue;
        }
        let dt = time.delta_secs();
        let was = tool.swing.cutting();
        if !tool.still {
            tool.swing.step(&tool.heft, Told { pressed: intent.use_hand, held: intent.using, block: intent.second }, dt);
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        tool.sway.step(&tool.heft, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let pose = tool.sway.put_on(tool.swing.pose());
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };

        let Some(blow) = tool.swing.cutting().filter(|_| !tool.still) else {
            tool.edge = None;
            continue;
        };
        if was.is_none() {
            (tool.done, tool.wet) = (false, false);
        }
        let edge = FEELS.map(|k| at.transform_point(Vec3::Y * tool.heft.long * k));
        let Some(before) = tool.edge.replace(edge) else { continue };
        let tip = edge[3];
        if !tool.wet && let Some(top) = sea.surface(tip) && tip.y < top && before[3].y >= top - 0.05 {
            tool.wet = true;
            splashes.write(Splash { at: tip.with_y(top), strength: 0.35 * tool.heft.hard });
        }
        if tool.done {
            continue;
        }
        let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT | MOVABLE | LOOSE).with_excluded_entities([me]);
        // Along the way of the edge, and along the blade itself: or something thin slips through between.
        let ways = before.iter().zip(&edge).map(|(a, b)| (*a, *b)).chain([(at.translation, tip)]);
        let hit = ways
            .filter_map(|(a, b)| {
                let (way, far) = Dir3::new_and_length(b - a).ok()?;
                let hit = space.cast_ray(a, way, far, false, &filter)?;
                Some((a + way * hit.distance, hit))
            })
            .min_by(|a, b| a.0.distance_squared(camera.translation).total_cmp(&b.0.distance_squared(camera.translation)));
        let Some((place, hit)) = hit else { continue };
        tool.done = true;
        let body = bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
        let hard = tool.heft.hard * if blow == Blow::Heavy { 2.2 } else { 1.0 };
        let way = (edge[2] - before[2]).normalize_or(*camera.forward());
        struck.write(Struck { body, at: place, push: way * hard });
        let (gain, from) = heard(&camera, place, 9.0);
        let mut say = |what: &'static str, loud: f32| _ = ui.write(ToUi::Sound { what, gain: gain * loud, way: from });
        if let Ok((mut thing, mut forces)) = things.get_mut(body) {
            // It flies off, and the blade goes on through.
            thing.taken();
            forces.apply_linear_impulse_at_point((way + Vec3::Y * 0.25) * 9.0 * hard, place);
            say("knock_light", 0.9);
        } else if posts.contains(body) {
            tool.swing.stop();
            say("knock_heavy", 0.7);
        } else if hit.normal.y > 0.75 {
            // Into the ground.
            tool.swing.stop();
            dusts.write(Dust { at: place, push: Vec3::Y * 0.5 + way * 0.4, wide: 0.15, puffs: 2 });
            say("knock_light", 0.5);
        } else {
            tool.swing.stop();
            bursts.write(Burst { at: place + hit.normal * 0.03, sparks: (9.0 * hard) as u32 });
            say("clang", 0.6);
        }
    }
}

/// The post gives a little, shakes itself still, and loses straw.
fn shake(
    mut commands: Commands,
    time: Res<Time>,
    bundle: Option<Res<Bundle>>,
    mut struck: MessageReader<Struck>,
    mut posts: Query<(&mut Post, &Transform, &Children), Without<Shakes>>,
    mut shaking: Query<&mut Transform, With<Shakes>>,
) {
    for hit in struck.read() {
        let (Ok((mut post, at, _)), Some(bundle)) = (posts.get_mut(hit.body), &bundle) else { continue };
        let high = ((hit.at.y - at.translation.y) / TALL).clamp(0.0, 1.0);
        post.speed += hit.push.xz() * 1.5 * high;
        if !(0.55..1.68).contains(&(hit.at.y - at.translation.y)) {
            continue;
        }
        for _ in 0..(5.0 * hit.push.length()) as u32 {
            post.struck = post.struck.wrapping_add(1);
            let r = |k: u32| pseudo_rand(post.struck.wrapping_mul(31).wrapping_add(k));
            let loose = Vec3::new(r(0) - 0.5, r(1) * 0.9, r(2) - 0.5);
            commands.spawn((
                InArea,
                Straw { speed: hit.push * (0.5 + r(3)) + loose * 2.2, spin: Vec3::new(r(4) - 0.5, r(5) - 0.5, r(6) - 0.5) * 22.0, age: 0.0, lies: false, floor: at.translation.y },
                Mesh3d(bundle.straw.clone()),
                MeshMaterial3d(bundle.look.clone()),
                Transform::from_translation(hit.at + loose * 0.08).with_rotation(Quat::from_euler(EulerRot::XYZ, r(7) * 6.0, r(8) * 6.0, 0.0)),
                NotShadowCaster,
            ));
        }
    }
    let dt = time.delta_secs().min(0.05);
    for (mut post, _, parts) in &mut posts {
        if post.lean.length() + post.speed.length() < 1e-4 {
            continue;
        }
        let steps = (dt / 0.004).ceil().max(1.0);
        for _ in 0..steps as u32 {
            let push = -post.lean * 900.0 - post.speed * 7.0;
            post.speed += push * dt / steps;
            let speed = post.speed;
            post.lean += speed * dt / steps;
        }
        for part in parts.iter() {
            if let Ok(mut at) = shaking.get_mut(part) {
                // About its foot, away from where it was struck.
                at.rotation = Quat::from_scaled_axis(Vec3::new(post.lean.y, 0.0, -post.lean.x));
            }
        }
    }
}

fn fly(mut commands: Commands, time: Res<Time>, mut straws: Query<(Entity, &mut Straw, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (one, mut straw, mut at) in &mut straws {
        straw.age += dt;
        if straw.age > 14.0 {
            commands.entity(one).despawn();
            continue;
        }
        if straw.lies {
            continue;
        }
        // Light as it is, the air soon has it.
        let drag = (-3.2 * dt).exp();
        straw.speed = straw.speed * drag - Vec3::Y * 9.8 * 0.45 * dt;
        at.translation += straw.speed * dt;
        at.rotate(Quat::from_scaled_axis(straw.spin * dt));
        if at.translation.y < straw.floor + 0.008 {
            at.translation.y = straw.floor + 0.008;
            let way = at.rotation * Vec3::Y;
            at.rotation = Quat::from_rotation_arc(Vec3::Y, way.with_y(0.0).normalize_or(Vec3::X));
            straw.lies = true;
        }
    }
}
