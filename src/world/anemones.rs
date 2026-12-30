//! Red beadlet anemones on the walls of the tide pools, after `reference/anemone`: in groups, their arms spread
//! under water, and shut to a wet red knob where the water has left them. The model is `assets/things/anemone`.

use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::brook::Still;
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

const SEEN: f32 = 14.0;
const CLOSE: f32 = 2.2;
/// Seconds from shut to open; it shuts three times as fast.
const OPENS: f32 = 24.0;

pub struct AnemonesPlugin;

impl Plugin for AnemonesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Anemones>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, (set_down, live).chain().run_if(resource_exists::<Anemones>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing))));
    }
}

#[derive(Resource)]
struct Anemones {
    /// Open, open far off, shut, shut far off: the order of the file.
    shapes: [Handle<Mesh>; 4],
    /// Soft under water, wet and shining out of it.
    paints: [Handle<Painted>; 2],
    /// Still to be set down, by pool.
    left: Option<Vec<Vec<Place>>>,
}

/// Where one would like to sit: x and z in the world.
#[derive(Debug, Clone, Copy)]
struct Place {
    at: Vec2,
    seed: u32,
}

#[derive(Component)]
struct Anemone {
    /// In the world, not as drawn.
    at: Vec3,
    turn: Quat,
    size: f32,
    seed: u32,
    /// 0 shut, 1 with all its arms out; not known before it is first seen.
    open: Option<f32>,
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>, mut paints: ResMut<Assets<Painted>>) {
    if !area.def.tiles || !switches.on("anemones") {
        return;
    }
    let shapes = std::array::from_fn(|mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset("things/anemone/anemone.glb")));
    let paints = [0.55, 0.14].map(|rough| {
        let base = StandardMaterial { perceptual_roughness: rough, fog_enabled: false, ..default() };
        paints.add(Painted { base, extension: PaintedLight::new(&area, Kind::Plain) })
    });
    commands.insert_resource(Anemones { shapes, paints, left: None });
}

/// In groups along the wall of a pool, close but never on top of each other.
fn beside(pool: &Still, n: u32) -> Vec<Place> {
    let mut all: Vec<Place> = vec![];
    let many = pool.edge.len();
    if many < 3 {
        return all;
    }
    let round: f32 = (0..many).map(|i| pool.edge[i].distance(pool.edge[(i + 1) % many])).sum();
    let groups = (round / 0.95).round().clamp(4.0, 12.0) as u32;
    for g in 0..groups {
        let luck = |what: u32| pseudo_rand(9100 + n * 997 + g * 131 + what);
        let spot = ((g as f32 + 0.8 * luck(0)) / groups as f32).fract() * many as f32;
        let (i, t) = (spot as usize % many, spot.fract());
        let edge = pool.edge[i].lerp(pool.edge[(i + 1) % many], t);
        // Down the wall, some deeper than others.
        let heart = pool.middle.xz().lerp(edge, 0.68 + 0.24 * luck(1));
        for k in 0..4 + (luck(2) * 11.0) as u32 {
            let own = |what: u32| luck(10 + k * 7 + what);
            let at = heart + Vec2::from_angle(own(0) * TAU) * (0.05 + 0.30 * own(1));
            // Out on the dry rock none could live.
            if pool.holds(at, 0.0) && all.iter().all(|a| a.at.distance(at) > 0.085) {
                all.push(Place { at, seed: 9100 + n * 997 + g * 131 + k * 17 });
            }
        }
    }
    all
}

/// A pool at a time, as its ground comes.
fn set_down(mut commands: Commands, mut anemones: ResMut<Anemones>, land: Res<Land>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Anemones { shapes, paints, left } = &mut *anemones.bypass_change_detection();
    let left = left.get_or_insert_with(|| plan.stills.iter().enumerate().map(|(n, pool)| beside(pool, n as u32)).collect());
    let Some(k) = left.iter().position(|all| all.iter().all(|p| land.spot(plan, &raws, p.at).is_some())) else { return };
    let places = left.swap_remove(k);
    info!("anemones: {} in one pool", places.len());
    for p in places {
        let Some(ground) = land.spot(plan, &raws, p.at) else { continue };
        let up = ground.up.normalize_or(Vec3::Y);
        commands.spawn((
            (InArea, Layer::Animals),
            Anemone {
                at: p.at.extend(ground.high).xzy(),
                turn: Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(pseudo_rand(p.seed) * TAU),
                size: 0.8 + 0.9 * pseudo_rand(p.seed + 1),
                seed: p.seed,
                open: None,
            },
            NotShadowCaster,
            Mesh3d(shapes[3].clone()),
            MeshMaterial3d(paints[1].clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// How it is stretched while it opens or shuts, sideways and up: small and drawn in just where the shape changes.
fn stretched(open: f32) -> Vec3 {
    if open >= 0.5 {
        let t = (open - 0.5) * 2.0;
        Vec3::new(0.45 + 0.55 * t, 0.70 + 0.30 * t, 0.45 + 0.55 * t)
    } else {
        let t = 1.0 - open * 2.0;
        Vec3::new(0.80 + 0.20 * t, 1.25 - 0.25 * t, 0.80 + 0.20 * t)
    }
}

#[allow(clippy::type_complexity)]
fn live(
    anemones: Res<Anemones>,
    sea: Sea,
    origin: Res<Origin>,
    time: Res<Time>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut all: Query<(&mut Anemone, &mut Transform, &mut Mesh3d, &mut MeshMaterial3d<Painted>, &mut Visibility), Without<PlayerCamera>>,
) {
    let off = origin.patterns();
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    for (mut one, mut at, mut shape, mut paint, mut shown) in &mut all {
        let place = one.at - off.extend(0.0).xzy();
        let far = place.distance(eye.translation);
        if far > SEEN {
            // Whoever comes back finds it as the water has it then.
            one.open = None;
            shown.set_if_neq(Visibility::Hidden);
            continue;
        }
        let under = sea.here(place).is_some_and(|(_, level)| level > place.y + 0.03 * one.size);
        let open = match one.open {
            None => f32::from(under),
            Some(o) if under => (o + dt / OPENS).min(1.0),
            Some(o) => (o - dt * 3.0 / OPENS).max(0.0),
        };
        one.open = Some(open);
        // The water that goes to and fro takes the open ones a little with it.
        let own = pseudo_rand(one.seed + 2) * TAU;
        let sway = 0.07 * open * Vec2::new((t * 0.9 + own).sin(), (t * 0.67 + own * 1.7).sin());
        *at = Transform::from_translation(place).with_rotation(one.turn * Quat::from_euler(EulerRot::XYZ, sway.x, 0.0, sway.y)).with_scale(stretched(open) * one.size);
        let wet = usize::from(open < 0.5);
        let wanted = &anemones.shapes[wet * 2 + usize::from(far > CLOSE)];
        if shape.0 != *wanted {
            shape.0 = wanted.clone();
        }
        if paint.0 != anemones.paints[wet] {
            paint.0 = anemones.paints[wet].clone();
        }
        shown.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_sit_in_the_pool_in_groups_and_not_on_each_other() {
        let edge = (0..32).map(|k| Vec2::from_angle(k as f32 / 32.0 * TAU) * Vec2::new(1.4, 0.9) + Vec2::new(-178.0, 10.0)).collect();
        let pool = Still { middle: Vec3::new(-178.0, 1.0, 10.0), edge, rings: vec![] };
        let all = beside(&pool, 0);
        assert!((25..130).contains(&all.len()), "{}", all.len());
        assert!(all.iter().all(|p| pool.holds(p.at, 0.0)), "on dry rock");
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a.at.distance(b.at) > 0.06));
        }
    }

    #[test]
    fn it_opens_without_growing_too_large() {
        assert_eq!((stretched(0.0), stretched(1.0)), (Vec3::ONE, Vec3::ONE));
        assert!((0..=20).all(|i| stretched(i as f32 / 20.0).max_element() < 1.3));
    }
}
