//! The camp on the knoll over the eastern sea (note 46): an old canvas tent one can creep into, with a bed, a rucksack and a
//! lantern that E lights, and a kettle over the fire. One file, `assets/things/camp.glb` from blender/camp.py.
//! The fire itself, its stones and the driftwood come with the land: `camp` in blender/set_in.py.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::air::unsteady;
use super::big_tent;
use super::collision;
use super::lamps::StandingLamp;
use super::lights::FIRELIT;
use super::origin::Origin;
use super::painted::Painted;
use super::tiles::{Land, Plan, Raw};
use super::yard;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/camp.glb";
/// The pan on its grate and the kettle's stone, about the middle of the fire: blender/pan.py.
const PAN: &str = "things/pan.glb";
/// What lies in the tent, about its middle: blender/tent_in.py. A piece named like one of camp.glb takes its place.
const WITHIN: &str = "things/tent_in.glb";
/// The kettle was modelled hanging 0.66 m over the fire. It stands on that stone now.
const KETTLE_DOWN: Vec3 = Vec3::new(-0.40, -0.568, -0.99);
/// Over the pan, from the fire's light: AT in blender/pan.py; the light hangs 0.53 m over the ground.
pub(super) const PAN_STEAMS: Vec3 = Vec3::new(0.468, -0.25, 0.189);
/// Half the tent, x and z: WIDE and LONG in blender/camp.py.
const HALF: Vec2 = Vec2::new(1.2, 1.35);
/// The light in the layout that is its fire; without it the land knows nothing of a camp.
pub(super) const FIRE: &str = "camp_fire";
/// From the fire to the middle of the tent, x and z: CAMP_FIRE and CAMP_TENT in blender/land/island.py.
const TENT: Vec2 = Vec2::new(-0.2, -4.8);
/// The lantern's flame from the middle of the tent: LAMP in blender/camp.py, whose y is our -z.
const LAMP: Vec3 = Vec3::new(-0.10, 0.135, -0.60);
pub(super) const LUMENS: f32 = 14_000.0;
/// Metres within which it throws shadows, and beyond which bed and ropes cannot be made out.
const SHADOWS_WITHIN: f32 = 14.0;
const SMALL: f32 = 55.0;
/// How bright the canvas is from within, where it is brightest.
const GLOW: f32 = 340.0;

pub struct CampPlugin;

impl Plugin for CampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, (set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)), burn));
    }
}

/// Rounds (x and z on the map, and how wide) where nothing grows: under the tent and so far about it that no leaf of
/// a mallow, which reaches out half a metre, comes near the cloth.
pub(super) fn kept_bare(area: &CurrentArea) -> impl Iterator<Item = (Vec2, f32)> {
    const WIDE: f32 = 1.3;
    let fire = area.layout.lights.iter().find(|l| l.name == FIRE).map(|l| Vec2::new(l.pos[0], l.pos[2]));
    fire.into_iter().flat_map(|fire| {
        let out = HALF - 0.33;
        (0..15).map(move |k| (fire + TENT + out * Vec2::new((k % 3) as f32 - 1.0, (k / 3) as f32 * 0.5 - 1.0), WIDE))
    })
}

/// The middle of the hall under the tent, x and z on the map.
pub(super) fn hall(area: &CurrentArea) -> Option<Vec2> {
    let fire = area.layout.lights.iter().find(|l| l.name == FIRE)?;
    Some(Vec2::new(fire.pos[0], fire.pos[2]) + TENT + Vec2::Y * big_tent::MIDDLE)
}

#[derive(Resource)]
struct Coming(Handle<Gltf>, Option<Handle<Gltf>>, Option<Handle<Gltf>>, Option<Handle<Gltf>>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("camp") && area.layout.lights.iter().any(|l| l.name == FIRE) {
        commands.insert_resource(Coming(assets.load(MODEL), switches.on("pan").then(|| assets.load(PAN)), switches.on("tent_in").then(|| assets.load(WITHIN)), switches.on("big_tent").then(|| assets.load(big_tent::THINGS))));
    }
}

/// The light of a lantern that stands by itself, and what glows with it. `yard.rs` has one too.
#[derive(Component)]
pub(super) struct TentLight {
    canvas: Option<Handle<Painted>>,
    glass: Option<Handle<Painted>>,
    lumens: f32,
    shown: f32,
}

/// What the lit canvas gives back.
#[derive(Component)]
struct FromTheCanvas;

/// Of the lantern's light.
const BACK: f32 = 0.22;

/// A small lantern's light at `flame` on `parent`: E and the hour turn it, `burn` does the rest.
pub(super) fn light_up(commands: &mut Commands, painted: &mut Assets<Painted>, parent: Entity, name: &'static str, flame: Vec3, canvas: Option<Handle<Painted>>, glass: Option<Handle<Painted>>) {
    light_as(commands, painted, parent, name, flame, [canvas, glass], (LUMENS, 5.0));
}

/// The same for one as bright as `lumens`, which reaches `range` metres.
pub(super) fn light_as(commands: &mut Commands, painted: &mut Assets<Painted>, parent: Entity, name: &'static str, flame: Vec3, [canvas, glass]: [Option<Handle<Painted>>; 2], (lumens, range): (f32, f32)) -> Entity {
    // Its glass goes by its own flame, not by the nearest of the lamps that painted.wesl knows.
    if let Some(mut glass) = glass.as_ref().and_then(|g| painted.get_mut(g)) {
        glass.extension.surface.by_itself();
    }
    // What they glow with is measured like all other light, before the eye has got used to it: left at 0, as a file from
    // Blender has it, it came out a thousand times too bright.
    for its in [&canvas, &glass].into_iter().flatten() {
        if let Some(mut its) = painted.get_mut(its) {
            its.base.emissive_exposure_weight = 1.0;
        }
    }
    commands.spawn((
        StandingLamp::new(name),
        TentLight { canvas, glass, lumens, shown: -1.0 },
        Name::new(name),
        PointLight { color: Color::linear_rgb(1.0, 0.56, 0.15), intensity: 0.0, range, radius: 0.03, shadow_maps_enabled: false, shadow_depth_bias: 0.04, ..default() },
        FIRELIT,
        Transform::from_translation(flame),
        Visibility::default(),
        ChildOf(parent),
    )).id()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Body {
    Air,
    /// Never drawn, only bumped into.
    Shell(Option<SolidDef>),
}

fn body(name: &str) -> Body {
    match name {
        // Boxes, so just as they are; bed and rucksack one steps on or over.
        "Tent_Shell" => Body::Shell(None),
        "Tent_Shell_Low" => Body::Shell(None),
        _ => Body::Air,
    }
}

/// The tent itself; all else of camp.glb but the kettle lies in it.
fn of_the_tent(name: &str) -> bool {
    matches!(name, "Tent_Canvas" | "Tent_Lining" | "Tent_Poles" | "Tent_Ropes" | "Tent_Pegs" | "Tent_Shell")
}

/// Before the hall the boots stand this much further in: they stood across the line where the tent ends (`big_tent::DOOR`), and their half in
/// the tent, where no lantern of the hall reaches, was pitch black (note 189). The groundsheet reaches over it too, and lies in the hall alone:
/// its last hand's breadth, in the light of the sky, was a pale blue strip before the lantern light.
const BOOTS: (&str, Vec3) = ("In_Boots_0", Vec3::new(-0.06, 0.0, -0.10));

fn small(name: &str) -> bool {
    !matches!(name, "Tent_Canvas" | "Tent_Poles")
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, mut images, looks): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
    (switches, mut door, mut bounce): (Res<Switches>, ResMut<big_tent::Doorway>, ResMut<super::cellar::Bounce>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) || [&coming.1, &coming.2, &coming.3].into_iter().flatten().any(|more| !assets.is_loaded_with_dependencies(more)) {
        return;
    }
    let (Some(gltf), Some(plan), Some(fire)) = (gltfs.get(&coming.0), plans.get(&land.plan), area.layout.lights.iter().find(|l| l.name == FIRE)) else { return };
    let fire = Vec2::new(fire.pos[0], fire.pos[2]);
    let high = |at: Vec2| land.spot(plan, &raws, at).map(|s| s.high);
    // The land comes in pieces; not before the ground under both is there.
    let (Some(by_fire), Some(by_tent)) = (high(fire), high(fire + TENT)) else { return };
    // How far below it its hall lies, if it has one: the land over that has to be there too.
    let deep = if switches.on("big_tent") {
        let Some(deep) = big_tent::depth(fire + TENT, by_tent, area.def.water_level_y.unwrap_or(f32::MIN), high) else { return };
        if deep.is_none() {
            warn!("no room under the camp for the tent's hall");
        }
        deep
    } else {
        None
    };
    let pan = coming.1.as_ref().and_then(|pan| gltfs.get(pan));
    let within = coming.2.as_ref().and_then(|within| gltfs.get(within));
    let furniture = coming.3.as_ref().and_then(|its| gltfs.get(its));
    let anew: Vec<&str> = within.into_iter().flat_map(|g| &g.nodes).filter_map(|n| nodes.get(n)).map(|n| n.name.as_str()).collect();
    commands.remove_resource::<Coming>();
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let named = |name: &str| gltf.named_materials.get(name).and_then(|m| paints.get(&m.id())).cloned();
    let (canvas, glass) = (named("Tent_Canvas"), named("Lantern_Glass"));
    let off = origin.here(IVec2::ZERO);
    let mut spot = |at: Vec2, high: f32, name: &str| {
        commands.spawn(((InArea, Layer::Things), Name::new(name.to_owned()), Switch::new("camp"), Transform::from_xyz(at.x + off.x, high, at.y + off.y), Visibility::default())).id()
    };
    let (tent, kettle) = (spot(fire + TENT, by_tent, "Tent"), spot(fire, by_fire, "Camp_Kettle"));
    // What is in the tent stands in the hall then, at the same place by its opening.
    let inside = deep.map_or(tent, |deep| spot(fire + TENT, by_tent - deep, "Tent_Inside"));
    let mut lantern = big_tent::Lantern { parts: Vec::new(), glass: glass.clone(), flame: LAMP };
    light_up(&mut commands, &mut painted, inside, "tent_lantern", LAMP, canvas, glass);
    // The canvas sends much of its light back, from everywhere at once: without that the floor was a black hole.
    commands.spawn((
        FromTheCanvas,
        Name::new("Tent_Canvas_Light"),
        PointLight { color: Color::linear_rgb(1.0, 0.50, 0.17), intensity: 0.0, range: 2.6, radius: 0.3, shadow_maps_enabled: false, ..default() },
        FIRELIT,
        Transform::from_xyz(0.0, 1.05, 0.0),
        ChildOf(tent),
    ));
    commands.entity(tent).insert(super::rain::Shelter(Vec3::new(-HALF.x, -0.5, -HALF.y), Vec3::new(HALF.x, 1.9, HALF.y)));
    let mut count = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        if pan.is_some() && name == "Kettle_Irons" || anew.contains(&name) {
            continue;
        }
        let whole = if name.starts_with("Kettle") { kettle } else if of_the_tent(name) { tent } else { inside };
        let place = if pan.is_some() && name == "Kettle" { Transform::from_translation(KETTLE_DOWN) * node.transform } else { node.transform };
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            if let Body::Shell(solid) = body(name) {
                if let Some(shell) = meshes.get(&part.mesh).and_then(|mesh| collision::collider(solid, mesh)) {
                    commands.spawn((RigidBody::Static, shell, Name::new(name.to_owned()), node.transform, ChildOf(whole)));
                    count += 1;
                }
                continue;
            }
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), place, FIRELIT.with(0), ChildOf(whole))).id();
            if small(name) {
                commands.entity(piece).insert(VisibilityRange::abrupt(0.0, SMALL));
            }
            if name.starts_with("Tent_Lantern") {
                lantern.parts.push((part.mesh.clone(), paint.clone()));
            }
            if name.starts_with("Tent_Lantern") || name == "Tent_Lining" {
                // Or its own tin would stand in its light; and the cloth throws one shadow, not two.
                commands.entity(piece).insert(NotShadowCaster);
            }
        }
    }
    for (file, model, whole) in [(PAN, pan, kettle), (WITHIN, within, inside)] {
        let Some(model) = model else { continue };
        let paints = yard::paints(file, model, &assets, &looks, &mut painted, &area);
        for node in model.nodes.iter().filter_map(|n| nodes.get(n)) {
            // The line with the socks hangs from the tent's own poles, and in the hall it hung from nothing.
            if deep.is_some() && whole == inside && ["In_Line", "In_Sock", "In_Peg"].iter().any(|its| node.name.starts_with(its)) {
                continue;
            }
            for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                let mut place = node.transform;
                if deep.is_some() && whole == inside && node.name == BOOTS.0 {
                    place.translation += BOOTS.1;
                }
                commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), place, FIRELIT.with(0), VisibilityRange::abrupt(0.0, SMALL), ChildOf(whole)));
            }
        }
    }
    if let Some(deep) = deep {
        let off = origin.here(IVec2::ZERO);
        let stands = Vec3::new(fire.x + TENT.x + off.x, by_tent, fire.y + TENT.y + off.y);
        let mut things = Vec::new();
        if let Some(model) = furniture {
            let paints = yard::paints(big_tent::THINGS, model, &assets, &looks, &mut painted, &area);
            if let Some(mut embers) = model.named_materials.get("Hall_Embers").and_then(|m| paints.get(&m.id())).and_then(|p| painted.get_mut(p)) {
                embers.base.emissive = LinearRgba::rgb(1.0, 0.30, 0.05) * 700.0;
                embers.base.emissive_exposure_weight = 1.0;
                embers.extension.surface.by_itself();
            }
            // Made in the hall's own metres, each where it stands.
            for part in model.nodes.iter().filter_map(|n| nodes.get(n)).filter_map(|n| shapes.get(n.mesh.as_ref()?)).flat_map(|m| &m.primitives) {
                things.extend(part.material.as_ref().and_then(|m| paints.get(&m.id())).map(|paint| (part.mesh.clone(), paint.clone())));
            }
        }
        big_tent::build(&mut commands, &mut meshes, &mut images, &mut painted, lantern, &area, &mut door, &mut bounce, &origin, things, inside, stands, deep);
    }
    info!("camp: tent at {:.1} {:.1}, {by_tent:.2} m up, {count} solid parts", fire.x + TENT.x, fire.y + TENT.y);
}

fn burn(
    time: Res<Time>,
    eye: Query<&GlobalTransform, With<PlayerCamera>>,
    mut painted: ResMut<Assets<Painted>>,
    mut lamps: Query<(&StandingLamp, &mut TentLight, &mut PointLight, &GlobalTransform)>,
    mut back: Query<&mut PointLight, (With<FromTheCanvas>, Without<StandingLamp>)>,
) {
    for (lamp, mut its, mut light, at) in &mut lamps {
        let lit = lamp.lit;
        light.intensity = its.lumens * lit * unsteady(33, 1.0, time.elapsed_secs_wrapped());
        if its.canvas.is_some() {
            for mut back in &mut back {
                back.intensity = light.intensity * BACK;
            }
        }
        let near = lit > 0.0 && eye.single().is_ok_and(|e| e.translation().distance(at.translation()) < SHADOWS_WITHIN);
        if light.shadow_maps_enabled != near {
            light.shadow_maps_enabled = near;
        }
        // Only while it comes up or dies away: a changed paint is sent to the card anew.
        if (its.shown - lit).abs() < 0.02 && (lit != 0.0 && lit != 1.0 || its.shown == lit) {
            continue;
        }
        its.shown = lit;
        if let Some(mut canvas) = its.canvas.as_ref().and_then(|c| painted.get_mut(c)) {
            canvas.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * (GLOW * lit);
        }
        if let Some(mut glass) = its.glass.as_ref().and_then(|g| painted.get_mut(g)) {
            glass.base.emissive = LinearRgba::rgb(1.0, 0.55, 0.18) * (900.0 * lit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_can_creep_in_but_not_through_the_cloth() {
        // Two slopes 1.2 m to each side and 1.85 m high, as in blender/camp.py; whoever creeps is 1.1 m tall and 0.6 wide.
        let slope = |side: f32| {
            let (a, b) = (Vec3::new(side * 1.23, -0.1, 0.0), Vec3::new(0.0, 1.85, 0.0));
            (Collider::cuboid(0.05, a.distance(b), 2.7), (a + b) / 2.0, Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))
        };
        let creeping = Collider::capsule(0.3, 0.5);
        let hits = |x: f32| [-1.0, 1.0].map(slope).iter().any(|(c, at, turn)| avian3d::collision::collider::contact_query::intersection_test(c, *at, *turn, &creeping, Vec3::new(x, 0.56, 0.0), Quat::IDENTITY).unwrap());
        assert!(!hits(0.0) && !hits(0.15) && !hits(-0.15), "there is room to turn");
        assert!(hits(0.7), "the cloth holds one back");
        assert_eq!(body("Tent_Canvas"), Body::Air, "what is drawn has folds, and nobody is to be caught in them");
    }
}
