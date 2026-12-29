//! Whoever was made on the character page, shaped for the world: the same pieces from head to foot, with the bones they
//! came with. `world/body.rs` has them stand and walk. Made beside the game, once for everybody chosen.

use std::sync::Arc;

use bevy::gltf::GltfAssetLabel;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};

use super::figure::{Dye, Piece, dressed, nameless, pieces, tied, work_out};
use super::folk::Person;
use super::keep::Kept;
use super::kit::{Follows, Kit, KitFile};
use crate::player::EYE_HEIGHT;
use crate::switches::Switches;
use crate::world::body::{self, BONES, Figure, HEAD, Places};

/// How far ahead of the neck the eyes are: `kit.rs`.
const FRONT: f32 = 0.0776;
const WARDROBE: &str = "things/people/page/wardrobe.glb";

struct Coming {
    who: Person,
    kit: Handle<KitFile>,
    /// Where the bones begin in the file all clothes are in.
    bones: Handle<SkinnedMeshInverseBindposes>,
    pieces: Vec<(Piece, Handle<Mesh>, Handle<StandardMaterial>)>,
}

#[derive(Resource, Default)]
struct Whole {
    /// Who stands there, or is on the way.
    who: Option<Person>,
    coming: Option<Coming>,
    work: Option<Task<Option<Figure>>>,
}

pub struct WholePlugin;

impl Plugin for WholePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Whole>().add_systems(Update, (send_for, shape).chain());
    }
}

fn send_for(kept: Res<Kept>, switches: Res<Switches>, assets: Res<AssetServer>, mut whole: ResMut<Whole>) {
    if !(kept.is_changed() || whole.who.is_none()) || !switches.on("own_body") {
        return;
    }
    // Of loose curls the shadow is not worth their picture.
    let Some(who) = super::maker::folk_of(&kept).now().map(|who| dressed(&nameless(who), true)) else { return };
    if whole.who.as_ref() == Some(&who) {
        return;
    }
    let pieces = pieces(&who)
        .into_iter()
        // Nobody sees eyes and lashes in a shadow.
        .filter(|p| !matches!(p.follows, Follows::Eye(..)) && p.called != "Lashes")
        .map(|p| {
            let file = format!("things/people/{}.glb", p.file);
            (assets.load(GltfAssetLabel::Primitive { mesh: p.shape, primitive: 0 }.from_asset(file.clone())), assets.load(format!("{file}#Material{}/std", p.paint)), p)
        })
        .map(|(mesh, paint, p)| (p, mesh, paint))
        .collect();
    whole.work = None;
    whole.coming = Some(Coming { who: who.clone(), kit: assets.load("things/people/kit.folk"), bones: assets.load(GltfAssetLabel::InverseBindMatrices(0).from_asset(WARDROBE)), pieces });
    whole.who = Some(who);
}

fn shape(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut whole: ResMut<Whole>,
    (kits, binds, meshes, paints): (Res<Assets<KitFile>>, Res<Assets<SkinnedMeshInverseBindposes>>, Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
) {
    if let Some(done) = whole.work.as_mut().and_then(check_ready) {
        whole.work = None;
        match done {
            Some(figure) => commands.insert_resource(figure),
            None => warn!("one's own body could not be shaped: one goes without"),
        }
    }
    let Some(coming) = &whole.coming else { return };
    let lost = |id: UntypedHandle| assets.load_state(&id).is_failed();
    if lost(coming.kit.clone().untyped()) || lost(coming.bones.clone().untyped()) || coming.pieces.iter().any(|(_, m, p)| lost(m.clone().untyped()) || lost(p.clone().untyped())) {
        warn!("one's own body cannot be read: one goes without");
        whole.coming = None;
        return;
    }
    let (Some(kit), Some(bones)) = (kits.get(&coming.kit), binds.get(&coming.bones)) else { return };
    let ready: Option<Vec<_>> = coming.pieces.iter().map(|(p, m, paint)| Some((p.clone(), meshes.get(m)?.clone(), paints.get(paint)?.clone()))).collect();
    let Some(ready) = ready else { return };
    let (kit, who) = (kit.0.clone(), coming.who.clone());
    let bones: Vec<Vec3> = bones.iter().map(|m| m.inverse().w_axis.truncate()).collect();
    whole.coming = None;
    whole.work = Some(AsyncComputeTaskPool::get().spawn(async move { made(&kit, who, &bones, ready) }));
}

fn made(kit: &Kit, who: Person, bones: &[Vec3], parts: Vec<(Piece, Mesh, StandardMaterial)>) -> Option<Figure> {
    let goes = kit.goes(&who)?;
    // Bones go where the cloth over them goes.
    let mut joints: Places = goes.moved(bones, &kit.tie(bones, &Follows::Dress), &Follows::Dress).try_into().ok()?;
    // The view is as high for everybody, and it is their eyes: so whoever is tall is so on the page only.
    let size = EYE_HEIGHT / goes.eyes_at();
    joints.iter_mut().for_each(|j| *j *= size);
    let mut ties = vec![];
    let mut kept = vec![];
    for (piece, mesh, paint) in parts {
        let head = piece.follows != Follows::Dress;
        let bound = (mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).cloned(), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).cloned());
        if !head && (bound.0.is_none() || bound.1.is_none()) {
            return None;
        }
        let part = tied(kit, mesh, piece.follows.clone())?;
        ties.push((piece, Some(Arc::new(part))));
        kept.push((head, bound, paint));
    }
    let shaped = work_out(kit, who, ties, None, None)?;
    let pieces = shaped
        .pieces
        .into_iter()
        .zip(kept)
        .filter_map(|((piece, mesh), (head, bound, mut paint))| {
            let mut mesh = mesh?;
            let (index, weight) = if head {
                let n = mesh.count_vertices();
                (VertexAttributeValues::Uint16x4(vec![[HEAD as u16, 0, 0, 0]; n]), VertexAttributeValues::Float32x4(vec![[1.0, 0.0, 0.0, 0.0]; n]))
            } else {
                (bound.0?, bound.1?)
            };
            mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, index);
            mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weight);
            if let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
                points.iter_mut().for_each(|p| *p = p.map(|v| v * size));
            }
            if let Some(rough) = piece.rough {
                (paint.perceptual_roughness, paint.double_sided, paint.cull_mode) = (rough, true, None);
            }
            Some(body::Piece { mesh, paint, skin: matches!(piece.dye, Dye::Skin | Dye::Hand), head })
        })
        .collect();
    const { assert!(BONES.len() == 27) };
    Some(Figure { pieces, joints, eyes: Vec3::new(0.0, EYE_HEIGHT, -FRONT * size) })
}
