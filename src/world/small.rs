//! Small finds, each a file of its own set down on something bigger that is there already: the comb by the black pool in
//! the cave (plan 8), the lantern on the handcart in the workshop's yard (plan 1), another in the passage behind the waterfall, bottles on the shelf by the fireplace (note 73), swords over it (note 72).

use std::f32::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::painted::Painted;
use super::lamps::EVER;
use super::{camp, yard};
use crate::area::CurrentArea;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

struct Find {
    /// In assets/switches.json; written out as a call, for that is how the test there finds the names in use.
    switch: fn() -> Switch,
    on_now: fn(&Switches) -> bool,
    file: &'static str,
    /// The thing it lies on, by its name; its place and turn from there.
    on: &'static str,
    at: Vec3,
    turn: f32,
    size: f32,
    /// Metres from which it cannot be made out.
    seen: f32,
    /// How much of the sky's light gets there; 1 is under the open sky.
    sky: f32,
    /// A lamp of its own: its name, and where its flame is.
    lamp: Option<(&'static str, Vec3)>,
    /// What hung there before and goes.
    instead: Option<Old>,
}

/// Something that is one mesh with much else: whatever of `of` wears one of `kinds` and lies whole between two corners.
struct Old {
    of: &'static str,
    kinds: &'static [&'static str],
    low: Vec3,
    high: Vec3,
}

const LANTERN: f32 = 1.4;
const FINDS: [Find; 5] = [
    // Measured on the rock: 0.6 m from the water, on the side one comes from.
    Find { switch: || Switch::new("comb"), on_now: |switches| switches.on("comb"), file: "things/comb.glb", on: "Cave", at: Vec3::new(-7.95, -2.005, -36.26), turn: 0.7, size: 1.0, seen: 14.0, sky: 0.03, lamp: None, instead: None },
    // On the boards of the cart; it hangs from its origin.
    Find { switch: || Switch::new("yard_lantern"), on_now: |switches| switches.on("yard_lantern"), file: "things/lantern.glb", on: "Yard", at: Vec3::new(4.6, 0.62 + 0.277 * LANTERN, 7.6), turn: 0.5, size: LANTERN, seen: 60.0, sky: 1.0, lamp: Some(("yard_lantern", Vec3::new(0.0, -0.18, 0.0))), instead: None },
    // On the floor by the outer wall, where the passage behind the waterfall turns: whoever comes in sees that there is more.
    Find { switch: || Switch::new("cave_lantern"), on_now: |switches| switches.on("cave_lantern"), file: "things/lantern.glb", on: "Cave", at: Vec3::new(8.9, -1.35 + 0.277 * LANTERN, -40.62), turn: 2.1, size: LANTERN, seen: 45.0, sky: 0.05, lamp: Some((EVER, Vec3::new(0.0, -0.18, 0.0))), instead: None },
    // The middle of the shelf's board, `keepsake_shelf` in furnish.py; its left end keeps the two teal bottles.
    Find { switch: || Switch::new("shelf_bottles"), on_now: |switches| switches.on("shelf_bottles"), file: "things/booze.glb", on: "Area", at: Vec3::new(12.362, 8.0803, 34.135), turn: 96.0 * PI / 180.0, size: 1.0, seen: 16.0, sky: 1.0, lamp: None, instead: None },
    // Over the middle of the mantel, its back on the stones. The old reflector (`reflector` in furnish.py) hung there, with its nail.
    Find {
        switch: || Switch::new("swords"),
        on_now: |switches| switches.on("swords"),
        file: "things/swords.glb",
        on: "Area",
        at: Vec3::new(12.556, 8.788, 32.533),
        turn: -84.0 * PI / 180.0,
        size: 1.0,
        seen: 25.0,
        sky: 1.0,
        lamp: None,
        instead: Some(Old { of: "House_great_things", kinds: &["Indoor_Brass", "Indoor_Iron", "Indoor_Paint"], low: Vec3::new(-2.15, 0.78, 0.13), high: Vec3::new(-1.85, 1.42, 0.74) }),
    },
];

pub struct SmallPlugin;

impl Plugin for SmallPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), |mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, switches: Res<Switches>| {
            commands.insert_resource(Coming(if area.def.tiles { FINDS.iter().map(|f| (f.on_now)(&switches).then(|| assets.load(f.file))).collect() } else { Vec::new() }));
        })
        .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)));
    }
}

/// The files not yet set down, in the order of `FINDS`.
#[derive(Resource)]
struct Coming(Vec<Option<Handle<Gltf>>>);

fn set_down(
    mut commands: Commands,
    mut coming: ResMut<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    homes: Query<(Entity, &Name), Without<ChildOf>>,
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut painted, mut images, mut meshes): (ResMut<Assets<Painted>>, ResMut<Assets<Image>>, ResMut<Assets<Mesh>>),
    (names, mut old): (Query<&Name>, Query<(&ChildOf, &GltfMaterialName, &mut Mesh3d)>),
) {
    if coming.0.iter().all(Option::is_none) {
        return;
    }
    for (find, file) in FINDS.iter().zip(&mut coming.0) {
        let Some(gltf) = file.as_ref().filter(|f| assets.is_loaded_with_dependencies(*f)).and_then(|f| gltfs.get(f)) else { continue };
        let Some((home, _)) = homes.iter().find(|(_, name)| name.as_str() == find.on) else { continue };
        if let Some(gone) = &find.instead {
            let mut met = false;
            for (parent, kind, mut mesh) in &mut old {
                if names.get(parent.parent()).is_ok_and(|n| n.as_str() == gone.of) && gone.kinds.contains(&kind.0.as_str()) {
                    met = true;
                    if let Some(less) = meshes.get(&mesh.0).and_then(|m| without(m, gone.low, gone.high)) {
                        mesh.0 = meshes.add(less);
                    }
                }
            }
            if !met {
                // The house is not there yet.
                continue;
            }
        }
        let paints = yard::paints(find.file, gltf, &assets, &looks, &mut painted, &area);
        if find.sky < 1.0 {
            // One grey dot says it of the whole thing. Without it the comb shone in a dark room.
            let grey = (find.sky * 255.0).round() as u8;
            let dot = images.add(Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, &[grey, grey, grey, 255], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD));
            for paint in paints.values() {
                if let Some(mut paint) = painted.get_mut(paint) {
                    paint.base.occlusion_texture = Some(dot.clone());
                }
            }
        }
        let at = Transform::from_translation(find.at).with_rotation(Quat::from_rotation_y(find.turn)).with_scale(Vec3::splat(find.size));
        let whole = commands.spawn((Name::new(find.file), (find.switch)(), at, Visibility::default(), ChildOf(home))).id();
        // A plainer copy for far off is left out: before it would count, the thing itself is no longer drawn.
        for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)).filter(|n| !n.name.ends_with("_Far")) {
            for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, NotShadowCaster, VisibilityRange::abrupt(0.0, find.seen), ChildOf(whole))).id();
                // glass.rs knows by this what to draw as glass.
                if let Some((name, _)) = gltf.named_materials.iter().find(|(name, m)| name.starts_with("Glass_") && part.material.as_ref() == Some(*m)) {
                    commands.entity(piece).insert(GltfMaterialName(name.to_string()));
                }
            }
        }
        if let Some((name, flame)) = find.lamp {
            let glass = gltf.named_materials.get("Lantern_Glass").and_then(|m| paints.get(&m.id())).cloned();
            camp::light_up(&mut commands, &mut painted, whole, name, flame, None, glass);
        }
        *file = None;
    }
}

/// The mesh without the triangles that lie whole between two corners; none if there are no such.
fn without(mesh: &Mesh, low: Vec3, high: Vec3) -> Option<Mesh> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let within = |i: usize| (Vec3::from(points[i]).cmpge(low) & Vec3::from(points[i]).cmple(high)).all();
    let all: Vec<usize> = mesh.indices()?.iter().collect();
    let kept: Vec<u32> = all.chunks_exact(3).filter(|t| !t.iter().all(|&i| within(i))).flatten().map(|&i| i as u32).collect();
    (kept.len() < all.len()).then(|| {
        let mut less = mesh.clone();
        less.insert_indices(Indices::U32(kept));
        less
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_hung_there_goes() {
        let mut both = Mesh::from(Cuboid::new(0.2, 0.2, 0.2)).translated_by(Vec3::X * 3.0);
        both.merge(&Mesh::from(Cuboid::new(0.2, 0.2, 0.2))).unwrap();
        let left = without(&both, Vec3::splat(-0.15), Vec3::splat(0.15)).unwrap();
        assert_eq!(left.indices().unwrap().len(), 36);
        let points = left.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert!(left.indices().unwrap().iter().all(|i| points[i][0] > 2.0));
        assert!(without(&both, Vec3::splat(5.0), Vec3::splat(6.0)).is_none(), "nothing there, nothing changed");
    }
}
