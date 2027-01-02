//! Fixed things are drawn together, by material and by place. Every separate
//! drawing costs the processor time, and a stony shore has hundreds.
//!
//! Each object stays where it was, with its name and its shape to walk into;
//! only what is drawn moves over to the group.

use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use super::holster::Pouch;
use super::in_hand::Carried;
use super::indoors::{Furnishing, Within};
use super::layers::{Layer, layer_of};
use super::loose::Loose;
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

/// Where in the common mesh a part is, for what may come loose one day (`breaking.rs`), and what it was drawn with alone.
#[derive(Component)]
pub struct Share {
    pub whole: Handle<Mesh>,
    from: usize,
    pub mesh: Handle<Mesh>,
    pub paint: Handle<Painted>,
}

impl Share {
    /// Takes it out: all its corners in one place draw nothing. `many` corners it has; hands back where they were, for `join`.
    pub fn leave(&self, whole: &mut Mesh, many: usize) -> Vec<[f32; 3]> {
        let Some(VertexAttributeValues::Float32x3(places)) = whole.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { return vec![] };
        let Some(mine) = places.get_mut(self.from..self.from + many) else { return vec![] };
        let were = mine.to_vec();
        if let Some(one) = were.first() {
            mine.fill(*one);
        }
        were
    }

    /// Puts it back where it was.
    pub fn join(&self, whole: &mut Mesh, were: &[[f32; 3]]) {
        if let Some(VertexAttributeValues::Float32x3(places)) = whole.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            && let Some(mine) = places.get_mut(self.from..self.from + were.len())
        {
            mine.copy_from_slice(were);
        }
    }
}

/// Never drawn as one with others: it has a near and a far shape, and among the others it would forget from where to where
/// each is drawn. Only for what says so itself. When all that has a range stayed out, the timber, the smithy, the yard and the
/// well were drawn piece by piece: 554 things as 35 instead of 619 as 55.
#[derive(Component, Clone, Copy)]
pub struct Alone;

pub struct MergePlugin;

impl Plugin for MergePlugin {
    fn build(&self, app: &mut App) {
        // After the lights have marked what stands round the fire, on entering.
        app.add_systems(Update, merge.run_if(in_state(AppState::Playing).and_then(resource_changed::<State<AppState>>)));
    }
}

/// Same material, same square, same vertex data, same lights to shade it, same layer to be left out with.
/// And in the house or not, which is drawn only from near by: `indoors.rs`.
type Group = (AssetId<Painted>, IVec2, Vec<String>, Vec<usize>, bool, bool, Option<Layer>);

pub fn merge(
    mut commands: Commands,
    area: Res<CurrentArea>,
    shown: Query<
        (Entity, &ChildOf, &Mesh3d, &MeshMaterial3d<Painted>, &GlobalTransform, Option<&RenderLayers>, Has<NotShadowCaster>, Has<Furnishing>),
        (Without<Within>, Without<Alone>),
    >,
    names: Query<&Name>,
    loose: Query<(), Or<(With<Loose>, With<Pouch>, With<Carried>)>>,
    (says, parents): (Query<(Option<&Layer>, Option<&Name>)>, Query<&ChildOf>),
    painted: Res<Assets<Painted>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut groups: HashMap<Group, (Mesh, Handle<Painted>, Vec<(Entity, Option<(usize, Handle<Mesh>)>)>)> = default();
    for (part, object, mesh, paint, at, layers, unshaded, indoors) in &shown {
        let Ok(name) = names.get(object.parent()).map(|n| n.as_str()) else { continue };
        // Not all that is loose is in the scene's own list: the cellar's barrels were not, and stood there as a picture of themselves
        // that nothing could break (note 149). Nor is what somebody carries or has on them: a pouch of two pieces alike was built into
        // the world, and nobody had one at the belt (note 186).
        if moves(&area, name) || loose.contains(object.parent()) {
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
        let key = (paint.0.id(), square, shape, layers.unwrap_or(&default()).iter().collect(), unshaded, indoors, layer_of(part, &says, &parents));
        let stands = super::breaking::stands(name);
        if stands {
            commands.entity(object.parent()).insert(super::breaking::Stands);
        }
        let share = |from: usize| stands.then(|| (from, mesh.0.clone()));
        let moved = source.clone().transformed_by(at);
        match groups.get_mut(&key) {
            Some((whole, _, from)) => {
                let begins = whole.count_vertices();
                if whole.merge(&moved).is_ok() {
                    from.push((part, share(begins)));
                }
            }
            None => {
                groups.insert(key, (moved, paint.0.clone(), vec![(part, share(0))]));
            }
        }
    }
    let (mut before, mut after) = (0, 0);
    for ((_, _, _, layers, unshaded, indoors, layer), (whole, paint, from)) in groups {
        if from.len() < 2 {
            continue;
        }
        before += from.len();
        after += 1;
        let whole = meshes.add(whole);
        for (part, share) in from {
            commands.entity(part).remove::<(Mesh3d, MeshMaterial3d<Painted>)>();
            if let Some((from, mesh)) = share {
                commands.entity(part).insert(Share { whole: whole.clone(), from, mesh, paint: paint.clone() });
            }
        }
        let mut group = commands.spawn((InArea, Together, Mesh3d(whole), MeshMaterial3d(paint), Transform::default(), RenderLayers::from_layers(&layers)));
        if let Some(layer) = layer {
            group.insert(layer);
        }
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
        || ["Oar", "Boat", "Mara", "Ship_", "Sword", "Axe", "Hammer", "Portal_Gun", "Laser_Rifle", "Spell_Book", "Hop_Glass", "Practice_Post", "Fishing_Boat", "Stoker", "Fisher", "Sailor"].iter().any(|n| name.starts_with(n))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_part_leaves_the_common_mesh_and_joins_it_again() {
        let one = Mesh::from(Cuboid::from_length(1.0));
        let mut whole = one.clone();
        let from = whole.count_vertices();
        whole.merge(&one.clone().translated_by(Vec3::X * 3.0)).unwrap();
        let places = |m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        let before = places(&whole);
        let share = Share { whole: default(), from, mesh: default(), paint: default() };
        let were = share.leave(&mut whole, one.count_vertices());
        let now = places(&whole);
        assert!(now[..from] == before[..from] && now[from..].iter().all(|p| *p == now[from]) && were.len() == one.count_vertices());
        share.join(&mut whole, &were);
        assert_eq!(places(&whole), before);
    }

    use bevy::camera::visibility::VisibilityRange;

    use super::*;
    use crate::world::geometry::scenes;
    use crate::world::painted::PaintedLight;

    /// Note 149: whatever is loose keeps its own picture, whether or not the scene's list knows its name.
    #[test]
    fn what_is_loose_is_not_drawn_with_what_is_fixed() {
        use avian3d::prelude::Collider;
        let mut app = scenes::app();
        app.init_asset::<Painted>();
        let extension = PaintedLight::mullein(app.world().resource::<CurrentArea>());
        let paint = app.world_mut().resource_mut::<Assets<Painted>>().add(Painted { base: default(), extension });
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(0.2));
        let parts = [("Timber", 1.0), ("Timber", 2.0), ("Porch_Barrel_Cellar", 3.0), ("Prop_crate1_0_Cellar", 4.0)].map(|(name, x)| {
            let at = Transform::from_xyz(x, 0.0, 1.0);
            let object = app.world_mut().spawn((Name::new(name), at)).id();
            let part = app.world_mut().spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), GlobalTransform::from(at), ChildOf(object))).id();
            if name.ends_with("_Cellar") {
                let bounds = crate::world::loose::Aabb3 { min: Vec3::splat(-0.1), max: Vec3::splat(0.1) };
                crate::world::loose::let_go(&mut app.world_mut().commands(), object, at, vec![(part, Collider::cuboid(0.2, 0.2, 0.2), bounds)], 200.0);
            }
            part
        });
        app.world_mut().flush();
        app.world_mut().run_system_cached(merge).unwrap();
        app.world_mut().flush();
        assert_eq!(parts.map(|e| app.world().entity(e).contains::<Mesh3d>()), [false, false, true, true]);
    }

    /// Note 186: the same pouch open and drawn shut, two pieces alike, hangs on a belt and is not built into the world.
    #[test]
    fn what_one_has_on_oneself_is_not_drawn_with_what_is_fixed() {
        let mut app = scenes::app();
        app.init_asset::<Painted>();
        let extension = PaintedLight::mullein(app.world().resource::<CurrentArea>());
        let paint = app.world_mut().resource_mut::<Assets<Painted>>().add(Painted { base: default(), extension });
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(0.1));
        let pouch = app.world_mut().spawn((Name::new("Whatever_Pouch"), Pouch("Hop_Glass"), Transform::default())).id();
        let post = app.world_mut().spawn((Name::new("Timber"), Transform::default())).id();
        let parts = [pouch, pouch, post, post].map(|of| app.world_mut().spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), GlobalTransform::default(), ChildOf(of))).id());
        app.world_mut().run_system_cached(merge).unwrap();
        app.world_mut().flush();
        assert_eq!(parts.map(|e| app.world().entity(e).contains::<Mesh3d>()), [true, true, false, false]);
    }

    #[test]
    fn what_has_a_range_is_drawn_with_the_others_and_only_what_says_so_stays_alone() {
        let mut app = scenes::app();
        app.init_asset::<Painted>().add_systems(Update, merge);
        let extension = PaintedLight::mullein(app.world().resource::<CurrentArea>());
        let paint = app.world_mut().resource_mut::<Assets<Painted>>().add(Painted { base: default(), extension });
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(0.2));
        let mut put = |x: f32| {
            let object = app.world_mut().spawn(Name::new("Timber")).id();
            let at = Transform::from_xyz(x, 0.0, 1.0);
            app.world_mut().spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), at, GlobalTransform::from(at), ChildOf(object))).id()
        };
        let [plain, ranged, one, other] = [1.0, 2.0, 3.0, 4.0].map(&mut put);
        app.world_mut().entity_mut(ranged).insert(VisibilityRange::abrupt(0.0, 40.0));
        for hung in [one, other] {
            app.world_mut().entity_mut(hung).insert((VisibilityRange::abrupt(0.0, 8.0), Alone));
        }
        app.update();
        let own = |e: Entity| app.world().entity(e).contains::<Mesh3d>();
        assert_eq!([plain, ranged, one, other].map(own), [false, false, true, true]);
        assert_eq!(app.world_mut().query::<&Together>().iter(app.world()).count(), 1);
    }
}
