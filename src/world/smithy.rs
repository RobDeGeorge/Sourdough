//! The smithy in the workshop's open shed (note 61): one file, `assets/things/smithy.glb`, in the yard's own measures,
//! so it stands where the yard does. The fire on the hearth is `Hearth` (`fire.rs` draws it, `smoke.rs` sends its smoke
//! up the pipe). What is called `Solid_...` is never drawn, only bumped into. The empties `Rack_...` say where a weapon
//! hangs on the rack: whoever makes the weapons asks `Peg`.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::fire::Hearth;
use super::tiles::{Land, Plan};
use super::lights::FIRELIT;
use super::origin::Origin;
use super::painted::Painted;
use super::yard;
use crate::world::layers::Layer;
use crate::area::{AreaHandles, CurrentArea, InArea, Places};
use crate::messages::ToUi;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/smithy.glb";
const GLOW: Color = Color::linear_rgb(1.0, 0.42, 0.11);
/// The mouth of the pipe over the roof, from the middle of the yard.
const PIPE: Vec3 = Vec3::new(-0.60, 4.86, 7.35);
/// How much the coals glow, and the light they throw.
const EMBER: f32 = 1300.0;
const LIGHT: (f32, f32) = (130_000.0, 6.0);
/// Neither light throws shadows, so neither may reach the far side of a wall. The larger is a cone out of the hearth into
/// the shed, to the smith and the anvil; the lesser is for the hood and the wall by the fire.
const WAY: Vec3 = Vec3::new(-0.80, 0.0, -0.60);
const HALF_CONE: f32 = 1.12;
const NEAR: (f32, f32) = (8_000.0, 1.05);
/// Where the coals are heard from, above the flame: that stands within the forge's own solid shape, and its stone would swallow
/// every way out (`real_space`).
const HEARD: Vec3 = Vec3::new(0.0, 0.25, 0.0);
/// Metres from which tongs and hammers cannot be made out.
const SMALL: f32 = 45.0;

pub struct SmithyPlugin;

impl Plugin for SmithyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, breathe);
    }
}

/// A place on the rack, by the name of what hangs there: "Sword", "Axe", "Hammer", "Fourth". Its `Transform` is the
/// weapon's own, in the world: up along the weapon, edge to the side.
#[derive(Component, Debug)]
#[allow(dead_code)]
pub(super) struct Peg(pub String);

/// The light of the coals, and what glows.
#[derive(Component)]
struct Coals(Handle<Painted>);

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("yard") && switches.on("smithy") {
        commands.insert_resource(Coming(assets.load(MODEL)));
    }
}

fn small(name: &str) -> bool {
    matches!(name, "Forge_Tools" | "Anvil_Hammer" | "Smithy_Shovel" | "Smithy_Bars" | "Smithy_Wall")
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, origin): (Res<Land>, Res<Assets<Plan>>, Res<Origin>),
    (handles, named): (Res<AreaHandles>, Res<Assets<Places>>),
    (area, switches): (Res<CurrentArea>, Res<Switches>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(named)) = (gltfs.get(&coming.0), plans.get(&land.plan), named.get(&handles.places)) else { return };
    commands.remove_resource::<Coming>();
    let Some((at, place)) = yard::stands(plan, named, &origin) else { return };

    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let ember = gltf.named_materials.get("Smithy_Ember").and_then(|m| paints.get(&m.id())).cloned();
    for paint in paints.values() {
        if let Some(mut paint) = painted.get_mut(paint) {
            paint.extension.under_roof(at + yard::SHED[0], yard::SHED[1]);
        }
    }
    if let Some(mut own) = ember.as_ref().and_then(|e| painted.get_mut(e)) {
        own.extension.surface.by_itself();
        own.base.emissive_exposure_weight = 1.0;
        own.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * EMBER;
    }
    // The water in the tub has the coal's paint in the file. As dull as that it shone like milk in low light: water is
    // smooth, and mirrors the dark roof over it, not the sky.
    let water = gltf.named_materials.get("Smithy_Coal").and_then(|m| paints.get(&m.id())).and_then(|p| painted.get(p)).cloned();
    let water = water.map(|mut own| {
        own.base.base_color = Color::linear_rgb(0.25, 0.30, 0.32);
        (own.base.perceptual_roughness, own.base.reflectance) = (0.12, 0.15);
        painted.add(own)
    });
    let smithy = commands.spawn(((InArea, Layer::Buildings), Name::new("Smithy"), Switch::new("smithy"), Transform::from_translation(place), Visibility::default())).id();
    let mut solid = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        if let Some(what) = name.strip_prefix("Rack_") {
            commands.spawn(((InArea, Layer::Buildings), Name::new(node.name.clone()), Peg(what.into()), Transform::from_translation(place) * node.transform));
        }
        if let ("Forge_Flame", Some(ember)) = (name, &ember) {
            let fire = place + node.transform.translation;
            commands.spawn((
                (InArea, Layer::Buildings),
                Name::new("Forge_Flame"),
                Switch::new("smithy"),
                Hearth { chimney: place + PIPE, sparks: 0.7 },
                Coals(ember.clone()),
                super::hearing::Hum { what: "forge", at: HEARD, reach: 3.0, loud: 1.0 },
                PointLight { color: GLOW, intensity: NEAR.0, range: NEAR.1, radius: 0.10, shadow_maps_enabled: false, ..default() },
                FIRELIT,
                Transform::from_translation(fire),
                Visibility::default(),
            ));
            commands.spawn((
                (InArea, Layer::Buildings),
                Name::new("Forge_Glow"),
                Switch::new("smithy"),
                SpotLight { color: GLOW, intensity: LIGHT.0, range: LIGHT.1, radius: 0.12, inner_angle: 0.45, outer_angle: HALF_CONE, shadow_maps_enabled: false, ..default() },
                FIRELIT,
                Transform::from_translation(fire).looking_to(WAY, Vec3::Y),
                Visibility::default(),
            ));
        }
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            if name.starts_with("Solid_") {
                if let Some(shell) = meshes.get(&part.mesh).and_then(Collider::convex_hull_from_mesh) {
                    commands.spawn((RigidBody::Static, shell, Name::new(node.name.clone()), node.transform, ChildOf(smithy)));
                    solid += 1;
                }
                continue;
            }
            // The plain shapes are smaller than these two: one went through the horn and into the upper half of the bellows (note 188).
            if matches!(name, "Anvil" | "Bellows") && switches.on("still_solid") && let Some(shell) = meshes.get(&part.mesh).and_then(Collider::trimesh_from_mesh) {
                commands.spawn((RigidBody::Static, shell, Name::new(format!("Solid_{name}_Itself")), node.transform, ChildOf(smithy)));
                solid += 1;
            }
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let paint = water.as_ref().filter(|_| name == "Quench_Water").unwrap_or(paint);
            let mut piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, FIRELIT.with(0), ChildOf(smithy)));
            if small(name) {
                piece.insert((VisibilityRange::abrupt(0.0, SMALL), NotShadowCaster));
            } else if matches!(name, "Forge_Fire" | "Forge_Coal" | "Quench_Water") {
                piece.insert(NotShadowCaster);
            }
        }
    }
    info!("smithy: stands at {place:.1}, {solid} solid parts");
}

/// Between 0.7 and 1.3: slow, as the draught in the pipe comes and goes, with a flutter on it.
fn draught(t: f32) -> f32 {
    1.0 + 0.10 * (t * 0.9).sin() + 0.07 * (t * 2.3 + 1.0).sin() + 0.07 * (t * 9.7).sin() + 0.045 * (t * 15.1 + 2.0).sin()
}

fn breathe(time: Res<Time>, mut painted: ResMut<Assets<Painted>>, mut coals: Query<(&Coals, &mut PointLight, &mut super::hearing::Hum, &InheritedVisibility)>, mut cones: Query<(&mut SpotLight, &InheritedVisibility, &Name)>, mut told: Local<f32>, mut said: MessageReader<ToUi>, mut blown: Local<f32>) {
    if coals.is_empty() {
        return;
    }
    // Whoever strikes the bellows blows into it: it flares, and takes some seconds to calm down.
    if said.read().any(|s| matches!(s, ToUi::Happens { what: "bellows", .. })) {
        *blown = 1.0;
    }
    *blown *= (-time.delta_secs() / 1.4).exp();
    let calm = draught(time.elapsed_secs_wrapped());
    let now = calm + 0.7 * *blown;
    for (mut light, shown, _) in cones.iter_mut().filter(|(_, _, name)| name.as_str() == "Forge_Glow") {
        light.intensity = if shown.get() { LIGHT.0 * now } else { 0.0 };
    }
    for (coals, mut light, mut hum, shown) in &mut coals {
        // It roars as it glows.
        hum.loud = 0.8 * calm * calm;
        light.intensity = if shown.get() { NEAR.0 * now } else { 0.0 };
        // Telling a paint anew is dear, so only when one would see it.
        if (now - *told).abs() > 0.03 {
            *told = now;
            if let Some(mut paint) = painted.get_mut(&coals.0) {
                paint.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * (EMBER * now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn model() -> Value {
        let file = std::fs::read(format!("assets/{MODEL}")).unwrap();
        let long = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&file[20..20 + long]).unwrap()
    }

    fn at(node: &Value) -> Vec3 {
        let t: Vec<f32> = node["translation"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap() as f32).collect()).unwrap_or(vec![0.0; 3]);
        Vec3::new(t[0], t[1], t[2])
    }

    #[test]
    fn the_file_has_what_the_game_asks_for() {
        let model = model();
        let nodes = model["nodes"].as_array().unwrap();
        let find = |name: &str| nodes.iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("no {name}"));
        for name in ["Forge_Fire", "Forge_Flame", "Rack_Sword", "Rack_Axe", "Rack_Hammer", "Solid_Forge", "Solid_Rack", "Forge_Tools", "Anvil_Hammer"] {
            find(name);
        }
        assert!(model["materials"].as_array().unwrap().iter().any(|m| m["name"] == "Smithy_Ember"));
        // In the shed, all of it.
        let shed = [yard::SHED[0] - yard::SHED[1], yard::SHED[0] + yard::SHED[1]];
        for name in ["Forge_Flame", "Rack_Sword", "Rack_Hammer"] {
            let at = at(find(name)).xz();
            assert!(at.cmpgt(shed[0]).all() && at.cmplt(shed[1]).all(), "{name} at {at}");
        }
        // The pipe stands over its own fire.
        assert!(at(find("Forge_Flame")).xz().distance(PIPE.xz()) < 0.4);
    }

    #[test]
    fn a_weapon_on_the_rack_stands_upright() {
        for node in model()["nodes"].as_array().unwrap().iter().filter(|n| n["name"].as_str().is_some_and(|n| n.starts_with("Rack_"))) {
            let q: Vec<f32> = node["rotation"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let turned = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
            assert!((turned * Vec3::Y).y > 0.99);
            // Broadside to whoever stands before it.
            assert!((turned * Vec3::Z).x.abs() > 0.99);
        }
    }

    #[test]
    fn no_light_falls_on_the_far_side_of_a_wall() {
        let model = model();
        let fire = at(model["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Forge_Flame").unwrap());
        // Outside the boards, a hand's breadth on: the north wall, the back and the south wall. The front is open.
        let (lo, hi) = (yard::SHED[0] - yard::SHED[1] - 0.1, yard::SHED[0] + yard::SHED[1] + 0.1);
        for i in 0..2000 {
            let t = i as f32 / 1999.0;
            for spot in [Vec2::new(hi.x, lo.y + t * (hi.y - lo.y)), Vec2::new(lo.x + t * (hi.x - lo.x), hi.y), Vec2::new(lo.x, lo.y + t * (hi.y - lo.y))] {
                for high in [0.0, 1.0, 2.0] {
                    let to = Vec3::new(spot.x, high, spot.y) - fire;
                    let lit = to.length() < LIGHT.1 && to.normalize().dot(WAY.normalize()) > HALF_CONE.cos();
                    assert!(!lit, "the cone reaches {spot} at {high}");
                    assert!(to.length() > NEAR.1 * 0.8, "the glow reaches {spot}");
                }
            }
        }
    }

    /// Ears where the smith stands, and all that is solid here as boxes: the coals reach them straight.
    #[test]
    fn the_forge_is_not_swallowed_by_its_own_stone() {
        use nature_sound::rays::{Hit, Material, Source, Tracer};
        let model = model();
        let nodes = model["nodes"].as_array().unwrap();
        let flame = at(nodes.iter().find(|n| n["name"] == "Forge_Flame").unwrap());
        let corner = |a: &Value, which: &str| Vec3::from_array(std::array::from_fn(|i| a[which][i].as_f64().unwrap() as f32));
        let mut solid = Vec::new();
        for node in nodes.iter().filter(|n| n["name"].as_str().is_some_and(|n| n.starts_with("Solid_"))) {
            assert!(node.get("rotation").is_none() && node.get("scale").is_none(), "{} is turned: its box is another", node["name"]);
            for part in model["meshes"][node["mesh"].as_u64().unwrap() as usize]["primitives"].as_array().unwrap() {
                let shape = &model["accessors"][part["attributes"]["POSITION"].as_u64().unwrap() as usize];
                solid.push((at(node) + corner(shape, "min"), at(node) + corner(shape, "max")));
            }
        }
        assert!(solid.len() > 1);
        // As the game's own rays: whoever begins within something has met it at once.
        let world = |from: [f32; 3], way: [f32; 3], far: f32| {
            let (from, way) = (Vec3::from(from), Vec3::from(way));
            let met = |(lo, hi): &(Vec3, Vec3)| {
                let (a, b) = ((*lo - from) / way, (*hi - from) / way);
                let (near, off) = (a.min(b).max_element().max(0.0), a.max(b).min_element());
                (near <= off && near < far).then_some(near)
            };
            let distance = solid.iter().filter_map(met).min_by(f32::total_cmp)?;
            Some(Hit { distance, normal: (-way).to_array(), material: Material::ROCK, onward: None })
        };
        let straight = |place: Vec3, ear: Vec3| {
            let mut tracer = Tracer::new(17);
            for _ in 0..60 {
                tracer.listen(&world, ear.to_array(), &[Source { id: 1, at: place.to_array() }], 110, 1.0 / 60.0);
            }
            tracer.heard(1).map_or(0.0, |h| h.direct.gain[1] * ear.distance(place).max(1.0))
        };
        for ear in [Vec3::new(-2.2, 1.65, 7.3), Vec3::new(-2.6, 1.65, 6.2), Vec3::new(-3.6, 1.65, 7.8)] {
            let (now, before) = (straight(flame + HEARD, ear), straight(flame, ear));
            println!("{ear}: {now:.2}, from the flame itself {before:.2}");
            assert!(now > 0.8, "only {now} of the coals gets to {ear}");
        }
    }

    #[test]
    fn the_coals_never_go_out() {
        for i in 0..5000 {
            assert!((0.7..1.3).contains(&draught(i as f32 * 0.05)));
        }
    }
}
