//! Grass, grown on the ground when an area is built. Nothing to download: the
//! land tool already painted where it belongs.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::area::{CurrentArea, InArea};

/// Tufts per square metre of full grass.
const DENSITY: f32 = 20.0;
/// Blades are gathered into patches this wide, so unseen ones are skipped.
const PATCH: f32 = 12.5;

pub struct GrassPlugin;

impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(grow);
    }
}

#[derive(Default)]
struct Patch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Patch {
    /// A few curved blades from one root. Colour: red is height up the blade,
    /// green its shade, blue its length in metres, alpha how far wind moves it.
    fn tuft(&mut self, root: Vec3, slope: Vec3, normal: Vec3, seed: u32, tall: f32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(31).wrapping_add(i));
        for blade in 0..3 {
            let b = blade * 7;
            let turn = r(b) * std::f32::consts::TAU;
            let across = Vec3::new(turn.cos(), 0.0, turn.sin());
            // Tall grass stands in tight clumps; every foot is on the slope.
            let mut foot = Vec3::new(r(b + 1) - 0.5, 0.0, r(b + 2) - 0.5) * if tall > 0.34 { 0.11 } else { 0.22 };
            foot.y = -(foot.x * slope.x + foot.z * slope.z) / slope.y.max(0.3);
            let foot = root + foot;
            let height = tall * (0.65 + 0.7 * r(b + 3));
            // Everything here leans away from the sea wind.
            let lean = Vec3::new(0.30 + r(b + 4) * 0.35, 0.0, (r(b + 5) - 0.35) * 0.5) * height;
            let wide = 0.009 + 0.009 * r(b + 6);
            let shade = r(b + 3);
            let first = self.positions.len() as u32;
            // Long blades need more joints to bend smoothly.
            let joints: &[(f32, f32)] = if height > 0.34 {
                &[(0.0, 0.5), (0.3, 1.0), (0.6, 0.72), (0.85, 0.36), (1.0, 0.0)]
            } else {
                &[(0.0, 0.7), (0.5, 0.75), (1.0, 0.0)]
            };
            for &(t, w) in joints {
                let spine = foot + Vec3::Y * (height * t - 0.045) + lean * t * t;
                let sides: &[f32] = if w > 0.0 { &[-1.0, 1.0] } else { &[0.0] };
                for side in sides {
                    self.positions.push((spine + across * wide * w * *side).to_array());
                    self.normals.push(normal.to_array());
                    self.colors.push([t, shade, height * 1.2, t * t * (height * 1.6)]);
                }
            }
            let tip = (joints.len() as u32 - 1) * 2;
            for i in (0..tip - 2).step_by(2) {
                self.indices.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2].map(|i| first + i));
            }
            self.indices.extend([tip - 2, tip - 1, tip].map(|i| first + i));
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

fn grow(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    parts: Query<&Mesh3d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
) {
    let ground = children.iter_descendants(ready.entity).find(|&part| {
        parts.contains(part)
            && parents
                .get(part)
                .and_then(|p| names.get(p.parent()))
                .is_ok_and(|n| n.as_str() == "Ground")
    });
    let Some(mesh) = ground.and_then(|g| parts.get(g).ok()).and_then(|m| meshes.get(&m.0)) else {
        return;
    };
    let patches = grow_on(mesh);
    let material = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, ..default() },
        extension: PaintedLight::new(&area, Kind::Grass),
    });
    for ((x, z), patch) in patches {
        // Positions are relative to the patch, so its distance means something.
        let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * PATCH;
        commands.spawn((
            InArea,
            NotShadowCaster,
            Mesh3d(meshes.add(patch.mesh())),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(middle),
            VisibilityRange::abrupt(0.0, 62.0),
        ));
    }
}

fn grow_on(mesh: &Mesh) -> HashMap<(i32, i32), Patch> {
    let mut patches: HashMap<(i32, i32), Patch> = HashMap::default();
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
        return patches;
    };
    let grass: Vec<f32> = match color {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| c[1]).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c[1] as f32 / 255.0).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c[1] as f32 / 65535.0).collect(),
        _ => return patches,
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).enumerate() {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let cover = (grass[tri[0]] + grass[tri[1]] + grass[tri[2]]) / 3.0;
        if cover < 0.35 {
            continue;
        }
        let size = (b - a).cross(c - a).length() * 0.5;
        let seed = n as u32 * 64;
        let want = size * DENSITY * cover + pseudo_rand(seed);
        for k in 0..want as u32 {
            let s = seed + k * 3 + 1;
            let (mut u, mut v) = (pseudo_rand(s), pseudo_rand(s + 1));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let spot = a + (b - a) * u + (c - a) * v;
            let slope = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let slope = slope * slope.y.signum();
            let normal = Vec3::from(normals[tri[0]]).lerp(Vec3::Y, 0.4).normalize_or(Vec3::Y);
            // Long at the back of the beach, shorter in the meadow.
            let drift = ((spot.x * 0.23).sin() + (spot.z * 0.31 + spot.x * 0.1).sin()) * 0.25 + 0.5;
            // Marram: tall tussocks where the turf gives out into sand.
            let edge = ((1.0 - cover) * 2.2).min(1.0);
            let tussock = pseudo_rand((spot.x * 1.4).floor() as i32 as u32 ^ ((spot.z * 1.4).floor() as i32 as u32).wrapping_mul(7919));
            let tall = 0.15 + 0.20 * drift + edge * (0.18 + 0.42 * tussock);
            let key = ((spot.x / PATCH).floor() as i32, (spot.z / PATCH).floor() as i32);
            let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * PATCH;
            patches.entry(key).or_default().tuft(spot - middle, slope, normal, s, tall);
        }
    }
    patches
}
