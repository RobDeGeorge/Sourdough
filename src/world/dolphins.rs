//! Four dolphins that pass off the cove on most evenings, swim round, breathe and now and then leap.
//! `Pod` in `animals.rs` moves them; this gives it the sea and draws them, bent by `spine` in painted.wesl.
//! The model is `assets/things/sea_beasts/dolphin.glb`, from `models/sea-beasts`.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use avian3d::prelude::{LayerMask, SpatialQuery, SpatialQueryFilter};

use super::animals::{Event, Pod, Pose, Seen, World as Around};
use super::beasts::{Heights, Here};
use super::day::Clock;
use super::doze::{Doze, Eyes, Since, steps};
use super::origin::{Origin, Shifted};
use super::painted::{Kind, Painted, PaintedLight};
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::world::layers::Layer;
use crate::messages::ToUi;
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Where they pass, x and z: off the mouth of the cove, in ten metres of water, in sight of the dock and the strand.
const HOME: Vec2 = Vec2::new(-30.0, -100.0);
const SEEN: f32 = 420.0;
const CLOSE: f32 = 35.0;
/// While nobody can see one of them they live on in steps this long, not at every picture.
const UNSEEN: f32 = 0.045;
/// Hidden closer than this they may still be heard to breathe.
const HIDES: f32 = 150.0;

#[derive(Resource)]
struct Dolphins {
    pod: Pod,
    /// Skin and eyes of each.
    paints: [[Handle<Painted>; 2]; 4],
    heights: Heights,
    before: Option<Vec3>,
    /// Seconds they have not lived through yet.
    owed: f32,
}

/// Where the first of them is, on the surface over it, and whether somebody wants them here at once, for a picture.
#[derive(Resource, Default)]
pub struct PodAt {
    pub at: Vec3,
    pub now: bool,
}

#[derive(Component)]
struct Dolphin(usize);

#[derive(Component, PartialEq, Clone, Copy)]
enum Shape {
    Near,
    Far,
}

pub struct DolphinsPlugin;

impl Plugin for DolphinsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PodAt>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Dolphins>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, live.run_if(resource_exists::<Dolphins>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing)).and_then(awake)));
    }
}

/// They doze while they are hidden far out, and while nobody can see any of them.
fn awake(dolphins: Res<Dolphins>, known: Res<PodAt>, eyes: Eyes, mut doze: Doze) -> bool {
    let near = known.now || dolphins.pod.pose().iter().any(|p| if p.visible { eyes.may_see(p.at, 3.0, SEEN) } else { eyes.far(p.at) < HIDES });
    doze.over(near, 0.13)
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, origin: Res<Origin>, assets: Res<AssetServer>, mut paints: ResMut<Assets<Painted>>) {
    let Some(middle) = area.def.water_level_y else { return };
    if !matches!(area.id.as_str(), "twinmoon_cove" | "island_cove") || !switches.on("dolphins") {
        return;
    }
    let file = "things/sea_beasts/dolphin.glb";
    let shape = |mesh, primitive| Mesh3d(assets.load(GltfAssetLabel::Primitive { mesh, primitive }.from_asset(file)));
    let paints: [[_; 2]; 4] = std::array::from_fn(|_| {
        // Wet skin, eyes.
        [0.33, 0.08].map(|rough| {
            let base = StandardMaterial { perceptual_roughness: rough, fog_enabled: false, double_sided: true, cull_mode: None, ..default() };
            let mut extension = PaintedLight::new(&area, Kind::Plain);
            extension.bends();
            paints.add(Painted { base, extension })
        })
    });
    for (i, own) in paints.iter().enumerate() {
        commands.spawn(((InArea, Layer::Animals), Dolphin(i), Transform::default(), Visibility::Hidden)).with_children(|one| {
            for (n, paint) in own.iter().enumerate() {
                one.spawn((Shape::Near, shape(0, n), MeshMaterial3d(paint.clone()), NotShadowCaster, NoFrustumCulling));
            }
            one.spawn((Shape::Far, shape(1, 0), MeshMaterial3d(own[0].clone()), NotShadowCaster, NoFrustumCulling));
        });
    }
    let home = (HOME - origin.patterns()).extend(middle - 1.2).xzy();
    commands.insert_resource(Dolphins { pod: Pod::new(home, 4101), paints, heights: Heights::default(), before: None, owed: 0.0 });
}

/// How its spine runs: three times four numbers for `spine` in painted.wesl. The last one says that it swings up and down.
fn spine(pose: &Pose) -> [Vec4; 3] {
    let [fluke, _, _, side, breath, arch] = pose.parts;
    // In a leap head and tail hang down from the back.
    [Vec4::new(-0.45 * arch, side * 0.6, fluke * 0.5 - 0.55 * arch, breath * 0.3), Vec4::from(pose.bend), Vec4::new(0.0, 0.0, 0.0, 1.0)]
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn live(
    mut dolphins: ResMut<Dolphins>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, clock, mut slept): (Res<Time>, Res<Clock>, Local<Since>),
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Query<Entity, With<Player>>),
    mut shifts: MessageReader<Shifted>,
    (mut splashes, mut ui): (MessageWriter<crate::world::Splash>, MessageWriter<ToUi>),
    mut known: ResMut<PodAt>,
    mut paints: ResMut<Assets<Painted>>,
    mut whole: Query<(&Dolphin, &Children, &mut Transform, &mut Visibility), (Without<PlayerCamera>, Without<Shape>)>,
    mut shapes: Query<(&Shape, &mut Visibility), Without<Dolphin>>,
) {
    let _watch = super::survey::watch("dolphins");
    let Some(middle) = area.def.water_level_y else { return };
    let dolphins = &mut *dolphins;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    dolphins.pod.shift(moved);
    let (who, since) = (eye.translation, slept.last(&time));
    let speed = dolphins.before.map_or(Vec3::ZERO, |b| (who + moved - b) / since.max(1e-3));
    let speed = if speed.length() > 30.0 { Vec3::ZERO } else { speed };
    dolphins.before = Some(who);
    let level = sea.level().unwrap_or(middle);
    // For a picture the clock stands still: then they swim a second and a bit all at once.
    let called = std::mem::take(&mut known.now);
    if called {
        dolphins.pod.rehearse(level);
    }
    let now = dolphins.pod.pose();
    if !called && now[0].at.distance(who) > SEEN + 150.0 {
        return;
    }
    dolphins.owed = dolphins.owed + since;
    if !called && dolphins.owed < UNSEEN && !now.iter().any(|p| p.visible && p.at.distance(who) < SEEN) {
        return;
    }
    let dt = std::mem::take(&mut dolphins.owed);
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(body.iter());
    let here = Here { solid: &solid, sea: &sea, middle, surf: &surf, land, off: origin.patterns(), space: &space, heights: &dolphins.heights };
    let deep = here.bed(who.xz() + here.off).is_some_and(|bed| level - bed > 0.9);
    let seen = Seen { player: who, speed, swimming: deep && who.y < level + 0.6, hour: clock.hour, day: clock.day.max(0) as u32, ..default() };
    let (many, dt) = if called { (36, 1.0 / 30.0) } else { steps(dt) };
    for _ in 0..many {
        for event in dolphins.pod.step(&here, &seen, dt) {
            match event {
                Event::Splash { at, strength } => _ = splashes.write(crate::world::Splash { at, strength }),
                Event::Breath { at } => {
                    let (gain, way) = super::hearing::heard(&eye, at, 2e+01);
                    ui.write(ToUi::Sound { what: "blow", gain: gain * 0.55, way });
                }
                _ => {}
            }
        }
    }
    let poses = dolphins.pod.pose();
    known.at = poses[0].at.with_y(level);
    if called {
        for (i, p) in poses.iter().enumerate() {
            let (water, bed) = (here.water(p.at.x, p.at.z), here.ground(p.at.x, p.at.z));
            info!("dolphin {i} called: at {:.1}, turn {:.2}, bend {:.2?}, parts {:.2?}, visible {}, under {}, water {water:.1?}, bed {bed:.1?}, eye {who:.1}, {} drawn", p.at, p.turn, p.bend, p.parts, p.visible, p.under, whole.iter().count());
        }
    }
    for (one, parts, mut at, mut shown) in &mut whole {
        let pose = &poses[one.0];
        let far = pose.at.distance(who);
        shown.set_if_neq(if pose.visible && far < SEEN { Visibility::Inherited } else { Visibility::Hidden });
        if !pose.visible || far >= SEEN {
            continue;
        }
        // Ahead is +Z for `animals.rs`, and the model's nose is at -Z.
        *at = Transform::from_translation(pose.at).with_rotation(pose.turn * Quat::from_rotation_y(std::f32::consts::PI));
        for part in parts {
            if let Ok((shape, mut shown)) = shapes.get_mut(*part) {
                shown.set_if_neq(if (*shape == Shape::Near) == (far < CLOSE) { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        for paint in &dolphins.paints[one.0][..if far < CLOSE { 2 } else { 1 }] {
            if let Some(mut paint) = paints.get_mut(paint) {
                paint.extension.spine(spine(pose));
            }
        }
    }
}
