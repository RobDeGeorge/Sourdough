//! Pines from further off. Close by, needles are drawn on small cards with holes in them
//! (`needles` in painted.wesl), and holes are dear: the graphics card cannot tell what
//! they hide until it has drawn it. Beyond `FAR` each twig is a few pointed strokes
//! instead, solid, made here from the same cards, so a tree keeps its shape and colours.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

/// Metres at which strokes take over.
pub const FAR: f32 = 20.0;

/// Three strokes: where each leaves the twig, which way it points and how wide it is,
/// all in shares of the card. Across from -1 to 1, along from 0 to 1.
const STROKES: [[[f32; 2]; 3]; 3] = [
    [[-0.16, 0.10], [0.16, 0.06], [0.05, 1.00]],
    [[0.02, 0.08], [0.02, 0.42], [-0.92, 0.80]],
    [[-0.02, 0.02], [-0.02, 0.34], [0.88, 0.62]],
];
/// What the shader makes of a needle's colour on the average, which strokes do without.
const AS_NEEDLES: Vec3 = Vec3::new(1.15, 1.10, 0.76);

/// Solid strokes for every `each`th card of `cards`. `None` if they are not such cards.
pub fn strokes(cards: &Mesh, each: usize) -> Option<Mesh> {
    let at = cards.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let up = cards.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let VertexAttributeValues::Float32x2(uv) = cards.attribute(Mesh::ATTRIBUTE_UV_0)? else { return None };
    let paint: Vec<Vec4> = match cards.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| Vec4::from(*c)).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 255.0))).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 65535.0))).collect(),
        _ => return None,
    };
    let corners: Vec<usize> = cards.indices()?.iter().collect();
    let (mut points, mut normals, mut colors) = (vec![], vec![], vec![]);
    for card in corners.chunks_exact(6).step_by(each) {
        // A card is two triangles; three of its corners say where all of it is.
        let across = |i: usize| uv[i][0] - 20.0 - ((uv[i][0] - 18.0) / 4.0).floor() * 4.0;
        let find = |x: f32, y: f32| card.iter().copied().find(|i| (across(*i) - x).abs() < 0.1 && (uv[*i][1] - y).abs() < 0.1);
        let (Some(a), Some(b), Some(d)) = (find(-1.0, 0.0), find(1.0, 0.0), find(-1.0, 1.0)) else { continue };
        let [pa, pb, pd] = [a, b, d].map(|i| Vec3::from(at[i]));
        let tone = paint[a].truncate() * AS_NEEDLES;
        for stroke in STROKES {
            for [x, y] in stroke {
                points.push((pa + (pb - pa) * (x + 1.0) / 2.0 + (pd - pa) * y).to_array());
                normals.push(up[a]);
                // Darker at the root, where the others stand round it. The last number is the wind.
                colors.push((tone * (0.72 + 0.40 * y)).extend(paint[a].w.lerp(paint[d].w, y)).to_array());
            }
        }
    }
    if points.is_empty() {
        return None;
    }
    let count = points.len() as u32;
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32((0..count).collect())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_becomes_three_strokes_inside_it() {
        let card = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 3.0, 0.0], [0.0, 3.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.1, 0.2, 0.1, 0.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[27.0, 0.0], [29.0, 0.0], [29.0, 1.0], [27.0, 1.0]])
            .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let made = strokes(&card, 1).unwrap();
        let points = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 9);
        assert!(points.iter().all(|p| (0.0..=2.0).contains(&p[0]) && (0.0..=3.0).contains(&p[1])), "{points:?}");
        assert!(strokes(&Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), 1).is_none());
    }
}
