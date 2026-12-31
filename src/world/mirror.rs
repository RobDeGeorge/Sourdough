//! The looking glasses in the house. An eye stands as far behind the glass as one stands before it, and sees the room
//! through the pane and nothing beside it: what is drawn a second time is only what the glass shows. It draws only while
//! one stands in front of it, near by; from further off the painted pane from Blender is enough. Switch `mirrors`.

use bevy::camera::primitives::Frustum;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::camera::{CameraProjection, CameraUpdateSystems, Exposure, Hdr, RenderTarget, SubCameraView};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::pbr::ScreenSpaceTransmission;
use bevy::prelude::*;
use bevy::render::camera::TemporalJitter;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::render::view::NoIndirectDrawing;
use bevy::shader::ShaderRef;
use bevy::shape::ViewFrustum;
use bevy::transform::TransformSystems;

use super::origin::Origin;
use super::water::so_deep;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::{CameraSystems, PlayerCamera};
use crate::switches::Switches;

/// The middle of each pane in the land, how wide and high it is, and which way it looks (`basin_mirror` and `visitor_mirror` in furnish.py).
const PANES: [(Vec3, Vec2, f32); 2] =
    [(Vec3::new(19.472, 8.41, 35.821), Vec2::new(0.340, 0.460), 1.0), (Vec3::new(25.2066, 8.325, 35.8518), Vec2::new(0.330, 0.450), -1.0)];
/// Where they hang.
const AREA: &str = "island_cove";
/// The first looks this way, the other the opposite way: the last number of each.
const OUT: Vec3 = Vec3::new(0.9945, 0.0, -0.1045);
/// In front of the painted pane, which is 3 mm thick on this side.
const OFF: f32 = 0.005;
/// From so far one sees oneself in it, and from a little nearer wholly.
const SEEN: f32 = 3.6;
const FADES: f32 = 0.6;
/// From so far its eye begins to draw, unseen, for so long: else hair, clothes and face came into the glass one after the other.
const WAKES: f32 = 9.0;
const WARMS: f32 = 2.5;
const DOTS: UVec2 = UVec2::new(576, 780);

/// What an eye sees through a pane that it looks at squarely, though not from its middle. In metres at the pane.
#[derive(Clone, Debug)]
struct Pane {
    /// How far off the pane is.
    far: f32,
    /// Its edges, from the point straight ahead: left and lower, right and upper.
    low: Vec2,
    high: Vec2,
    end: f32,
}

/// So many steps to a metre at the pane: a piece of a picture is told in whole ones.
const STEPS: f32 = 200_000.0;

impl Pane {
    /// An everyday lens that looks straight ahead, wide enough for the whole pane, and the piece of its picture that the pane is. A
    /// lens of its own kind did the same, but for that the engine makes every program of the card a second time: 57 of them
    /// when one first came near a mirror, and until they were there things were missing (31 December).
    fn lens(&self) -> (PerspectiveProjection, SubCameraView) {
        let half = self.low.abs().max(self.high.abs());
        let whole = |v: Vec2| (v * STEPS).round().max(Vec2::ONE).as_uvec2();
        let (full, size) = (whole(half * 2.0), whole(self.high - self.low));
        let lens = PerspectiveProjection { fov: 2.0 * (half.y / self.far).atan(), aspect_ratio: half.x / half.y, near: self.far, far: self.end, near_clip_plane: Vec4::new(0.0, 0.0, -1.0, -self.far) };
        (lens, SubCameraView { full_size: full, offset: Vec2::new(self.low.x + half.x, half.y - self.high.y) * STEPS, size })
    }

    fn put(&self, lens: &mut Projection, eye: &mut Camera) {
        let (whole, piece) = self.lens();
        *lens = Projection::Perspective(whole);
        eye.sub_camera_view = Some(piece);
    }
}

/// The eye behind a pane at `mid` that looks towards `out`, for one who stands at `eye`. None from behind.
fn behind(mid: Vec3, size: Vec2, out: Vec3, eye: Vec3, end: f32) -> Option<(Transform, Pane)> {
    let far = (eye - mid).dot(out);
    if far < 0.02 {
        return None;
    }
    let at = Transform::from_translation(eye - out * 2.0 * far).looking_to(out, Vec3::Y);
    let to = (at.rotation.inverse() * (mid - at.translation)).xy();
    Some((at, Pane { far, low: to - size / 2.0, high: to + size / 2.0, end }))
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct MirrorMaterial {
    /// How wide and high the pane is, in metres; z: how much of the glass is there, 0 to 1.
    #[uniform(0)]
    pane: Vec4,
    #[texture(1)]
    #[sampler(2)]
    seen: Handle<Image>,
}

impl Material for MirrorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/mirror.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Component)]
struct Glass(usize);

/// One for all: nobody stands before two of them. For how long it has been drawing.
#[derive(Component)]
struct Eye(f32);

pub struct MirrorPlugin;

impl Plugin for MirrorPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<MirrorMaterial>::default())
            .add_systems(Update, hang.run_if(resource_exists::<CurrentArea>))
            .add_systems(PostUpdate, (look.after(CameraSystems).before(CameraUpdateSystems).before(TransformSystems::Propagate), narrow.after(VisibilitySystems::UpdateFrusta).before(VisibilitySystems::CheckVisibility)));
    }
}

/// Which pane one stands before, and how far off.
fn before(eye: Vec3, off: Vec3) -> Option<(usize, f32)> {
    (0..PANES.len())
        .map(|i| (i, eye - PANES[i].0 - off))
        .filter(|(i, to)| to.dot(OUT * PANES[*i].2) > 0.02 && to.length() < SEEN)
        .map(|(i, to)| (i, to.length()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

fn off(origin: &Origin) -> Vec3 {
    let off = origin.here(IVec2::ZERO);
    Vec3::new(off.x, 0.0, off.y)
}

/// Not before somebody comes near one: a camera costs something even when it draws nothing.
fn hang(
    mut commands: Commands,
    (origin, switches, area): (Res<Origin>, Res<Switches>, Res<CurrentArea>),
    there: Query<(), With<Glass>>,
    player: Option<Single<(&Transform, Option<&Exposure>, Has<DepthPrepass>, Has<MotionVectorPrepass>, Option<&ScreenSpaceTransmission>), With<PlayerCamera>>>,
    (mut meshes, mut images, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<MirrorMaterial>>),
) {
    let Some(player) = player else { return };
    // Without a body of one's own the glass would show the room and nobody in it.
    if !there.is_empty() || area.id != AREA || !switches.on("mirrors") || !switches.on("own_body") || PANES.iter().all(|p| player.0.translation.distance(p.0 + off(&origin)) > WAKES) {
        return;
    }
    let seen = images.add(Image::new_target_texture(DOTS.x, DOTS.y, TextureFormat::Rgba16Float, None));
    let mut eye = commands.spawn((
        (InArea, Layer::Things),
        Eye(0.0),
        // High and dry, or half the picture is taken for sea.
        so_deep(-10.0),
        Camera3d::default(),
        Camera { order: -12, is_active: false, ..default() },
        RenderTarget::Image(seen.clone().into()),
        (Hdr, Tonemapping::None, Msaa::Off),
        player.1.copied().unwrap_or_default(),
        crate::player::light_grid(),
        RenderLayers::from_layers(&[0, super::lights::OTHERS]),
    ));
    // As the portals' eyes are made: `set_up` in see_through.rs says why.
    if player.2 {
        eye.insert(DepthPrepass);
    }
    if player.3 {
        eye.insert((MotionVectorPrepass, TemporalJitter::default()));
    }
    if let Some(behind) = player.4 {
        eye.insert(behind.clone());
    }
    if super::blocks::lists(&switches) {
        eye.insert(NoIndirectDrawing);
    }
    for (i, (_, size, _)) in PANES.iter().enumerate() {
        let paint = paints.add(MirrorMaterial { pane: size.extend(0.0).extend(0.0), seen: seen.clone() });
        commands.spawn(((InArea, Layer::Things), Glass(i), Mesh3d(meshes.add(Rectangle::from_size(*size))), MeshMaterial3d(paint), NotShadowCaster, Visibility::Hidden));
    }
}

fn look(
    time: Res<Time<Real>>,
    origin: Res<Origin>,
    player: Option<Single<(&Transform, &Projection), With<PlayerCamera>>>,
    mut glasses: Query<(&Glass, &mut Transform, &mut Visibility, &MeshMaterial3d<MirrorMaterial>), (Without<PlayerCamera>, Without<Eye>)>,
    eye: Option<Single<(&mut Eye, &mut Transform, &mut Projection, &mut Camera), Without<PlayerCamera>>>,
    mut paints: ResMut<Assets<MirrorMaterial>>,
) {
    let (Some(player), Some(eye)) = (player, eye) else { return };
    let (me, lens) = *player;
    let (mut eye, mut place, mut pane, mut draws) = eye.into_inner();
    let off = off(&origin);
    // Not while it hangs behind one's back.
    let one = before(me.translation, off).filter(|(i, far)| *far < 0.6 || me.forward().angle_between(PANES[*i].0 + off - me.translation) < 1.35);
    let warm = eye.0 > WARMS;
    draws.is_active = one.is_some() || !warm;
    if draws.is_active && eye.0 < WARMS * 2.0 {
        eye.0 += time.delta_secs().min(0.1);
    }
    if !warm && one.is_none() {
        // Whatever will be in the glass, above all oneself, once from close by.
        *place = Transform::from_translation(me.translation + me.forward() * 1.3).looking_at(me.translation, Vec3::Y);
        // Not a square: painted_depth.wesl takes that for a lamp.
        Pane { far: 0.3, low: Vec2::new(-0.2, -0.25), high: Vec2::new(0.2, 0.25), end: lens.far() }.put(&mut pane, &mut draws);
    }
    for (glass, mut at, mut shown, paint) in &mut glasses {
        let mine = one.filter(|(i, _)| *i == glass.0);
        shown.set_if_neq(if mine.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((i, far)) = mine else { continue };
        let (size, out) = (PANES[i].1, OUT * PANES[i].2);
        let mid = PANES[i].0 + off + out * OFF;
        at.set_if_neq(Transform::from_translation(mid).looking_to(-out, Vec3::Y));
        if let Some((stands, through)) = behind(mid, size, out, me.translation, lens.far()) {
            *place = stands;
            through.put(&mut pane, &mut draws);
        }
        let there = ((SEEN - far) / FADES).min((eye.0 - WARMS) / FADES).clamp(0.0, 1.0);
        if paints.get(&paint.0).is_some_and(|p| p.pane.z != there)
            && let Some(mut paint) = paints.get_mut(&paint.0)
        {
            paint.pane.z = there;
        }
    }
}

/// The engine leaves out what the whole lens does not see; here what the pane does not show.
fn narrow(mut eyes: Query<(&mut Frustum, &GlobalTransform, &Projection, &Camera), With<Eye>>) {
    for (mut sees, at, lens, eye) in &mut eyes {
        if let Some(piece) = eye.sub_camera_view.as_ref().filter(|_| eye.is_active) {
            let clip = lens.get_clip_from_view_for_sub(piece) * at.affine().inverse();
            *sees = Frustum(ViewFrustum::from_clip_from_world_custom_far(&clip, &at.translation(), &at.back(), lens.far()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(pane: &Pane) -> Mat4 {
        let (lens, piece) = pane.lens();
        lens.get_clip_from_view_for_sub(&piece)
    }

    /// Where on the picture of the eye behind it a place comes to lie: -1 to 1, right and up.
    fn lies(p: Vec3, eye: Vec3) -> Vec2 {
        let (mid, size, _) = PANES[0];
        let (at, pane) = behind(mid, size, OUT, eye, 100.0).unwrap();
        let c = clip(&pane) * (at.rotation.inverse() * (p - at.translation)).extend(1.0);
        c.xy() / c.w
    }

    #[test]
    fn the_picture_is_the_pane_from_edge_to_edge() {
        let (mid, size, _) = PANES[0];
        // As the eye behind it sees it, its right is the left of whoever stands in the room.
        let right = OUT.cross(Vec3::Y);
        for eye in [mid + OUT * 0.8, mid + OUT * 1.5 + right * 0.7 + Vec3::Y * 0.3] {
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (0.0, 0.0)] {
                let at = lies(mid + right * x * size.x / 2.0 + Vec3::Y * y * size.y / 2.0, eye);
                assert!(at.distance(Vec2::new(x, y)) < 1e-3, "{at} for {x} {y}");
            }
        }
    }

    #[test]
    fn one_sees_ones_own_eye_straight_ahead() {
        let mid = PANES[0].0;
        let eye = mid + OUT * 0.8 + Vec3::Y * 0.05;
        // The way from the eye to its image meets the glass at the same height: 5 cm over the middle.
        assert!((lies(eye, eye) - Vec2::new(0.0, 0.05 / 0.23)).length() < 1e-3);
    }

    #[test]
    fn nothing_between_the_wall_and_the_eye_behind_it_is_drawn() {
        let (mid, size, _) = PANES[0];
        let (at, pane) = behind(mid, size, OUT, mid + OUT, 100.0).unwrap();
        let deep = |p: Vec3| {
            let c = clip(&pane) * (at.rotation.inverse() * (p - at.translation)).extend(1.0);
            c.z / c.w
        };
        assert!(deep(mid - OUT * 0.05) > 1.0, "the wall");
        assert!((0.0..1.0).contains(&deep(mid + OUT * 0.05)), "the room");
        assert!(behind(mid, size, OUT, mid - OUT, 100.0).is_none());
    }

    #[test]
    fn from_the_visitors_room_only_the_glass_there_is_seen() {
        assert_eq!(before(PANES[1].0 - OUT, Vec3::ZERO).map(|b| b.0), Some(1));
        assert_eq!(before(PANES[0].0 + OUT, Vec3::ZERO).map(|b| b.0), Some(0));
        assert_eq!(before(PANES[1].0 + OUT, Vec3::ZERO), None, "through the wall from outside");
    }
}
