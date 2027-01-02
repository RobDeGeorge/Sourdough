//! Single strands of hair for the character page (tufts6.py), some hundred thousand points to a head. All that is slow about them is
//! done away from the picture: they are read and sorted into heaps by a loader of their own, their ties to the skin are a file
//! (`.ties`, written by the test `write_the_ties`), and they go to the card a few heaps to a picture, so that no picture waits.

use std::sync::{Arc, OnceLock};

use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader};
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::folk::GROWN_ON;
use super::kit::{Follows, Goes, Kit, Knot, hashed};

/// So many points along strands to a heap, at most: with both edges of each ribbon they can still be counted in sixteen bits.
const HEAP: usize = 24_000;
/// Each edge follows what of the face is nearest to it, and 0.3 mm apart one went with the cheek and one with the jaw: so both lie at the
/// middle, almost. `page_skin.wesl` knows the same number.
const LIES: f32 = 0.00001;
/// Nothing turns what throws the shadow to the lamp, and so it has its width here, half a millimetre: for one in five that is plenty.
const HALF: f32 = 0.00025;

/// An even share of all strands of a head.
struct Heap {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    /// How wide, and a number that all points of one strand share.
    says: Vec<[f32; 2]>,
    colors: Vec<[u8; 4]>,
    /// Which points of the file these are.
    from: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Strands {
    heaps: Vec<Heap>,
    /// What the skin and the strands were when they were tied, and the ties.
    ties: Option<(u64, Vec<[u8; 4]>)>,
    stamp: u64,
    knots: OnceLock<Vec<Vec<Knot>>>,
}

/// For one person: the ribbons in heaps, and the few that throw their shadow.
pub(super) struct Hung {
    pub heaps: Vec<Mesh>,
    pub shade: Mesh,
}

#[derive(Asset, TypePath)]
pub(super) struct StrandsFile(pub Arc<Strands>);

#[derive(TypePath, Default)]
pub(super) struct StrandsLoader;

impl AssetLoader for StrandsLoader {
    type Asset = StrandsFile;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(&self, reader: &mut dyn Reader, _: &(), context: &mut LoadContext<'_>) -> Result<StrandsFile, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let ties = context.path().path().with_extension("ties");
        let ties = context.read_asset_bytes(ties).await.ok();
        Strands::read(&bytes, ties.as_deref()).map(|s| StrandsFile(Arc::new(s))).ok_or_else(|| std::io::Error::other("no strands, or cut short"))
    }
}

impl Strands {
    pub fn read(glb: &[u8], ties: Option<&[u8]>) -> Option<Self> {
        let long = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?) as usize;
        let said: serde_json::Value = serde_json::from_slice(glb.get(20..20 + long)?).ok()?;
        let blob = glb.get(28 + long..)?;
        let names = &said["meshes"][0]["primitives"][0]["attributes"];
        let of = |name: &str, wide: usize| -> Option<(&[u8], usize)> {
            let given = &said["accessors"][names[name].as_u64()? as usize];
            let view = &said["bufferViews"][given["bufferView"].as_u64()? as usize];
            let (at, many) = (view["byteOffset"].as_u64().unwrap_or(0) + given["byteOffset"].as_u64().unwrap_or(0), given["count"].as_u64()? as usize);
            Some((blob.get(at as usize..at as usize + many * wide)?, many))
        };
        let floats = |name: &str, each: usize| -> Option<Vec<f32>> { Some(of(name, each * 4)?.0.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()) };
        let (points, normals, says) = (floats("POSITION", 3)?, floats("NORMAL", 3)?, floats("TEXCOORD_0", 2)?);
        let (points, normals, says) = (points.as_chunks::<3>().0, normals.as_chunks::<3>().0, says.as_chunks::<2>().0);
        let colors = of("COLOR_0", 4)?.0.as_chunks::<4>().0;
        let many = points.len();
        if many == 0 || [normals.len(), says.len(), colors.len()] != [many; 3] {
            return None;
        }
        // The strands one after the other, dealt out like cards.
        let begins: Vec<usize> = (0..many).filter(|i| *i == 0 || says[*i][1] != says[i - 1][1]).chain([many]).collect();
        let longest = begins.windows(2).map(|w| w[1] - w[0]).max()?;
        let heaps = many.div_ceil(HEAP);
        let mut dealt: Vec<Heap> = (0..heaps).map(|_| Heap { points: vec![], normals: vec![], says: vec![], colors: vec![], from: vec![] }).collect();
        for (n, w) in begins.windows(2).enumerate() {
            let heap = &mut dealt[n % heaps];
            heap.points.extend(points[w[0]..w[1]].iter().map(|p| Vec3::from(*p)));
            heap.normals.extend(normals[w[0]..w[1]].iter().map(|p| Vec3::from(*p)));
            heap.says.extend(&says[w[0]..w[1]]);
            heap.colors.extend(&colors[w[0]..w[1]]);
            heap.from.extend(w[0] as u32..w[1] as u32);
        }
        // Were all long ones in one heap, it could not be counted.
        if longest > HEAP || dealt.iter().any(|h| h.points.len() * 2 > u16::MAX as usize) {
            return None;
        }
        let ties = ties.and_then(|file| {
            let (stamp, ties) = file.split_first_chunk::<8>()?;
            (ties.len() == many * 4).then(|| (u64::from_le_bytes(*stamp), ties.as_chunks::<4>().0.to_vec()))
        });
        Some(Self { heaps: dealt, ties, stamp: hashed(points.iter().flatten().map(|v| v.to_bits())), knots: OnceLock::new() })
    }

    /// Changes with the strands and with the skin they grow from.
    fn stamp(&self, kit: &Kit) -> u64 {
        self.stamp ^ kit.grown_on().rotate_left(17)
    }

    fn ties(&self, kit: &Kit) -> Vec<Vec<Knot>> {
        let to = Follows::Own(GROWN_ON.into());
        self.heaps.iter().map(|h| kit.tie(&h.points, &to)).collect()
    }

    fn knots(&self, kit: &Kit) -> &[Vec<Knot>] {
        self.knots.get_or_init(|| {
            let fits = self.ties.as_ref().filter(|(stamp, _)| *stamp == self.stamp(kit));
            let read = fits.and_then(|(_, ties)| self.heaps.iter().map(|h| kit.unpacked(&h.from.iter().map(|i| ties[*i as usize]).collect::<Vec<_>>())).collect());
            read.unwrap_or_else(|| {
                warn!("the ties of some hair are missing or older than it: tied now, which takes a while (test write_the_ties)");
                self.ties(kit)
            })
        })
    }

    /// As they lie on one person's head. By several hands: somebody has clicked and waits.
    pub fn hung(&self, kit: &Kit, goes: &Goes, follows: &Follows) -> Hung {
        let (knots, carries) = (self.knots(kit), kit.carries(follows));
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        let all: Vec<_> = self.heaps.iter().zip(knots).collect();
        let made: Vec<(Mesh, Few)> = std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(hands)).map(|part| s.spawn(|| part.iter().map(|(heap, knots)| heap.hung(&goes.carried(&heap.points, knots, carries.as_deref()))).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().expect("hair should lie on a head")).collect()
        });
        let (heaps, few): (Vec<_>, Vec<_>) = made.into_iter().unzip();
        Hung { heaps, shade: shade(few) }
    }
}

/// The few of a heap that throw a shadow: points, normals, what they say, corners.
type Few = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);

/// Away to the card and nowhere else: no copy is left here, and none is made on the way.
fn for_the_card() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
}

fn shade(few: Vec<Few>) -> Mesh {
    let (mut at, mut up, mut says, mut flat) = (vec![], vec![], vec![], vec![]);
    for (p, n, s, f) in few {
        let first = at.len() as u32;
        flat.extend(f.iter().map(|i| i + first));
        at.extend(p);
        up.extend(n);
        says.extend(s);
    }
    let mut mesh = for_the_card().with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, says).with_inserted_indices(Indices::U32(flat));
    _ = mesh.compress_normals();
    mesh
}

impl Heap {
    /// Each strand becomes a ribbon, which `page_skin.wesl` turns toward the eye; until then it lies on the head, as wide as `LIES`.
    fn hung(&self, points: &[Vec3]) -> (Mesh, Few) {
        let many = points.len() * 2;
        let (mut at, mut up, mut uv, mut paint, mut ways, mut flat) = (Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::<u16>::with_capacity(many * 3));
        let mut few: Few = default();
        for (i, p) in points.iter().enumerate() {
            let same = |j: usize| j < points.len() && self.says[j][1] == self.says[i][1];
            let (from, to) = (if i > 0 && same(i - 1) { i - 1 } else { i }, if same(i + 1) { i + 1 } else { i });
            let way = (points[to] - points[from]).normalize_or(Vec3::NEG_Y);
            let n = self.normals[i];
            let n = (n - way * n.dot(way)).normalize_or(way.any_orthonormal_vector());
            let aside = n.cross(way);
            // Eight bits are few for what is dark: they hold the root of the colour.
            let color = self.colors[i].map(|v| (v as f32 / 255.0).powi(2));
            let shades = (self.says[i][1] * 97.0).fract() < 0.2;
            let (a, b) = (i as u16 * 2, few.0.len() as u32);
            for side in [-1.0, 1.0] {
                at.push((*p + aside * (LIES * side)).to_array());
                up.push(n.to_array());
                uv.push(self.says[i]);
                paint.push(color);
                ways.push(way.extend(side).to_array());
                if shades {
                    few.0.push((*p + aside * (HALF * side)).to_array());
                    few.1.push(n.to_array());
                    few.2.push(self.says[i]);
                }
            }
            if to > i {
                flat.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
                if shades {
                    few.3.extend([b, b + 1, b + 3, b, b + 3, b + 2]);
                }
            }
        }
        let mut mesh = for_the_card()
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paint)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, ways)
            .with_inserted_indices(Indices::U16(flat));
        // Half as many bytes. Where they lie stays as exact as it was: a hair is a twentieth of a millimetre.
        let small = mesh.compress_normals().and_then(|m| m.compress_tangents()).and_then(|m| m.quantize_colors(AttributeQuantization::Unorm16)).map(|_| ());
        debug_assert!(small.is_ok(), "{small:?}");
        (mesh, few)
    }
}

#[cfg(test)]
mod tests {
    use super::super::folk::Person;
    use super::*;

    const ALL: [&str; 6] = ["crop", "pony", "ponylow", "curls", "beard", "full"];

    fn page(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/page").join(name)
    }

    fn read(cut: &str) -> Strands {
        let file = |end: &str| std::fs::read(page(&format!("mara2-own-{cut}-strands.{end}")));
        Strands::read(&file("glb").unwrap(), file("ties").ok().as_deref()).unwrap()
    }

    fn kit() -> Kit {
        Kit::read(&std::fs::read(page("../kit.folk")).unwrap()).unwrap()
    }

    /// After new strands or another skin: `cargo test write_the_ties -- --ignored`.
    #[test]
    #[ignore = "writes files"]
    fn write_the_ties() {
        let kit = kit();
        for cut in ALL {
            let strands = read(cut);
            let mut all = vec![[0; 4]; strands.heaps.iter().map(|h| h.points.len()).sum()];
            for (heap, knots) in strands.heaps.iter().zip(strands.ties(&kit)) {
                heap.from.iter().zip(kit.packed(&knots)).for_each(|(i, tie)| all[*i as usize] = tie);
            }
            let file = [&strands.stamp(&kit).to_le_bytes()[..], all.as_flattened()].concat();
            std::fs::write(page(&format!("mara2-own-{cut}-strands.ties")), file).unwrap();
        }
    }

    /// Without them, or with old ones, the page is slow again, and nobody would know why.
    #[test]
    fn the_ties_are_those_of_these_strands() {
        let kit = kit();
        for cut in ALL {
            let strands = read(cut);
            assert!(strands.ties.as_ref().is_some_and(|t| t.0 == strands.stamp(&kit)), "{cut}: cargo test write_the_ties -- --ignored");
        }
    }

    /// Tied from the file a beard lies where it lay when it was tied anew, on whoever wears it.
    #[test]
    fn read_ties_are_as_good_as_new_ones() {
        let (kit, strands) = (kit(), read("beard"));
        let face = [("jaw_wide".to_string(), 1.0), ("chin_long".to_string(), 1.0), ("age".to_string(), 1.0)].into();
        let who = Person { from: "fisher2".into(), face, ..default() };
        let (goes, follows) = (kit.goes(&who).unwrap(), Follows::Own("fisher2".into()));
        let carries = kit.carries(&follows);
        for ((heap, file), new) in strands.heaps.iter().zip(strands.knots(&kit)).zip(strands.ties(&kit)) {
            let (a, b) = (goes.carried(&heap.points, file, carries.as_deref()), goes.carried(&heap.points, &new, carries.as_deref()));
            let most = a.iter().zip(&b).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(most < 0.0001, "{most}");
        }
    }

    /// What a click waits for, apart from the card. Only in a quick build do the numbers mean anything.
    #[test]
    #[ignore = "measures"]
    fn how_long_hair_takes() {
        let kit = kit();
        for cut in ALL {
            let begun = std::time::Instant::now();
            let strands = read(cut);
            let (read, begun) = (begun.elapsed(), std::time::Instant::now());
            strands.knots(&kit);
            let (tied, who) = (begun.elapsed(), Person { from: "fisher2".into(), ..default() });
            let (goes, begun) = (kit.goes(&who).unwrap(), std::time::Instant::now());
            let hung = strands.hung(&kit, &goes, &Follows::Own("fisher2".into()));
            let bytes = |m: &Mesh| m.get_vertex_buffer_size() + m.get_index_buffer_bytes().map_or(0, <[u8]>::len);
            println!("{cut}: read {read:.0?}, ties {tied:.0?}, on a head {:.0?}, {} heaps of {:.1} MB, shadow {:.1} MB", begun.elapsed(), hung.heaps.len(), bytes(&hung.heaps[0]) as f32 / 1e6, bytes(&hung.shade) as f32 / 1e6);
        }
    }

    #[test]
    fn heaps_are_even_shares_and_nothing_is_lost() {
        let strands = read("crop");
        let (most, least) = (strands.heaps.iter().map(|h| h.points.len()).max().unwrap(), strands.heaps.iter().map(|h| h.points.len()).min().unwrap());
        assert!(most < least * 11 / 10 && most * 2 < 65_000, "{least} to {most}");
        let mut all: Vec<u32> = strands.heaps.iter().flat_map(|h| h.from.clone()).collect();
        all.sort();
        assert!(all.iter().enumerate().all(|(i, k)| i as u32 == *k));
    }

    /// Folded open on the head a strand is next to nothing wide; its shadow is half a millimetre, and one in five throws one.
    #[test]
    fn a_shadow_is_a_small_part_of_the_hair() {
        let many = 500;
        let heap = Heap {
            points: (0..many * 4).map(|i| Vec3::new((i / 4) as f32, 1.6 - (i % 4) as f32 * 0.01, 0.0)).collect(),
            normals: vec![Vec3::Z; many * 4],
            says: (0..many * 4).map(|i| [0.1, ((i / 4) as f32 * 0.618).fract()]).collect(),
            colors: vec![[255; 4]; many * 4],
            from: vec![],
        };
        let (hair, (at, _, says, flat)) = heap.hung(&heap.points);
        assert_eq!((hair.count_vertices(), hair.indices().unwrap().len()), (many * 8, many * 18));
        assert!((many / 7..many / 4).contains(&(at.len() / 8)), "{}", at.len() / 8);
        assert_eq!((at.len() / 8 * 18, flat.iter().max()), (flat.len(), Some(&(at.len() as u32 - 1))));
        assert!(at.iter().zip(&says).all(|(p, s)| (p[0].round() * 0.618).fract() == s[1]));
        assert!((Vec3::from(at[0]).distance(Vec3::from(at[1])) - 0.0005).abs() < 0.00005);
        let lies = hair.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
        assert!(Vec3::from(lies[0]).distance(Vec3::from(lies[1])) < 0.0001);
        // What is sent: half of what it was.
        assert!(hair.get_vertex_size() <= 36, "{}", hair.get_vertex_size());
    }
}
