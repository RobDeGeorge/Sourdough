//! She comes on about one evening in five, off the headland of the island: sings from afar, watches whoever stands
//! there with only her head over the water, and dives when one comes near. `Mermaid` in `animals.rs` moves her;
//! this gives her the sea and draws her, bent by `spine` in painted.wesl.
//! The model is `assets/things/sea_beasts/mermaid.glb`, laid flat by `blender/mermaid_swims.py`.

use avian3d::prelude::*;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::animals::{Animal, Event, Kind as Beast, Pose, Seen, World as _};
use super::beasts::{Heights, Here};
use super::day::Clock;
use super::doze::{Doze, Eyes, Since, steps};
use super::origin::{Origin, Shifted};
use super::painted::Painted;
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use super::yard;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

const FILE: &str = "things/sea_beasts/mermaid.glb";
/// Seven metres of water, sixty from the edge of the headland.
const HOME: Vec2 = Vec2::new(-222.0, -72.0);
/// Says which evenings are hers.
const SEED: u64 = 6;
const SEEN: f32 = 300.0;
/// Hidden, she only drifts about under water; closer than this she does it at every picture.
const HIDES: f32 = 150.0;
/// Closer than this she is drawn with every hair.
const CLOSE: f32 = 13.0;
/// From her hips, where the model has its middle, up to her throat.
const THROAT: f32 = 0.52;
/// So far she lifts her throat out of the water where she stands: shoulders and all, or from the headland one sees a seal.
const RISE: f32 = 0.28;

#[derive(Resource)]
struct Her {
    moves: Animal,
    file: Handle<Gltf>,
    paints: Vec<Handle<Painted>>,
    heights: Heights,
    before: Option<Vec3>,
    /// 1 where she stands upright in the water.
    stands: f32,
    /// Called for a picture: this evening is hers.
    evening: Option<u32>,
}

/// Where her throat is, and whether somebody wants her here at once, for a picture.
#[derive(Resource, Default)]
pub struct MermaidAt {
    pub at: Vec3,
    pub now: bool,
}

#[derive(Component)]
struct Mermaid;

#[derive(Component, PartialEq, Clone, Copy)]
enum Shape {
    Near,
    Far,
}

pub struct MermaidPlugin;

impl Plugin for MermaidPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MermaidAt>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Her>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, (draw, live).chain().run_if(resource_exists::<Her>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing)).and_then(awake)));
    }
}

/// She dozes while she is hidden far out, and while nobody can see her.
fn awake(her: Res<Her>, known: Res<MermaidAt>, eyes: Eyes, mut doze: Doze) -> bool {
    let pose = her.moves.pose();
    let near = known.now || if pose.visible { eyes.may_see(pose.at, 3.0, SEEN) } else { eyes.far(pose.at) < HIDES };
    doze.over(near, 0.11)
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, origin: Res<Origin>, assets: Res<AssetServer>) {
    let Some(middle) = area.def.water_level_y else { return };
    if area.id != "island_cove" || !switches.on("mermaid") {
        return;
    }
    let home = (HOME - origin.patterns()).extend(middle - 1.0).xzy();
    commands.spawn(((InArea, Layer::People), Mermaid, Transform::default(), Visibility::Hidden));
    commands.insert_resource(Her { moves: Animal::new(Beast::Mermaid, home, SEED), file: assets.load(FILE), paints: Vec::new(), heights: Heights::default(), before: None, stands: 0.0, evening: None });
}

/// Once, when her file has come.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    mut her: ResMut<Her>,
    whole: Single<Entity, With<Mermaid>>,
    area: Res<CurrentArea>,
    assets: Res<AssetServer>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    looks: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    if !her.paints.is_empty() || !assets.is_loaded_with_dependencies(&her.file) {
        return;
    }
    let Some(gltf) = gltfs.get(&her.file) else { return };
    let paints = yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    for paint in paints.values() {
        if let Some(mut paint) = painted.get_mut(paint) {
            paint.extension.bends();
        }
    }
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let shape = if node.name.starts_with("far_") { Shape::Far } else { Shape::Near };
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            // The shader bends her out of her box.
            commands.spawn((ChildOf(*whole), shape, Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Visibility::Hidden, NotShadowCaster, NoFrustumCulling));
        }
    }
    her.paints = paints.into_values().collect();
}

/// Where the straight model goes, and how its spine runs: three times four numbers for `spine` in painted.wesl.
fn posed(pose: &Pose, stands: f32) -> (Transform, [Vec4; 3]) {
    let [fluke, _, _, side, look, song] = pose.parts;
    // Ahead is +Z for `animals.rs`, and the model's head is at -Z, its face down. Upright, her whole body turns to look.
    let ahead = pose.turn * Quat::from_rotation_y(std::f32::consts::PI);
    let level = Quat::from_rotation_y((pose.turn * Vec3::Z).x.atan2((pose.turn * Vec3::Z).z) + look + std::f32::consts::PI);
    let turn = ahead.slerp(level * Quat::from_rotation_x(1.48), stands);
    // `at` is her throat when she stands, so that her head is over the water, and near her middle when she swims.
    let at = pose.at + (Vec3::Y * RISE - turn * Vec3::NEG_Z * THROAT) * stands;
    // Swimming she holds her head up, to see where she goes.
    let neck = 0.30 * (1.0 - stands);
    let spine = [Vec4::new(neck, side * 0.5, fluke * 0.5, song * 0.3), Vec4::from(pose.bend) * (1.0 - 0.55 * stands), Vec4::new(0.0, 0.0, 0.0, 1.0)];
    (Transform::from_translation(at).with_rotation(turn), spine)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn live(
    mut her: ResMut<Her>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, clock, mut slept): (Res<Time>, Res<Clock>, Local<Since>),
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Query<Entity, With<Player>>),
    mut shifts: MessageReader<Shifted>,
    mut splashes: MessageWriter<crate::world::Splash>,
    mut known: ResMut<MermaidAt>,
    mut paints: ResMut<Assets<Painted>>,
    whole: Single<(&mut Transform, &mut Visibility), (With<Mermaid>, Without<PlayerCamera>, Without<Shape>)>,
    mut shapes: Query<(&Shape, &mut Visibility), Without<Mermaid>>,
) {
    let _watch = super::survey::watch("mermaid");
    let Some(middle) = area.def.water_level_y else { return };
    let her = &mut *her;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    her.moves.shift(moved);
    let since = slept.last(&time);
    let (many, piece) = steps(since);
    let (who, dt) = (eye.translation, many as f32 * piece);
    let speed = her.before.map_or(Vec3::ZERO, |b| (who + moved - b) / since.max(1e-3));
    let speed = if speed.length() > 30.0 { Vec3::ZERO } else { speed };
    her.before = Some(who);
    let (mut at, mut shown) = whole.into_inner();
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(body.iter());
    let here = Here { solid: &solid, sea: &sea, middle, surf: &surf, land, off: origin.patterns(), space: &space, heights: &her.heights };
    // Until the sea bed has been measured nobody knows where the water is.
    if her.moves.home().distance(who) > SEEN + 200.0 || here.bed(her.moves.home().xz() + here.off).is_none() {
        return;
    }
    let level = sea.level().unwrap_or(middle);
    let deep = here.bed(who.xz() + here.off).is_some_and(|bed| level - bed > 0.9);
    let seen = Seen { player: who, speed, swimming: deep && who.y < level + 0.6, hour: clock.hour, day: clock.day.max(0) as u32, ..default() };
    if std::mem::take(&mut known.now) {
        // The clock stands still for a picture: she comes at once, and has seen somebody a good way off.
        let home = her.moves.home();
        let from = Seen { player: home + (who - home).with_y(0.0).normalize_or(Vec3::X) * 34.0, speed: Vec3::ZERO, swimming: false, hour: 20.5, ..seen };
        for day in 0..60 {
            her.moves = Animal::new(Beast::Mermaid, home, SEED);
            her.moves.step(&here, &Seen { day, ..from }, 0.0);
            if her.moves.pose().visible {
                her.evening = Some(day);
                break;
            }
        }
        for _ in 0..90 {
            her.moves.step(&here, &Seen { day: her.evening.unwrap_or(0), ..from }, 1.0 / 30.0);
        }
        her.stands = 1.0;
        let p = her.moves.pose();
        info!("mermaid called: evening {:?}, visible {}, under {}, at {:.1}, home {:.1}, eye {:.1}, water {:?}, bed {:?}, parts {}", her.evening, p.visible, p.under, p.at, home, who, here.water(p.at.x, p.at.z), here.bed(p.at.xz() + here.off), her.paints.len());
    }
    let seen = Seen { day: her.evening.unwrap_or(seen.day), ..seen };
    for _ in 0..many {
        for event in her.moves.step(&here, &seen, piece) {
            if let Event::Splash { at, strength } = event {
                // Slipping under, not falling in: a few soft ones side by side. A hard one throws a jet straight up.
                for (i, [x, z]) in [[0.0, 0.0], [0.24, 0.13], [-0.19, 0.22], [0.07, -0.27], [-0.26, -0.10]].into_iter().enumerate() {
                    let share = 0.30 - 0.03 * i as f32;
                    splashes.write(crate::world::Splash { at: at + Vec3::new(x, 0.0, z), strength: strength.min(1.0) * share });
                }
            }
        }
    }
    let pose = her.moves.pose();
    let far = pose.at.distance(who);
    let stands = !pose.under;
    her.stands += (f32::from(stands) - her.stands) * (1.0 - (-dt * 1.8).exp());
    let (place, spine) = posed(&pose, her.stands);
    (*at, known.at) = (place, pose.at);
    let see = pose.visible && far < SEEN;
    shown.set_if_neq(if see { Visibility::Inherited } else { Visibility::Hidden });
    if !see {
        return;
    }
    for (shape, mut shown) in &mut shapes {
        shown.set_if_neq(if (*shape == Shape::Near) == (far < CLOSE) { Visibility::Inherited } else { Visibility::Hidden });
    }
    for paint in &her.paints {
        if let Some(mut paint) = paints.get_mut(paint) {
            paint.extension.spine(spine);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(at: Vec3) -> Pose {
        Pose { at, turn: Quat::IDENTITY, bend: [0.0; 4], parts: [0.0; 6], glow: 0.0, under: false, visible: true }
    }

    #[test]
    fn she_swims_face_down_and_stands_facing_you() {
        let (at, _) = posed(&pose(Vec3::ZERO), 0.0);
        assert!((at.rotation * Vec3::NEG_Z - Vec3::Z).length() < 1e-4, "head first");
        assert!((at.rotation * Vec3::NEG_Y - Vec3::NEG_Y).length() < 1e-4, "face down");
        let (at, _) = posed(&pose(Vec3::ZERO), 1.0);
        assert!((at.rotation * Vec3::NEG_Y).z > 0.95, "she looks ahead");
        // Eyes 0.66 m from her hips, the fin 1.8 the other way.
        assert!((0.05..0.25).contains(&(at.transform_point(Vec3::new(0.0, 0.0, -0.66)).y - RISE)));
        assert!(at.transform_point(Vec3::new(0.0, 0.0, 1.8)).y < -1.8);
    }
}
