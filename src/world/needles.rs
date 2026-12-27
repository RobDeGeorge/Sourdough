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
/// them. A tuft is one card of the far woods, 0.7 to 2 metres wide; lengths in it are shares of that.
/// Bark on the far trunks is painted in painted.wesl, which is a file as well.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeedlesRecipe {
    /// Metres from the eye up to which a pine shows single needles. They are dear.
    pub needles_to: f32,
    /// Further off, one twig in so many is drawn: 1 is all of them.
    pub twigs: f32,
    /// Whether the pines close by throw a shadow.
    pub shadow: bool,
    /// Metres from where one arrives up to which far tufts have sprays. Beyond, a plain clump does.
    pub sprays_to: f32,
    /// Sprays to a tuft, at most seven: each is one triangle, and there are some 60,000 tufts.
    pub sprays: f32,
    pub spray_long: f32,
    /// Half the width of a spray at its foot.
    pub spray_wide: f32,
    /// How far from the middle of the tuft a spray begins.
    pub spray_from: f32,
    /// How unevenly they point: 0 is a star.
    pub spray_uneven: f32,
    /// The dark middle of a tuft with sprays: how big, and how light.
    pub heart: f32,
    pub heart_light: f32,
    /// Size of the plain clumps furthest off.
    pub clump: f32,
    /// What strokes, sprays and clumps make of the colour.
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
            sprays_to: 115.0,
            sprays: 7.0,
            spray_long: 1.12,
            spray_wide: 0.075,
            spray_from: 0.12,
            spray_uneven: 1.0,
            heart: 0.46,
            heart_light: 0.70,
            clump: 1.0,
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
            (&mut self.sprays_to, 0.0, 400.0),
            (&mut self.sprays, 0.0, 7.0),
            (&mut self.spray_long, 0.1, 3.0),
            (&mut self.spray_wide, 0.005, 0.5),
            (&mut self.spray_from, 0.0, 0.9),
            (&mut self.spray_uneven, 0.0, 4.0),
            (&mut self.heart, 0.0, 1.5),
            (&mut self.heart_light, 0.0, 2.0),
            (&mut self.clump, 0.1, 2.0),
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
/// The far woods have tufts more than a metre across, and of those three strokes make a star on
/// a pole. They become a solid clump with a torn edge: these are its corners, in shares of the
/// card as above, pulled in and out by `torn` so that no two are alike. Seen from the near trees
/// that is still a flat flake: up to `sprays_to` the clump is only a dark heart, with sprays round it.
const CLUMP: [[f32; 2]; 7] = [[-0.25, 0.0], [0.45, 0.04], [1.0, 0.42], [0.62, 0.78], [0.10, 1.06], [-0.55, 0.86], [-1.0, 0.36]];

/// Which way each spray points: the tip, in shares of the card.
const SPRAYS: [[f32; 2]; 7] = [[-1.05, 0.12], [-0.98, 0.58], [-0.60, 0.98], [0.05, 1.15], [0.62, 0.95], [1.02, 0.55], [1.00, 0.10]];

fn torn(card: usize, corner: usize) -> f32 {
    let mut n = (card as u32).wrapping_mul(0x9E37_79B9) ^ (corner as u32 + 1).wrapping_mul(0x85EB_CA6B);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    0.62 + 0.55 * (n & 0xFFFF) as f32 / 65535.0
}

#[derive(Clone, Copy, PartialEq)]
pub enum As {
    /// Pointed strokes, for the pines close by.
    Strokes,
    /// Clumps, with sprays round them near this place.
    Clumps(Vec3),
}

/// Something solid for the `cards`. The far woods have trunks and dark
/// shoots in the same mesh: those stay as they are. `None` if there are no cards.
pub fn solid(cards: &Mesh, how: As, recipe: &NeedlesRecipe) -> Option<Mesh> {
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
    // Spread over the whole round, however many are asked for.
    let sprays = recipe.sprays.round() as usize;
    let spread: Vec<[f32; 2]> = (0..sprays.min(SPRAYS.len())).map(|k| SPRAYS[k * SPRAYS.len() / sprays]).collect();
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
        if how == As::Strokes && (met - 1) % each != 0 {
            continue;
        }
        let [pa, pb, tip] = [a, b, d].map(|i| Vec3::from(at[i]));
        let pd = if across(d) < 0.0 { tip } else { tip - (pb - pa) };
        let tone = paint[a].truncate() * Vec3::from(recipe.tone);
        let mut put = |[x, y]: [f32; 2], light: f32| {
            points.push((pa + (pb - pa) * (x + 1.0) / 2.0 + (pd - pa) * y).to_array());
            normals.push(up[a]);
            // Darker at the root, where the others stand round it. The last number is the wind.
            colors.push((tone * light * (recipe.root_light + recipe.tip_light * y)).extend(paint[a].w.lerp(paint[d].w, y)).to_array());
        };
        match how {
            As::Strokes => STROKES.into_iter().flatten().for_each(|p| put(p, 1.0)),
            As::Clumps(eye) => {
                let near = (pa - eye).xz().length_squared() < recipe.sprays_to * recipe.sprays_to;
                let heart = if near { recipe.heart } else { recipe.clump };
                let shade = if near { recipe.heart_light } else { 1.0 };
                let rim: Vec<[f32; 2]> = CLUMP.iter().step_by(if near { 2 } else { 1 }).enumerate().map(|(k, [x, y])| {
                    let pull = torn(met, k) * heart;
                    [x * pull, 0.5 + (y - 0.5) * pull]
                }).collect();
                for k in 1..rim.len() - 1 {
                    [rim[0], rim[k], rim[k + 1]].into_iter().for_each(|p| put(p, shade));
                }
                for (k, [x, y]) in spread.iter().copied().enumerate().filter(|_| near) {
                    // Narrow and never quite even, or the lot reads as the leaf of a maple.
                    let long = torn(met, k + 9) * recipe.spray_long;
                    let way = Vec2::from_angle((torn(met, k + 53) - 0.895) * recipe.spray_uneven).rotate(Vec2::new(x, y - 0.4));
                    let (tip, foot, side) = (way * long, way * recipe.spray_from, way.perp().normalize_or_zero() * recipe.spray_wide);
                    let light = 0.85 + 0.35 * torn(met, k + 31);
                    for p in [foot - side, foot + side, tip] {
                        put([p.x, p.y + 0.4], light);
                    }
                }
            }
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
        let made = solid(&card, As::Strokes, &all).unwrap();
        let points = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 9);
        assert!(points.iter().all(|p| (0.0..=2.0).contains(&p[0]) && (0.0..=3.0).contains(&p[1])), "{points:?}");
        assert!(solid(&Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), As::Clumps(Vec3::ZERO), &all).is_none());

        // A piece of trunk first, so that no card begins at a sixth corner.
        let trunk = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[9.0, 0.0, 0.0], [9.0, 1.0, 0.0], [9.0, 0.0, 1.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[1.0, 0.0, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.3, 0.2, 0.1, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3])
            .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
        assert!(solid(&trunk, As::Strokes, &all).is_none());
        let mut both = trunk;
        both.merge(&card).unwrap();
        let made = solid(&both, As::Strokes, &all).unwrap();
        let points = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 12);
        assert_eq!(points[0], [9.0, 0.0, 0.0]);
        let clump = |from| solid(&both, As::Clumps(from), &all).unwrap().count_vertices();
        assert_eq!(clump(Vec3::X * 900.0), 3 + 5 * 3);
        assert_eq!(clump(Vec3::ZERO), 3 + 2 * 3 + 7 * 3);
    }

    /// Whatever is in the file: it can be read, and the code's own numbers are within their bounds.
    #[test]
    fn the_recipe_can_be_read_and_the_usual_one_is_within_its_bounds() {
        crate::recipes::from_file::<NeedlesRecipe>();
        assert!(NeedlesRecipe::default().bounds().iter().all(|(v, least, most)| (*least..=*most).contains(&**v)));
    }
}
