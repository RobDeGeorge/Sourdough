//! The workshop yard: an open shed with its bench, timber and sawhorses. One file,
//! `assets/things/yard.glb` from blender/yard.py, set down whole on the level round that the
//! land's `tiles.json` calls `workshop`. Not part of the baked land, so it can change without it.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::camp;
use super::collision;
use super::lights::FIRELIT;
use super::origin::Origin;
use super::painted::{LandPaint, Painted, dressed};
use super::slates;
use super::tiles::{Land, Plan};
use crate::world::layers::Layer;
use crate::area::{AreaHandles, CurrentArea, InArea, Places, SolidDef};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/yard.glb";
const PLACE: &str = "workshop";
/// And what the game calls that place: `CALLED` in blender/set_in.py.
const CALLED: &str = "smithy";
/// Metres from which tools and shavings cannot be made out.
const SMALL: f32 = 45.0;
/// The flame of the lantern on its hook, from the middle of the yard: blender/yard.py. The area's own
/// lamps are all given away (`MAX_LAMPS`), so this is one of the engine's;
/// E and the hour turn it: `camp.rs`.
const LAMP: Vec3 = Vec3::new(-2.77, 1.74, 7.78);
/// The shed: its middle from the middle of the yard, and half its size.
pub(super) const SHED: [Vec2; 2] = [Vec2::new(-4.1, 7.1), Vec2::new(4.3, 3.0)];
const LUMENS: f32 = 60_000.0;

pub struct YardPlugin;

impl Plugin for YardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Model>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Model>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Model(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("yard") {
        commands.insert_resource(Model(assets.load(MODEL)));
    }
}

/// Metres that nobody steps on to.
const TOO_HIGH: f32 = 1.0;

/// What a thing is to walk into.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Body {
    /// Nobody should be stopped by it.
    Air,
    /// Every board and post of it.
    AsItLooks,
    /// Skin-tight around the outside.
    Hull,
    /// Straight up and down all round, and `TOO_HIGH` at the least. The body is round below, so it
    /// steps on to anything up to some 72 cm: on to a cart, and over a grindstone.
    Upright,
}

fn body(name: &str) -> Body {
    match name {
        // The roof is solid as its boards are; the slates on it need not be.
        n if n.starts_with("Slates_") => Body::Air,
        "Shed_Hook" | "Shed_Lantern" | "Shed_Ridge" | "Shed_Laths" | "Bench_Tools" => Body::Air,
        // The paving one walks over as one flat round, with no gaps to stumble in.
        "Paving_Round" | "Timber_Stack" => Body::Hull,
        "Bench_Frame" | "Bench_Vice" | "Grindstone_Frame" | "Grindstone_Stone" | "Handcart_Frame" | "Handcart_Boards" => Body::Upright,
        _ => Body::AsItLooks,
    }
}

fn shell(name: &str, mesh: &Mesh) -> Option<Collider> {
    match body(name) {
        Body::Air => None,
        Body::AsItLooks => collision::collider(None, mesh),
        Body::Hull => collision::collider(Some(SolidDef::Hull), mesh),
        Body::Upright => {
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
            let top = points.iter().map(|p| p[1]).fold(TOO_HIGH, f32::max);
            // From the ground, or one could get under what hangs above it.
            let sides: Vec<Vec3> = points.iter().flat_map(|p| [Vec3::new(p[0], 0.0, p[2]), Vec3::new(p[0], top, p[2])]).collect();
            Collider::convex_hull(&sides)
        }
    }
}

/// The game's own paints for a file of models, by the names they have in Blender.
pub(super) fn paints(
    file: &str,
    gltf: &Gltf,
    assets: &AssetServer,
    looks: &Assets<StandardMaterial>,
    painted: &mut Assets<Painted>,
    area: &CurrentArea,
) -> HashMap<AssetId<GltfMaterial>, Handle<Painted>> {
    let mut paints = HashMap::default();
    for (name, handle) in &gltf.named_materials {
        // The loader keeps what the engine paints with under a name of its own.
        let index = gltf.materials.iter().position(|m| m == handle);
        let look = index.and_then(|i| assets.get_handle::<StandardMaterial>(format!("{file}#Material{i}/std")));
        let Some(base) = look.and_then(|h| looks.get(&h)).cloned() else {
            warn!("{file}: the paint {name} is missing");
            continue;
        };
        paints.insert(handle.id(), painted.add(dressed(name, base, area)));
    }
    paints
}

/// The middle of the yard on the land, and in the world as it is now.
pub(super) fn stands(plan: &Plan, named: &Places, origin: &Origin) -> Option<(Vec2, Vec3)> {
    let (at, spot) = (plan.place(PLACE)?, named.places.get(CALLED)?);
    let middle = origin.here(IVec2::ZERO);
    // set_in.py has whoever goes there look at a point one metre above the middle.
    Some((at, Vec3::new(at.x + middle.x, spot.target[1] - 1.0, at.y + middle.y)))
}

fn set_up(
    mut commands: Commands,
    model: Res<Model>,
    assets: Res<AssetServer>,
    (land, plans, origin): (Res<Land>, Res<Assets<Plan>>, Res<Origin>),
    (handles, named): (Res<AreaHandles>, Res<Assets<Places>>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, looks): (ResMut<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    (mut painted, lands): (ResMut<Assets<Painted>>, Res<LandPaint>),
    switches: Res<Switches>,
) {
    if !assets.is_loaded_with_dependencies(&model.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(named)) = (gltfs.get(&model.0), plans.get(&land.plan), named.get(&handles.places)) else { return };
    commands.remove_resource::<Model>();
    let Some((at, place)) = stands(plan, named, &origin) else {
        warn!("no {PLACE} on this land, so no yard");
        return;
    };

    let paints = paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    // The yard's own things, and the ground they stand on.
    for paint in paints.values().chain(&lands.0) {
        if let Some(mut paint) = painted.get_mut(paint) {
            paint.extension.under_roof(at + SHED[0], SHED[1]);
        }
    }
    // The sample of better wood (#16): this shed, and nothing else yet.
    if switches.on("fabric") {
        for paint in paints.values() {
            if let Some(mut paint) = painted.get_mut(paint) {
                paint.extension.finer_wood(switches.on("scans"));
            }
        }
    }
    let yard = commands.spawn(((InArea, Layer::Buildings), Name::new("Yard"), super::rain::Shelter((SHED[0] - SHED[1]).extend(-1.0).xzy(), (SHED[0] + SHED[1]).extend(2.5).xzy()), Switch::new("yard"), Transform::from_translation(place), Visibility::default())).id();
    let glass = gltf.named_materials.get("Lantern_Glass").and_then(|m| paints.get(&m.id())).cloned();
    camp::light_as(&mut commands, &mut painted, yard, "shed_lantern", LAMP, [None, glass], (LUMENS, 12.0));
    let mut count = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        let object = commands.spawn((Name::new(node.name.clone()), node.transform, Visibility::default(), ChildOf(yard))).id();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let shell = meshes.get(&part.mesh).and_then(|mesh| shell(name, mesh));
            let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), FIRELIT.with(0), ChildOf(object))).id();
            if let Some(shell) = shell {
                commands.entity(piece).insert((RigidBody::Static, shell));
                count += 1;
            }
            if name == "Shed_Lantern" {
                // Or its own tin would stand in its light.
                commands.entity(piece).insert(NotShadowCaster);
            } else if name == "Bench_Tools" {
                commands.entity(piece).insert((VisibilityRange::abrupt(0.0, SMALL), NotShadowCaster));
            } else if name.starts_with("Slates_") {
                slates::lay(&mut commands, &mut meshes, piece, &part.mesh, paint);
            }
        }
    }
    info!("yard: stands at {place:.1}, {count} solid parts");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_land_calls_it_as_this_file_does() {
        // The builders on the other machines get no blender folder.
        let Ok(text) = std::fs::read_to_string("blender/set_in.py") else { return };
        assert!(text.contains(&format!("CALLED = {{\"{PLACE}\": \"{CALLED}\"}}")));
    }

    #[test]
    fn one_can_walk_in_and_not_through_the_boards() {
        assert_eq!(body("Shed_Boards"), Body::AsItLooks, "or the open side would be shut");
        assert_eq!(body("Shed_Frame"), Body::AsItLooks);
        assert_eq!(body("Slates_Shed"), Body::Air);
        // Low, with legs that slant outwards, as the grindstone's do.
        let legs = Mesh::from(ConicalFrustum { radius_top: 0.2, radius_bottom: 0.5, height: 0.7 }).translated_by(Vec3::Y * 0.35);
        let shell = shell("Grindstone_Frame", &legs).unwrap();
        assert!(shell.contains_point(Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.45, 0.95, 0.0)), "upright to the top");
    }
}
