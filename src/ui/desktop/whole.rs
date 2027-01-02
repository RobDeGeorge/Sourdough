//! Whoever was made on the character page, shaped for the world: the same pieces from head to foot, with the bones they
//! came with. `world/body.rs` has them stand and walk. Made beside the game, once for everybody chosen.

use std::sync::Arc;

use bevy::gltf::GltfAssetLabel;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};

use super::cloths::Cloths;
use super::figure::{Dye, Piece, colour, dressed, in_the_world, more_hands, nameless, numbers, one_by_one, painted_hairs, pieces, shines, tied, work_out};
use super::folk::Person;
use super::keep::Kept;
use super::layers::{self, Layer};
use super::kit::{Follows, Kit, KitFile};
use super::someone::{HEADS, Someone};
use super::skin::{HAND, Layers, hand, layers_of, skin_tone, strands};
use crate::player::EYE_HEIGHT;
use crate::switches::Switches;
use crate::world::bones::WHOSE;
use crate::world::clearance::Bulk;
use crate::world::islanders::{Folk, Lacks};
use crate::world::body::{self, BONES, Figure, HEAD, Places};
use crate::world::gait::{CHEST, HANDS, NECK, smooth};
use crate::world::postures::Palm;

/// How far ahead of the neck the eyes are: `kit.rs`.
const FRONT: f32 = 0.0776;

struct Coming {
    who: Person,
    kit: Handle<KitFile>,
    pieces: Vec<(Piece, Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The skin of the face in layers, where it shines, and the pictures of hairs.
    layers: Vec<Handle<Image>>,
    shine: Handle<Image>,
    hairs: Vec<(&'static str, Handle<Image>)>,
    /// The cloth of each piece that has a picture of it.
    cloths: Vec<(&'static str, Handle<Image>)>,
    /// The skin of a hand in layers, and how high it stands.
    hand: [Handle<Image>; 2],
    /// Whether covered cloth goes with what lies over it: the switch `layers_follow`.
    follow: bool,
}

/// The pictures a face is painted with. Where they will lie is known before they are made.
struct Face {
    layers: Option<Layers>,
    coat: [Handle<Image>; 3],
    shine: Handle<Image>,
    hairs: Vec<(&'static str, Handle<Image>)>,
    cloths: Vec<(&'static str, Handle<Image>)>,
    /// The layers of a hand, and where its skin and relief will lie.
    hand: Option<([Image; 2], [Handle<Image>; 2])>,
}

/// Somebody shaped, and the pictures that belong to them.
struct Made {
    figure: Figure,
    pictures: Vec<(Handle<Image>, Image)>,
}

/// One's own, and the three of the island.
#[derive(Resource, Default)]
struct Everybody([Whole; 4]);

#[derive(Default)]
struct Whole {
    /// Who stands there, or is on the way.
    who: Option<Person>,
    coming: Option<Coming>,
    work: Option<Task<Option<Made>>>,
    /// The pictures of hairs cannot be read: then another cut, and no beard.
    bald: bool,
}

pub struct WholePlugin;

impl Plugin for WholePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Everybody>().add_systems(Update, (send_for, shape, show).chain()).add_systems(Update, tell_islanders);
    }
}

fn send_for(kept: Res<Kept>, switches: Res<Switches>, assets: Res<AssetServer>, (mut cloths, images): (ResMut<Cloths>, Res<Assets<Image>>), folk: Res<Folk>, mut all: ResMut<Everybody>) {
    let [own, others @ ..] = &mut all.bypass_change_detection().0;
    super::folk::real(&switches);
    if (kept.is_changed() || switches.is_changed() || own.who.is_none()) && switches.on("own_body") && let Some(who) = super::maker::folk_of(&kept).now() {
        ask(own, who, (&assets, &mut cloths, &images), switches.on("layers_follow"));
    }
    for (i, one) in others.iter_mut().enumerate().filter(|(i, one)| folk.wanted[*i] && one.who.is_none()) {
        let head = HEADS.iter().find(|h| h.id == WHOSE[i].0).unwrap_or(&HEADS[0]);
        let mut who = Someone::default();
        who.wear(head);
        ask(one, &Person::of(&who), (&assets, &mut cloths, &images), switches.on("layers_follow"));
    }
}

fn ask(whole: &mut Whole, who: &Person, (assets, cloths, images): (&AssetServer, &mut Cloths, &Assets<Image>), follow: bool) {
    let who = dressed(&nameless(who), whole.bald);
    if whole.who.as_ref() == Some(&who) {
        return;
    }
    let worn: Vec<_> = pieces(&who).into_iter().chain(more_hands(&who)).map(|p| Piece { file: in_the_world(p.file), ..p }).collect();
    let mut hairs: Vec<_> = worn.iter().filter(|p| p.dye == Dye::Hair).filter_map(|p| painted_hairs(&p.file)).map(|(name, _)| name).collect();
    hairs.dedup();
    let cloths = worn.iter().filter_map(|p| Some((p.called, cloths.of(p.called, assets, images)?))).collect();
    let pieces = worn
        .into_iter()
        .map(|p| {
            let file = format!("things/people/{}.glb", p.file);
            (assets.load(GltfAssetLabel::Primitive { mesh: p.shape, primitive: 0 }.from_asset(file.clone())), assets.load(format!("{file}#Material{}/std", p.paint)), p)
        })
        .map(|(mesh, paint, p)| (p, mesh, paint))
        .collect();
    whole.work = None;
    let layers = layers_of(&who.from).map(|l| numbers(assets, format!("things/people/skin/{}-{l}.png", who.from))).collect();
    let hairs = hairs.into_iter().map(|name| (name, numbers(assets, format!("things/people/page/{name}.png")))).collect();
    whole.coming = Some(Coming { kit: assets.load("things/people/kit.folk"), pieces, layers, shine: shines(assets, &who.from), hairs, cloths, hand: HAND.map(|l| numbers(assets, l.to_string())), who: who.clone(), follow });
    whole.who = Some(who);
}

fn shape(
    mut commands: Commands,
    assets: Res<AssetServer>,
    (mut all, mut folk): (ResMut<Everybody>, ResMut<Folk>),
    (kits, meshes, paints): (Res<Assets<KitFile>>, Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut images: ResMut<Assets<Image>>,
) {
    for (i, whole) in all.bypass_change_detection().0.iter_mut().enumerate() {
        let Some(mut figure) = shaped(whole, &assets, &kits, &meshes, &paints, &mut images) else { continue };
        match i.checked_sub(1) {
            None => {
                lashes(&mut figure);
                commands.insert_resource(figure);
            }
            Some(i) => folk.figures[i] = Some(figure),
        }
    }
}

/// One's own lashes one by one, as on the page, and the shade of the lids on one's eyes. For the islanders `bones.rs` does both, for each lash hangs on its lid.
fn lashes(figure: &mut Figure) {
    let mut fine = figure.pieces.iter_mut().filter(|p| p.head && !p.skin && p.fine);
    if let (Some(l), Some(r), Some(strip)) = (fine.next(), fine.next(), fine.next())
        && let Some(edge) = strip.mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3())
    {
        for ball in [l, r] {
            crate::world::bones::in_its_shade(&mut ball.mesh, edge.iter().map(|p| Vec3::from(*p)));
        }
    }
    let Some(piece) = figure.pieces.iter_mut().filter(|p| p.head && !p.skin && p.fine).nth(2) else { return };
    one_by_one(&mut piece.mesh, crate::world::bones::thick());
    crate::world::bones::soften(&mut piece.paint);
    let n = piece.mesh.count_vertices();
    piece.mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[HEAD as u16, 0, 0, 0]; n]));
    piece.mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0]; n]);
}

/// Takes one of them a step further; the figure, once it is made. `images` as it is handed in, or all pictures would count as changed all the time.
fn shaped(whole: &mut Whole, assets: &AssetServer, kits: &Assets<KitFile>, meshes: &Assets<Mesh>, paints: &Assets<StandardMaterial>, images: &mut ResMut<Assets<Image>>) -> Option<Figure> {
    if let Some(done) = whole.work.as_mut().and_then(check_ready) {
        whole.work = None;
        match done {
            Some(made) => {
                for (place, picture) in made.pictures {
                    _ = images.insert(place.id(), picture);
                }
                return Some(made.figure);
            }
            None => warn!("a body could not be shaped: they go without"),
        }
    }
    let coming = whole.coming.as_ref()?;
    let lost = |id: UntypedHandle| assets.load_state(&id).is_failed();
    if lost(coming.kit.clone().untyped()) || coming.pieces.iter().any(|(_, m, p)| lost(m.clone().untyped()) || lost(p.clone().untyped())) {
        warn!("one's own body cannot be read: one goes without");
        whole.coming = None;
        return None;
    }
    if coming.hairs.iter().any(|(_, h)| lost(h.clone().untyped())) {
        // Asked for once more, without them.
        (whole.coming, whole.who, whole.bald) = (None, None, true);
        return None;
    }
    let kit = kits.get(&coming.kit)?;
    let faceless = coming.layers.iter().chain([&coming.shine]).any(|h| lost(h.clone().untyped()));
    if !faceless && !coming.layers.iter().chain([&coming.shine]).all(|h| images.contains(h)) || !coming.hairs.iter().all(|(_, h)| images.contains(h)) {
        return None;
    }
    let handless = coming.hand.iter().any(|h| lost(h.clone().untyped()));
    if !handless && !coming.hand.iter().all(|h| images.contains(h)) {
        return None;
    }
    let ready: Option<Vec<_>> = coming.pieces.iter().map(|(p, m, paint)| Some((p.clone(), meshes.get(m)?.clone(), paints.get(paint)?.clone()))).collect();
    let ready = ready?;
    let (kit, who) = (kit.0.clone(), coming.who.clone());
    let layers = if faceless { None } else { Layers::read(&coming.layers.iter().filter_map(|h| images.get(h)).collect::<Vec<_>>()) };
    let raw: Vec<_> = coming.hairs.iter().filter_map(|(name, h)| Some((*name, images.get(h)?.clone()))).collect();
    let hand = (!handless).then(|| (coming.hand.each_ref().map(|h| images.get(h).expect("just seen").clone()), std::array::from_fn(|_| images.reserve_handle())));
    let face = Face { layers, hand, shine: coming.shine.clone(), coat: std::array::from_fn(|_| images.reserve_handle()), hairs: raw.iter().map(|(name, _)| (*name, images.reserve_handle())).collect(), cloths: coming.cloths.clone() };
    let follow = coming.follow;
    whole.coming = None;
    whole.work = Some(AsyncComputeTaskPool::get().spawn(async move { made(&kit, who, ready, face, raw, follow) }));
    None
}

fn tell_islanders(programs: Option<Res<super::curtain::Waiting>>, mut lacks: ResMut<Lacks>) {
    lacks.0 = programs.is_some_and(|p| !p.over());
}

/// The body is seen once the card can draw all of it: some pictures after it was hung up nothing is waited for any more. Land that
/// comes meanwhile keeps the card busy too, so not for ever.
fn show(time: Res<Time<Real>>, figure: Option<Res<Figure>>, programs: Option<Res<super::curtain::Waiting>>, mut shown: ResMut<body::Shown>, mut since: Local<(u32, f32)>) {
    let Some(figure) = figure else { return };
    if figure.is_changed() || shown.whole {
        *since = (0, 0.0);
        return;
    }
    since.1 += time.delta_secs();
    since.0 = if programs.is_none_or(|p| p.over()) { since.0 + 1 } else { 0 };
    if since.0 > 20 && since.1 > 0.5 || since.1 > 30.0 {
        shown.whole = true;
    }
}

fn made(kit: &Kit, who: Person, parts: Vec<(Piece, Mesh, StandardMaterial)>, face: Face, raw: Vec<(&'static str, Image)>, follow: bool) -> Option<Made> {
    let goes = kit.goes(&who)?;
    let begin = kit.joints(&goes);
    let begin: Option<Vec<Vec3>> = BONES.iter().map(|name| begin.iter().find(|(n, _)| n == name).map(|(_, at)| *at)).collect();
    let mut joints: Places = begin?.try_into().ok()?;
    // Clothes come as they were cut, for the bones as they were made: those of anybody's body lie elsewhere.
    let cut = kit.cut_for();
    let cut: Option<Vec<Vec3>> = BONES.iter().map(|name| cut.iter().find(|(n, _)| n == name).map(|(_, at)| *at)).collect();
    let made_for: Places = cut?.try_into().ok()?;
    // The view is as high for everybody, and it is their eyes: so whoever is tall is so on the page only.
    let size = EYE_HEIGHT / goes.eyes_at();
    joints.iter_mut().for_each(|j| *j *= size);
    let mut ties = vec![];
    let mut once = std::collections::HashMap::new();
    let mut kept = vec![];
    let edges: Vec<Vec<[f32; 3]>> = parts.iter().map(|(piece, mesh, _)| if piece.follows == Follows::Dress { edge(mesh) } else { vec![] }).collect();
    for (i, (piece, mesh, paint)) in parts.into_iter().enumerate() {
        let head = piece.follows != Follows::Dress;
        let mut bound = (mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).cloned(), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).cloned());
        if let (Some(VertexAttributeValues::Uint16x4(index)), Some(VertexAttributeValues::Float32x4(weight))) = (&mut bound.0, &mut bound.1) {
            soften(&mesh, &seams(&edges, i), index, weight);
        }
        if !head && (bound.0.is_none() || bound.1.is_none()) {
            return None;
        }
        if super::cloths::cloth_of(piece.called).is_some() {
            once.insert(piece.called, uncut(&mesh)?);
        }
        let part = tied(kit, mesh, piece.follows.clone())?;
        // Waistcoat and shirt before layers follow each other, so that the one still goes with the other; collars that are worn alone
        // on the finished body, below.
        if let (true, Some(VertexAttributeValues::Uint16x4(index)), Some(VertexAttributeValues::Float32x4(weight))) = (TWO.contains(&piece.called), &mut bound.0, &mut bound.1) {
            part.0.points.iter().zip(index).zip(weight).for_each(|((p, i), w)| collar(*p, &made_for, i, w));
        }
        ties.push((piece, Some(Arc::new(part))));
        kept.push((head, bound, paint));
    }
    let mut hidden = std::collections::HashMap::new();
    let mut deeper = std::collections::HashMap::new();
    if follow {
        let mut layers = vec![];
        for ((piece, part), (_, bound, _)) in ties.iter().zip(&kept).filter(|((p, _), _)| p.follows == Follows::Dress) {
            let (Some(part), Some(VertexAttributeValues::Uint16x4(index)), Some(VertexAttributeValues::Float32x4(weight))) = (part, &bound.0, &bound.1) else { continue };
            layers.push(Layer { name: piece.called, points: part.0.points.clone(), normals: part.0.normals.clone(), tris: part.0.tris.clone(), index: index.clone(), weight: weight.clone() });
        }
        hidden = layers::hidden(&layers);
        deeper = layers::follow(&mut layers);
        for ((piece, _), (_, bound, _)) in ties.iter().zip(&mut kept).filter(|((p, _), _)| p.follows == Follows::Dress) {
            if let Some(layer) = layers.iter_mut().find(|l| l.name == piece.called) {
                *bound = (Some(VertexAttributeValues::Uint16x4(std::mem::take(&mut layer.index))), Some(VertexAttributeValues::Float32x4(std::mem::take(&mut layer.weight))));
            }
        }
    }
    // How far clothes lie over each other was measured as they were cut: a hem that follows the body comes nearer to what is under it.
    let close = 0.0065 * who.body.get("trim").map_or(0.0, |v| (v * 2.0).clamp(0.0, 1.0));
    let as_made = |name: &str| ties.iter().find(|(p, _)| p.called == name).and_then(|(_, part)| part.as_ref().map(|p| (p.0.points.clone(), p.0.normals.clone())));
    let (flat, round_a_ball) = (as_made("Hand_Bare_R"), as_made("Hand_Ball_R"));
    let shaped = work_out(kit, who.clone(), ties, face.layers.map(Arc::new), None)?;
    let mut pictures: Vec<_> = face.hairs.iter().zip(raw).filter_map(|((_, place), (_, raw))| Some((place.clone(), strands(&raw)?))).collect();
    let hand = face.hand.and_then(|([layers, high], places)| {
        pictures.extend(places.iter().cloned().zip(hand(&layers, &high, skin_tone(who.skin))?));
        Some(places)
    });
    let mut coat = None;
    if let Some((_, new)) = shaped.painted {
        let [skin, relief, eye] = &face.coat;
        pictures.extend([(skin.clone(), new.skin), (eye.clone(), new.eye)]);
        pictures.extend(new.relief.map(|r| (relief.clone(), r)));
        coat = Some(&face.coat);
    }
    let (called, mut pieces): (Vec<&str>, Vec<body::Piece>) = shaped
        .pieces
        .into_iter()
        .zip(kept)
        .filter_map(|((piece, mesh), (head, bound, mut paint))| {
            let mut mesh = mesh?;
            if let Some(gone) = hidden.get(piece.called) {
                let corners: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
                let seen = corners.chunks_exact(3).zip(gone).filter(|(_, gone)| !**gone).flat_map(|(t, _)| t.iter().copied()).collect();
                mesh.insert_indices(bevy::mesh::Indices::U32(seen));
            }
            if let Some(deeper) = deeper.get(piece.called) {
                let normals: Vec<[f32; 3]> = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?.to_vec();
                let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { return None };
                for ((p, n), [by, _, covered]) in points.iter_mut().zip(normals).zip(deeper) {
                    *p = (Vec3::from(*p) - Vec3::from(n) * (*by + covered * close)).to_array();
                }
            }
            let places: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| Vec3::from(*p) * size).collect();
            let (index, weight) = if head {
                let (index, weight) = if piece.called == "Head" { places.iter().map(|p| neck(*p, &joints)).unzip() } else { places.iter().map(|_| ([HEAD as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])).unzip() };
                (VertexAttributeValues::Uint16x4(index), VertexAttributeValues::Float32x4(weight))
            } else {
                let mut bound = (bound.0?, bound.1?);
                if let (VertexAttributeValues::Uint16x4(index), VertexAttributeValues::Float32x4(weight)) = (&mut bound.0, &mut bound.1)
                    && piece.called.starts_with("Top_")
                    && !TWO.contains(&piece.called)
                {
                    places.iter().zip(index).zip(weight).for_each(|((p, i), w)| collar(*p, &joints, i, w));
                }
                bound
            };
            mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, index);
            mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weight);
            if let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
                points.iter_mut().for_each(|p| *p = p.map(|v| v * size));
            }
            let hairs = painted_hairs(&piece.file).and_then(|(name, _)| face.hairs.iter().find(|h| h.0 == name)).map(|h| &h.1);
            colour(&piece, &who, &mut paint, coat, Some(&face.shine), hairs, face.cloths.iter().find(|c| c.0 == piece.called).map(|c| &c.1));
            if piece.dye == Dye::Skin && piece.called == "Head" && paint.metallic_roughness_texture.is_some() {
                // The blue of that picture is not metal but how strong the shine is. Only the world's own paint knows it (skin.wesl), the page's does not.
                paint.metallic = 1.0;
            }
            let fine = matches!(piece.follows, Follows::Eye(..)) || piece.called == "Lashes";
            let own_gloves = who.hands.is == "leather_gloves";
            let hand = match piece.called {
                "Hand_Bare_L" => Some(body::Hand(0, body::OPEN)),
                "Hand_Bare_R" => Some(body::Hand(1, body::OPEN)),
                "Hand_Grip_L" | "Glove_Grip_L" => Some(body::Hand(0, body::CLOSED)),
                "Hand_Grip_R" | "Glove_Grip_R" => Some(body::Hand(1, body::CLOSED)),
                "Hand_Ball_R" => Some(body::Hand(1, body::BALL)),
                "Glove_Rest_L" => Some(body::Hand(0, if own_gloves { body::OPEN | body::GLOVED } else { body::GLOVED })),
                "Glove_Rest_R" => Some(body::Hand(1, body::OPEN)),
                _ => None,
            };
            Some((piece.called, body::Piece { hand, mesh, paint, skin: matches!(piece.dye, Dye::Skin | Dye::Hand), head, fine }))
        })
        .unzip();
    // Nose, chin, hat and collar keep the sky off a face. Hair does not: what lies under it is darkened by its picture.
    if let Some(i) = called.iter().position(|c| *c == "Head") {
        let (before, rest) = pieces.split_at_mut(i);
        let (face, after) = rest.split_at_mut(1);
        let in_the_way = |c: &str| c.starts_with("Hat_") || c.starts_with("Top_");
        let others = before.iter().zip(&called).chain(after.iter().zip(&called[i + 1..])).filter(|(_, c)| in_the_way(c)).map(|(p, _)| &p.mesh);
        crate::world::hollows::shade(&mut face[0].mesh, others, crate::world::hollows::SIDES);
    }
    // For the arms the foot of a shirt's collar is still chest, though the neck pulls it: else the chest ends lower and is thin where
    // hardly a point is left, and an arm sinks in there. And the shirt is as thick as before it gave way to the waistcoat's edge.
    // Cloth that was cut open for its picture is measured as if it were whole.
    type Measured = (Vec<[f32; 3]>, Vec<[u16; 4]>, Vec<[f32; 4]>);
    let foot: Vec<Option<Measured>> = called
        .iter()
        .zip(&pieces)
        .map(|(called, p)| {
            let (true, Some(VertexAttributeValues::Uint16x4(index)), Some(VertexAttributeValues::Float32x4(weight))) = (TWO.contains(called) || once.contains_key(called), p.mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), p.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) else { return None };
            let mut points = p.mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.to_vec();
            if let Some(deeper) = deeper.get(called) {
                let normals = p.mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
                points.iter_mut().zip(normals).zip(deeper).for_each(|((p, n), [by, heeded, _])| *p = (Vec3::from(*p) + Vec3::from(*n) * (by - heeded) * size).to_array());
            }
            let on_chest = |((p, i), w): ((&[f32; 3], &[u16; 4]), &[f32; 4])| {
                let most = i[(0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap()] as usize;
                if TWO.contains(called) && [NECK, HEAD].contains(&most) && Vec2::new(p[0] - joints[NECK].x, p[2] - joints[NECK].z).length() > FOOT { [CHEST as u16; 4] } else { *i }
            };
            let index: Vec<_> = points.iter().zip(index).zip(weight).map(on_chest).collect();
            let counts = |i: &usize| once.get(called).is_none_or(|once| once[*i]);
            let all: Vec<usize> = (0..points.len()).filter(counts).collect();
            Some((all.iter().map(|i| points[*i]).collect(), all.iter().map(|i| index[*i]).collect(), all.iter().map(|i| weight[*i]).collect()))
        })
        .collect();
    let worn = pieces.iter().zip(&foot).filter(|(p, _)| !p.head && p.hand.is_none()).filter_map(|(p, foot)| {
        let points = p.mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let (Some(VertexAttributeValues::Uint16x4(index)), Some(VertexAttributeValues::Float32x4(weight))) = (p.mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), p.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) else { return None };
        Some(foot.as_ref().map_or((points, &index[..], &weight[..]), |f| (&f.0[..], &f.1[..], &f.2[..])))
    });
    let open = |arm: usize| pieces.iter().find(|p| p.hand.is_some_and(|h| h.0 == arm && h.1 & body::OPEN != 0)).and_then(|p| p.mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).unwrap_or(&[]);
    let mut bulk = Bulk::of(worn, [open(0), open(1)], &joints);
    bulk.room = close * 3.1;
    let palm = round_a_ball.zip(flat).and_then(|((made, normals), (flat, _))| {
        let open = pieces.iter().zip(&called).find(|(_, c)| **c == "Hand_Bare_R")?.0.mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.to_vec();
        let (mut skin, normals, palm) = closed(&flat, &open, &made, &normals, joints[HANDS[1]])?;
        close_round(&mut skin, joints[HANDS[1]] + palm.ball);
        let mesh = &mut pieces.iter_mut().zip(&called).find(|(_, c)| **c == "Hand_Ball_R")?.0.mesh;
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, skin);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        Some(palm)
    });
    Some(Made { figure: Figure { head: super::folk::before(&who.from).into(), pieces, joints, bulk, eyes: Vec3::new(0.0, EYE_HEIGHT, -FRONT * size), hand, palm }, pictures })
}

/// The ball's middle in the hand `Hand_Ball_R` as the wardrobe has it, where its fingers point and on which side its thumb is: as
/// blender/people/legs/ballhand.py says them.
const IN_PALM: [Vec3; 3] = [Vec3::new(0.3964, 0.7945, -0.0068), Vec3::new(0.3410, -0.9308, -0.1317), Vec3::new(-0.0300, 0.1293, -0.9912)];

/// Somebody's own hand, closed round a ball: its points, its normals, and the ball in it from the wrist. Shaped like all else that is worn,
/// each point by what lies nearest to it, a closed hand gets crumpled finger ends, for its fingers are not where those of the body are. So
/// what was done to the open hand, `flat` to `open`, is done to the closed one, `made`, as one turning, stretching and slant; and where the
/// two are the same, at the wrist, they stay the same to the last bit, for the sleeve.
#[allow(clippy::type_complexity)]
fn closed(flat: &[Vec3], open: &[[f32; 3]], made: &[Vec3], normals: &[Vec3], wrist: Vec3) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Palm)> {
    if flat.len() != made.len() || open.len() != made.len() {
        return None;
    }
    let hand: Vec<(Vec3, Vec3)> = flat.iter().zip(open).map(|(a, b)| (*a, Vec3::from(*b))).filter(|(a, _)| a.distance(IN_PALM[0]) < 0.14).collect();
    let n = hand.len().max(1) as f32;
    let (from, to) = hand.iter().fold((Vec3::ZERO, Vec3::ZERO), |(a, b), (p, q)| (a + *p / n, b + *q / n));
    // The best of all that bring the one hand to the other: by least squares.
    let outer = |a: Vec3, b: Vec3| Mat3::from_cols(a * b.x, a * b.y, a * b.z);
    let (mut across, mut own) = (Mat3::ZERO, Mat3::ZERO);
    for (p, q) in &hand {
        let (p, q) = ((*p - from) * 20.0, (*q - to) * 20.0);
        across += outer(q, p);
        own += outer(p, p);
    }
    let goes = across * own.inverse();
    if !goes.is_finite() || hand.len() < 20 {
        return None;
    }
    let there = |p: Vec3| to + goes * (p - from);
    let skin = made.iter().zip(flat).zip(open).map(|((c, a), b)| (there(*c) + (Vec3::from(*b) - there(*a)) * (1.0 - smooth(0.0, 0.02, c.distance(*a)))).to_array()).collect();
    let turned = goes.inverse().transpose();
    let normals = normals.iter().map(|n| (turned * *n).normalize_or(*n).to_array()).collect();
    let [ball, fingers, thumb] = IN_PALM;
    Some((skin, normals, Palm { ball: there(ball) - wrist, fingers: (goes * fingers).normalize_or(Vec3::NEG_Y), thumb: (goes * thumb).normalize_or(Vec3::NEG_Z) }))
}

/// The glass is as big for small hands as for large ones: fingers and palm open or close until they just touch it. What is further than
/// three centimetres from the skin that lies on it stays where it is.
fn close_round(skin: &mut [[f32; 3]], ball: Vec3) {
    let nearest = skin.iter().map(|p| ball.distance(Vec3::from(*p))).fold(f32::MAX, f32::min);
    let by = (crate::world::hop::BALL - nearest).clamp(-0.012, 0.012);
    for p in skin {
        let from = Vec3::from(*p) - ball;
        let far = from.length();
        *p = (ball + from.normalize_or_zero() * (far + by * (1.0 - smooth(0.0, 0.03, far - nearest)))).to_array();
    }
}

/// Worn together, one over the other.
const TWO: [&str; 2] = ["Top_Waistcoat", "Top_Shirt_Under"];
/// So far from the middle of the neck the foot of their collar begins.
const FOOT: f32 = 0.066;

/// What the neck hangs on at this place, chest, neck and head, and how much of a place belongs to it at all: not what is wide of it.
/// All three turn about the lower end of the neck. What lies ahead of the throat is the jaw, and goes with the head.
fn bends(p: Vec3, joints: &Places) -> ([f32; 3], f32) {
    let from = p - joints[NECK];
    let long = joints[HEAD].y - joints[NECK].y;
    let up = from.y / long + ((joints[HEAD].z - p.z) / long - 0.7).max(0.0);
    let (off, head) = (smooth(0.09, 0.55, up), smooth(0.60, 1.05, up));
    ([1.0 - off, off * (1.0 - head), off * head], smooth(0.105, 0.080, from.with_y(0.0).length()) * smooth(-0.3, 0.0, up))
}

/// The skin of head and neck: were it stiff down to the shoulders, it would come out of the collar behind as soon as somebody bends.
fn neck(p: Vec3, joints: &Places) -> ([u16; 4], [f32; 4]) {
    // The underside of a jaw goes with the head as well, more and more towards the chin: left to the neck it hung from the lip to the
    // collar like a flap as soon as somebody bent ahead and looked up.
    let long = joints[HEAD].y - joints[NECK].y;
    let (up, ahead) = ((p.y - joints[NECK].y) / long, (joints[HEAD].z - p.z) / long);
    let jaw = (0.6 * smooth(0.10, 0.80, ahead) * smooth(0.25, 0.75, up) - (ahead - 0.7).max(0.0)).max(0.0);
    let ([chest, neck, head], _) = bends(p + Vec3::Y * jaw * long, joints);
    // Whatever lies wide of the neck below the jaw is shoulder.
    let wide = 1.0 - smooth(0.105, 0.080, (p - joints[NECK]).with_y(0.0).length());
    let wide = wide * (1.0 - head);
    ([HEAD as u16, NECK as u16, CHEST as u16, 0], [head * (1.0 - wide), neck * (1.0 - wide), chest + (neck + head) * wide, 0.0])
}

/// A collar that lies close to the neck bends as the skin in it does, and no longer with the arms.
fn collar(p: Vec3, joints: &Places, index: &mut [u16; 4], weight: &mut [f32; 4]) {
    let (own, much) = bends(p, joints);
    if much <= 0.0 && !(0..4).any(|k| index[k] == NECK as u16 && weight[k] > 0.0) {
        return;
    }
    let mut pull = [0.0; BONES.len()];
    (0..4).for_each(|k| pull[index[k] as usize] += weight[k]);
    let up = pull[NECK] + pull[HEAD];
    let head = own[2] / (own[1] + own[2]).max(1e-6);
    (pull[NECK], pull[HEAD]) = (up * (1.0 - head), up * head);
    pull.iter_mut().for_each(|w| *w *= 1.0 - much);
    [CHEST, NECK, HEAD].into_iter().zip(own).for_each(|(b, w)| pull[b] += w * much);
    let mut most: Vec<(usize, f32)> = pull.into_iter().enumerate().collect();
    most.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sum: f32 = most[..4].iter().map(|m| m.1).sum();
    for k in 0..4 {
        (index[k], weight[k]) = (most[k].0 as u16, most[k].1 / sum);
    }
}

/// Which points were there before a cloth was cut open for its picture: of those that lie at one place and look one way, the first.
fn uncut(mesh: &Mesh) -> Option<Vec<bool>> {
    let mut been = std::collections::HashSet::new();
    let (points, normals) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?, mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?);
    Some(points.iter().zip(normals).map(|(p, n)| been.insert((p.map(f32::to_bits), n.map(f32::to_bits)))).collect())
}

/// The places at the open edges of a piece: a line between two corners that belongs to one triangle only.
fn edge(mesh: &Mesh) -> Vec<[f32; 3]> {
    let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) else { return vec![] };
    let Some(corners) = mesh.indices().map(|i| i.iter().collect::<Vec<_>>()) else { return vec![] };
    let place = |i: usize| points[i].map(|v| (v * 20_000.0).round() as i32);
    let mut lines = std::collections::HashMap::new();
    for t in corners.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (p, q) = (place(a), place(b));
            lines.entry((p.min(q), p.max(q))).or_insert((0, [a, b])).0 += 1;
        }
    }
    lines.values().filter(|(times, _)| *times == 1).flat_map(|(_, ends)| ends.map(|i| points[i])).collect()
}

/// Where the edge of one piece meets the edge of another, as the leg of the trousers and its cuff do below the knee.
fn seams(edges: &[Vec<[f32; 3]>], one: usize) -> Vec<[f32; 3]> {
    let meets = |p: &[f32; 3]| edges.iter().enumerate().any(|(i, other)| i != one && other.iter().any(|q| Vec3::from(*p).distance_squared(Vec3::from(*q)) < 0.0005 * 0.0005));
    edges[one].iter().filter(|p| meets(p)).copied().collect()
}

/// Where a sleeve is grown together with the side of a jersey, one corner of a triangle goes with the arm and the next with the
/// chest: a raised arm would tear it into rags. There the pull is shared out over a hand's width, and it folds.
/// What lies at a seam keeps its pull: the piece on the other side knows nothing of this, and the seam would open.
fn soften(mesh: &Mesh, seams: &[[f32; 3]], index: &mut [[u16; 4]], weight: &mut [[f32; 4]]) {
    const JUMPS: f32 = 0.35;
    const ROUND: usize = 7;
    const TIMES: usize = 24;
    let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) else { return };
    let Some(corners) = mesh.indices().map(|i| i.iter().collect::<Vec<_>>()) else { return };
    // Corners at one place are one, though they are painted differently.
    let mut places = std::collections::HashMap::new();
    let of: Vec<usize> = points
        .iter()
        .map(|p| {
            let next = places.len();
            *places.entry(p.map(|v| (v * 20_000.0).round() as i32)).or_insert(next)
        })
        .collect();
    let mut pull = vec![[0.0_f32; BONES.len()]; places.len()];
    for (i, place) in of.iter().enumerate() {
        pull[*place] = [0.0; BONES.len()];
        for k in 0..4 {
            pull[*place][index[i][k] as usize] += weight[i][k];
        }
    }
    let mut beside = vec![vec![]; places.len()];
    for t in corners.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (of[a], of[b]);
            if a != b {
                beside[a].push(b);
                beside[b].push(a);
            }
        }
    }
    let jump = |a: &[f32; BONES.len()], b: &[f32; BONES.len()]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>() * 0.5;
    let mut soft: Vec<bool> = (0..pull.len()).map(|a| beside[a].iter().any(|b| jump(&pull[a], &pull[*b]) > JUMPS)).collect();
    if !soft.contains(&true) {
        return;
    }
    for _ in 0..ROUND {
        let was = soft.clone();
        (0..was.len()).filter(|a| was[*a]).for_each(|a| beside[a].iter().for_each(|b| soft[*b] = true));
    }
    for held in seams {
        if let Some(at) = places.get(&held.map(|v| (v * 20_000.0).round() as i32)) {
            soft[*at] = false;
        }
    }
    for _ in 0..TIMES {
        let was = pull.clone();
        for a in (0..was.len()).filter(|a| soft[*a] && !beside[*a].is_empty()) {
            for bone in 0..BONES.len() {
                let round = beside[a].iter().map(|b| was[*b][bone]).sum::<f32>() / beside[a].len() as f32;
                pull[a][bone] = (was[a][bone] + round) * 0.5;
            }
        }
    }
    for (i, place) in of.iter().enumerate().filter(|(_, p)| soft[**p]) {
        let mut most: Vec<(usize, f32)> = pull[*place].iter().copied().enumerate().collect();
        most.sort_by(|a, b| b.1.total_cmp(&a.1));
        let all: f32 = most[..4].iter().map(|m| m.1).sum();
        for k in 0..4 {
            (index[i][k], weight[i][k]) = (most[k].0 as u16, most[k].1 / all.max(1e-6));
        }
    }
}

#[cfg(test)]
#[path = "clipping.rs"]
mod clipping;

#[cfg(test)]
mod tests {
    use super::*;

    /// The chin is the head's, the throat in the collar and the nape are as ever.
    #[test]
    fn a_chin_goes_with_the_head() {
        let mut joints = [Vec3::ZERO; BONES.len()];
        (joints[NECK], joints[HEAD]) = (Vec3::new(0.0, 1.41, 0.014), Vec3::new(0.0, 1.52, 0.005));
        let head = |p: Vec3| neck(p, &joints).1[0];
        assert!(head(Vec3::new(0.0, 1.48, -0.085)) > 0.95 && head(Vec3::new(0.0, 1.475, -0.06)) > 0.5);
        assert!(head(Vec3::new(0.0, 1.44, -0.035)) < 0.02);
        for y in [1.44, 1.47, 1.50, 1.53] {
            let p = Vec3::new(0.0, y, 0.07);
            assert!((head(p) - bends(p, &joints).0[2]).abs() < 1e-6);
        }
        // No step from one place under the jaw to the next, 2 mm on.
        let at = |i: i32| head(Vec3::new(0.02, 1.47 + 0.0005 * i as f32, -0.002 * i as f32));
        assert!((0..40).all(|i| (at(i + 1) - at(i)).abs() < 0.12));
    }

    #[test]
    fn a_seam_between_two_bones_is_shared_out() {
        // A strip of cloth, half of it tied to one bone and half to another.
        let n = 60;
        let points: Vec<[f32; 3]> = (0..n).flat_map(|i| [[i as f32 * 0.01, 0.0, 0.0], [i as f32 * 0.01, 0.01, 0.0]]).collect();
        let corners: Vec<u32> = (0..n - 1).flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2].map(|c| c as u32)).collect();
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(bevy::mesh::Indices::U32(corners));
        let mut index: Vec<[u16; 4]> = (0..2 * n).map(|i| [if i < n { 2 } else { 7 }, 0, 0, 0]).collect();
        let mut weight = vec![[1.0, 0.0, 0.0, 0.0]; 2 * n];
        soften(&mesh, &[], &mut index, &mut weight);
        let arm = |i: usize| (0..4).filter(|k| index[i][*k] == 7).map(|k| weight[i][k]).sum::<f32>();
        assert!((0..n - 1).all(|i| (arm(2 * i) - arm(2 * i + 2)).abs() < 0.2), "{:?}", (20..40).map(|i| arm(2 * i)).collect::<Vec<_>>());
        assert!(weight.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-4));
        // Far from the seam nothing has changed.
        assert_eq!((arm(0), arm(2 * n - 1)), (0.0, 1.0));
    }

    /// The leg of the trousers bends at the knee, the cuff begins a little lower and has nothing to share out: note 120, holes below
    /// the knee of whoever squats.
    #[test]
    fn a_seam_between_two_pieces_stays_shut() {
        let strip = |from: usize, to: usize| {
            let points: Vec<[f32; 3]> = (from..=to).flat_map(|i| [[i as f32 * 0.01, 0.0, 0.0], [i as f32 * 0.01, 0.01, 0.0]]).collect();
            let corners: Vec<u32> = (0..(to - from) as u32).flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2]).collect();
            Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(bevy::mesh::Indices::U32(corners))
        };
        let (leg, cuff) = (strip(0, 30), strip(30, 60));
        let edges = [edge(&leg), edge(&cuff)];
        // The knee is 5 cm from the seam.
        let bent = |seams: &[[f32; 3]]| {
            let mut index: Vec<[u16; 4]> = (0..62).map(|i| [if i / 2 < 25 { 2 } else { 7 }, 0, 0, 0]).collect();
            let mut weight = vec![[1.0, 0.0, 0.0, 0.0]; 62];
            soften(&leg, seams, &mut index, &mut weight);
            move |i: usize| (0..4).filter(|k| index[i][*k] == 7).map(|k| weight[i][k]).sum::<f32>()
        };
        let (open, shut) = (bent(&[]), bent(&seams(&edges, 0)));
        assert!(open(60) < 0.99, "without it the seam opens: {}", open(60));
        assert_eq!((shut(60), shut(61)), (1.0, 1.0));
        assert!((0..30).all(|i| (shut(2 * i) - shut(2 * i + 2)).abs() < 0.2));
        assert!(!seams(&edges, 1).is_empty() && seams(&edges[..1], 0).is_empty());
    }

    /// The weights in the file call bones by number.
    #[test]
    fn bones_are_in_the_order_of_the_wardrobe() {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/page/wardrobe.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let names: Vec<&str> = said["skins"][0]["joints"].as_array().unwrap().iter().map(|j| said["nodes"][j.as_u64().unwrap() as usize]["name"].as_str().unwrap()).collect();
        assert_eq!(names, BONES);
    }

    /// Note 156: the glass lies in everybody's palm. Every finger touches it, nothing of the hand is in it, and its middle is on the side
    /// the palm looks to (Maud): once the glass was held by the back of the hand, and all that was measured was how near the fingers were.
    #[test]
    fn a_ball_lies_in_everybodys_palm() {
        use crate::world::hop;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let kit = Kit::read(&std::fs::read(root.join("assets/things/people/kit.folk")).unwrap()).unwrap();
        let glb = std::fs::read(root.join("assets/things/people/page/wardrobe.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let bin = &glb[28 + long..];
        let shape = |i: usize, name: &str| -> Vec<Vec3> {
            assert_eq!(said["meshes"][i]["name"], name);
            let acc = &said["accessors"][said["meshes"][i]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let view = &said["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
            let [at, more, step, n] = [&view["byteOffset"], &acc["byteOffset"], &view["byteStride"], &acc["count"]].map(|v| v.as_u64().map(|v| v as usize));
            let from = at.unwrap_or(0) + more.unwrap_or(0);
            (0..n.unwrap()).map(|i| Vec3::from(std::array::from_fn(|k| f32::from_le_bytes(bin[from + i * step.unwrap_or(12) + k * 4..][..4].try_into().unwrap())))).collect()
        };
        let (open, shut) = (shape(10, "Hand_Bare_R"), shape(23, "Hand_Ball_R"));
        let blank = open.len();
        let part = super::super::kit::Part::new(&kit, Follows::Dress, open.clone(), vec![Vec3::Y; blank], vec![Vec4::ONE; blank], vec![], vec![]);
        for who in super::super::folk::looks() {
            let goes = kit.goes(who).unwrap();
            let size = EYE_HEIGHT / goes.eyes_at();
            let wrist = kit.joints(&goes).iter().find(|(n, _)| *n == BONES[HANDS[1]]).unwrap().1 * size;
            let flat: Vec<[f32; 3]> = part.shaped(&goes).0.iter().map(|p| (Vec3::from(*p) * size).to_array()).collect();
            let (mut now, _, palm) = closed(&open, &flat, &shut, &vec![Vec3::Y; blank], wrist).unwrap();
            // The sleeve fits both, and no finger end is crumpled: what lies close together stays so, as near as in the hand as it was made.
            for ((a, b), (c, d)) in now.iter().zip(&flat).zip(open.iter().zip(&shut)).filter(|(_, (c, d))| c.distance(**d) < 1e-3) {
                let (off, made) = (Vec3::from(*a).distance(Vec3::from(*b)), c.distance(*d));
                assert!(off < made * 1.5 + 2e-4, "{}: the wrist is {off} m from that of the open hand, {made} as made", who.name);
            }
            for (i, a) in shut.iter().enumerate().filter(|(i, a)| a.distance(open[*i]) > 0.03) {
                for (k, b) in shut.iter().enumerate().filter(|(k, b)| *k != i && shut[*k].distance(open[*k]) > 0.03 && (0.002..0.006).contains(&a.distance(**b))) {
                    let long = Vec3::from(now[i]).distance(Vec3::from(now[k])) / a.distance(*b);
                    assert!((0.65..1.5).contains(&long), "{}: a finger end is crumpled, {long}", who.name);
                }
            }
            close_round(&mut now, wrist + palm.ball);
            for pulled in [0.0, 0.5, 1.0] {
                let held = hop::held(pulled);
                let (fingers, thumb) = (held.turn * Vec3::NEG_Z, held.turn * Vec3::Y);
                let (at, turn) = palm.round(held.at, fingers, thumb);
                // Before the eye as it is drawn.
                let skin: Vec<Vec3> = now.iter().map(|p| at + turn * (Vec3::from(*p) - wrist)).collect();
                let off = |p: &Vec3| p.distance(held.at) - hop::BALL;
                let nearest = skin.iter().map(off).fold(f32::MAX, f32::min);
                assert!((-0.003..0.003).contains(&nearest), "{} at {pulled}: {nearest} m from the glass", who.name);
                // The glass lies before the palm: all of what does not move when a hand closes is on the other side of its middle.
                let out = thumb.cross(fingers).normalize();
                let side = |p: &Vec3| (*p - held.at).dot(out);
                let flat: Vec<f32> = open.iter().zip(&shut).zip(&skin).filter(|((a, b), _)| a.distance(**b) < 0.005 && b.distance(IN_PALM[0]) < hop::BALL + 0.05).map(|(_, s)| side(s)).collect();
                let front = flat.iter().copied().fold(f32::MIN, f32::max);
                assert!(flat.len() > 40 && front < -0.02, "{}: the glass is not before the palm, {front} of {}", who.name, flat.len());
                // Whatever closes, closes towards the glass: the points that moved most from the open hand are nearer to the side it lies on.
                let moved: Vec<Vec3> = open.iter().zip(&shut).zip(&skin).filter(|((a, b), _)| a.distance(**b) > 0.05).map(|(_, s)| *s).collect();
                assert!(moved.len() > 20 && moved.iter().map(side).sum::<f32>() / moved.len() as f32 > -0.012, "{}: the fingers close on the other side", who.name);
                // And the arm comes from where an elbow can be.
                let bend = (at - Vec3::new(0.33, -0.48, -0.05)).angle_between(fingers).to_degrees();
                assert!(bend < 75.0, "{} at {pulled}: the wrist is bent by {bend}", who.name);
            }
        }
    }

    /// The model's arms are spread, everybody's own hang: the opening of the fist turns with them, and `IN_FIST` has to follow.
    #[test]
    fn a_handle_goes_through_everybodys_fist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let kit = Kit::read(&std::fs::read(root.join("assets/things/people/kit.folk")).unwrap()).unwrap();
        let glb = std::fs::read(root.join("assets/things/people/page/wardrobe.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let bin = &glb[28 + long..];
        for (shape, arm, name) in [(16_usize, 0_usize, "Hand_Grip_L"), (17, 1, "Hand_Grip_R"), (5, 0, "Glove_Grip_L"), (6, 1, "Glove_Grip_R")] {
            assert_eq!(said["meshes"][shape]["name"], name);
            let acc = &said["accessors"][said["meshes"][shape]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let view = &said["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
            let [at, more, step, n] = [&view["byteOffset"], &acc["byteOffset"], &view["byteStride"], &acc["count"]].map(|v| v.as_u64().map(|v| v as usize));
            let from = at.unwrap_or(0) + more.unwrap_or(0);
            let points: Vec<Vec3> = (0..n.unwrap()).map(|i| Vec3::from(std::array::from_fn(|k| f32::from_le_bytes(bin[from + i * step.unwrap_or(12) + k * 4..][..4].try_into().unwrap())))).collect();
            let blank = points.len();
            let part = super::super::kit::Part::new(&kit, Follows::Dress, points.clone(), vec![Vec3::Y; blank], vec![Vec4::ONE; blank], vec![], vec![]);
            for who in super::super::folk::looks() {
                let goes = kit.goes(who).unwrap();
                let wrist = kit.joints(&goes).iter().find(|(n, _)| *n == BONES[crate::world::gait::HANDS[arm]]).unwrap().1;
                let size = EYE_HEIGHT / goes.eyes_at();
                let new = part.shaped(&goes).0;
                let side = arm as f32 * 2.0 - 1.0;
                let hole = crate::world::postures::IN_FIST * Vec3::new(side, 1.0, 1.0);
                // Seen along the handle: how near anything comes to its middle, and whether something is on every side.
                let mut near = f32::MAX;
                let mut round = [f32::MAX; 8];
                for p in &new {
                    let off = (Vec3::from(*p) - wrist) * size - hole;
                    if off.z.abs() > 0.045 || off.y > 0.045 {
                        continue;
                    }
                    let far = off.truncate().length();
                    let way = ((off.y.atan2(off.x * side) / std::f32::consts::TAU).rem_euclid(1.0) * 8.0) as usize % 8;
                    near = near.min(far);
                    round[way] = round[way].min(far);
                }
                let sides = round.iter().filter(|r| **r < 0.045).count();
                // The handle is 19 mm thick to each side: fingers press on it a little. A glove's thumb lies across.
                assert!(sides >= 6 && (near > 0.010 || name.starts_with("Glove")), "{name} of {}: {near} m, on {sides} of 8 sides", who.name);
            }
        }
    }

    /// Note 154: whoever one is, on the Skimmer both hands are at the grips however far the bar is turned, the elbows hang below the
    /// shoulders, and no arm is much longer than it is.
    #[test]
    fn everybody_reaches_the_bar() {
        use crate::world::{gait::ARMS, postures::IN_FIST, skimmer::rider};
        let kit = Kit::read(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/kit.folk")).unwrap()).unwrap();
        let mut people: Vec<Person> = super::super::folk::looks().to_vec();
        for (name, much) in super::super::folk::BODY.sliders.iter().flat_map(|s| [(s.0, -1.0), (s.0, 1.0)]) {
            people.push(Person { name: format!("{name} {much}"), body: [(name.to_string(), much)].into(), ..default() });
        }
        let mut wrong = vec![];
        for who in people {
            let name = who.name.clone();
            let face = Face { layers: None, hand: None, coat: default(), shine: default(), hairs: vec![], cloths: vec![] };
            let figure = made(&kit, who, vec![], face, vec![], true).unwrap().figure;
            for whole in [true, false] {
                for share in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                    let (pose, grips) = rider(share, whole, &figure.joints, figure.eyes);
                    for (arm, side) in [-1.0, 1.0].into_iter().enumerate() {
                        let [_, upper, _, fore, hand] = ARMS[arm];
                        let fist = pose.at[hand] + pose.turn[hand] * (IN_FIST * Vec3::new(side, 1.0, 1.0));
                        let (off, below, long) = (fist.distance(grips[arm]), pose.at[upper].y - pose.at[fore].y, pose.long[upper]);
                        if off > if whole { 0.015 } else { 0.05 } || below < 0.05 || whole && long > 1.33 {
                            wrong.push(format!("{name}, {whole}, bar {share}, arm {arm}: {off:.3} m off, elbow {below:.2} m below, {long:.2} times as long"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Note 162: whoever sits, on a bench, at the oars, at a bar, and looks as far round and down as they can, sees no piece of their
    /// own collar, and no neck is wrung. Seen as wide as most do and as wide as the settings go.
    #[test]
    fn nobody_looks_into_their_own_collar() {
        use crate::player::neck::Neck;
        use crate::world::gait::{CHEST, HEAD, NECK, wrap};
        use crate::world::postures::{aboard, lay, sits};
        let kit = Kit::read(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/kit.folk")).unwrap()).unwrap();
        let (head, chest) = (75f32.to_radians(), 35f32.to_radians());
        let most = head + chest;
        let mut wrong = vec![];
        for dice in 0..12 {
            let face = Face { layers: None, hand: None, coat: default(), shine: default(), hairs: vec![], cloths: vec![] };
            let figure = made(&kit, Person::anybody(dice), vec![], face, vec![], true).unwrap().figure;
            let (rest, eyes) = (&figure.joints, figure.eyes);
            let sat = Vec3::new(3.0, 1.25, -2.0);
            for (place, seat) in [("bench", 0.0f32), ("bench", 2.5), ("oars", -1.0), ("bar", 3.0)] {
                let turn = Quat::from_rotation_y(seat);
                let feet = [-1.0, 1.0].map(|s| Vec3::new(s * 0.13, -1.1, -0.5));
                let hands = [-1.0, 1.0].map(|s| Some(sat + turn * Vec3::new(s * 0.3, -0.5, -0.5)));
                for n in -11..=11 {
                    let aside = n as f32 * 10f32.to_radians();
                    let yaw = seat + aside;
                    let mut neck = Neck { own: true, seat: Some(seat), eyes: eyes - rest[NECK], ..default() };
                    let swung = neck.swings(yaw, most);
                    let eye = sat + swung;
                    let mut plan = match place {
                        "bench" => sits(sat - Vec3::Y * 0.75, turn * Vec3::NEG_Z, 1.0, 0.1, &|_| Some(0.0)),
                        _ => aboard(Transform::from_translation(sat).with_rotation(turn), feet, hands, if place == "oars" { 1.0 } else { 0.3 }, eye),
                    };
                    plan.shift -= swung;
                    plan.glance = aside / most * if place == "bench" { chest } else { chest * 0.43 };
                    let pose = lay(&plan, eye, (yaw, -0.5), rest, eyes);
                    let way = |part: usize| { let a = pose.turn[part] * Vec3::NEG_Z; (-a.x).atan2(-a.z) };
                    let twist = wrap(way(HEAD) - way(CHEST)).abs();
                    (neck.chest, neck.lid) = (way(CHEST), pose.at[NECK] - eye);
                    for half in [30f32, 35.0, 47.0].map(f32::to_radians) {
                        let lowest = neck.lowest(yaw, half);
                        let look = Quat::from_euler(EulerRot::YXZ, yaw, lowest, 0.0);
                        let seen = |p: Vec3| {
                            let p = look.inverse() * (p - eye);
                            -p.z > 0.0 && p.y.abs() < -p.z * half.tan() && p.x.abs() < -p.z * half.tan() * 16.0 / 9.0
                        };
                        let collar = (0..16).map(|k| Quat::from_rotation_y(k as f32 * 0.3927) * Vec3::X * 0.075).filter(|p| seen(pose.at[NECK] + pose.turn[CHEST] * *p)).count();
                        let round = wrap(yaw - neck.chest).abs() > 1.0;
                        if seen(pose.at[NECK]) || round && collar > 0 || twist > 76f32.to_radians() || lowest - half > -1.05 {
                            wrong.push(format!("{dice} {place} {:.0} aside, {:.0} wide: down to {:.0}, {collar} of the collar, neck {:.0}, lid {:.2}", aside.to_degrees(), half.to_degrees() * 2.0, lowest.to_degrees(), twist.to_degrees(), neck.lid));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.iter().step_by(wrong.len() / 40 + 1).cloned().collect::<Vec<_>>().join("\n"));
    }

    /// Every piece of the wardrobe as it lies on people of many shapes, for `blender/people/legs/layers/come.py`, which counts what comes
    /// through what in twelve postures: `CLOTHES=folder cargo test the_clothes_as_worn -- --ignored`.
    #[test]
    #[ignore]
    fn the_clothes_as_worn() {
        use super::super::folk::{BODY, looks};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let out = std::path::PathBuf::from(std::env::var("CLOTHES").expect("CLOTHES says where to"));
        let kit = Kit::read(&std::fs::read(root.join("assets/things/people/kit.folk")).unwrap()).unwrap();
        let glb = std::fs::read(root.join("assets/things/people/page/wardrobe.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let bin = &glb[28 + long..];
        // Bytes of one attribute, corner by corner.
        let read = |acc: &serde_json::Value, wide: usize| -> Vec<Vec<u8>> {
            let acc = &said["accessors"][acc.as_u64().unwrap() as usize];
            let view = &said["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
            let [at, more, step, n] = [&view["byteOffset"], &acc["byteOffset"], &view["byteStride"], &acc["count"]].map(|v| v.as_u64().map(|v| v as usize));
            let from = at.unwrap_or(0) + more.unwrap_or(0);
            (0..n.unwrap()).map(|i| bin[from + i * step.unwrap_or(wide)..][..wide].to_vec()).collect()
        };
        let floats = |b: &Vec<u8>| -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
        let mut people: Vec<Person> = looks().to_vec();
        for (name, _) in BODY.sliders.iter().map(|s| (s.0, 0)) {
            for much in [-1.0, 1.0] {
                people.push(Person { name: format!("{name} {much}"), body: [(name.to_string(), much)].into(), ..default() });
            }
        }
        for (m, mesh) in said["meshes"].as_array().unwrap().iter().enumerate() {
            let prim = &mesh["primitives"][0];
            let points: Vec<Vec3> = read(&prim["attributes"]["POSITION"], 12).iter().map(|b| Vec3::from_slice(&floats(b))).collect();
            let blank = points.len();
            let small = said["accessors"][prim["attributes"]["JOINTS_0"].as_u64().unwrap() as usize]["componentType"] == 5121;
            let mut index: Vec<[u16; 4]> = if small {
                read(&prim["attributes"]["JOINTS_0"], 4).iter().map(|b| std::array::from_fn(|k| b[k].into())).collect()
            } else {
                read(&prim["attributes"]["JOINTS_0"], 8).iter().map(|b| std::array::from_fn(|k| u16::from_le_bytes([b[2 * k], b[2 * k + 1]]))).collect()
            };
            let mut weight: Vec<[f32; 4]> = read(&prim["attributes"]["WEIGHTS_0"], 16).iter().map(|b| floats(b).try_into().unwrap()).collect();
            let wide = if said["accessors"][prim["indices"].as_u64().unwrap() as usize]["componentType"] == 5125 { 4 } else { 2 };
            let corners: Vec<u32> = read(&prim["indices"], wide).iter().map(|b| b.iter().rev().fold(0, |sum, byte| sum << 8 | u32::from(*byte))).collect();
            let mut shape = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default());
            shape.insert_attribute(Mesh::ATTRIBUTE_POSITION, points.iter().map(|p| p.to_array()).collect::<Vec<_>>());
            shape.insert_indices(bevy::mesh::Indices::U32(corners));
            soften(&shape, &[], &mut index, &mut weight);
            let part = super::super::kit::Part::new(&kit, Follows::Dress, points, vec![Vec3::Y; blank], vec![Vec4::ONE; blank], vec![], vec![]);
            let mut all: Vec<u8> = index.iter().flatten().flat_map(|v| v.to_le_bytes()).chain(weight.iter().flatten().flat_map(|v| v.to_le_bytes())).collect();
            for who in &people {
                let goes = kit.goes(who).unwrap();
                all.extend(part.shaped(&goes).0.iter().flat_map(|p| Vec3::from(*p).to_array()).flat_map(|v| v.to_le_bytes()));
            }
            std::fs::write(out.join(format!("{m}.bin")), all).unwrap();
        }
        let said: Vec<_> = people.iter().map(|who| serde_json::json!({"name": who.name, "joints": kit.joints(&kit.goes(who).unwrap()).iter().map(|(n, at)| (n.to_string(), at.to_array().to_vec())).collect::<std::collections::BTreeMap<_, _>>()})).collect();
        std::fs::write(out.join("people.json"), serde_json::to_string(&said).unwrap()).unwrap();
    }

    #[test]
    fn everybody_has_all_their_bones_and_eyes_at_the_view() {
        let kit = Kit::read(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/kit.folk")).unwrap()).unwrap();
        for dice in 0..12 {
            let face = Face { layers: None, hand: None, coat: default(), shine: default(), hairs: vec![], cloths: vec![] };
            let figure = made(&kit, Person::anybody(dice), vec![], face, vec![], true).unwrap().figure;
            assert!(figure.eyes.y == EYE_HEIGHT && figure.joints.iter().all(|j| (0.0..1.6).contains(&j.y)), "{:?}", figure.joints);
        }
    }
}
