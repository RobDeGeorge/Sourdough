//! The slates on the roofs, `lay_slates` in blender/station.py, drawn no more than can be
//! seen of them. Cut into squares, each on one slope: a square that looks away from the
//! eye is left out, so from indoors there are none, and from the ground only one side.
//! Further off only the tops are drawn, without their broken edges. The plain roof under
//! them throws the shadow.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use super::painted::Painted;
use crate::player::PlayerCamera;

/// Metres along the side of a square.
const SQUARE: f32 = 4.0;
/// Beyond this an edge is thinner than a pixel or two. The roofs are 15 m long: who stands on one sees every edge of it (note 139).
const EDGES: f32 = 24.0;
/// So much thicker are the slabs along the ridge than they were modelled: the tails of the topmost slates lift by up to
/// 5 cm, and came through them in ragged bits (note 139).
const RIDGE_UP: f32 = 0.024;
/// Metres the eye may be under a slope and still get it: who stands below the eaves
/// sees the ends of the lowest slates.
const UNDER: f32 = 1.3;

pub struct SlatesPlugin;

impl Plugin for SlatesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, turn_away);
    }
}

/// A square of a roof: a place on it and which way it looks, seen from the roof.
#[derive(Component)]
struct Slope(Vec3, Vec3);

fn turn_away(eye: Query<&Transform, With<PlayerCamera>>, mut squares: Query<(&Slope, &GlobalTransform, &mut Visibility)>) {
    let Ok(eye) = eye.single() else { return };
    for (slope, roof, mut shown) in &mut squares {
        let wanted = if (eye.translation - roof.transform_point(slope.0)).dot(roof.affine().transform_vector3(slope.1)) > -UNDER { Visibility::Inherited } else { Visibility::Hidden };
        shown.set_if_neq(wanted);
    }
}

#[derive(Default)]
struct Square {
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    /// Corners of the tops, and of the edges.
    tops: Vec<u32>,
    edges: Vec<u32>,
}

fn cut(slates: &Mesh) -> Option<Vec<Square>> {
    let mut at = slates.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.to_vec();
    let up = slates.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let VertexAttributeValues::Float32x2(uv) = slates.attribute(Mesh::ATTRIBUTE_UV_0)? else { return None };
    let corners: Vec<usize> = slates.indices()?.iter().collect();
    raise_ridge(&mut at, uv, &corners);
    // Which way each slate lies is told by its top, and its edges come after it: a slate's
    // own number is the first of its two UVs.
    let mut squares: HashMap<(i32, i32, bool, bool), (Square, HashMap<usize, u32>)> = default();
    let mut home: HashMap<u32, (i32, i32, bool, bool)> = default();
    let is_top = |t: &[usize]| t.iter().all(|i| uv[*i][1] < 0.7);
    for tops in [true, false] {
        for t in corners.chunks_exact(3).filter(|t| is_top(t) == tops) {
            let own = uv[t[0]][0].to_bits();
            let here = Vec3::from(at[t[0]]) / SQUARE;
            let mut key = (here.x.floor() as i32, here.z.floor() as i32, up[t[0]][0] > 0.05, up[t[0]][2] > 0.05);
            if tops {
                key = *home.entry(own).or_insert(key);
            } else if let Some(k) = home.get(&own) {
                key = *k;
            }
            let (square, known) = squares.entry(key).or_default();
            for i in t {
                let j = *known.entry(*i).or_insert_with(|| {
                    square.at.push(at[*i]);
                    square.up.push(up[*i]);
                    square.uv.push(uv[*i]);
                    square.at.len() as u32 - 1
                });
                if tops { square.tops.push(j) } else { square.edges.push(j) }
            }
        }
    }
    Some(squares.into_values().map(|s| s.0).filter(|s| !s.tops.is_empty()).collect())
}

/// The upper side of the slabs along the ridge goes up, and with it the upper rim of their edges; what they lie on stays.
/// Their tops alone have the same second number at every corner: `lay_slates`.
fn raise_ridge(at: &mut [[f32; 3]], uv: &[[f32; 2]], corners: &[usize]) {
    let bits = |p: [f32; 3]| p.map(f32::to_bits);
    let slab = |t: &&[usize]| t.iter().all(|i| (uv[*i][1] - 0.2).abs() < 0.002);
    let tops: HashSet<[u32; 3]> = corners.chunks_exact(3).filter(slab).flatten().map(|i| bits(at[*i])).collect();
    // By its number too, or a slate that happens to touch one would be pulled along.
    let slabs: HashSet<u32> = corners.chunks_exact(3).filter(slab).flatten().map(|i| uv[*i][0].to_bits()).collect();
    for (p, uv) in at.iter_mut().zip(uv) {
        if slabs.contains(&uv[0].to_bits()) && tops.contains(&bits(*p)) {
            p[1] += RIDGE_UP;
        }
    }
}

/// Put the squares in the place of the slates that `part` was.
pub fn lay(commands: &mut Commands, meshes: &mut Assets<Mesh>, part: Entity, mesh: &Handle<Mesh>, paint: &Handle<Painted>) {
    let Some(squares) = meshes.get(mesh).and_then(cut) else {
        warn!("slates that cannot be cut into squares");
        return;
    };
    commands.entity(part).remove::<(Mesh3d, MeshMaterial3d<Painted>)>();
    for s in squares {
        let Some(bounds) = Aabb::enclosing(s.at.iter().map(|p| Vec3::from(*p))) else { continue };
        let up = s.tops.iter().map(|i| Vec3::from(s.up[*i as usize])).sum::<Vec3>().normalize_or(Vec3::Y);
        let slope = || Slope(bounds.center.into(), up);
        let made = |corners: Vec<u32>| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.at.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.up.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, s.uv.clone())
                .with_inserted_indices(Indices::U32(corners))
        };
        let range = |from, to| VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
        for (corners, range) in [([s.tops.clone(), s.edges.clone()].concat(), range(0.0, EDGES)), (s.tops.clone(), range(EDGES, 10_000.0))] {
            commands.spawn((ChildOf(part), Mesh3d(meshes.add(made(corners))), MeshMaterial3d(paint.clone()), Transform::default(), bounds, range, slope(), NotShadowCaster));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grain of the roofs boiled under a still eye (note 139): it was laid by a direction told from neighbouring pixels.
    #[test]
    fn roofs_and_rooms_lay_their_pattern_by_a_steady_way() {
        let paint = include_str!("../../assets/shaders/painted.wesl");
        for (from, to) in [("if sort() == 14.0 {", "var laid = "), ("if sort() == 8.0 || sort() == 15.0 {", "// Shelves of books")] {
            let part = paint.split(from).skip(1).find_map(|rest| rest.split_once(to)).expect(from).0;
            let laid: Vec<&str> = part.lines().filter(|l| ["let fall =", "let steep =", "let v = dot", "let n ="].iter().any(|k| l.contains(k))).collect();
            assert!(laid.iter().any(|l| l.contains("steady_way(")), "{from}");
            assert!(laid.iter().all(|l| !l.contains("facet") && !l.contains("up.")), "{laid:?}");
        }
        // Nor may a slate's own number, which comes from its corners, be scrambled.
        let slate = paint.split_once("let own = laid.x;").unwrap().1.split_once("} else if up.y > 0.4 {").unwrap().0;
        assert!(slate.contains("to_and_fro(own") && !slate.contains("hash"));
    }

    #[test]
    fn a_slab_of_the_ridge_gets_thicker_and_a_slate_stays() {
        // A slab's top, its edge down from it, and a slate that touches it.
        let mut at = vec![[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.9, 0.0], [0.0, 1.0, 0.0], [1.0, 0.8, 0.0], [0.0, 0.8, 1.0]];
        let uv = [[30.1, 0.2], [30.1, 0.2], [30.1, 0.2], [30.1, 1.0], [30.1, 1.0], [30.1, 1.0], [30.7, 0.2], [30.7, 0.05], [30.7, 0.1]];
        raise_ridge(&mut at, &uv, &(0..9).collect::<Vec<_>>());
        let high: Vec<bool> = at.iter().map(|p| p[1] > 1.01).collect();
        assert_eq!(high, [true, true, true, true, true, false, false, false, false]);
    }

    #[test]
    fn a_slate_keeps_its_edges_and_two_slopes_part() {
        // Two slates, one on either side of a ridge, each a top and one triangle of its edge.
        let top = |z: f32| [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 0.0, z + 0.5]];
        let slates = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, [top(1.0), top(1.0), top(2.0), top(2.0)].concat())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, [[[0.0, 0.8, 0.6]; 3], [[0.0, 0.0, -1.0]; 3], [[0.0, 0.8, -0.6]; 3], [[0.0, 0.0, 1.0]; 3]].concat())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, [[[30.2, 0.1]; 3], [[30.2, 1.0]; 3], [[30.6, 0.1]; 3], [[30.6, 1.0]; 3]].concat())
            .with_inserted_indices(Indices::U32((0..12).collect()));
        let squares = cut(&slates).unwrap();
        assert_eq!(squares.len(), 2);
        assert!(squares.iter().all(|s| s.tops.len() == 3 && s.edges.len() == 3));
    }
}
