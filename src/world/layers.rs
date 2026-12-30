//! What is drawn, sorted into layers that can be left out while one plays: grass, trees, people, shadows. Nothing is unloaded,
//! and all of it comes back as it was. For the Dev page, which holds `Hidden`; as long as that is empty this costs nothing.
//!
//! To join: a `Layer` beside `InArea` on whatever new thing is put into the world. What hangs from it goes with it, unless it
//! has one of its own. What comes with an area's `scene.glb` goes by its name: `BY_NAME`. `Unsorted` lists what has neither.

use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

use crate::area::InArea;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Layer {
    Grass,
    Plants,
    Trees,
    Rocks,
    Ground,
    Buildings,
    People,
    Animals,
    Boats,
    Things,
    Water,
    Sky,
    Weather,
    Lights,
    Shadows,
    Fire,
    /// What is written and drawn over the world: `ui/desktop/dev.rs` hides it.
    Hud,
}

impl Layer {
    pub const ALL: [(Self, &str, &str); 17] = [
        (Self::Grass, "Grass", "turf and tussocks"),
        (Self::Plants, "Plants and Bushes", "fern, heather, reed, flowers, and weed in the sea"),
        (Self::Trees, "Trees", "standing and fallen"),
        (Self::Rocks, "Rocks", "boulders, crags and loose stones"),
        (Self::Ground, "Ground", "the land itself"),
        (Self::Buildings, "Buildings", "house, lighthouse, smithy, and what is built into them"),
        (Self::People, "People", "all characters, and your own body"),
        (Self::Animals, "Animals", "birds, fish, crabs and the rest"),
        (Self::Boats, "Ship and Boats", ""),
        (Self::Things, "Things and Weapons", "what one can carry, robots, portals"),
        (Self::Water, "Water", "sea, brook and pools"),
        (Self::Sky, "Sky and Clouds", "stars and moons too"),
        (Self::Weather, "Rain and Fog", "all haze in the air"),
        (Self::Lights, "Lamps", "everything but sun and moon"),
        (Self::Shadows, "Shadows", "of sun, moon and lamps"),
        (Self::Fire, "Smoke and Fire", "sparks and spray too"),
        (Self::Hud, "HUD", "map, card, compass and words; this page stays"),
    ];
}

/// The layers that are left out, a bit for each. Not kept: the next start shows everything.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hidden(u32);

impl Hidden {
    pub fn has(self, layer: Layer) -> bool {
        self.0 & (1 << layer as u32) != 0
    }

    pub fn turn(&mut self, layer: Layer) {
        self.0 ^= 1 << layer as u32;
    }

    /// Only this one is seen, with the ground under it, sky and light; or all again, if that was so already.
    pub fn only(&mut self, layer: Layer) {
        let kept = [layer, Layer::Hud, Layer::Ground, Layer::Sky, Layer::Shadows];
        let to = Layer::ALL.iter().filter(|l| !kept.contains(&l.0)).fold(0, |bits, l| bits | 1 << l.0 as u32);
        self.0 = if self.0 == to { 0 } else { to };
    }

    pub fn nothing(self) -> bool {
        self.0 == 0
    }

    pub fn all_on(&mut self) {
        self.0 = 0;
    }
}

/// How many meshes of each layer the player's eye sees now. Counted only while somebody looks at the page.
#[derive(Resource, Default)]
pub struct Counted {
    pub wanted: bool,
    pub seen: [u32; Layer::ALL.len()],
}

/// How the names in an area's scene begin.
const BY_NAME: [(&str, Layer); 40] = [
    ("Ground", Layer::Ground),
    ("Sea", Layer::Water),
    ("Open sea", Layer::Water),
    ("boulder", Layer::Rocks),
    ("slab", Layer::Rocks),
    ("crag", Layer::Rocks),
    ("bush", Layer::Plants),
    ("pine", Layer::Trees),
    ("Woods", Layer::Trees),
    ("Mara", Layer::People),
    ("House_Rain_Water", Layer::Water),
    ("Fire_Coals", Layer::Fire),
    ("Fire_Logs", Layer::Fire),
    ("Camp_Fire_Coals", Layer::Fire),
    ("Camp_Fire_Logs", Layer::Fire),
    ("Fire_Stone", Layer::Rocks),
    ("Camp_Fire_Stone", Layer::Rocks),
    ("Beached", Layer::Boats),
    ("Moored", Layer::Boats),
    ("Dry_Boat", Layer::Boats),
    ("Oar", Layer::Boats),
    ("Boat", Layer::Boats),
    ("House", Layer::Buildings),
    ("Station", Layer::Buildings),
    ("Slates", Layer::Buildings),
    ("Cove_Lighthouse", Layer::Buildings),
    ("LanternDock", Layer::Buildings),
    ("Dock", Layer::Buildings),
    ("Path", Layer::Buildings),
    ("Plinth", Layer::Buildings),
    ("Porch", Layer::Buildings),
    ("Door", Layer::Buildings),
    ("Tower", Layer::Buildings),
    ("Hearth", Layer::Things),
    ("Camp", Layer::Things),
    ("Bark", Layer::Things),
    ("Prop", Layer::Things),
    ("Kerosene", Layer::Things),
    ("stick", Layer::Things),
    ("driftwood", Layer::Things),
];

pub fn by_name(name: &str) -> Option<Layer> {
    BY_NAME.iter().filter(|(begins, _)| name.starts_with(begins)).max_by_key(|(begins, _)| begins.len()).map(|b| b.1)
}

/// From the thing itself upwards, whoever says it first.
pub fn layer_of(thing: Entity, says: &Query<(Option<&Layer>, Option<&Name>)>, parents: &Query<&ChildOf>) -> Option<Layer> {
    std::iter::once(thing).chain(parents.iter_ancestors(thing)).find_map(|e| {
        let (layer, name) = says.get(e).ok()?;
        layer.copied().or_else(|| name.and_then(|n| by_name(n)))
    })
}

pub struct LayersPlugin;

impl Plugin for LayersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hidden>().init_resource::<Counted>().add_systems(
            PostUpdate,
            (
                hide.run_if(|hidden: Res<Hidden>, mut before: Local<bool>| std::mem::replace(&mut *before, !hidden.nothing()) || !hidden.nothing())
                    .after(VisibilitySystems::VisibilityPropagate)
                    .before(VisibilitySystems::CheckVisibility),
                no_shadows.run_if(|hidden: Res<Hidden>, mut before: Local<bool>| std::mem::replace(&mut *before, hidden.has(Layer::Shadows)) || hidden.has(Layer::Shadows)).before(VisibilitySystems::VisibilityPropagate),
                count.run_if(|counted: Res<Counted>| counted.wanted).after(VisibilitySystems::MarkNewlyHiddenEntitiesInvisible),
            ),
        );
        #[cfg(feature = "autotest")]
        app.add_systems(Last, unsorted);
    }
}

type Drawn = Or<(With<Mesh3d>, With<PointLight>, With<SpotLight>)>;

/// The engine has just said what may be seen; what is left out is taken back from that. What comes back is asked about anew.
fn hide(
    hidden: Res<Hidden>,
    mut things: Query<(Entity, &mut Visibility, &mut InheritedVisibility, Has<PointLight>, Has<SpotLight>), Drawn>,
    says: Query<(Option<&Layer>, Option<&Name>)>,
    parents: Query<&ChildOf>,
    mut known: Local<EntityHashMap<Option<Layer>>>,
    mut gone: Local<EntityHashMap<()>>,
) {
    if hidden.nothing() {
        known.clear();
    }
    for (thing, mut asked, mut seen, point, spot) in &mut things {
        let layer = if point || spot { Some(Layer::Lights) } else { *known.entry(thing).or_insert_with(|| layer_of(thing, &says, &parents)) };
        if layer.is_some_and(|l| hidden.has(l)) {
            if seen.get() {
                *seen = InheritedVisibility::HIDDEN;
            }
            gone.insert(thing, ());
        } else if gone.remove(&thing).is_some() {
            // Heard by the engine in the next picture.
            asked.set_changed();
        }
    }
    if hidden.nothing() {
        gone.clear();
    }
}

/// The lamps are asked anew in every picture whether they throw shadows; the sun only now and then, so that is remembered.
fn no_shadows(
    hidden: Res<Hidden>,
    mut suns: Query<(Entity, &mut DirectionalLight)>,
    mut points: Query<&mut PointLight>,
    mut spots: Query<&mut SpotLight>,
    mut were: Local<EntityHashMap<()>>,
) {
    if !hidden.has(Layer::Shadows) {
        for (sun, mut light) in &mut suns {
            if were.remove(&sun).is_some() {
                light.shadow_maps_enabled = true;
            }
        }
        were.clear();
        return;
    }
    for (sun, mut light) in &mut suns {
        if light.shadow_maps_enabled {
            light.shadow_maps_enabled = false;
            were.insert(sun, ());
        }
    }
    for mut light in points.iter_mut().filter(|l| l.shadow_maps_enabled) {
        light.shadow_maps_enabled = false;
    }
    for mut light in spots.iter_mut().filter(|l| l.shadow_maps_enabled) {
        light.shadow_maps_enabled = false;
    }
}

fn count(
    mut counted: ResMut<Counted>,
    time: Res<Time<Real>>,
    mut next: Local<f32>,
    things: Query<(Entity, &ViewVisibility), With<Mesh3d>>,
    lights: Query<&ViewVisibility, Or<(With<PointLight>, With<SpotLight>)>>,
    says: Query<(Option<&Layer>, Option<&Name>)>,
    parents: Query<&ChildOf>,
) {
    // Twice a second is enough to read.
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 0.5;
    counted.seen = default();
    for (thing, _) in things.iter().filter(|(_, seen)| seen.get()) {
        if let Some(layer) = layer_of(thing, &says, &parents) {
            counted.seen[layer as usize] += 1;
        }
    }
    counted.seen[Layer::Lights as usize] = lights.iter().filter(|seen| seen.get()).count() as u32;
}

/// Whatever stands in the world and belongs to no layer, once for each name: a walk says so aloud.
#[cfg(feature = "autotest")]
fn unsorted(
    fresh: Query<(Entity, Option<&RenderLayers>), Added<Mesh3d>>,
    mut wait: Local<Vec<(Entity, u8)>>,
    mut told: Local<bevy::platform::collections::HashSet<String>>,
    says: Query<(Option<&Layer>, Option<&Name>)>,
    parents: Query<&ChildOf>,
    in_area: Query<(), With<InArea>>,
) {
    wait.extend(fresh.iter().map(|(e, _)| (e, 0)));
    wait.retain_mut(|(thing, pictures)| {
        *pictures += 1;
        // A scene hangs in the world only some pictures after it was made.
        if *pictures < 30 {
            return true;
        }
        let root = parents.iter_ancestors(*thing).last().unwrap_or(*thing);
        if in_area.contains(root) && layer_of(*thing, &says, &parents).is_none() {
            let name = std::iter::once(*thing).chain(parents.iter_ancestors(*thing)).find_map(|e| says.get(e).ok()?.1).map_or("no name", |n| n.as_str());
            if told.insert(name.into()) {
                println!("NO LAYER {name}");
            }
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_has_its_line() {
        for (i, (layer, name, _)) in Layer::ALL.iter().enumerate() {
            assert_eq!((*layer as usize, name.is_empty()), (i, false));
        }
        let mut hidden = Hidden::default();
        hidden.only(Layer::Trees);
        assert!(hidden.has(Layer::Grass) && !hidden.has(Layer::Trees) && !hidden.has(Layer::Hud));
        hidden.only(Layer::Trees);
        assert!(hidden.nothing());
    }

    #[test]
    fn the_longer_name_counts() {
        assert_eq!(by_name("House_Rain_Water"), Some(Layer::Water));
        assert_eq!(by_name("House_Rain_Butt"), Some(Layer::Buildings));
        assert_eq!(by_name("Camp_Fire_Stone_03"), Some(Layer::Rocks));
        assert_eq!(by_name("Something"), None);
    }

    #[test]
    fn what_is_left_out_comes_back_as_it_was() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
        app.add_plugins((bevy::camera::visibility::VisibilityPlugin, LayersPlugin));
        let tree = app.world_mut().spawn((InArea, Layer::Trees, Visibility::default(), Transform::default())).id();
        let leaf = app.world_mut().spawn((Mesh3d::default(), ChildOf(tree))).id();
        let hidden_leaf = app.world_mut().spawn((Mesh3d::default(), Visibility::Hidden, ChildOf(tree))).id();
        let stone = app.world_mut().spawn((InArea, Name::new("boulder_7"), Mesh3d::default())).id();
        let sees = |app: &mut App| {
            (0..3).for_each(|_| app.update());
            [leaf, hidden_leaf, stone].map(|e| app.world().get::<InheritedVisibility>(e).unwrap().get())
        };
        assert_eq!(sees(&mut app), [true, false, true]);
        app.world_mut().resource_mut::<Hidden>().turn(Layer::Trees);
        assert_eq!(sees(&mut app), [false, false, true]);
        app.world_mut().resource_mut::<Hidden>().turn(Layer::Rocks);
        assert_eq!(sees(&mut app), [false, false, false]);
        app.world_mut().resource_mut::<Hidden>().turn(Layer::Trees);
        assert_eq!(sees(&mut app), [true, false, false]);
        app.world_mut().resource_mut::<Hidden>().all_on();
        assert_eq!(sees(&mut app), [true, false, true]);
    }

    /// Somebody goes out of sight or comes back by themselves while their layer is left out: that counts when it returns.
    #[test]
    fn who_was_hidden_meanwhile_stays_hidden() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
        app.add_plugins((bevy::camera::visibility::VisibilityPlugin, LayersPlugin));
        let man = app.world_mut().spawn((InArea, Layer::People, Visibility::Inherited, Transform::default())).id();
        let coat = app.world_mut().spawn((Mesh3d::default(), ChildOf(man))).id();
        let sees = |app: &mut App| {
            (0..3).for_each(|_| app.update());
            app.world().get::<InheritedVisibility>(coat).unwrap().get()
        };
        for own in [Visibility::Hidden, Visibility::Inherited, Visibility::Hidden] {
            app.world_mut().resource_mut::<Hidden>().turn(Layer::People);
            assert!(!sees(&mut app));
            app.world_mut().entity_mut(man).insert(own);
            assert!(!sees(&mut app), "{own:?} brought them back while their layer is left out");
            app.world_mut().resource_mut::<Hidden>().turn(Layer::People);
            assert_eq!(sees(&mut app), own == Visibility::Inherited);
        }
    }

    /// Whoever puts something new into the world says what it is, or it could never be left out.
    #[test]
    fn whatever_is_put_into_the_world_belongs_to_a_layer() {
        let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/world")];
        let mut without = vec![];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
                // `merge.rs` takes over the layer of what it puts together.
                if code.contains("Mesh3d(") && code.contains("InArea,") && !code.contains("Layer::") && !code.contains("layer_of(") {
                    without.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
        assert!(without.is_empty(), "say `Layer::...` beside `InArea` in {without:?}");
    }
}
