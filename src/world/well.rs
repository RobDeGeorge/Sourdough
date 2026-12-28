//! The old well on the islet in the lagoon (note 58), whose water glows blue by itself, as plankton does: soft by day, at
//! night enough for the inside of its wall, the edge of the rim, the bars, the rope and the beam over it: light goes up. One file, `assets/things/well.glb`, set down on the place
//! that the land calls `well`. No lamp is spent on it: all these glow by their own paint. A breath of it lies on the
//! sand, a haze stands over the mouth, seen from the beach, and a few motes hang in it.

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
use super::tiles::{Land, Plan};
use super::yard;
use crate::area::{AreaHandles, CurrentArea, InArea, Lore};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/well.glb";
const PLACE: &str = "well";
/// The wall, and how high the stones on it lie; a post on each side, from the middle. As in the model.
const WALL: [f32; 2] = [0.94, 0.88];
const POST: Vec2 = Vec2::new(-0.916, -0.524);
/// How bright water and wall are at night, before the eye has got used to it, and what is left of that by day.
const WATER: f32 = 1700.0;
const STONE: f32 = 520.0;
/// The frame hangs in the middle of the light, and is what one sees of it from afar.
const FRAME: f32 = 1150.0;
const BY_DAY: f32 = 0.42;
/// The shimmer on the sand: from where to where, and its light by the wall. This is added to what is there.
const SAND: [f32; 2] = [0.93, 2.9];
const SHIMMER: Vec3 = Vec3::new(0.0010, 0.0065, 0.017);
/// Where a stone is gone from the ring on top, and most of the light comes out; elsewhere only this much of it.
const GAP: Vec2 = Vec2::new(0.498, -0.867);
const ELSEWHERE: f32 = 0.35;
/// The haze over the mouth: how high its middle, how wide and high it is, and its light there.
const HAZE: [f32; 3] = [0.95, 1.05, 0.85];
/// Between these distances the haze grows by so much, wide and high, and so much brighter: it beckons across the lagoon.
const FAR: [f32; 2] = [9.0, 26.0];
const FARTHER: Vec3 = Vec3::new(1.5, 2.4, 3.2);
const HAZE_LIGHT: Vec3 = Vec3::new(0.004, 0.030, 0.075);
/// Metres from which rope, weed and bars are not made out, from which a lighter copy does, and as far as motes are seen.
const SMALL: f32 = 40.0;
const PLAIN: f32 = 32.0;
const MOTES_SEEN: f32 = 30.0;
const MOTES: usize = 14;
/// From the water up to where the last of them goes out.
const RISE: [f32; 2] = [0.16, 1.75];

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

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("well") {
        commands.insert_resource(Coming(assets.load(MODEL)));
    }
}

#[derive(Component)]
struct Well {
    water: Option<Handle<Painted>>,
    /// All that the water lights: stone, wood, and iron with rope.
    lit: Vec<(Handle<Painted>, f32)>,
    air: Handle<StandardMaterial>,
    /// How far into the night they were last painted for.
    shown: f32,
    /// How bright the haze and the sparks were last made.
    airy: f32,
}

#[derive(Component)]
struct Surface;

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
    let slow = 17.0 + 14.0 * own(0.618);
    let along = (seconds / slow + own(0.414)).fract();
    let (turn, out) = (TAU * own(0.732) + (seconds * 0.11 + 5.0 * own(0.271)).sin() * 0.9, 0.12 + 0.38 * own(0.549) + 0.22 * along);
    let sway = Vec3::new((seconds * 0.43 + i as f32).sin(), 0.0, (seconds * 0.37 + 2.0 * i as f32).cos()) * 0.05;
    let shown = (along / 0.12).min((1.0 - along) / 0.35).clamp(0.0, 1.0);
    let twinkle = 0.75 + 0.25 * (seconds * (0.9 + own(0.183)) + i as f32 * 1.7).sin();
    (Vec3::new(turn.cos() * out, RISE[0] + (RISE[1] - RISE[0]) * along, turn.sin() * out) + sway, shown * twinkle)
}

/// Rings round the middle, lying flat: `(how far out, colour)` each. The colours are light that is added.
fn rings(sides: u32, stops: &[(f32, Vec3)], uneven: f32, share: impl Fn(Vec2) -> f32) -> Mesh {
    let (mut points, mut colours, mut faces) = (vec![], vec![], vec![]);
    let across = sides + 1;
    for (k, (out, colour)) in stops.iter().enumerate() {
        for i in 0..across {
            let a = (i % sides) as f32 / sides as f32 * TAU;
            // Not a drawn circle: light on sand has no edge, and is not as far on every side.
            let inner = if k == 0 { 0.0 } else { uneven };
            let out = out * (1.0 + inner * ((a * 3.0 + 0.7).sin() * 0.6 + (a * 5.0 + 2.1).sin() * 0.4));
            points.push([a.cos() * out, 0.0, a.sin() * out]);
            let colour = *colour * share(Vec2::from_angle(a));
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

fn shimmer() -> Mesh {
    const RINGS: usize = 9;
    let stops: Vec<_> = (0..=RINGS)
        .map(|k| {
            let k = k as f32 / RINGS as f32;
            (SAND[0] + (SAND[1] - SAND[0]) * k, SHIMMER * (1.0 - k).powf(2.4))
        })
        .collect();
    rings(48, &stops, 0.10, |way| {
        let k = ((way.dot(GAP) - 0.1) / 0.9).clamp(0.0, 1.0);
        ELSEWHERE + (1.0 - ELSEWHERE) * k * k * (3.0 - 2.0 * k)
    })
}

/// Bright in the middle and nothing at its edge; it stands upright and looks along z.
fn spark() -> Mesh {
    let light = Vec3::new(0.16, 0.72, 1.25);
    rings(10, &[(0.0, light), (0.30, light * 0.55), (0.60, light * 0.10), (1.0, Vec3::ZERO)], 0.0, |_| 1.0).rotated_by(Quat::from_rotation_x(TAU / 4.0))
}

/// Upright like a spark, and so soft that no edge shows.
fn haze_mesh() -> Mesh {
    const RINGS: usize = 8;
    let stops: Vec<_> = (0..=RINGS)
        .map(|k| k as f32 / RINGS as f32)
        .map(|k| (k, HAZE_LIGHT * (1.0 - k * k).powi(3)))
        .collect();
    rings(32, &stops, 0.0, |_| 1.0).rotated_by(Quat::from_rotation_x(TAU / 4.0))
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, origin): (Res<Land>, Res<Assets<Plan>>, Res<Origin>),
    (handles, lore): (Res<AreaHandles>, Res<Assets<Lore>>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, mut looks, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Painted>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(lore)) = (gltfs.get(&coming.0), plans.get(&land.plan), lore.get(&handles.lore)) else { return };
    commands.remove_resource::<Coming>();
    let (Some(at), Some(spot)) = (plan.place(PLACE), lore.places.get(PLACE)) else {
        warn!("no {PLACE} on this land, so none is set down");
        return;
    };
    let off = origin.here(IVec2::ZERO);
    // As in yard.rs: whoever goes there looks at a point one metre above the middle.
    let place = Vec3::new(at.x + off.x, spot.target[1] - 1.0, at.y + off.y);

    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let named = |name: &str| gltf.named_materials.get(name).and_then(|m| paints.get(&m.id())).cloned();
    let water = named("Well_Water");
    let lit: Vec<_> = [("Well_Stone", STONE), ("Well_Wood", FRAME), ("Well_Iron", STONE)].into_iter().filter_map(|(name, full)| Some((named(name)?, full))).collect();
    for paint in water.iter().chain(lit.iter().map(|(p, _)| p)) {
        if let Some(mut paint) = painted.get_mut(paint) {
            // Measured like all other light: see `light_as` in camp.rs.
            paint.base.emissive_exposure_weight = 1.0;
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
            InArea,
            Name::new("Well"),
            Switch::new("well"),
            Transform::from_translation(place),
            Visibility::default(),
            Well { water, lit, air: air.clone(), shown: -1.0, airy: -1.0 },
        ))
        .id();
    // Round and closed, up to over the bars: nobody falls in. The body steps on to what is lower than 72 cm.
    commands.spawn((RigidBody::Static, Collider::cylinder(WALL[0], WALL[1]), Name::new("Well_Shell"), Transform::from_xyz(0.0, WALL[1] / 2.0, 0.0), ChildOf(well)));
    for side in [-1.0, 1.0] {
        let at = Transform::from_xyz(POST.x * side, 0.9, POST.y * side);
        commands.spawn((RigidBody::Static, Collider::cylinder(0.08, 1.8), Name::new("Well_Post"), at, ChildOf(well)));
    }

    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let mut piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, ChildOf(well)));
            match name {
                "Well_Water" => piece.insert((Surface, NotShadowCaster)),
                "Well_Stone" | "Well_Frame" => piece.insert(VisibilityRange::abrupt(0.0, PLAIN)),
                n if n.ends_with("_Far") => piece.insert(VisibilityRange::abrupt(PLAIN, f32::INFINITY)),
                // The bars would throw a net of shadow on water that shines from below.
                "Well_Grating" | "Well_Weed" => piece.insert((VisibilityRange::abrupt(0.0, SMALL), NotShadowCaster)),
                _ => piece.insert(VisibilityRange::abrupt(0.0, SMALL)),
            };
        }
    }
    let unlit = (NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
    commands.spawn((Name::new("Well_Shimmer"), ByNight, Mesh3d(meshes.add(shimmer())), MeshMaterial3d(air.clone()), Transform::from_xyz(0.0, 0.03, 0.0), unlit.clone(), ChildOf(well)));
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
    mut surfaces: Query<&mut Transform, (With<Surface>, Without<Mote>, Without<Haze>)>,
    mut haze: Query<&mut Transform, (With<Haze>, Without<Mote>)>,
    mut nightly: Query<(&mut Visibility, Has<Mote>), With<ByNight>>,
    mut motes: Query<(&Mote, &mut Transform), Without<Surface>>,
) {
    let Ok((mut well, at)) = wells.single_mut() else { return };
    let night = now.stars.clamp(0.0, 1.0);
    let Ok(eye) = eye.single() else { return };
    let from_here = eye.translation() - at.translation();
    let far = ((from_here.length() - FAR[0]) / (FAR[1] - FAR[0])).clamp(0.0, 1.0);
    let far = far * far * (3.0 - 2.0 * far);
    // A changed paint is sent to the card anew, so only as the night comes and goes.
    if (well.shown - night).abs() > 0.02 || (well.shown != night && (night == 0.0 || night == 1.0)) {
        well.shown = night;
        for (paint, full) in well.water.iter().map(|p| (p, WATER)).chain(well.lit.iter().map(|(p, full)| (p, *full))) {
            if let Some(mut paint) = painted.get_mut(paint) {
                paint.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * (full * strength(night));
            }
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
    // It turns as it glows, too slowly to be seen turning; the wrapped clock would make it jump.
    for mut surface in &mut surfaces {
        surface.rotate_y(time.delta_secs() * 0.035);
    }
    if night <= 0.02 {
        return;
    }
    for (i, mut its) in &mut motes {
        let (at, size) = mote(i.0, seconds);
        // It faces whoever looks.
        let towards = (from_here - at).normalize_or(Vec3::Z);
        *its = Transform { translation: at, rotation: Quat::from_rotation_arc(Vec3::Z, towards), scale: Vec3::splat(size * 0.022) };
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
    fn nobody_steps_on_to_it_and_one_can_walk_round() {
        assert!(WALL[1] > 0.72, "the body steps on to anything up to some 72 cm");
        assert!(WALL[0] < 1.2 && POST.length() + 0.08 < 1.2);
    }

    #[test]
    fn motes_come_out_of_the_water_and_go_out_unseen() {
        for i in 0..MOTES {
            for step in 0..600 {
                let (at, size) = mote(i, step as f32 * 0.25);
                assert!((0.0..=1.0).contains(&size), "{size}");
                assert!(at.y >= RISE[0] - 0.01 && at.y <= RISE[1] + 0.01);
                assert!(Vec2::new(at.x, at.z).length() < 0.95, "it stays over the well");
            }
        }
    }

    #[test]
    fn the_shimmer_fades_out_before_its_edge() {
        let mesh = shimmer();
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!("no colours") };
        assert!(colours.last().unwrap()[2] < 1e-4 && colours.iter().any(|c| c[2] > 0.01));
        // Seen from above: its faces look up.
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        let Some(Indices::U32(faces)) = mesh.indices() else { panic!("no faces") };
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(points[faces[k] as usize]));
        assert!((b - a).cross(c - a).y > 0.0);
    }
}
