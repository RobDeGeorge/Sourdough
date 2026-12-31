//! What is seen of the Skimmer: `assets/things/skimmer.glb` from `blender/skimmer.py`, hung under her in the place of the stand-in.
//! How she is put together is in `assets_src/models/skimmer/README.md`. Switch `skimmer_model`.
//! Her handlebar turns with the `Bar` of `skimmer.rs`, whose post is where the model has it.

use avian3d::prelude::*;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::contact::{Rods, rod};
use super::day::Now;
use super::lights::SHADOW_ONLY;
use super::merge::Alone;
use super::painted::{Kind, Painted, PaintedLight};
use super::ship_lights::Nozzle;
use super::skimmer::{Bar, Skimmer, StandIn};
use crate::area::CurrentArea;
use crate::player::{Player, PlayerCamera};
use crate::switches::switched_on;

const MODEL: &str = "things/skimmer.glb";
/// Beyond this she is a plainer copy of herself, and it stays so for this much nearer.
const PLAINER: f32 = 30.0;
const SLACK: f32 = 1.5;
/// Her skids are drawn up so far, into her hull, and are gone from sight there.
const DRAWN_UP: f32 = 0.27;
/// How fast the fan turns at full power, radians a second: thirteen blades, faster would seem to stand still at sixty pictures.
const SPINS: f32 = 11.0;
/// Her lamp: how strong in candela, how far, how wide, and how far it is tipped down: from her bow its middle meets level ground
/// and sea some twenty metres ahead.
const LAMP: f32 = 2.5e6;
const REACHES: f32 = 70.0;
const CONE: [f32; 2] = [0.08, 0.25];
const TIPPED: f32 = 0.055;
const WARM: Vec3 = Vec3::new(1.0, 0.80, 0.52);
/// And a wide, soft light on the ground from some three metres on, or one would not see a rock coming: her hull hides what the beam
/// lights near by. It hangs higher than the lamp, where nobody sees it: from low over the grass the ground gets next to nothing.
/// The sea does not know of it.
const FLOOD: f32 = 4.5e5;
const FLOODS: [f32; 2] = [0.15, 0.62];
const FLOOD_TIPPED: f32 = 0.20;
const FLOOD_OVER: f32 = 1.7;
/// How far to either side of the bow it looks for what would burn white in it, in radians.
const BESIDE: f32 = 0.30;
/// What something square in its way gets at most, in lux: a rock close in front would be a white disc.
const SQUARE: f32 = 4000.0;
/// The same light on the sea, which has its own shader: how strong as `Ocean::beam` counts, and where it has faded out.
const ON_WATER: f32 = 1000.0;
const FADES: f32 = 62.0;

/// Her lamp as the sea has to be told of it, while it burns. There is room for one there, and the ship's gives way: nobody rides
/// the one and flies the other.
#[derive(Resource, Default)]
pub(super) struct OnTheSea(pub Option<[Vec4; 3]>);

/// How strong it may shine at what is `off` metres ahead and struck so `square`: 1 is a wall, near 0 sand that is only grazed.
fn dimmed(most: f32, off: f32, square: f32) -> f32 {
    most.min(SQUARE / square.clamp(0.05, 1.0) * off.max(2.0).powi(2))
}

/// Which way it shines: along her bow, but level however she pitches and leans, or its light would swing over the sea.
fn shines(her: Quat, tipped: f32) -> Quat {
    let bow = (her * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
    Transform::default().looking_to(bow, Vec3::Y).rotation * Quat::from_rotation_x(-tipped)
}

/// Her model, until it is there; `None` after it came to nothing.
#[derive(Default)]
enum Waits {
    #[default]
    Unasked,
    For(Handle<Gltf>),
    Lost,
}

/// She has her body, and how her parts stand: the fan, the skids, the fire as it was last painted, seen from afar.
#[derive(Component)]
struct Dressed {
    fire: Option<Handle<Painted>>,
    turned: f32,
    up: f32,
    shone: f32,
    afar: bool,
    /// How strong her lamp may shine just now, in candela, and the wide light.
    lamp: f32,
    flood: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Fan,
    Skids,
    Lamp,
    Flood,
}

/// Drawn near by, or from afar.
#[derive(Component)]
struct Seen {
    afar: bool,
}

pub struct SkimmerModelPlugin;

impl Plugin for SkimmerModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnTheSea>().add_systems(Update, (dress.run_if(switched_on("skimmer_model")), work).chain().in_set(crate::state::Playing));
    }
}

/// Puts her together once all of her has arrived.
fn dress(
    mut commands: Commands,
    mut waits: Local<Waits>,
    bare: Query<(Entity, &Children), (With<Skimmer>, Without<Dressed>)>,
    bars: Query<Entity, With<Bar>>,
    mut stand_ins: Query<(Entity, &mut Visibility), With<StandIn>>,
    (assets, area): (Res<AssetServer>, Res<CurrentArea>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    looks: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Some((her, parts)) = bare.iter().next() else { return };
    let model = match &*waits {
        Waits::Unasked => {
            *waits = Waits::For(assets.load(MODEL));
            return;
        }
        Waits::For(model) => model.clone(),
        Waits::Lost => return,
    };
    let root = if assets.is_loaded_with_dependencies(&model) {
        gltfs.get(&model).and_then(|gltf| Some((gltf, nodes.get(gltf.named_nodes.get("Skimmer")?)?)))
    } else if assets.load_state(&model).is_failed() {
        None
    } else {
        return;
    };
    let Some((gltf, root)) = root else {
        error!("{MODEL} has no Skimmer in it: she stays a stand-in");
        *waits = Waits::Lost;
        for (_, mut shown) in &mut stand_ins {
            *shown = Visibility::Inherited;
        }
        return;
    };
    // Another area, another one of her: then all is there already.
    let paints: HashMap<AssetId<GltfMaterial>, Handle<Painted>> = gltf
        .named_materials
        .iter()
        .filter_map(|(name, handle)| {
            // The loader keeps what the engine paints with under a name of its own.
            let index = gltf.materials.iter().position(|m| m == handle)?;
            let look = assets.get_handle::<StandardMaterial>(format!("{MODEL}#Material{index}/std")).and_then(|h| looks.get(&h)).cloned();
            let Some(mut base) = look else {
                warn!("the skimmer's paint {name} is missing");
                return None;
            };
            base.fog_enabled = false;
            if &**name == "Petrel_Glow" {
                base.emissive = LinearRgba::BLACK;
            }
            let mut light = PaintedLight::new(&area, Kind::Plain);
            if &**name == "Emissive_Fresnel" {
                light.lit_at_dusk();
            }
            Some((handle.id(), painted.add(Painted { base, extension: light })))
        })
        .collect();
    let fire = gltf.named_materials.get("Petrel_Glow").and_then(|h| paints.get(&h.id())).cloned();

    for (old, _) in &stand_ins {
        commands.entity(old).despawn();
    }
    let bar = parts.iter().find(|p| bars.contains(*p));
    let mut todo: Vec<(Entity, Handle<GltfNode>)> = root.children.iter().map(|c| (her, c.clone())).collect();
    while let Some((parent, handle)) = todo.pop() {
        let Some(node) = nodes.get(&handle) else { continue };
        let name = node.name.as_str();
        // The bar's own node is there already, and turns.
        let object = match bar.filter(|_| name == "Skim_Bar") {
            Some(bar) => bar,
            None => commands.spawn((Name::new(node.name.clone()), node.transform, Visibility::default(), ChildOf(parent))).id(),
        };
        match name {
            "Skim_Fan" => _ = commands.entity(object).insert(Part::Fan),
            "Skim_Skids" => _ = commands.entity(object).insert(Part::Skids),
            "Skim_Lamp" => {
                let light = SpotLight { color: Color::linear_rgb(WARM.x, WARM.y, WARM.z), intensity: 0.0, range: REACHES, inner_angle: CONE[0], outer_angle: CONE[1], shadow_maps_enabled: false, ..default() };
                let flood = SpotLight { range: 30.0, inner_angle: FLOODS[0], outer_angle: FLOODS[1], ..light };
                commands.spawn((Part::Lamp, light, Transform::default(), Visibility::Hidden, ChildOf(object)));
                commands.spawn((Part::Flood, flood, Transform::default(), Visibility::Hidden, ChildOf(object)));
            }
            _ => {}
        }
        let afar = name.starts_with("Skim_Plain_");
        for piece in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = piece.material.as_ref().and_then(|m| paints.get(&m.id())).or(fire.as_ref().filter(|_| name == "Skim_Shade")) else { continue };
            let mut one = commands.spawn((Mesh3d(piece.mesh.clone()), MeshMaterial3d(paint.clone()), Alone, Transform::default(), ChildOf(object)));
            // `Skim_Shade` throws the shadow for all of her.
            if name == "Skim_Shade" {
                one.insert(SHADOW_ONLY);
            } else if name == "Skim_Skids" {
                // They throw their own, for they are drawn up: without it she seemed to float a hand above the sand.
                one.insert((Seen { afar }, Visibility::Inherited));
            } else {
                one.insert((Seen { afar }, if afar { Visibility::Hidden } else { Visibility::Inherited }, NotShadowCaster));
            }
        }
        todo.extend(node.children.iter().map(|c| (object, c.clone())));
    }
    commands.entity(her).insert(Dressed { fire, turned: 0.0, up: 0.0, shone: 0.0, afar: false, lamp: LAMP, flood: FLOOD });
}

/// How bright the fire in her nozzle is: `power` 0 to 1, `push` as in [`Nozzle`].
fn fire(power: f32, push: f32) -> f32 {
    power * power * (0.35 + 1.35 * push.clamp(0.0, 1.3))
}

/// Her moving parts. All of it rests while she does.
fn work(
    time: Res<Time>,
    now: Option<Res<Now>>,
    camera: Single<&GlobalTransform, With<PlayerCamera>>,
    mut hers: Query<(Entity, &GlobalTransform, &mut Dressed)>,
    nozzles: Query<(&Nozzle, &ChildOf)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&mut SpotLight>), Without<Seen>>,
    mut pieces: Query<(&Seen, &mut Visibility), Without<Part>>,
    mut painted: ResMut<Assets<Painted>>,
    (space, player): (SpatialQuery, Option<Single<Entity, With<Player>>>),
    (mut sea, mut rods): (ResMut<OnTheSea>, ResMut<Rods>),
) {
    sea.0 = None;
    if !rods.0.is_empty() {
        rods.0.clear();
    }
    let Some((her, at, mut is)) = hers.iter_mut().next() else { return };
    let Some((nozzle, _)) = nozzles.iter().find(|n| n.1.parent() == her) else { return };
    let (dt, power) = (time.delta_secs(), nozzle.power);
    let far = camera.translation().distance(at.translation());
    let afar = far >= if is.afar { PLAINER } else { PLAINER + SLACK };
    if afar != is.afar {
        is.afar = afar;
        for (piece, mut shown) in &mut pieces {
            shown.set_if_neq(if piece.afar == afar { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    let up = if power > 0.6 { 1.0 } else { 0.0 };
    is.up += (up - is.up).clamp(-dt * 1.6, dt * 1.6);
    is.turned = (is.turned + SPINS * power * dt).rem_euclid(std::f32::consts::TAU);
    let lit = now.map_or(0.0, |n| n.lamps[0]) * power;
    let drawn = super::gait::smooth(0.0, 1.0, is.up);
    for (part, mut to, mut shown, light) in &mut parts {
        match part {
            Part::Fan => _ = to.map_unchanged(|t| &mut t.rotation).set_if_neq(Quat::from_rotation_z(is.turned)),
            Part::Skids => {
                _ = to.map_unchanged(|t| &mut t.translation.y).set_if_neq(HANGS + DRAWN_UP * drawn);
                shown.set_if_neq(if is.up < 1.0 { Visibility::Inherited } else { Visibility::Hidden });
            }
            Part::Lamp => {
                shown.set_if_neq(if lit > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
                if lit <= 0.02 {
                    continue;
                }
                let turn = shines(at.rotation(), TIPPED);
                to.rotation = at.rotation().inverse() * turn;
                let (from, way) = (at.transform_point(BULB), Dir3::new(turn * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z));
                let filter = SpatialQueryFilter::from_excluded_entities(player.iter().map(|p| **p)).with_mask(LayerMask::DEFAULT);
                let may = space.cast_ray(from, way, REACHES, true, &filter).map_or(LAMP, |h| dimmed(LAMP, h.distance, h.normal.dot(*way).abs()));
                // Dims quickly, comes back slowly: rocks passing in front do not make it flicker.
                let quick = if may < is.lamp { 14.0 } else { 2.0 };
                is.lamp += (may - is.lamp) * (1.0 - (-quick * dt).exp());
                if let Some(mut light) = light {
                    light.intensity = 4.0 * std::f32::consts::PI * is.lamp * lit;
                }
                sea.0 = Some([from.extend(ON_WATER * lit * is.lamp / LAMP), way.extend(CONE[1].cos()), WARM.extend(FADES)]);
            }
            Part::Flood => {
                shown.set_if_neq(if lit > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
                if lit <= 0.02 {
                    continue;
                }
                let level = shines(at.rotation(), 0.0);
                let bulb = at.transform_point(BULB);
                *to = Transform::from_translation(at.rotation().inverse() * Vec3::Y * FLOOD_OVER).with_rotation(at.rotation().inverse() * shines(at.rotation(), FLOOD_TIPPED));
                let filter = SpatialQueryFilter::from_excluded_entities(player.iter().map(|p| **p)).with_mask(LayerMask::DEFAULT);
                let may = [-BESIDE, 0.0, BESIDE].into_iter().fold(FLOOD, |least, aside| {
                    let way = Dir3::new(level * Quat::from_rotation_y(aside) * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z);
                    space.cast_ray(bulb, way, 12.0, true, &filter).map_or(least, |h| least.min(dimmed(FLOOD, h.distance, h.normal.dot(*way).abs())))
                });
                let quick = if may < is.flood { 14.0 } else { 2.0 };
                is.flood += (may - is.flood) * (1.0 - (-quick * dt).exp());
                if let Some(mut light) = light {
                    light.intensity = 4.0 * std::f32::consts::PI * is.flood * lit;
                }
            }
        }
    }
    // Without a dark line where the skids touch she seems to float, for the sun's shadow is too coarse for them.
    let near = ((1.0 - far / SHADED) * 3.0).clamp(0.0, 1.0) * (1.0 - drawn);
    if near > 0.05 {
        rods.0.extend(RODS.map(|(x, y, round)| rod(at.transform_point(Vec3::new(x, y, -1.20)), at.transform_point(Vec3::new(x, y, 1.33)), round * near)));
    }
    let flickers = 1.0 + 0.09 * (time.elapsed_secs() * 23.0).sin();
    let glow = fire(power, nozzle.push) * flickers;
    if (glow - is.shone).abs() > 0.01 || glow == 0.0 && is.shone != 0.0 {
        is.shone = glow;
        if let Some(mut paint) = is.fire.as_ref().and_then(|f| painted.get_mut(f)) {
            paint.base.emissive = LinearRgba::rgb(0.7 * glow, 2.6 * glow, 6.0 * glow);
        }
    }
}

/// What darkens the ground under her, from bow to stern: how far aside, how high, how thick. Both skids, and her hull.
const RODS: [(f32, f32, f32); 3] = [(0.30, 0.08, 0.085), (-0.30, 0.08, 0.085), (0.0, 0.42, 0.20)];
/// And from how near one sees it.
const SHADED: f32 = 16.0;
/// Where the bulb is, in her own space: the model's `Skim_Lamp`.
const BULB: Vec3 = Vec3::new(0.0, 0.548, -2.455);
/// Where the node of the skids is, as she stands.
const HANGS: f32 = 0.30;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::skimmer::{GRIPS, MOUTH, POST};

    fn node(name: &str) -> (Vec3, serde_json::Value) {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(MODEL)).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let all: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let one = all["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("{name} is missing")).clone();
        let at = |i: usize| one["translation"][i].as_f64().unwrap_or(0.0) as f32;
        (Vec3::new(at(0), at(1), at(2)), one)
    }

    /// The sums of `skimmer.rs` and the model speak of the same places.
    #[test]
    fn the_model_fits_what_she_is_steered_by() {
        assert!(node("Skim_Bar").0.distance(POST) < 1e-3);
        assert!(node("Skim_Jet").0.distance(MOUTH) < 1e-3);
        for (name, grip) in ["Skim_Grip_L", "Skim_Grip_R"].into_iter().zip(GRIPS) {
            assert!((node(name).0 + POST).distance(grip) < 1e-3, "{name}");
        }
        assert!((node("Skim_Skids").0.y - HANGS).abs() < 1e-3);
        for name in ["Skim_Hull", "Skim_Plain_Hull", "Skim_Fan", "Skim_Glow", "Skim_Screen", "Skim_Shade"] {
            assert!(node(name).1["mesh"].is_u64(), "{name} has no shape");
        }
        assert!(node("Skim_Lamp").0.distance(BULB) < 1e-3);
    }

    #[test]
    fn her_lamp_lies_on_the_sea_ahead_however_she_pitches() {
        for (nose, roll) in [(0.0, 0.0), (0.3, 0.0), (-0.2, 0.4)] {
            let way = shines(Quat::from_euler(EulerRot::YXZ, 0.7, nose, roll), TIPPED) * Vec3::NEG_Z;
            // From where the bulb is as she hovers, 1.1 m up.
            let lands = way.with_y(0.0).length() / -way.y * 1.1;
            assert!((15.0..30.0).contains(&lands), "{lands} m ahead");
            let bow = Quat::from_rotation_y(0.7) * Vec3::NEG_Z;
            assert!(way.with_y(0.0).normalize().dot(bow) > 0.98);
        }
    }

    /// What level ground gets straight ahead, from the light that hangs over the bow: about what the full moon gives, or more.
    #[test]
    fn the_ground_is_lit_from_near_by_on() {
        let high = 1.1 + FLOOD_OVER;
        let gets = |ahead: f32, aside: f32| {
            let to = Vec3::new(aside, -high, -ahead);
            let off = to.angle_between(Quat::from_rotation_x(-FLOOD_TIPPED) * Vec3::NEG_Z);
            let cone = ((off.cos() - FLOODS[1].cos()) / (FLOODS[0].cos() - FLOODS[1].cos())).clamp(0.0, 1.0);
            FLOOD * cone * cone / to.length_squared() * high / to.length()
        };
        for ahead in [4.0, 5.0, 6.0, 7.0] {
            assert!((2200.0..7000.0).contains(&gets(ahead, 0.0)), "{} lux at {ahead} m", gets(ahead, 0.0));
        }
        assert!(gets(6.0, 2.0) > 1500.0, "{} lux beside", gets(6.0, 2.0));
        assert!(gets(1.5, 0.0) < 500.0, "not on her own bow");
    }

    #[test]
    fn a_rock_in_front_does_not_burn_white() {
        assert!(dimmed(LAMP, 20.0, 0.055) == LAMP);
        for off in [2.0, 6.0, 15.0] {
            assert!(dimmed(LAMP, off, 1.0) / (off * off) <= SQUARE + 0.1);
        }
    }

    /// Bevy finds two queries that want the same thing only when the system is first made ready, in the game.
    #[test]
    fn what_the_systems_ask_for_does_not_clash() {
        let mut world = World::new();
        IntoSystem::into_system(dress).initialize(&mut world);
        IntoSystem::into_system(work).initialize(&mut world);
    }

    #[test]
    fn her_fire_is_out_with_the_engine_and_brighter_with_the_burner() {
        assert_eq!(fire(0.0, 1.0), 0.0);
        assert!(fire(1.0, 0.2) > 0.3 && fire(1.0, 1.2) > 2.0 * fire(1.0, 0.2));
    }
}
