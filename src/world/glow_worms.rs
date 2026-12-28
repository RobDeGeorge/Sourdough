//! Glow-worms on the roof of the cave, where hardly any daylight comes: small lights, each with a few threads hanging
//! under it, in colonies that lie closer together the darker it is. They show the way through the passage behind the
//! waterfall, without a word. Where it is dark the rock itself says: `alpha` in its corners, from blender/cave.py.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::cave::Hollow;
use super::pseudo_rand;
use crate::player::PlayerCamera;
use crate::recipes::Recipe;
use crate::state::AppState;

/// `assets/recipes/glow_worms.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GlowWormsRecipe {
    /// Colonies in all, how many metres they keep from one another, and how wide each is.
    pub colonies: f32,
    pub apart: f32,
    pub wide: f32,
    /// Worms in a full colony.
    pub worms: f32,
    /// More daylight than this, and there are none.
    pub dark: f32,
    /// How bright a worm is on the screen, and its threads beside it.
    pub bright: f32,
    pub threads: f32,
    /// Lumens that a colony gives the rock, and how many metres that reaches.
    pub lumens: f32,
    pub range: f32,
}

impl Default for GlowWormsRecipe {
    fn default() -> Self {
        Self { colonies: 16.0, apart: 2.4, wide: 0.55, worms: 26.0, dark: 0.10, bright: 2.2, threads: 0.16, lumens: 1500.0, range: 4.5 }
    }
}

impl Recipe for GlowWormsRecipe {
    const NAME: &'static str = "glow_worms";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        vec![
            (&mut self.colonies, 0.0, 24.0),
            (&mut self.apart, 1.0, 8.0),
            (&mut self.wide, 0.1, 2.0),
            (&mut self.worms, 0.0, 80.0),
            (&mut self.dark, 0.0, 0.5),
            (&mut self.bright, 0.0, 20.0),
            (&mut self.threads, 0.0, 1.0),
            (&mut self.lumens, 0.0, 40_000.0),
            (&mut self.range, 0.5, 10.0),
        ]
    }
}

/// Blue-green, as they are.
const COLOUR: LinearRgba = LinearRgba::rgb(0.10, 0.95, 0.72);
/// They cannot be seen from outside, and hardly farther than this within.
const SEEN: f32 = 45.0;
/// So many tries for a place, and the same places each time.
const TRIES: u32 = 900;

pub struct GlowWormsPlugin;

impl Plugin for GlowWormsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, wake.run_if(in_state(AppState::Playing)));
    }
}

/// What a colony gives the rock round it.
#[derive(Component)]
pub(super) struct Colony {
    lumens: f32,
    beat: f32,
}

/// The lights cost nothing while nobody is in the cave; within, they swell and fade a little, each in its own time.
fn wake(time: Res<Time>, eye: Single<&Transform, (With<PlayerCamera>, Without<Hollow>)>, cave: Query<&Transform, With<Hollow>>, mut colonies: Query<(&Colony, &mut PointLight, &mut Visibility)>) {
    let Ok(cave) = cave.single() else { return };
    let within = Hollow::holds(eye.translation - cave.translation);
    for (colony, mut light, mut seen) in &mut colonies {
        seen.set_if_neq(if within { Visibility::Inherited } else { Visibility::Hidden });
        if within {
            light.intensity = colony.lumens * (0.9 + 0.1 * (time.elapsed_secs_wrapped() * 0.35 + colony.beat).sin());
        }
    }
}

/// A piece of the roof in the dark: its corners, and how much daylight comes there.
struct Roof {
    corners: [Vec3; 3],
    light: f32,
}

/// All the dark roof of one mesh of the cave.
fn roofs(mesh: &Mesh, dark: f32) -> Vec<Roof> {
    let (Some(at), Some(color), Some(indices)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()), mesh.attribute(Mesh::ATTRIBUTE_COLOR), mesh.indices()) else { return Vec::new() };
    let light = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][3],
        VertexAttributeValues::Unorm16x4(c) => c[i][3] as f32 / 65535.0,
        VertexAttributeValues::Unorm8x4(c) => c[i][3] as f32 / 255.0,
        _ => 1.0,
    };
    let all: Vec<usize> = indices.iter().collect();
    all.chunks_exact(3)
        .filter_map(|t| {
            let corners = [t[0], t[1], t[2]].map(|i| Vec3::from(at[i]));
            let looks = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
            let light = t.iter().map(|&i| light(i)).sum::<f32>() / 3.0;
            (looks.y < -0.45 && light < dark).then_some(Roof { corners, light })
        })
        .collect()
}

/// Where the colonies are, and each one's worms.
fn settle(roof: &[Roof], r: &GlowWormsRecipe) -> Vec<(Vec3, Vec<Vec3>)> {
    let mut sum = 0.0;
    let sizes: Vec<f32> = roof.iter().map(|p| { sum += (p.corners[1] - p.corners[0]).cross(p.corners[2] - p.corners[0]).length() * 0.5; sum }).collect();
    let luck = |n: u32| pseudo_rand(n.wrapping_mul(7919).wrapping_add(17));
    let somewhere = |n: u32| {
        let piece = &roof[sizes.partition_point(|s| *s < luck(n) * sum).min(roof.len() - 1)];
        let (a, b) = (luck(n + 1), luck(n + 2));
        let (a, b) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
        (piece.corners[0] + (piece.corners[1] - piece.corners[0]) * a + (piece.corners[2] - piece.corners[0]) * b, piece.light)
    };
    let mut found: Vec<(Vec3, Vec<Vec3>)> = Vec::new();
    if roof.is_empty() {
        return found;
    }
    for i in 0..TRIES {
        if found.len() >= r.colonies as usize {
            break;
        }
        let (at, light) = somewhere(i * 5);
        // The darker, the closer together.
        let apart = r.apart * (1.0 + 1.2 * light / r.dark.max(0.001));
        if found.iter().all(|(other, _)| other.distance(at) > apart) {
            found.push((at, Vec::new()));
        }
    }
    let near: Vec<Vec<&Roof>> = found.iter().map(|(at, _)| roof.iter().filter(|p| p.corners.iter().any(|c| c.distance(*at) < r.wide * 2.2)).collect()).collect();
    for (k, (at, worms)) in found.iter_mut().enumerate() {
        let many = (r.worms * (0.45 + 0.55 * luck(90_000 + k as u32))) as usize;
        for i in 0..many as u32 * 12 {
            if worms.len() >= many || near[k].is_empty() {
                break;
            }
            let n = 100_000 + k as u32 * 4000 + i * 5;
            let piece = near[k][(luck(n) * near[k].len() as f32) as usize % near[k].len()];
            let (a, b) = (luck(n + 1), luck(n + 2));
            let (a, b) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
            let place = piece.corners[0] + (piece.corners[1] - piece.corners[0]) * a + (piece.corners[2] - piece.corners[0]) * b;
            // Many in the middle, few at the edge.
            if luck(n + 3) < (-(place.distance(*at) / r.wide).powi(2)).exp() {
                worms.push(place);
            }
        }
    }
    found
}

/// Every worm a small bead, and under it two to four threads with drops on them.
fn drawn(colonies: &[(Vec3, Vec<Vec3>)], r: &GlowWormsRecipe) -> Mesh {
    let (mut at, mut color, mut indices) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 4]>::new(), Vec::<u32>::new());
    // Six corners and eight faces, pulled long for a drop and longer for a thread.
    let mut bead = |middle: Vec3, wide: f32, high: f32, bright: f32| {
        let first = at.len() as u32;
        for way in [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z, Vec3::Y, -Vec3::Y] {
            at.push((middle + way * Vec3::new(wide, high, wide)).to_array());
            color.push([COLOUR.red * bright, COLOUR.green * bright, COLOUR.blue * bright, 1.0]);
        }
        for i in 0..4 {
            let j = (i + 1) % 4;
            indices.extend([first + 4, first + j, first + i, first + 5, first + i, first + j]);
        }
    };
    let mut n = 500_000;
    let mut luck = || { n += 1; pseudo_rand(n) };
    for place in colonies.iter().flat_map(|(_, worms)| worms) {
        let bright = r.bright * (0.45 + 0.55 * luck());
        bead(*place - Vec3::Y * 0.006, 0.0035 + 0.002 * luck(), 0.004, bright);
        for _ in 0..2 + (luck() * 3.0) as usize {
            let (from, long) = (*place + Vec3::new(luck() - 0.5, 0.0, luck() - 0.5) * 0.05, 0.04 + 0.13 * luck() * luck());
            bead(from - Vec3::Y * long * 0.5, 0.0005, long * 0.5, bright * r.threads);
            bead(from - Vec3::Y * long, 0.0013, 0.0018, bright * r.threads * 2.5);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(indices))
}

/// The colonies on the dark roof of these meshes, and what is drawn of them.
pub(super) fn plan<'a>(rock: impl Iterator<Item = &'a Mesh>, r: &GlowWormsRecipe) -> (Vec<(Vec3, Vec<Vec3>)>, Mesh) {
    let colonies = settle(&rock.flat_map(|m| roofs(m, r.dark)).collect::<Vec<_>>(), r);
    let mesh = drawn(&colonies, r);
    (colonies, mesh)
}

/// Hangs them up, as children of the cave.
pub(super) fn hang(commands: &mut Commands, cave: Entity, (colonies, mesh): (Vec<(Vec3, Vec<Vec3>)>, Mesh), meshes: &mut Assets<Mesh>, looks: &mut Assets<StandardMaterial>, r: &GlowWormsRecipe) {
    for (k, (at, worms)) in colonies.iter().enumerate() {
        let lumens = r.lumens * worms.len() as f32 / r.worms.max(1.0);
        let light = PointLight { color: COLOUR.into(), intensity: lumens, range: r.range, radius: 0.0, shadow_maps_enabled: false, ..default() };
        commands.spawn((Name::new("Glow_Worms_Light"), Colony { lumens, beat: k as f32 * 1.7 }, light, Transform::from_translation(*at - Vec3::Y * 0.35), Visibility::Hidden, ChildOf(cave)));
    }
    let look = looks.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, ..default() });
    let drawn = (Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), NotShadowCaster, NotShadowReceiver, VisibilityRange::abrupt(0.0, SEEN));
    commands.spawn((Name::new("Glow_Worms"), drawn, Transform::default(), Visibility::default(), ChildOf(cave)));
    info!("glow-worms: {} in {} colonies", colonies.iter().map(|(_, w)| w.len()).sum::<usize>(), colonies.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A roof of four by thirty metres that gets darker with x, and a floor under it.
    fn vault() -> Mesh {
        let (mut at, mut color, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for (high, turned) in [(2.5f32, false), (0.0, true)] {
            for i in 0..30u32 {
                let first = at.len() as u32;
                for (x, z) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                    let x = (i + x) as f32;
                    at.push([x, high, z as f32 * 4.0]);
                    color.push([0.0, 0.0, 1.0, 0.3 * (1.0 - x / 30.0)]);
                }
                indices.extend(if turned { [first, first + 2, first + 1, first, first + 3, first + 2] } else { [first, first + 1, first + 2, first, first + 2, first + 3] });
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color).with_inserted_indices(Indices::U32(indices))
    }

    #[test]
    fn they_hang_from_the_dark_roof_and_nowhere_else() {
        let r = GlowWormsRecipe::default();
        let (colonies, mesh) = plan([&vault()].into_iter(), &r);
        // 40 square metres of it are dark enough, and they keep 2.4 to 5 metres apart.
        assert!(colonies.len() >= 3, "{}", colonies.len());
        for (at, worms) in &colonies {
            assert!(!worms.is_empty());
            assert!(worms.iter().chain([at]).all(|w| (w.y - 2.5).abs() < 0.001 && w.x > 19.0), "{at}");
        }
        assert!(mesh.indices().unwrap().len() / 3 < 60_000);
        // No light, no worms, and nothing breaks.
        assert!(plan([].into_iter(), &r).0.is_empty());
    }
}
