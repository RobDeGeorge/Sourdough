//! Grass, grown on the ground when an area is built. Nothing to download: the
//! land tool already painted where it belongs.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::{NotShadowCaster, TransmittedShadowReceiver};
use bevy::mesh::{AttributeQuantization, MeshAttributeCompressionFlags, MeshCompressionArgs, MeshVertexAttribute, Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use half::f16;
use serde::{Deserialize, Serialize};

use super::edges::Shaped;
use super::flowers::{self, FlowersRecipe};
use super::heather::Taken;
use super::herbs::{Bed, Footing, HerbRecipe, Herbs, patchy};
use super::mullein::{LEAF, Mullein, MulleinRecipe};
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::graphics::{Graphics, Much};
use crate::recipes::Recipe;
use crate::switches::Switches;

/// Turf and marram: `assets/recipes/grass.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrassRecipe {
    /// Pinches of turf to a square metre of full grass, four blades each.
    turf: f32,
    /// How high turf is at the least, what the lie of the land adds, and what shaggy spots add.
    turf_tall: [f32; 3],
    /// Tussocks of marram to a square metre where they stand thickest.
    tussocks: f32,
    /// How high they are at the least, by spots, and at the edge of the turf.
    tussock_tall: [f32; 3],
    /// How much of it strays from the edge into the meadow.
    strays: f32,
    /// Width of every blade, as a share of the usual.
    wide: f32,
    /// How many blades are dead: of turf, of the youngest tussock, and what age adds.
    dead: [f32; 3],
    /// How far wind moves it, as a share of the usual.
    sways: f32,
    /// Marram, which turf leans towards the longer it is. Turf itself has the
    /// colour of the ground: `grass` and `grass_dry` in the area's `look`.
    marram: [f32; 3],
    dry: [f32; 3],
    /// Times all of it.
    tint: [f32; 3],
}

impl Default for GrassRecipe {
    fn default() -> Self {
        Self {
            turf: 17.0,
            turf_tall: [0.09, 0.14, 0.24],
            tussocks: 13.0,
            tussock_tall: [0.46, 0.34, 0.26],
            strays: 0.40,
            wide: 1.0,
            dead: [0.12, 0.10, 0.45],
            sways: 1.0,
            marram: [0.165, 0.165, 0.075],
            dry: [0.300, 0.235, 0.125],
            tint: [1.0; 3],
        }
    }
}

impl GrassRecipe {
    /// In the order of `PaintedLight::tinted`.
    fn colours(&self) -> [[f32; 3]; 4] {
        [self.marram, self.dry, self.tint, [1.0; 3]]
    }
}

impl Recipe for GrassRecipe {
    const NAME: &'static str = "grass";

    // There is a great deal of it: twice the usual is as much as a browser should be asked for.
    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.turf, 0.0, 34.0),
            (&mut self.tussocks, 0.0, 26.0),
            (&mut self.strays, 0.0, 1.0),
            (&mut self.wide, 0.3, 3.0),
            (&mut self.sways, 0.0, 3.0),
        ];
        all.extend(self.turf_tall.iter_mut().map(|v| (v, 0.0, 0.5)));
        all.extend(self.tussock_tall.iter_mut().map(|v| (v, 0.0, 1.0)));
        all.extend(self.dead.iter_mut().map(|v| (v, 0.0, 1.0)));
        all.extend(self.marram.iter_mut().chain(&mut self.dry).map(|v| (v, 0.0, 1.0)));
        all.extend(self.tint.iter_mut().map(|v| (v, 0.0, 3.0)));
        all
    }
}

/// "Grass and Plants" on the page "graphics": how much of the turf, of the tussocks and of the low plants there is, and
/// how wide blades are. How many stand on a bit of ground is so much and a throw of the dice that is always the same:
/// so thin is the usual meadow with some left out, each by itself, everywhere alike, and thick is the usual one with
/// more between. Wider blades make up for some that are missing. Flowers stay, they are few.
const THIN: [f32; 4] = [0.35, 0.45, 0.5, 1.25];
const THICK: [f32; 4] = [1.8, 1.8, 1.4, 1.0];

/// The two recipes for a meadow so thick.
pub(super) fn so_thick(plants: Much, grass: &GrassRecipe, herbs: &HerbRecipe) -> (GrassRecipe, HerbRecipe) {
    let (mut grass, mut herbs) = (grass.clone(), herbs.clone());
    let [turf, tussocks, low, wide] = match plants {
        Much::Less => THIN,
        Much::Usual => return (grass, herbs),
        Much::More => THICK,
    };
    grass.turf *= turf;
    grass.tussocks *= tussocks;
    grass.wide *= wide;
    for many in [&mut herbs.mallows, &mut herbs.chickweeds, &mut herbs.toothed, &mut herbs.straws, &mut herbs.stubs] {
        *many *= low;
    }
    (grass, herbs)
}

/// Blades are gathered into patches this wide, so unseen ones are skipped.
const PATCH: f32 = 12.5;

/// Low plants go in plots, each sort in its own, drawn from here to there from
/// the eye. The broad ones are drawn three times over, simpler further off;
/// straw and chickweed are small, so half of them go early (`EARLY`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Sort {
    /// How simply: see `Herbs::simple`.
    Broad(u8),
    Small,
    Early,
}

impl Sort {
    /// How wide its plots are. Much smaller, and a slow processor spends its
    /// time asking for them one by one.
    fn plot(self) -> f32 {
        if matches!(self, Sort::Broad(_)) { 9.0 } else { 5.0 }
    }

    /// Up to where they have sunk into the ground, `vertex` in painted.wesl,
    /// and half a plot more.
    fn drawn(self) -> VisibilityRange {
        match self {
            Sort::Broad(0) => VisibilityRange::abrupt(0.0, 11.5),
            Sort::Broad(1) => VisibilityRange::abrupt(11.5, 19.0),
            Sort::Broad(_) => VisibilityRange::abrupt(19.0, 34.0),
            Sort::Small => VisibilityRange::abrupt(0.0, 15.0),
            Sort::Early => VisibilityRange::abrupt(0.0, 11.0),
        }
    }
}

/// Mullein stands as high as a person, so it is seen from far: plots this wide,
/// each drawn three ways.
const STAND: f32 = 6.0;
/// Never more triangles of it than this all told, whatever its recipe asks for.
const MOST_MULLEIN: usize = 3_000_000;

pub struct GrassPlugin;

impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(grow).add_systems(Update, (flowers::come_close, regrow).run_if(resource_exists::<CurrentArea>));
    }
}

#[derive(Default)]
struct Patch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// As the graphics card gets them.
    colors: Vec<[f16; 4]>,
    indices: Vec<u32>,
}

/// How one blade grows. Angles are away from upright.
struct Blade {
    long: f32,
    /// Half its width at the widest, in metres.
    wide: f32,
    /// Which way it goes, and how far over it starts and ends.
    way: Vec2,
    from: f32,
    to: f32,
    /// Snapped over at this joint.
    snapped: Option<usize>,
    /// Below 0.2 it is dead; above, this picks its green.
    shade: f32,
    sways: f32,
    shape: &'static [(f32, f32)],
}

/// How far along, and how wide there.
const LONG: &[(f32, f32)] = &[(0.0, 0.65), (0.28, 1.0), (0.55, 0.85), (0.80, 0.50), (1.0, 0.0)];
const TURF: f32 = 0.30;
const SHORT: &[(f32, f32)] = &[(0.0, 0.8), (0.55, 0.8), (1.0, 0.0)];
/// A thin stalk with a spike of seed on it.
const SEEDING: &[(f32, f32)] = &[(0.0, 0.5), (0.45, 0.4), (0.74, 0.35), (0.80, 1.0), (0.92, 0.85), (1.0, 0.0)];

/// The wind off the sea has been at everything here: `art.md`.
const LEEWARD: Vec2 = Vec2::new(0.96, 0.28);

/// Room for so many more. A list left to itself doubles, and half of it stands empty; there are thousands of them at a time.
pub(super) fn make_room<T>(list: &mut Vec<T>, more: usize) {
    if list.capacity() - list.len() < more {
        list.reserve_exact(more.max(list.len() / 4).max(64));
    }
}

impl Patch {
    /// Colour: red is height up the blade, green its shade, blue its length in
    /// metres, alpha how far wind moves it.
    fn blade(&mut self, foot: Vec3, normal: Vec3, b: Blade) {
        let first = self.positions.len() as u32;
        let points = b.shape.len() * 2;
        make_room(&mut self.positions, points);
        make_room(&mut self.normals, points);
        make_room(&mut self.colors, points);
        make_room(&mut self.indices, points * 3);
        let (mut at, mut before) = (foot - Vec3::Y * 0.035, 0.0);
        for (joint, &(t, w)) in b.shape.iter().enumerate() {
            let mut over = b.from + (b.to - b.from) * t * t.sqrt();
            if b.snapped.is_some_and(|s| joint > s) {
                over = 1.9 + 0.5 * b.shade;
            }
            let way = b.way.lerp(LEEWARD, 0.15 + 0.45 * t).normalize_or(LEEWARD);
            at += Vec3::new(way.x * over.sin(), over.cos(), way.y * over.sin()) * b.long * (t - before);
            before = t;
            let across = Vec3::new(-way.y, 0.0, way.x) * b.wide * w;
            // Turned a little outward, so a tussock is lit as a round thing.
            let faces = (normal + Vec3::new(way.x, 0.0, way.y) * 0.55).normalize_or(Vec3::Y);
            let sides: &[f32] = if w > 0.0 { &[-1.0, 1.0] } else { &[0.0] };
            for side in sides {
                self.positions.push((at + across * *side).to_array());
                self.normals.push(faces.to_array());
                // Short turf says no more than 0.3, and goes sooner.
                let long = if b.shape.len() == SHORT.len() { (b.long * 1.2).min(TURF) } else { (b.long * 1.2).max(TURF + 0.03) };
                self.colors.push([t, b.shade, long, t * t * b.long * b.sways].map(f16::from_f32));
            }
        }
        let tip = (b.shape.len() as u32 - 1) * 2;
        for i in (0..tip - 2).step_by(2) {
            self.indices.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2].map(|i| first + i));
        }
        self.indices.extend([tip - 2, tip - 1, tip].map(|i| first + i));
    }

    /// Marram: a crowd of fine blades fanning out of one tight foot, long and
    /// short, green and dead, as at reference/dune-grass/02.jpg.
    fn tussock(&mut self, root: Vec3, slope: Vec3, normal: Vec3, seed: u32, size: f32, recipe: &GrassRecipe) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(197).wrapping_add(i));
        let blades = (8.0 + 32.0 * size * (0.7 + 0.6 * r(0))) as u32;
        let foot = 0.030 + 0.085 * size;
        // Some are old and half dead, some are young and green.
        let age = recipe.dead[1] + recipe.dead[2] * r(1) * r(2);
        let open = 0.75 + 0.6 * r(3);
        for blade in 0..blades {
            let k = 10 + blade * 9;
            let turn = blade as f32 * 2.4 + r(k) * 1.6;
            let way = Vec2::from_angle(turn);
            // The middle ones stand, the outer ones lie over.
            let out = r(k + 1).sqrt();
            let mut spot = Vec3::new(way.x, 0.0, way.y) * out * foot;
            spot.y = -(spot.x * slope.x + spot.z * slope.z) / slope.y.max(0.3);
            let dead = r(k + 2) < age;
            let long = size * (0.30 + 0.62 * r(k + 3).powf(0.7)) * if dead { 0.85 } else { 1.0 };
            let from = 0.04 + 0.42 * out * open;
            self.blade(root + spot, normal, Blade {
                long,
                wide: (0.0034 + 0.0036 * r(k + 4)) * (0.8 + 0.4 * size) * recipe.wide,
                way,
                from,
                to: from + 0.25 + 1.15 * r(k + 5) * r(k + 6) + if dead { 0.35 } else { 0.0 },
                snapped: (r(k + 7) < if dead { 0.30 } else { 0.05 }).then_some(1 + (r(k + 8) * 2.0) as usize),
                shade: if dead { 0.18 * r(k + 6) } else { 0.22 + 0.78 * r(k + 6) },
                sways: (0.9 + 0.8 * r(k + 4)) * recipe.sways,
                shape: LONG,
            });
        }
        if size > 0.55 && r(4) < 0.45 {
            for stalk in 0..1 + (r(5) * 3.0) as u32 {
                let k = 600 + stalk * 5;
                let from = 0.03 + 0.18 * r(k);
                self.blade(root, normal, Blade {
                    long: size * (0.85 + 0.35 * r(k + 1)),
                    wide: 0.0062 * recipe.wide,
                    way: Vec2::from_angle(r(k + 2) * std::f32::consts::TAU),
                    from,
                    to: from + 0.15 + 0.3 * r(k + 3),
                    snapped: None,
                    shade: 0.12 + 0.07 * r(k + 4),
                    sways: 1.3 * recipe.sways,
                    shape: SEEDING,
                });
            }
        }
    }

    /// A pinch of short turf.
    fn tuft(&mut self, root: Vec3, slope: Vec3, normal: Vec3, seed: u32, tall: f32, recipe: &GrassRecipe) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(31).wrapping_add(i));
        for blade in 0..4 {
            let b = blade * 8;
            let mut foot = Vec3::new(r(b + 1) - 0.5, 0.0, r(b + 2) - 0.5) * 0.17;
            foot.y = -(foot.x * slope.x + foot.z * slope.z) / slope.y.max(0.3);
            let from = 0.55 * r(b + 4);
            let dead = r(b + 5) < recipe.dead[0];
            self.blade(root + foot, normal, Blade {
                long: tall * (0.45 + 0.85 * r(b + 3)),
                wide: (0.0042 + 0.0044 * r(b + 6)) * recipe.wide,
                way: Vec2::from_angle(r(b) * std::f32::consts::TAU),
                from,
                to: from + 0.3 + 1.0 * r(b + 7),
                snapped: None,
                shade: if dead { 0.1 } else { 0.22 + 0.78 * r(b + 7) },
                sways: 1.4 * recipe.sways,
                shape: SHORT,
            });
        }
    }

    /// A few blades at the lip of the turf, leaning out over the edge.
    fn fringe(&mut self, root: Vec3, out: Vec3, seed: u32, recipe: &GrassRecipe) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(41).wrapping_add(i));
        for blade in 0..2 + (r(0) * 3.0) as u32 {
            let k = 1 + blade * 8;
            let along = Vec3::new(-out.z, 0.0, out.x);
            let way = (out + along * (r(k) - 0.5) * 1.8).xz().normalize_or(LEEWARD);
            let from = 0.15 + 0.95 * r(k + 1);
            self.blade(root + along * (r(k + 2) - 0.5) * 0.12 - out * (0.06 * r(k + 3) - 0.012), Vec3::Y, Blade {
                long: 0.09 + 0.20 * r(k + 4) * r(k + 4),
                wide: (0.0036 + 0.0040 * r(k + 5)) * recipe.wide,
                way,
                from,
                to: from + 0.7 + 0.9 * r(k + 6),
                snapped: None,
                shade: if r(k + 7) < 0.25 { 0.1 } else { 0.22 + 0.78 * r(k + 7) },
                sways: 0.8 * recipe.sways,
                shape: SHORT,
            });
        }
    }

    fn mesh(self) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            // How far wind moves a long blade is more than 1.
            .with_inserted_attribute(MeshVertexAttribute { format: VertexFormat::Float16x4, ..Mesh::ATTRIBUTE_COLOR }, VertexAttributeValues::Float16x4(self.colors))
            .with_inserted_indices(Indices::U32(self.indices));
        packed(mesh, AttributeQuantization::Float16)
    }
}

fn grow(
    ready: On<Add<Shaped>>,
    mut commands: Commands,
    parts: Query<&Shaped>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
    switches: Res<Switches>,
    graphics: Option<Res<Graphics>>,
    things: Query<(&Name, &Transform)>,
) {
    let Ok(shaped) = parts.get(ready.entity) else { return };
    let Some(mesh) = meshes.get(&shaped.whole) else { return };
    let recipe = &area.recipes.mullein;
    let stands = mulleins(mesh, shaped, recipe);
    let mut taken = Taken::by_heather(mesh, shaped, &area, &switches);
    let mut flowers = vec![];
    if switches.on("flowers") {
        let pines: Vec<Vec2> = things.iter().filter(|(name, _)| name.starts_with("pine_")).map(|(_, at)| at.translation.xz()).collect();
        flowers = flowers::spots(mesh, shaped, 0, flowers::REACH, &area.recipes.flowers, &taken, &pines);
        info!("flowers: thinner under {} pines", pines.len());
        taken = taken.and(flowers.iter().filter_map(flowers::Spot::low));
    }
    let mut grown = Grown::default();
    let thick = graphics.map_or(Much::Usual, |g| g.plants());
    let (grass, herbs) = so_thick(thick, &area.recipes.grass, &area.recipes.herbs);
    grow_on(mesh, shaped, 0, &grass, &herbs, &taken, &mut grown);
    let patches = &grown.patches;
    info!("grass: {} points in the short, {} in the long", patches.iter().filter(|p| p.0.2).map(|p| p.1.positions.len()).sum::<usize>(), patches.iter().filter(|p| !p.0.2).map(|p| p.1.positions.len()).sum::<usize>());
    let paint = flowers::paint(&area, &mut painted);
    for (mesh, at, seen, close) in flowers::pieces(&flowers, &area.recipes.flowers, f32::MAX) {
        let mut part = commands.spawn(((InArea, Layer::Grass), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), Transform::from_translation(at), seen));
        if let Some(close) = close {
            part.insert(close);
        }
    }
    let paints = GrassPaint::new(&area, &mut painted, &switches);
    let parts = grown.pieces(&paints).map(|(mesh, paint, at, seen, _)| commands.spawn(((InArea, Layer::Grass), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(at), seen)).id()).collect();
    commands.entity(ready.entity).insert(Lawn { thick, taken: Arc::new(taken), paints, parts, old: vec![], coming: None, left: vec![], fresh: vec![] });
    let material = painted.add(Painted {
        // How much light goes through is for painted.wesl to say; here only that some does.
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.92, diffuse_transmission: 0.01, thickness: 0.03, ..default() },
        extension: PaintedLight::mullein(&area),
    });
    info!("mullein: {} plants in {} stands", stands.values().map(Vec::len).sum::<usize>(), stands.len());
    let [near, middling, far] = recipe.seen;
    // In order, whatever the file says.
    let seen = [0.0, near, middling.max(near), far.max(middling).max(near)];
    let mut drawn = 0;
    for ((x, z), plants) in stands {
        if drawn > MOST_MULLEIN {
            warn!("mullein: the recipe asks for more than {MOST_MULLEIN} triangles; the rest is left out");
            break;
        }
        for (root, _) in &plants {
            debug!("mullein at {:.2} {:.2} {:.2}", root.x, root.y, root.z);
        }
        let high = plants.iter().map(|p| p.0.y).sum::<f32>() / plants.len() as f32 + 0.8;
        let middle = Vec3::new((x as f32 + 0.5) * STAND, high, (z as f32 + 0.5) * STAND);
        for simple in 0..3 {
            let shape = stand(&plants, middle, simple, recipe);
            drawn += shape.indices().map_or(0, Indices::len) / 3;
            let mut one = commands.spawn((
                (InArea, Layer::Grass),
                TransmittedShadowReceiver,
                Mesh3d(meshes.add(shape)),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(middle),
                VisibilityRange::abrupt(seen[simple], seen[simple + 1]),
            ));
            // So far off nobody misses its shadow.
            if simple == 2 || !recipe.shadow {
                one.insert(NotShadowCaster);
            }
        }
    }
}

/// The grass on ground that is one piece, such as the cove's. Land in tiles looks after its own: `Meadow` in tiles.rs.
#[derive(Component)]
pub struct Lawn {
    thick: Much,
    /// What bushes and flowers take of it.
    taken: Arc<Taken>,
    paints: GrassPaint,
    parts: Vec<Entity>,
    /// What stood here until a moment ago.
    old: Vec<Entity>,
    /// Another choice was made: what grows for it, what has grown and is on its way to the graphics card, and what is there, unseen.
    coming: Option<Task<Vec<Piece>>>,
    left: Vec<Piece>,
    fresh: Vec<Entity>,
}

impl Lawn {
    /// Whether what one sees is not yet what was chosen.
    pub fn busy(&self) -> bool {
        self.coming.is_some() || !self.left.is_empty() || !self.fresh.is_empty() || !self.old.is_empty()
    }
}

/// Thinner or thicker while one plays. It grows on another thread, comes a little at a time, and changes places with what stands
/// here once all of it is there.
fn regrow(mut commands: Commands, mut lawns: Query<(&Shaped, &mut Lawn)>, mut meshes: ResMut<Assets<Mesh>>, area: Res<CurrentArea>, graphics: Option<Res<Graphics>>) {
    let thick = graphics.map_or(Much::Usual, |g| g.plants());
    for (shaped, mut lawn) in &mut lawns {
        if lawn.thick == thick && !lawn.busy() {
            continue;
        }
        let lawn = &mut *lawn;
        // A picture later than the new was shown, so that there is never a hole.
        lawn.old.drain(..).for_each(|part| commands.entity(part).despawn());
        if lawn.thick != thick {
            // Not there yet: asked again in the next picture.
            let Some(ground) = meshes.get(&shaped.whole).cloned() else { continue };
            lawn.thick = thick;
            lawn.fresh.drain(..).for_each(|part| commands.entity(part).despawn());
            lawn.left.clear();
            let (faces_from, taken, paints, (grass, herbs)) = (shaped.faces_from, lawn.taken.clone(), lawn.paints.clone(), so_thick(thick, &area.recipes.grass, &area.recipes.herbs));
            lawn.coming = Some(AsyncComputeTaskPool::get().spawn(async move {
                let (shaped, mut grown) = (Shaped { lips: vec![], faces_from, whole: default() }, Grown::default());
                grow_on(&ground, &shaped, 0, &grass, &herbs, &taken, &mut grown);
                grown.pieces(&paints).collect()
            }));
        }
        if let Some(pieces) = lawn.coming.as_mut().and_then(check_ready) {
            (lawn.coming, lawn.left) = (None, pieces);
        }
        if lawn.coming.is_some() {
            continue;
        }
        if lawn.left.is_empty() && !lawn.fresh.is_empty() {
            for part in &lawn.fresh {
                commands.entity(*part).insert(Visibility::Inherited);
            }
            lawn.old = std::mem::replace(&mut lawn.parts, std::mem::take(&mut lawn.fresh));
        }
        let mut handed = 0;
        while handed < super::grove::HANDED && let Some((mesh, paint, at, seen, _)) = lawn.left.pop() {
            handed += mesh.count_vertices();
            lawn.fresh.push(commands.spawn(((InArea, Layer::Grass), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(at), seen, Visibility::Hidden)).id());
        }
    }
}

/// What has been grown so far, before it is anything to draw.
#[derive(Default)]
pub struct Grown {
    patches: Patches<Patch>,
    beds: Plots,
    /// Only on land in tiles; the cove alone draws its own further off.
    flowers: Vec<flowers::Spot>,
}

/// Grass, then the low plants.
#[derive(Clone)]
pub struct GrassPaint([Handle<Painted>; 2], Flowering);

/// What flowers wear and their numbers; none while the switch is off.
type Flowering = Option<(Handle<Painted>, FlowersRecipe)>;

#[cfg(test)]
impl GrassPaint {
    pub fn none() -> Self {
        Self(default(), None)
    }
}

impl GrassPaint {
    /// All that grows here wears one of these.
    pub fn all(&self) -> impl Iterator<Item = &Handle<Painted>> {
        self.0.iter().chain(self.1.as_ref().map(|(paint, _)| paint))
    }

    pub fn new(area: &CurrentArea, painted: &mut Assets<Painted>, switches: &Switches) -> Self {
        let recipes = &area.recipes;
        let mut recipe = recipes.flowers.clone();
        if !switches.on("sea_pinks") {
            recipe.pinks.clear();
        }
        let flowering = switches.on("flowers").then(|| (flowers::paint(area, painted), recipe));
        let green = [(Kind::Grass, recipes.grass.colours()), (Kind::Herb, recipes.herbs.colours())].map(|(kind, colours)| {
            painted.add(Painted {
                base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, ..default() },
                extension: PaintedLight::tinted(area, kind, colours),
            })
        });
        Self(green, flowering)
    }
}

/// The last only on flowers, which are drawn finer once somebody comes near.
pub type Piece = (Mesh, Handle<Painted>, Vec3, VisibilityRange, Option<flowers::UpClose>);

/// On land in tiles they go where the long grass goes.
const FLOWERS_SEEN: f32 = 62.0;

impl Grown {
    /// Flowers on a piece of land, before its grass; gives what they take of it.
    pub(super) fn flower(&mut self, mesh: &Mesh, shaped: &Shaped, first: usize, paints: &GrassPaint, taken: &Taken) -> Option<Taken> {
        let (_, recipe) = paints.1.as_ref()?;
        let spots = flowers::spots(mesh, shaped, first, f32::MAX, recipe, taken, &[]);
        let low: Vec<_> = spots.iter().filter_map(flowers::Spot::low).collect();
        self.flowers.extend(spots);
        (!low.is_empty()).then(|| taken.clone().and(low.into_iter()))
    }

    /// One mesh after another, so that whoever is in a hurry can stop between them.
    pub fn pieces(self, paints: &GrassPaint) -> impl Iterator<Item = Piece> + Send + Sync + 'static {
        let Self { patches, beds, flowers } = self;
        let [grass, herb] = paints.0.clone();
        // Every drawing of a plot changes over at the same step, so they measure
        // from one middle, at the height the plants stand.
        let mut heights: HashMap<(i32, i32, bool), Vec2> = HashMap::default();
        for ((x, z, sort), bed) in &beds {
            let span = heights.entry((*x, *z, matches!(sort, Sort::Broad(_)))).or_insert(Vec2::new(f32::MAX, f32::MIN));
            *span = Vec2::new(span.x.min(bed.span().x), span.y.max(bed.span().y));
        }
        let turf = patches.into_iter().map(move |((x, z, short), patch)| {
            // Positions are relative to the patch, so its distance means something.
            let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * PATCH;
            // Sunk into the ground by then: `vertex` in painted.wesl.
            let seen = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, if short { 37.0 } else { 62.0 }) };
            (patch.mesh(), grass.clone(), middle, seen, None)
        });
        let low = beds.into_iter().filter(|(_, bed)| !bed.is_empty()).map(move |((x, z, sort), bed)| {
            let high = heights[&(x, z, matches!(sort, Sort::Broad(_)))].element_sum() * 0.5;
            let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * sort.plot() + Vec3::Y * high;
            (bed.mesh(high), herb.clone(), middle, sort.drawn(), None)
        });
        let flowers = paints.1.clone().filter(|_| !flowers.is_empty()).into_iter().flat_map(move |(paint, recipe)| {
            flowers::pieces(&flowers, &recipe, FLOWERS_SEEN).into_iter().map(move |(mesh, at, seen, close)| (mesh, paint.clone(), at, seen, close))
        });
        turf.chain(low).chain(flowers)
    }
}

type Stands = HashMap<(i32, i32), Vec<(Vec3, u32)>>;

/// Where mullein stands: a few together in dry, open, level meadow, and then
/// none for a long way, as in `reference/mine/wild-plants/02`.
fn mulleins(mesh: &Mesh, shaped: &Shaped, recipe: &MulleinRecipe) -> Stands {
    let mut stands = Stands::default();
    let (Some(VertexAttributeValues::Float32x3(at)), Some(color), Some(indices), Some(VertexAttributeValues::Float32x2(joins))) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.indices(),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
    ) else {
        return stands;
    };
    let grass = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][1],
        VertexAttributeValues::Unorm8x4(c) => c[i][1] as f32 / 255.0,
        VertexAttributeValues::Unorm16x4(c) => c[i][1] as f32 / 65535.0,
        _ => 0.0,
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).take(shaped.faces_from).enumerate() {
        // Well inside the turf, off the path and the sand.
        if tri.iter().any(|&i| joins[i][0] < 0.5 || grass(i) < 0.9) {
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let across = (b - a).cross(c - a);
        let heart = (a + b + c) / 3.0;
        // Only where somebody can come near.
        if heart.x.abs().max(heart.z.abs()) > 75.0 || heart.y < 2.4 || across.normalize_or(Vec3::Y).y.abs() < 0.86 {
            continue;
        }
        let company = ((patchy(heart.x / recipe.groups + 3.0, heart.z / recipe.groups, 53) - recipe.open) * 10.0).clamp(0.0, 1.0);
        let salt = (n as u32).wrapping_mul(64).wrapping_add(6 << 27);
        if pseudo_rand(salt) < across.length() * 0.5 * recipe.plants * company {
            let (mut u, mut v) = (pseudo_rand(salt + 1), pseudo_rand(salt + 2));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let spot = a + (b - a) * u + (c - a) * v;
            let plants = stands.entry(((spot.x / STAND).floor() as i32, (spot.z / STAND).floor() as i32)).or_default();
            // Their leaves need half a metre each way.
            if plants.iter().all(|p| p.0.distance(spot) > 0.65) {
                plants.push((spot, salt));
            }
        }
    }
    stands
}

fn stand(plants: &[(Vec3, u32)], middle: Vec3, simple: usize, recipe: &MulleinRecipe) -> Mesh {
    let (mut positions, mut normals, mut colors, mut uvs, mut indices) = (vec![], vec![], vec![], vec![], vec![]);
    for (root, seed) in plants {
        let plant = Mullein::grown(*seed, simple, recipe);
        let (first, shift) = (positions.len() as u32, *root - middle);
        colors.extend(plant.painted());
        positions.extend(plant.positions.iter().map(|p| (Vec3::from(*p) + shift).to_array()));
        normals.extend(plant.normals);
        // The shader has to tell leaves from the rest.
        uvs.extend(plant.uvs.iter().zip(&plant.colors).map(|(uv, c)| [uv[0], uv[1] + if c[2] == LEAF { 0.0 } else { 2.0 }]));
        indices.extend(plant.indices.iter().map(|i| i + first));
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices));
    packed(mesh, AttributeQuantization::Unorm8)
}

/// Under half the bytes for each point: there are millions, and all of them
/// stay on the graphics card.
pub fn packed(mesh: Mesh, colors: AttributeQuantization) -> Mesh {
    let mut mesh = packed_but_uv(mesh, colors);
    // Grass has none, and says so.
    let _ = mesh.quantize_float32_attribute(Mesh::ATTRIBUTE_UV_0, AttributeQuantization::Float16);
    mesh
}

/// For uv that say more than Float16 holds, which knows nothing above 65504.
pub(super) fn packed_but_uv(mesh: Mesh, colors: AttributeQuantization) -> Mesh {
    let small = MeshCompressionArgs {
        compress_indices: true,
        quantize_attributes: vec![(Mesh::ATTRIBUTE_COLOR.id, colors)].into(),
        // Not the positions: Bevy 0.20 forgets how to unpack those of a mesh
        // that only the graphics card keeps, and draws nothing.
        // Nor the uv, which are only written shorter: to unpack them each mesh needs a
        // buffer to itself, and that is dear every picture (`tables.rs`).
        compress_attributes: MeshAttributeCompressionFlags::COMPRESS_NORMAL,
    };
    let mut mesh = mesh.compressed_mesh(&small).unwrap_or_else(|(mesh, _)| mesh);
    // Lists that grew by doubling are up to half empty, and may wait for long.
    for (_, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(all) => all.shrink_to_fit(),
            VertexAttributeValues::Float32x2(all) => all.shrink_to_fit(),
            _ => {}
        }
    }
    match mesh.indices_mut() {
        Some(Indices::U16(all)) => all.shrink_to_fit(),
        Some(Indices::U32(all)) => all.shrink_to_fit(),
        None => {}
    }
    mesh
}

/// Nothing falls where nothing grew.
fn smooth_in(cover: f32) -> f32 {
    ((cover - 0.35) / 0.25).clamp(0.0, 1.0)
}

/// By patch, and by whether it is short turf.
type Patches<T> = HashMap<(i32, i32, bool), T>;
type Plots = HashMap<(i32, i32, Sort), Herbs>;

/// `first` is the number of its first triangle, which decides how each plant
/// looks: land made in many meshes gives every one its own.
pub(super) fn grow_on(mesh: &Mesh, shaped: &Shaped, first: usize, recipe: &GrassRecipe, herbs: &HerbRecipe, taken: &Taken, grown: &mut Grown) {
    let Grown { patches, beds, .. } = grown;
    let (
        Some(VertexAttributeValues::Float32x3(at)),
        Some(VertexAttributeValues::Float32x3(normals)),
        Some(color),
        Some(indices),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.indices(),
    )
    else {
        warn!("the ground has no paint to grow grass from");
        return;
    };
    let grass: Vec<f32> = match color {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| c[1]).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c[1] as f32 / 255.0).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c[1] as f32 / 65535.0).collect(),
        _ => return,
    };
    // Rock and trodden path, which is whatever the paint leaves over.
    let hard: Vec<f32> = match color {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| 1.0 - c[0] - c[1]).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| 1.0 - (c[0] as f32 + c[1] as f32) / 255.0).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| 1.0 - (c[0] as f32 + c[1] as f32) / 65535.0).collect(),
        _ => return,
    };
    // Metres inside the turf: `edges.rs`. Plants keep to it.
    let Some(VertexAttributeValues::Float32x2(joins)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
        return;
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).take(shaped.faces_from).enumerate().map(|(n, tri)| (n + first, tri)) {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let inside = (joins[tri[0]][0] + joins[tri[1]][0] + joins[tri[2]][0]) / 3.0;
        if inside < 0.0 {
            // Marram goes ahead of the turf, out into the sand.
            let (size, up) = ((b - a).cross(c - a).length() * 0.5, Vec3::from(normals[tri[0]]));
            let heart = (a + b + c) / 3.0;
            let sand = 1.0 - (hard[tri[0]] + grass[tri[0]]).min(1.0);
            let many = 5.0 * smooth_in(inside * 0.4 + 0.6) * ((patchy(heart.x / 1.7, heart.z / 1.7, 37) - 0.30) * 2.4).clamp(0.0, 1.0) * (sand * 6.0).min(1.0);
            let s = (n as u32).wrapping_mul(64).wrapping_add(5 << 28);
            if pseudo_rand(s) < size * many {
                let key = ((heart.x / PATCH).floor() as i32, (heart.z / PATCH).floor() as i32, false);
                let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * PATCH;
                patches.entry(key).or_default().tussock(heart - middle, up, up, s, 0.25 + 0.55 * pseudo_rand(s + 1), recipe);
            }
            continue;
        }
        let cover = ((grass[tri[0]] + grass[tri[1]] + grass[tri[2]]) / 3.0).max(0.45);
        let size = (b - a).cross(c - a).length() * 0.5;
        let seed = (n as u32).wrapping_mul(64);
        let slope = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let slope = slope * slope.y.signum();
        let heart = (a + b + c) / 3.0;
        let bed = Bed::at(heart.x, heart.z, (hard[tri[0]] + hard[tri[1]] + hard[tri[2]]) / 3.0);
        // How steep it is here at large: by the single triangle whole ones stay bare on a hill, with sharp edges.
        let lie = tri.iter().map(|&k| Vec3::from(normals[k]).normalize_or(Vec3::Y).y).sum::<f32>() / 3.0;
        if lie > 0.72 {
            let mut sow = |each: f32, salt: u32, small: bool, plant: fn(&mut Herbs, Footing, u32)| {
                let salt = (n as u32).wrapping_mul(512).wrapping_add(salt << 27);
                for k in 0..(size * each + pseudo_rand(salt)) as u32 {
                    let s = salt.wrapping_add(k * 3 + 1);
                    // Spread evenly, never quite in rows: chance alone leaves holes.
                    let (mut u, mut v) = (
                        (pseudo_rand(salt ^ 1) + k as f32 * 0.754_877_7).fract(),
                        (pseudo_rand(salt ^ 2) + k as f32 * 0.569_840_3).fract(),
                    );
                    if u + v > 1.0 {
                        (u, v) = (1.0 - u, 1.0 - v);
                    }
                    let spot = a + (b - a) * u + (c - a) * v;
                    if taken.room(spot) < 0.6 {
                        continue;
                    }
                    let sorts: &[Sort] = match small {
                        true if k % 2 == 1 => &[Sort::Early],
                        true => &[Sort::Small],
                        false => &[Sort::Broad(0), Sort::Broad(1), Sort::Broad(2)],
                    };
                    for &sort in sorts {
                        let wide = sort.plot();
                        let key = ((spot.x / wide).floor() as i32, (spot.z / wide).floor() as i32, sort);
                        let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * wide;
                        let bed = beds.entry(key).or_insert_with(|| match sort {
                            Sort::Broad(simple) => Herbs::drawn(simple, false),
                            Sort::Small => Herbs::default(),
                            Sort::Early => Herbs::drawn(0, true),
                        });
                        plant(bed, Footing { at: spot - middle, up: slope }, s);
                    }
                }
            };
            sow(herbs.mallows * bed.mallow * cover, 1, false, Herbs::mallow);
            sow(herbs.chickweeds * bed.chickweed * cover, 2, true, Herbs::chickweed);
            // Last year's blades: under the tussocks, and between the mallows.
            let fallen = ((1.0 - cover) * 0.5).max(bed.mallow).max(bed.chickweed * 0.25) + 0.03;
            sow(herbs.straws * fallen * smooth_in(cover), 3, true, Herbs::straw);
            sow(herbs.stubs * fallen * smooth_in(cover), 4, true, Herbs::stub);
            // Here and there in the other two, hardly ever alone.
            let company = (bed.chickweed * 0.8).max(bed.mallow * 0.4).max(0.015);
            sow(herbs.toothed * company * cover, 5, false, Herbs::toothed);
        }
        let normal = Vec3::from(normals[tri[0]]).lerp(Vec3::Y, 0.4).normalize_or(Vec3::Y);
        // Where turf gives out into sand, marram takes over.
        let edge = ((1.0 - cover) * 2.2).min(1.0);
        // It stands in companies with gaps between, and strays into the meadow.
        let company = patchy(heart.x / 1.7, heart.z / 1.7, 37);
        let strays = ((patchy(heart.x / 7.0 + 9.0, heart.z / 7.0, 41) - 0.36) * 2.4).clamp(0.0, 1.0);
        // Feet keep it off the path.
        let trodden = (hard[tri[0]] + hard[tri[1]] + hard[tri[2]]) / 3.0;
        let marram = (edge * 1.1).max(strays * recipe.strays) * ((company - 0.30) * 2.4).clamp(0.06, 1.3) * bed.room() * (1.0 - trodden * 3.5).max(0.0);
        let mut grow = |many: f32, salt: u32, short: bool, plant: &mut dyn FnMut(&mut Patch, Vec3, Vec3, u32)| {
            let salt = seed.wrapping_add(salt << 28);
            for k in 0..(size * many + pseudo_rand(salt)) as u32 {
                let s = salt.wrapping_add(k * 3 + 1);
                let (mut u, mut v) = (pseudo_rand(s), pseudo_rand(s.wrapping_add(1)));
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                let spot = a + (b - a) * u + (c - a) * v;
                // Turf thins out towards a bush; a tussock wants all its room.
                let room = taken.room(spot);
                if room < 1.0 && (!short || pseudo_rand(s.wrapping_add(2)) >= room) {
                    continue;
                }
                let key = ((spot.x / PATCH).floor() as i32, (spot.z / PATCH).floor() as i32, short);
                let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * PATCH;
                plant(patches.entry(key).or_default(), spot, spot - middle, s);
            }
        };
        grow(recipe.turf * cover * bed.room() * (1.0 - 0.45 * edge), 0, true, &mut |patch, spot, root, s| {
            // Cropped here, shaggy there, never one height for long.
            let drift = ((spot.x * 0.23).sin() + (spot.z * 0.31 + spot.x * 0.1).sin()) * 0.25 + 0.5;
            let shaggy = patchy(spot.x / 0.9, spot.z / 0.9, 43);
            let [least, lie, spots] = recipe.turf_tall;
            let tall = least + lie * drift + spots * shaggy * shaggy;
            // A small bush would drown in what is shaggy.
            let tall = tall * (1.0 - 0.45 * (1.0 - taken.room(spot)));
            patch.tuft(root, slope, normal, s, tall * (0.6 + 0.4 * bed.room()), recipe);
        });
        grow(recipe.tussocks * marram, 1, false, &mut |patch, spot, root, s| {
            let luck = pseudo_rand(s.wrapping_add(2));
            let [least, spots, rim] = recipe.tussock_tall;
            let tall = least + spots * patchy(spot.x / 4.0, spot.z / 4.0 + 5.0, 47) + rim * edge;
            patch.tussock(root, slope, normal, s, tall * (0.35 + 0.95 * luck * luck.sqrt()), recipe);
        });
    }
    // Blades that have grown out past the edge of the turf hang over it.
    for (n, (at, out)) in shaped.lips.iter().enumerate() {
        let key = ((at.x / PATCH).floor() as i32, (at.z / PATCH).floor() as i32, true);
        let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * PATCH;
        patches.entry(key).or_default().fringe(*at - middle, *out, n as u32 * 64 + 7, recipe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bit of meadow, 30 m each way, that gives out into sand on one side and
    /// into a path on another, gently rolling.
    fn meadow() -> (Mesh, Shaped) {
        const N: usize = 61;
        let (mut at, mut color, mut joins, mut indices) = (vec![], vec![], vec![], vec![]);
        for j in 0..N {
            for i in 0..N {
                let (x, z) = (i as f32 * 0.5 - 15.0, j as f32 * 0.5 - 15.0);
                at.push([x, 3.0 + 0.3 * (x * 0.4).sin() * (z * 0.3).cos(), z]);
                let turf = ((x + 12.0) * 0.25).clamp(0.0, 1.0);
                let path = ((z - 11.0) * 0.4).clamp(0.0, 1.0);
                let grass = turf * (1.0 - path);
                color.push([1.0 - turf, grass, 0.0, 1.0]);
                joins.push([x + 12.0, 0.0]);
                if i + 1 < N && j + 1 < N {
                    let a = (j * N + i) as u32;
                    indices.extend([a, a + N as u32, a + 1, a + 1, a + N as u32, a + N as u32 + 1]);
                }
            }
        }
        let faces_from = indices.len() / 3;
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, joins)
            .with_inserted_indices(Indices::U32(indices))
            .with_computed_smooth_normals();
        let lips = (0..200).map(|n| (Vec3::new(-12.0, 3.0, n as f32 * 0.1 - 10.0), Vec3::NEG_X)).collect();
        (mesh, Shaped { lips, faces_from, whole: default() })
    }

    fn grown(mesh: &Mesh, shaped: &Shaped, recipe: &GrassRecipe, herbs: &HerbRecipe) -> Grown {
        let mut grown = Grown::default();
        grow_on(mesh, shaped, 0, recipe, herbs, &Taken::default(), &mut grown);
        grown
    }

    /// Every number of every point that grows on it, in one, as the graphics card gets them.
    fn fingerprint(recipe: &GrassRecipe, herbs: &HerbRecipe) -> u64 {
        let (mesh, shaped) = meadow();
        let Grown { patches, beds: plots, .. } = grown(&mesh, &shaped, recipe, herbs);
        let mut all = 0xcbf2_9ce4_8422_2325u64;
        let mut take = |mesh: Mesh| {
            let points = mesh.create_packed_vertex_buffer_data();
            points.iter().chain(mesh.get_index_buffer_bytes().unwrap()).for_each(|b| all = (all ^ *b as u64).wrapping_mul(0x0100_0000_01b3));
        };
        let mut patches: Vec<_> = patches.into_iter().collect();
        patches.sort_by_key(|p| p.0);
        patches.into_iter().for_each(|(_, p)| take(p.mesh()));
        let mut plots: Vec<_> = plots.into_iter().map(|((x, z, sort), bed)| ((x, z, match sort { Sort::Broad(n) => n, Sort::Small => 3, Sort::Early => 4 }), bed)).collect();
        plots.sort_by_key(|p| p.0);
        plots.into_iter().filter(|(_, bed)| !bed.is_empty()).for_each(|(_, bed)| take(bed.mesh(0.0)));
        all
    }

    /// The usual recipes give the grass as it was when recipes came in. Changed how it
    /// grows, on purpose? Then this is the new number.
    #[test]
    fn the_usual_recipe_is_the_usual_grass() {
        const USUAL: u64 = 0x0f93_b5a8_5831_42e9;
        let (mut grass, mut herbs) = (GrassRecipe::default(), HerbRecipe::default());
        assert_eq!(fingerprint(&grass, &herbs), USUAL, "{:#x}", fingerprint(&grass, &herbs));
        herbs.straws = 180.0;
        assert_ne!(fingerprint(&grass, &herbs), USUAL);
        (grass.turf_tall[0], herbs) = (0.10, default());
        assert_ne!(fingerprint(&grass, &herbs), USUAL);
    }

    #[test]
    fn thin_leaves_out_here_and_there_and_thick_adds() {
        let (mesh, shaped) = meadow();
        let feet = |much: Much| {
            let (mut grass, herbs) = so_thick(much, &GrassRecipe::default(), &HerbRecipe::default());
            // Only where they stand is compared.
            grass.wide = 1.0;
            let mut all: HashMap<(i32, i32), Vec<[u32; 3]>> = HashMap::default();
            for ((x, z, short), patch) in grown(&mesh, &shaped, &grass, &herbs).patches {
                if short {
                    all.entry((x, z)).or_default().extend(patch.positions.iter().map(|p| p.map(f32::to_bits)));
                }
            }
            all
        };
        let (thin, usual, thick) = (feet(Much::Less), feet(Much::Usual), feet(Much::More));
        let within = |few: &HashMap<_, Vec<[u32; 3]>>, many: &HashMap<_, Vec<[u32; 3]>>| few.iter().all(|(at, few)| {
            let many: bevy::platform::collections::HashSet<_> = many[at].iter().collect();
            few.iter().all(|p| many.contains(p))
        });
        assert!(within(&thin, &usual) && within(&usual, &thick), "the same blades, fewer or more");
        // Alike in every patch: none bare, none as it was.
        for (at, usual) in usual.iter().filter(|(_, points)| points.len() > 5000) {
            let share = |of: &HashMap<_, Vec<_>>| of.get(at).map_or(0, Vec::len) as f32 / usual.len() as f32;
            assert!((0.27..0.45).contains(&share(&thin)) && (1.6..2.0).contains(&share(&thick)), "{at:?}: {} and {}", share(&thin), share(&thick));
        }
        let (grass, herbs) = so_thick(Much::Usual, &GrassRecipe::default(), &HerbRecipe::default());
        assert!(grass == GrassRecipe::default() && herbs == HerbRecipe::default());
    }

    #[test]
    fn the_recipes_in_the_files_can_be_grown() {
        let (mesh, shaped) = meadow();
        let mut extremes = [(GrassRecipe::default(), HerbRecipe::default()), default()];
        extremes[0].0.bounds().into_iter().chain(extremes[0].1.bounds()).for_each(|(v, least, _)| *v = least);
        extremes[1].0.bounds().into_iter().chain(extremes[1].1.bounds()).for_each(|(v, _, most)| *v = most);
        let files = (crate::recipes::from_file::<GrassRecipe>(), crate::recipes::from_file::<HerbRecipe>());
        for (grass, herbs) in extremes.iter().chain([&files]) {
            let Grown { patches, beds: plots, .. } = grown(&mesh, &shaped, grass, herbs);
            assert!(patches.values().all(|p| p.positions.iter().chain(&p.normals).flatten().all(|v| v.is_finite()) && p.colors.iter().flatten().all(|v| v.is_finite())));
            assert!(plots.values().all(|b| b.is_empty() || b.span().is_finite()));
        }
    }
}
