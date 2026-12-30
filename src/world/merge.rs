//! Fixed things are drawn together, by material and by place. Every separate
//! drawing costs the processor time, and a stony shore has hundreds.
//!
//! Each object stays where it was, with its name and its shape to walk into;
//! only what is drawn moves over to the group.

use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::indoors::{Furnishing, Within};
use super::painted::Painted;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::state::AppState;

/// Measured: 12 m splits up what the engine already draws together, and costs
/// more than it saves. This gains a slow processor about a quarter.
const SQUARE: f32 = 60.0;
/// Bigger things are worth a drawing of their own.
const FEW: usize = 3300;
const SMALL: f32 = 7.0;

/// Many small things, drawn as one.
#[derive(Component)]
pub struct Together;

pub struct MergePlugin;

impl Plugin for MergePlugin {
    fn build(&self, app: &mut App) {
        // After the lights have marked what stands round the fire, on entering.
        app.add_systems(Update, merge.run_if(in_state(AppState::Playing).and_then(resource_changed::<State<AppState>>)));
    }
}

/// Same material, same square, same vertex data, same lights to shade it.
/// And in the house or not, which is drawn only from near by: `indoors.rs`.
type Group = (AssetId<Painted>, IVec2, Vec<String>, Vec<usize>, bool, bool);

pub fn merge(
    mut commands: Commands,
    area: Res<CurrentArea>,
    shown: Query<
        (Entity, &ChildOf, &Mesh3d, &MeshMaterial3d<Painted>, &GlobalTransform, Option<&RenderLayers>, Has<NotShadowCaster>, Has<Furnishing>),
        // One that is drawn only from so near or so far would forget that among the others.
        (Without<Within>, Without<VisibilityRange>),
    >,
    names: Query<&Name>,
    painted: Res<Assets<Painted>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut groups: HashMap<Group, (Mesh, Handle<Painted>, Vec<Entity>)> = default();
    for (part, object, mesh, paint, at, layers, unshaded, indoors) in &shown {
        let Ok(name) = names.get(object.parent()).map(|n| n.as_str()) else { continue };
        if moves(&area, name) {
            continue;
        }
        // What only the graphics card has (the ground's squares) cannot be asked.
        let Some(source) = meshes.get(&mesh.0).filter(|m| m.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) && m.count_vertices() < FEW) else { continue };
        // See-through things are drawn back to front, one by one.
        if painted.get(&paint.0).is_none_or(|p| !matches!(p.base.alpha_mode, AlphaMode::Opaque)) {
            continue;
        }
        let at = at.compute_transform();
        let spread = source
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .map_or(f32::MAX, |p| p.iter().map(|p| (at.scale * Vec3::from(*p)).length_squared()).fold(0.0, f32::max).sqrt());
        // Turned inside out, a mirrored thing would show its back.
        if spread > SMALL || at.scale.min_element() <= 0.0 {
            continue;
        }
        let shape = source.attributes().map(|(a, v)| format!("{}{:?}", a.name, std::mem::discriminant(v))).collect();
        let square = (at.translation.xz() / SQUARE).floor().as_ivec2();
        let key = (paint.0.id(), square, shape, layers.unwrap_or(&default()).iter().collect(), unshaded, indoors);
        let moved = source.clone().transformed_by(at);
        match groups.get_mut(&key) {
            Some((whole, _, from)) => {
                if whole.merge(&moved).is_ok() {
                    from.push(part);
                }
            }
            None => {
                groups.insert(key, (moved, paint.0.clone(), vec![part]));
            }
        }
    }
    let (mut before, mut after) = (0, 0);
    for ((_, _, _, layers, unshaded, indoors), (whole, paint, from)) in groups {
        if from.len() < 2 {
            continue;
        }
        before += from.len();
        after += 1;
        for part in from {
            commands.entity(part).remove::<(Mesh3d, MeshMaterial3d<Painted>)>();
        }
        let mut group = commands.spawn((InArea, Together, Mesh3d(meshes.add(whole)), MeshMaterial3d(paint), Transform::default(), RenderLayers::from_layers(&layers)));
        if unshaded {
            group.insert(NotShadowCaster);
        }
        if indoors {
            group.insert(Furnishing);
        }
    }
    info!("{before} fixed things drawn as {after}");
}

/// Swings, floats, rolls, breathes, or is held.
pub fn moves(area: &CurrentArea, name: &str) -> bool {
    matches!(area.layout.solids.get(name), Some(SolidDef::Loose { .. } | SolidDef::Boat))
        || super::doors::is_door(name)
        || area.layout.hangs.iter().any(|h| h == name)
        || ["Oar", "Boat", "Mara", "Ship_", "Sword", "Axe", "Hammer", "Portal_Gun", "Laser_Rifle", "Practice_Post", "Fishing_Boat", "Stoker", "Fisher", "Sailor"].iter().any(|n| name.starts_with(n))
}
