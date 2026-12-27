//! Pines from further off. Close by, needles are drawn on small cards with holes in them
//! (`needles` in painted.wesl), and holes are dear: the graphics card cannot tell what
//! they hide until it has drawn it. Beyond `needles_to` each twig is a few pointed strokes
//! instead, solid, made here from the same cards, so a tree keeps its shape and colours.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::grass::packed;
use crate::recipes::Recipe;

/// `assets/recipes/needles.json`. Colours are linear, and factors: 1 leaves them as Blender painted
/// them. The far woods have no needles of their own: `woods_shape` in blender/make_land.py.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeedlesRecipe {
    /// Metres from the eye up to which a pine shows single needles. They are dear.
    pub needles_to: f32,
    /// Further off, one twig in so many is drawn: 1 is all of them.
    pub twigs: f32,
    /// Whether the pines close by throw a shadow.
    pub shadow: bool,
    /// What strokes make of the colour.
    pub tone: [f32; 3],
    /// Light at the root of a tuft, and how much more there is at its tip.
    pub root_light: f32,
    pub tip_light: f32,
}

impl Default for NeedlesRecipe {
    fn default() -> Self {
        Self {
            needles_to: 20.0,
            twigs: 3.0,
            shadow: true,
            // What the shader makes of a needle's colour on the average.
            tone: [1.15, 1.10, 0.76],
            root_light: 0.72,
            tip_light: 0.40,
        }
    }
}

impl Recipe for NeedlesRecipe {
    const NAME: &'static str = "needles";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.needles_to, 2.0, 60.0),
            (&mut self.twigs, 1.0, 20.0),
            (&mut self.root_light, 0.0, 2.0),
            (&mut self.tip_light, 0.0, 2.0),
        ];
        all.extend(self.tone.iter_mut().map(|v| (v, 0.0, 4.0)));
        all
    }
}

/// Three strokes: where each leaves the twig, which way it points and how wide it is,
/// all in shares of the card. Across from -1 to 1, along from 0 to 1.
const STROKES: [[[f32; 2]; 3]; 3] = [
    [[-0.16, 0.10], [0.16, 0.06], [0.05, 1.00]],
    [[0.02, 0.08], [0.02, 0.42], [-0.92, 0.80]],
    [[-0.02, 0.02], [-0.02, 0.34], [0.88, 0.62]],
];
/// Something solid for the `cards`. What is no card stays as it is. `None` if there are no cards.
pub fn solid(cards: &Mesh, recipe: &NeedlesRecipe) -> Option<Mesh> {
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
    let mut met = 0;
    let each = (recipe.twigs.round() as usize).max(1);
    for half in corners.chunks_exact(3) {
        if half.iter().any(|i| uv[*i][0] < 18.0) {
            for i in half {
                points.push(at[*i]);
                normals.push(up[*i]);
                colors.push(paint[*i].to_array());
            }
            continue;
        }
        // A card is two triangles, and the exporter does not keep them together. The one with
        // both corners at the root says where all of it is; the other says nothing new.
        let across = |i: usize| uv[i][0] - 20.0 - ((uv[i][0] - 18.0) / 4.0).floor() * 4.0;
        let root = |x: f32| half.iter().copied().find(|i| (across(*i) - x).abs() < 0.1 && uv[*i][1] < 0.1);
        let (Some(a), Some(b), Some(d)) = (root(-1.0), root(1.0), half.iter().copied().find(|i| uv[*i][1] > 0.9)) else { continue };
        met += 1;
        if (met - 1) % each != 0 {
            continue;
        }
        let [pa, pb, tip] = [a, b, d].map(|i| Vec3::from(at[i]));
        let pd = if across(d) < 0.0 { tip } else { tip - (pb - pa) };
        let tone = paint[a].truncate() * Vec3::from(recipe.tone);
        for [x, y] in STROKES.into_iter().flatten() {
            points.push((pa + (pb - pa) * (x + 1.0) / 2.0 + (pd - pa) * y).to_array());
            normals.push(up[a]);
            // Darker at the root, where the others stand round it. The last number is the wind.
            colors.push((tone * (recipe.root_light + recipe.tip_light * y)).extend(paint[a].w.lerp(paint[d].w, y)).to_array());
        }
    }
    if met == 0 {
        return None;
    }
    let count = points.len() as u32;
    Some(packed(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32((0..count).collect())),
        AttributeQuantization::Float16,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_becomes_three_strokes_inside_it() {
        let all = NeedlesRecipe { twigs: 1.0, ..default() };
        let card = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 3.0, 0.0], [0.0, 3.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.1, 0.2, 0.1, 0.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[27.0, 0.0], [29.0, 0.0], [29.0, 1.0], [27.0, 1.0]])
            .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let made = solid(&card, &all).unwrap();
        let points = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 9);
        assert!(points.iter().all(|p| (0.0..=2.0).contains(&p[0]) && (0.0..=3.0).contains(&p[1])), "{points:?}");
        assert!(solid(&Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), &all).is_none());

        // A piece of trunk first, so that no card begins at a sixth corner.
        let trunk = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[9.0, 0.0, 0.0], [9.0, 1.0, 0.0], [9.0, 0.0, 1.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[1.0, 0.0, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.3, 0.2, 0.1, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3])
            .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
        assert!(solid(&trunk, &all).is_none());
        let mut both = trunk;
        both.merge(&card).unwrap();
        let made = solid(&both, &all).unwrap();
        let points = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 12);
        assert_eq!(points[0], [9.0, 0.0, 0.0]);
    }

    /// Whatever is in the file: it can be read, and the code's own numbers are within their bounds.
    #[test]
    fn the_recipe_can_be_read_and_the_usual_one_is_within_its_bounds() {
        crate::recipes::from_file::<NeedlesRecipe>();
        assert!(NeedlesRecipe::default().bounds().iter().all(|(v, least, most)| (*least..=*most).contains(&**v)));
    }
}
