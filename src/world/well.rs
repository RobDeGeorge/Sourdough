//! The great old well on the islet in the lagoon (notes 58 and 80), whose water glows blue by itself, as plankton does: soft
//! by day, at night enough for its walls, the grass round it and whoever leans over. One goes up two steps and through a gap
//! in the wall, and down steps along its inside into the water. That is the sea's: `Own::open` in tiles.rs leaves the land
//! out where the shaft is, so it can be swum in like any other sea, and stands as high as the tide. One file,
//! `assets/things/well.glb`, set down on the place that the land calls `well`. A haze stands over the mouth, seen from the
//! beach, and motes hang in it.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::day::Now;
use super::origin::Origin;
use super::painted::Painted;
use super::tide::Tide;
use super::tiles::{Land, Plan};
use super::yard;
use crate::world::layers::Layer;
use crate::area::{AreaHandles, CurrentArea, InArea, Places};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/well.glb";
const PLACE: &str = "well";
/// The wall from its inner side to its outer one, and how high the stones on it lie. All this as in the model.
const WALL: [f32; 3] = [2.60, 3.20, 0.90];
/// The gap: how high its sill, half its width; and which way it looks, from the model's x: to where one lands on the islet.
const GAP: [f32; 2] = [0.52, 0.62];
const FACES: f32 = 0.985;
/// The floor of the shaft, and the flags round the foot: how far out and how high.
const DEEP: f32 = -5.4;
const FLAGS: [f32; 2] = [4.05, 0.045];
/// The land is left out so far from the middle. Its last piece reaches some 35 cm further in or out: under the wall and the flags.
const OPEN: f32 = 3.25;
/// Steps down the inside: how many, how much lower each, how far round (radians), and from where to where they reach.
const STEPS: usize = 10;
const RISE: f32 = 0.285;
const TURN: f32 = 0.178;
const TREAD: [f32; 2] = [1.92, 2.70];
/// Pieces that the round wall is solid in.
const SIDES: usize = 40;
/// How bright the floor and the stones are at night, before the eye has got used to it, and what is left of that by day.
const FLOOR: f32 = 1500.0;
const STONE: f32 = 620.0;
const BY_DAY: f32 = 0.42;
/// The light that falls on grass, flags and faces at night: how high over the ground, how strong, how far.
const LAMP: [f32; 3] = [1.35, 5200.0, 12.0];
/// The haze over the mouth: how high its middle, how wide and high it is, and its light there.
const HAZE: [f32; 3] = [0.95, 3.1, 1.25];
/// Between these distances the haze grows by so much, wide and high, and so much brighter: it beckons across the lagoon.
const FAR: [f32; 2] = [12.0, 34.0];
const FARTHER: Vec3 = Vec3::new(1.2, 2.2, 2.6);
const HAZE_LIGHT: Vec3 = Vec3::new(0.0025, 0.019, 0.048);
/// Metres from which a lighter copy does, and as far as motes are seen.
const PLAIN: f32 = 45.0;
const MOTES_SEEN: f32 = 40.0;
const MOTES: usize = 40;
/// From the water up to where the last of them goes out.
const RISES: [f32; 2] = [-0.9, 2.1];

pub struct WellPlugin;

impl Plugin for WellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(
                Update,
                (
                    set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
                    glow.run_if(resource_exists::<Now>),
                ),
            );
    }
}

/// Where the land is left out for the shaft: x and z of its middle, and how far out.
pub(super) fn shaft(plan: &Plan) -> Option<Vec3> {
    plan.place(PLACE).map(|at| at.extend(OPEN))
}

/// Whether a place is in the shaft of a well that stands at `middle`: the water is the sea's, but no wave comes in.
pub(super) fn shelters(middle: Vec3, at: Vec2) -> bool {
    middle.xz().distance(at) < OPEN
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("well") {
        commands.insert_resource(Coming(assets.load(MODEL)));
    }
}

#[derive(Component)]
pub(super) struct Well {
    /// The floor, and all that the water lights.
    lit: Vec<(Handle<Painted>, f32)>,
    air: Handle<StandardMaterial>,
    /// How far into the night they were last painted for.
    shown: f32,
    /// How bright the haze and the sparks were last made.
    airy: f32,
}

/// The face of the water. It rises and falls with the sea.
#[derive(Component)]
struct Surface;

/// What falls on the grass.
#[derive(Component)]
struct Lamp;

/// What is only there at night.
#[derive(Component)]
struct ByNight;

#[derive(Component)]
struct Mote(usize);

#[derive(Component)]
struct Haze;

/// How brightly the water glows: `night` is 0 in the day and 1 when the stars are out.
fn strength(night: f32) -> f32 {
    BY_DAY + (1.0 - BY_DAY) * night
}

/// Where a mote is, from the middle of the well, and how large: it comes out of the water, wanders up and goes out.
fn mote(i: usize, seconds: f32) -> (Vec3, f32) {
    let own = |k: f32| (i as f32 * k + 0.37).fract();
    let slow = 24.0 + 18.0 * own(0.618);
    let along = (seconds / slow + own(0.414)).fract();
    let (turn, out) = (TAU * own(0.732) + (seconds * 0.07 + 5.0 * own(0.271)).sin() * 0.6, 2.2 * own(0.549).sqrt());
    let sway = Vec3::new((seconds * 0.43 + i as f32).sin(), 0.0, (seconds * 0.37 + 2.0 * i as f32).cos()) * 0.08;
    let shown = (along / 0.12).min((1.0 - along) / 0.35).clamp(0.0, 1.0);
    let twinkle = 0.75 + 0.25 * (seconds * (0.9 + own(0.183)) + i as f32 * 1.7).sin();
    (Vec3::new(turn.cos() * out, RISES[0] + (RISES[1] - RISES[0]) * along, turn.sin() * out) + sway, shown * twinkle)
}

/// All of it that one can stand on or bump into, round its middle on the ground.
fn solid() -> Collider {
    let turned = |a: f32| Quat::from_rotation_y(a);
    // From one height to another, between two distances from the middle, so wide, in the direction `a`.
    let block = |a: f32, out: [f32; 2], high: [f32; 2], wide: f32| {
        let middle = turned(a) * Vec3::new((out[0] + out[1]) / 2.0, (high[0] + high[1]) / 2.0, 0.0);
        (middle, turned(a), Collider::cuboid(out[1] - out[0], high[1] - high[0], wide))
    };
    let wide = |out: f32| 2.0 * out * (TAU / SIDES as f32 / 2.0).tan() + 0.01;
    let mut all = vec![(Vec3::Y * (DEEP - 0.25), Quat::IDENTITY, Collider::cylinder(WALL[1], 0.5))];
    for i in 0..SIDES {
        let a = i as f32 / SIDES as f32 * TAU;
        let off = a.min(TAU - a) * WALL[0];
        let top = if off < GAP[1] - 0.1 { GAP[0] } else { WALL[2] };
        all.push(block(a, [WALL[0], WALL[1]], [DEEP, top], wide(WALL[1])));
        all.push(block(a, [WALL[1] - 0.05, FLAGS[0]], [-0.6, FLAGS[1]], wide(FLAGS[0])));
    }
    all.push(block(0.0, [3.1, 4.02], [-0.1, 0.175], 1.72));
    all.push(block(0.0, [3.1, 3.62], [-0.1, 0.350], 1.48));
    for k in 0..STEPS {
        let top = tread(k);
        all.push(block(TURN * k as f32 + if k > 0 { 0.02 } else { 0.0 }, TREAD, [top - 0.17, top], if k == 0 { 1.24 } else { 0.50 }));
    }
    Collider::compound(all)
}

/// How high a step inside lies.
fn tread(k: usize) -> f32 {
    GAP[0] - 0.25 - RISE * k as f32
}

/// Rings round the middle, lying flat: `(how far out, colour)` each. The colours are light that is added.
fn rings(sides: u32, stops: &[(f32, Vec3)]) -> Mesh {
    let (mut points, mut colours, mut faces) = (vec![], vec![], vec![]);
    let across = sides + 1;
    for (k, (out, colour)) in stops.iter().enumerate() {
        for i in 0..across {
            let a = (i % sides) as f32 / sides as f32 * TAU;
            points.push([a.cos() * out, 0.0, a.sin() * out]);
            colours.push([colour.x, colour.y, colour.z, 1.0]);
            if k > 0 && i < sides {
                let (a, b) = ((k as u32 - 1) * across + i, k as u32 * across + i);
                faces.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; points.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(faces))
}

/// Bright in the middle and nothing at its edge; it stands upright and looks along z.
fn spark() -> Mesh {
    let light = Vec3::new(0.16, 0.72, 1.25);
    rings(10, &[(0.0, light), (0.30, light * 0.55), (0.60, light * 0.10), (1.0, Vec3::ZERO)]).rotated_by(Quat::from_rotation_x(TAU / 4.0))
}

/// Upright like a spark, and so soft that no edge shows.
fn haze_mesh() -> Mesh {
    const RINGS: usize = 8;
    let stops: Vec<_> = (0..=RINGS)
        .map(|k| k as f32 / RINGS as f32)
        .map(|k| (k, HAZE_LIGHT * (1.0 - k * k).powi(3)))
        .collect();
    rings(32, &stops).rotated_by(Quat::from_rotation_x(TAU / 4.0))
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, origin): (Res<Land>, Res<Assets<Plan>>, Res<Origin>),
    (handles, named): (Res<AreaHandles>, Res<Assets<Places>>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, mut looks, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Painted>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(named)) = (gltfs.get(&coming.0), plans.get(&land.plan), named.get(&handles.places)) else { return };
    commands.remove_resource::<Coming>();
    let (Some(at), Some(spot)) = (plan.place(PLACE), named.places.get(PLACE)) else {
        warn!("no {PLACE} on this land, so none is set down");
        return;
    };
    let off = origin.here(IVec2::ZERO);
    // As in yard.rs: whoever goes there looks at a point one metre above the middle.
    let place = Vec3::new(at.x + off.x, spot.target[1] - 1.0, at.y + off.y);

    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let named = |name: &str| gltf.named_materials.get(name).and_then(|m| paints.get(&m.id())).cloned();
    let lit: Vec<_> = [("Well_Deep", FLOOR), ("Well_Shaft", STONE), ("Well_Steps", STONE), ("Well_Stone", STONE), ("Well_Foot", STONE)].into_iter().filter_map(|(name, full)| Some((named(name)?, full))).collect();
    for (paint, full) in &lit {
        if let Some(mut paint) = painted.get_mut(paint) {
            // Measured like all other light: see `light_as` in camp.rs.
            paint.base.emissive_exposure_weight = 1.0;
            // The floor has no colour in the model, only its glow, and the sun made a white plate of it.
            if *full == FLOOR {
                paint.base.base_color = Color::linear_rgb(0.010, 0.030, 0.045);
            }
        }
    }
    let air = looks.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let well = commands
        .spawn((
            (InArea, Layer::Buildings),
            Name::new("Well"),
            Switch::new("well"),
            Transform::from_translation(place).with_rotation(Quat::from_rotation_y(FACES)),
            Visibility::default(),
            Well { lit, air: air.clone(), shown: -1.0, airy: -1.0 },
        ))
        .id();
    commands.spawn((RigidBody::Static, solid(), Name::new("Well_Shell"), Transform::default(), ChildOf(well)));
    // Clear enough to look down through, with the sky in it.
    let face = looks.add(StandardMaterial {
        base_color: Color::linear_rgba(0.004, 0.030, 0.050, 0.42),
        perceptual_roughness: 0.10,
        reflectance: 0.35,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let round = Mesh::from(Circle::new(WALL[0] + 0.06)).rotated_by(Quat::from_rotation_x(-TAU / 4.0));
    commands.spawn((Surface, Name::new("Well_Water"), Mesh3d(meshes.add(round)), MeshMaterial3d(face), Transform::from_xyz(0.0, -place.y, 0.0), NotShadowCaster, NotShadowReceiver, ChildOf(well)));
    let light = PointLight { color: Color::linear_rgb(0.10, 0.50, 1.0), intensity: 0.0, range: LAMP[2], radius: 0.8, shadow_maps_enabled: false, ..default() };
    commands.spawn((Lamp, Name::new("Well_Light"), light, Transform::from_xyz(0.0, LAMP[0], 0.0), ChildOf(well)));

    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let mut piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, ChildOf(well)));
            match name {
                "Well_Stone" | "Well_Foot" => piece.insert(VisibilityRange::abrupt(0.0, PLAIN)),
                // Down there no sun throws a shadow. Always one of the two is drawn, or one looks through the land.
                "Well_Shaft" => piece.insert((VisibilityRange::abrupt(0.0, PLAIN), NotShadowCaster)),
                n if n.ends_with("_Far") => piece.insert((VisibilityRange::abrupt(PLAIN, f32::INFINITY), NotShadowCaster)),
                _ => piece.insert(NotShadowCaster),
            };
        }
    }
    let unlit = (NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
    let haze = Transform::from_xyz(0.0, HAZE[0], 0.0).with_scale(Vec3::new(HAZE[1], HAZE[2], 1.0));
    commands.spawn((Haze, ByNight, Name::new("Well_Haze"), Mesh3d(meshes.add(haze_mesh())), MeshMaterial3d(air.clone()), haze, unlit.clone(), ChildOf(well)));
    let spark = meshes.add(spark());
    for i in 0..MOTES {
        commands.spawn((Mote(i), ByNight, Mesh3d(spark.clone()), MeshMaterial3d(air.clone()), Transform::from_scale(Vec3::ZERO), unlit.clone(), ChildOf(well)));
    }
    info!("well: stands at {place:.1}");
}

fn glow(
    time: Res<Time>,
    now: Res<Now>,
    eye: Query<&GlobalTransform, With<PlayerCamera>>,
    mut painted: ResMut<Assets<Painted>>,
    mut looks: ResMut<Assets<StandardMaterial>>,
    mut wells: Query<(&mut Well, &GlobalTransform)>,
    (tide, area): (Res<Tide>, Option<Res<CurrentArea>>),
    mut surfaces: Query<&mut Transform, (With<Surface>, Without<Mote>, Without<Haze>)>,
    mut lamps: Query<&mut PointLight, With<Lamp>>,
    mut haze: Query<&mut Transform, (With<Haze>, Without<Mote>)>,
    mut nightly: Query<(&mut Visibility, Has<Mote>), With<ByNight>>,
    mut motes: Query<(&Mote, &mut Transform), Without<Surface>>,
) {
    let Ok((mut well, at)) = wells.single_mut() else { return };
    let night = now.stars.clamp(0.0, 1.0);
    let Ok(eye) = eye.single() else { return };
    let from_here = eye.translation() - at.translation();
    if let Some(level) = area.as_ref().and_then(|a| tide.level(a)) {
        for mut face in &mut surfaces {
            // As high as `Seas::surface` says it is, to whoever swims.
            face.translation.y = level - 0.01 - at.translation().y;
        }
    }
    let far = ((from_here.length() - FAR[0]) / (FAR[1] - FAR[0])).clamp(0.0, 1.0);
    let far = far * far * (3.0 - 2.0 * far);
    // A changed paint is sent to the card anew, so only as the night comes and goes.
    if (well.shown - night).abs() > 0.02 || (well.shown != night && (night == 0.0 || night == 1.0)) {
        well.shown = night;
        for (paint, full) in &well.lit {
            if let Some(mut paint) = painted.get_mut(paint) {
                paint.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * (*full * strength(night));
            }
        }
        for mut lamp in &mut lamps {
            lamp.intensity = LAMP[1] * night;
        }
    }
    let air = night * (1.0 + (FARTHER.z - 1.0) * far);
    if (well.airy - air).abs() > 0.04 || (well.airy != air && air == 0.0) {
        well.airy = air;
        if let Some(mut paint) = looks.get_mut(&well.air) {
            paint.base_color = Color::linear_rgb(air, air, air);
        }
    }
    let near = from_here.length() < MOTES_SEEN;
    for (mut seen, is_mote) in &mut nightly {
        seen.set_if_neq(if night > 0.02 && (near || !is_mote) { Visibility::Inherited } else { Visibility::Hidden });
    }
    // In the well's own bearings from here on, for it is turned itself.
    let from_here = at.rotation().inverse() * from_here;
    // It turns about the upright only: a haze that leans would dip into the stones.
    for mut haze in &mut haze {
        haze.rotation = Quat::from_rotation_y(from_here.x.atan2(from_here.z));
        let grown = Vec2::ONE.lerp(FARTHER.xy(), far);
        haze.scale = Vec3::new(HAZE[1] * grown.x, HAZE[2] * grown.y, 1.0);
        // Its foot stays where it is.
        haze.translation.y = HAZE[0] + HAZE[2] * (grown.y - 1.0) * 0.8;
    }
    if !near {
        return;
    }
    let seconds = time.elapsed_secs_wrapped();
    if night <= 0.02 {
        return;
    }
    for (i, mut its) in &mut motes {
        let (at, size) = mote(i.0, seconds);
        // It faces whoever looks.
        let towards = (from_here - at).normalize_or(Vec3::Z);
        *its = Transform { translation: at, rotation: Quat::from_rotation_arc(Vec3::Z, towards), scale: Vec3::splat(size * 0.024) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_glows_by_day_and_more_at_night() {
        assert!(strength(0.0) > 0.2 && strength(0.0) < 0.6);
        assert_eq!(strength(1.0), 1.0);
    }

    #[test]
    fn the_wall_keeps_one_out_and_the_gap_lets_one_in() {
        assert!(WALL[2] > 0.72, "the body steps on to anything up to some 72 cm");
        assert!(GAP[1] > 0.45, "a body is 60 cm wide");
        // The land's last pieces end under the wall and the flags, never in the shaft or in the grass.
        assert!(OPEN - 0.36 > WALL[0] && OPEN + 0.36 < FLAGS[0] - 0.2);
    }

    #[test]
    fn one_gets_out_at_every_tide() {
        // The ground lies 0.95 over the middle of the sea, which goes half a metre up and down.
        let low = -0.95 - 0.55;
        assert!(low - tread(STEPS - 1) > 0.6 && low - tread(STEPS - 1) < 1.3, "one swims on to the last step and stands");
        assert!(RISE < 0.42 && GAP[0] - tread(0) < 0.42, "and each is one step");
        assert!(TURN * STEPS as f32 <= TAU / 2.0, "nothing hangs over one's head");
        assert!(TREAD[1] - TREAD[0] > 0.7);
    }

    #[test]
    fn motes_come_out_of_the_water_and_go_out_unseen() {
        for i in 0..MOTES {
            for step in 0..600 {
                let (at, size) = mote(i, step as f32 * 0.25);
                assert!((0.0..=1.0).contains(&size), "{size}");
                assert!(at.y >= RISES[0] - 0.01 && at.y <= RISES[1] + 0.01);
                assert!(Vec2::new(at.x, at.z).length() < WALL[0], "it stays over the well");
            }
        }
    }
}
