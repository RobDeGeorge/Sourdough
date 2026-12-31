//! What is seen in a portal (note 56): the world drawn once more, from behind the other one. An eye stands there as the
//! player's stands here, and everything between it and that portal's wall is cut away. The arithmetic is in `portal.rs`.
//! Dear: whatever is in view there is drawn a second time. So an eye only draws while its portal is seen.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::primitives::Frustum;
use bevy::camera::visibility::VisibilitySystems;
use bevy::camera::{CameraProjection, CameraUpdateSystems, Exposure, Hdr, RenderTarget, SubCameraView, Viewport};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, SimulationLightSystems};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, ScreenSpaceTransmission};
use bevy::prelude::*;
use bevy::render::camera::TemporalJitter;
use bevy::render::view::NoIndirectDrawing;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::shape::ViewFrustum;
use bevy::transform::TransformSystems;

use super::portal::{HALF, Portal, Way};
use super::water::{Sea, so_deep};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::{CameraSystems, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// The two that are open: the blue one and the orange one.
#[derive(Resource, Default, Clone, Copy)]
pub struct Portals(pub [Option<Portal>; 2]);

/// So much of the picture's own sharpness, each way: what is seen in a portal may be a little softer.
const SHARP: f32 = 0.75;
/// Further away than this one sees only its glow.
const SEEN: f32 = 45.0;
/// Dots to spare round the piece of the picture that an opening covers: its rim breathes a little.
const SPARE: f32 = 4.0;
/// In front of the wall, or the two would fight for the same place.
const OFF: f32 = 0.012;
const COLOURS: [Vec3; 2] = [Vec3::new(0.10, 0.45, 1.0), Vec3::new(1.0, 0.42, 0.06)];

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct PortalMaterial {
    /// The colour of its rim; w: 1 while something is to be seen in it, 0 while it stands alone.
    #[uniform(0)]
    rim: Vec4,
    #[texture(1)]
    #[sampler(2)]
    seen: Handle<Image>,
}

impl Material for PortalMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/portal.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The opening of the first or the second.
#[derive(Component)]
struct Opening(usize);

/// The eye that sees what is to be seen in the first or the second.
#[derive(Component)]
struct Eye(usize);

pub struct SeeThroughPlugin;

impl Plugin for SeeThroughPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<PortalMaterial>::default())
            .init_resource::<Portals>()
            .add_systems(OnEnter(AppState::Building), |mut open: ResMut<Portals>| *open = default())
            // Before the body takes its next step: `through.rs` asks where they are.
            .add_systems(PreUpdate, move_along)
            .add_systems(Update, set_up.run_if(resource_exists::<CurrentArea>))
            .add_systems(PostUpdate, (
                look.after(CameraSystems).before(TransformSystems::Propagate).before(CameraUpdateSystems),
                wet_eyes.run_if(resource_exists::<CurrentArea>),
                whole_lens.after(CameraUpdateSystems).before(VisibilitySystems::UpdateFrusta).before(SimulationLightSystems::UpdateDirectionalLightCascades),
                only_what_is_seen.after(VisibilitySystems::UpdateFrusta).before(VisibilitySystems::CheckVisibility),
            ));
    }
}

/// The middle of the numbers has moved, and they stay where they are in the land.
fn move_along(mut open: ResMut<Portals>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        open.0.iter_mut().flatten().for_each(|one| one.at -= off);
    }
}

fn picture(size: UVec2) -> Image {
    Image::new_target_texture(size.x.max(1), size.y.max(1), TextureFormat::Rgba16Float, None)
}

/// Nothing of it is there until the first portal opens: a camera costs something even when it draws nothing.
fn set_up(
    mut commands: Commands,
    open: Res<Portals>,
    switches: Res<Switches>,
    there: Query<(), With<Opening>>,
    player: Option<Single<(&Projection, Option<&Exposure>, Has<DepthPrepass>, Has<MotionVectorPrepass>, Option<&ScreenSpaceTransmission>), With<PlayerCamera>>>,
    (mut meshes, mut images, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<PortalMaterial>>),
) {
    let Some(player) = player else { return };
    if !there.is_empty() || open.0.iter().all(Option::is_none) || !switches.on("portals") {
        return;
    }
    let (lens, light, depth, motion, behind) = *player;
    // A little larger than the opening: the glow goes past the rim.
    let lists = super::blocks::lists(&switches);
    let sheet = meshes.add(Rectangle::from_size(HALF * 2.0 * 1.25));
    for i in 0..2 {
        let seen = images.add(picture(UVec2::new(960, 540)));
        let mut eye = commands.spawn((
            (InArea, Layer::Things),
            Eye(i),
            Camera3d::default(),
            Camera { order: -10 + i as isize, is_active: false, ..default() },
            RenderTarget::Image(seen.clone().into()),
            // In the light as it is: the player's own camera does the rest, once.
            (Hdr, Tonemapping::None, Msaa::Off),
            light.copied().unwrap_or_default(),
            lens.clone(),
            crate::player::light_grid(),
            // Whoever sees themselves through it sees all of themselves.
            RenderLayers::from_layers(&[0, super::lights::OTHERS]),
        ));
        // All that the player's own eye has and that a program for the card goes by: whatever is drawn is made ready for
        // that. Without these two nearly every program was made a second time, and the game stood still for seconds.
        if depth {
            eye.insert(DepthPrepass);
        }
        // Smoothing over time: the player's eye smooths what is seen in here along with all else. This one never trembles.
        if motion {
            eye.insert((MotionVectorPrepass, TemporalJitter::default()));
        }
        if let Some(behind) = behind {
            eye.insert(behind.clone());
        }
        if lists {
            eye.insert(NoIndirectDrawing);
        }
        let rim = COLOURS[i].extend(0.0);
        commands.spawn(((InArea, Layer::Things), Opening(i), Mesh3d(sheet.clone()), MeshMaterial3d(paints.add(PortalMaterial { rim, seen })), NotShadowCaster, Visibility::Hidden));
    }
}

/// Every frame: the openings to their places, the eyes behind them.
fn look(
    open: Res<Portals>,
    player: Option<Single<(&Transform, &Projection, &Camera), With<PlayerCamera>>>,
    mut openings: Query<(&Opening, &mut Transform, &mut Visibility, &MeshMaterial3d<PortalMaterial>), (Without<PlayerCamera>, Without<Eye>)>,
    mut eyes: Query<(&Eye, &mut Transform, &mut Projection, &mut Camera), Without<PlayerCamera>>,
    (mut images, mut paints): (ResMut<Assets<Image>>, ResMut<Assets<PortalMaterial>>),
) {
    let Some(player) = player else { return };
    let (eye, lens, camera) = *player;
    let Projection::Perspective(lens) = lens else { return };
    for (opening, mut at, mut shown, paint) in &mut openings {
        let i = opening.0;
        shown.set_if_neq(if open.0[i].is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(portal) = open.0[i] {
            // The sheet looks along +Z, the portal out of its wall along -Z.
            let flat = Transform { translation: portal.at + portal.out() * OFF, rotation: portal.turn * Quat::from_rotation_y(std::f32::consts::PI), scale: Vec3::ONE };
            at.set_if_neq(flat);
        }
        let both = open.0[0].is_some() && open.0[1].is_some();
        let Some((_, mut place, mut glass, mut draws)) = eyes.iter_mut().find(|(e, ..)| e.0 == i) else { continue };
        let way = open.0[i].zip(open.0[1 - i]).map(|(from, to)| Way { from, to });
        let sees = way.filter(|w| in_view(&w.from, eye, lens));
        draws.is_active = sees.is_some();
        if let Some(paint_now) = paints.get(&paint.0) {
            let alight = if both { 1.0 } else { 0.0 };
            if paint_now.rim.w != alight
                && let Some(mut paint) = paints.get_mut(&paint.0)
            {
                paint.rim.w = alight;
            }
        }
        let Some(way) = sees else { continue };
        *place = way.eye(*eye);
        *glass = Projection::Perspective(PerspectiveProjection { near_clip_plane: cut(&way.to, &place), ..lens.clone() });
        if let (Some(size), Some(paint)) = (camera.physical_target_size(), paints.get(&paint.0)) {
            let want = (size.as_vec2() * SHARP).round().as_uvec2().max(UVec2::ONE);
            if images.get(&paint.seen).is_some_and(|now| now.size() != want) {
                _ = images.insert(&paint.seen.clone(), picture(want));
            }
            // Only the piece that the opening covers: the picture round it was drawn for nothing, and cost as much as the world itself.
            let clip = lens.get_clip_from_view() * eye.to_matrix().inverse();
            let Some((corner, wide)) = piece(&clip, corners(&at), want) else {
                draws.is_active = false;
                continue;
            };
            draws.viewport = Some(Viewport { physical_position: corner, physical_size: wide, ..default() });
            draws.sub_camera_view = Some(SubCameraView { full_size: want, offset: corner.as_vec2(), size: wide });
        }
    }
}

fn corners(opening: &Transform) -> [Vec3; 4] {
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| opening.transform_point(Vec3::new(x * HALF.x, y * HALF.y, 0.0) * 1.02))
}

/// The piece of a picture this large that an opening covers: its upper left corner and how large it is, in dots. All of it
/// if part of the opening is beside or behind the eye; nothing if it is outside.
pub(super) fn piece(clip_from_world: &Mat4, corners: [Vec3; 4], picture: UVec2) -> Option<(UVec2, UVec2)> {
    let full = picture.as_vec2();
    let (mut least, mut most) = (Vec2::MAX, Vec2::MIN);
    for corner in corners {
        let at = *clip_from_world * corner.extend(1.0);
        if at.w < 0.05 {
            return Some((UVec2::ZERO, picture));
        }
        let dot = (at.xy() / at.w * Vec2::new(0.5, -0.5) + 0.5) * full;
        (least, most) = (least.min(dot), most.max(dot));
    }
    whole_dots(least, most, picture)
}

/// From one corner to the other in whole dots, with some to spare, as far as the picture goes; nothing if that is outside.
pub(super) fn whole_dots(least: Vec2, most: Vec2, picture: UVec2) -> Option<(UVec2, UVec2)> {
    let full = picture.as_vec2();
    let least = (least - SPARE).floor().max(Vec2::ZERO);
    let most = (most + SPARE).ceil().min(full);
    if (most - least).min_element() < 1.0 {
        return None;
    }
    let (corner, mut wide) = (least.as_uvec2(), (most - least).as_uvec2());
    // By a square painted_depth.wesl knows a lamp.
    if wide.x == wide.y && wide.x > 1 {
        wide.x -= 1;
    }
    Some((corner, wide))
}

/// The engine makes a lens as wide as the piece it draws. The sun's shadows go by the lens and not by the piece, so it
/// gets back the width it has.
fn whole_lens(player: Option<Single<&Projection, With<PlayerCamera>>>, mut eyes: Query<(&mut Projection, &Camera), (With<Eye>, Without<PlayerCamera>)>) {
    let Some(Projection::Perspective(own)) = player.map(|p| p.into_inner()) else { return };
    for (mut lens, camera) in &mut eyes {
        if camera.is_active && let Projection::Perspective(lens) = &mut *lens {
            lens.aspect_ratio = own.aspect_ratio;
        }
    }
}

/// And what lies outside the piece need not go to the card at all.
fn only_what_is_seen(mut eyes: Query<(&mut Frustum, &GlobalTransform, &Projection, &Camera), With<Eye>>) {
    for (mut frustum, at, lens, camera) in &mut eyes {
        if !camera.is_active || camera.sub_camera_view.is_none() {
            continue;
        }
        let clip = camera.clip_from_view() * at.affine().inverse();
        *frustum = Frustum(ViewFrustum::from_clip_from_world_custom_far(&clip, &at.translation(), &at.back(), lens.far()));
    }
}

/// What an eye sees comes in through the portal it looks out of, so it is as deep under water as that one. Where the eye
/// itself stands, behind the wall, says nothing: that may be in the middle of a hill.
fn wet_eyes(mut commands: Commands, open: Res<Portals>, sea: Sea, eyes: Query<(Entity, &Eye)>) {
    for (entity, eye) in &eyes {
        if let Some(out) = open.0[1 - eye.0] {
            commands.entity(entity).insert(so_deep(wholly(sea.surface(out.at).map_or(-1.0, |level| level - out.at.y))));
        }
    }
}

/// Under water or not: the line where the water laps at the glass is only drawn for one's own eye, `eye_under` in air.wesl.
fn wholly(under: f32) -> f32 {
    if under > 0.0 { under.max(0.3) } else { under.min(-0.3) }
}

/// The wall of the portal one looks out of, as the eye behind it sees it: what is nearer is not drawn.
fn cut(to: &Portal, eye: &Transform) -> Vec4 {
    // Before its own sheet as well, or that is all one sees.
    cut_by(to, eye, OFF + 0.03)
}

/// The same, so many metres before that wall.
pub(super) fn cut_by(to: &Portal, eye: &Transform, before: f32) -> Vec4 {
    let back = eye.rotation.inverse();
    // Towards what is to be seen.
    let mut n = back * to.out();
    // Seen dead straight the engine takes its own near side instead of this one: never quite straight, then.
    if n.xy().length_squared() < 1e-6 {
        n = (n + Vec3::X * 1e-3).normalize();
    }
    let p = back * (to.at + to.out() * before - eye.translation);
    n.extend(-n.dot(p))
}

/// Whether anything of it can be in the picture: from the front, not too far, and within what one sees.
fn in_view(portal: &Portal, eye: &Transform, lens: &PerspectiveProjection) -> bool {
    let to = portal.at - eye.translation;
    let far = to.length();
    if portal.seen(eye.translation).z > 0.0 || far > SEEN {
        return false;
    }
    if far < HALF.y * 1.5 {
        return true;
    }
    // Half the way across the picture, corner to corner, and half the portal.
    let up = (lens.fov / 2.0).tan();
    let widest = (up * (1.0 + lens.aspect_ratio * lens.aspect_ratio).sqrt()).atan();
    eye.forward().angle_between(to) < widest + (HALF.y / far).asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_portals_stay_where_they_are_in_the_land() {
        let mut app = App::new();
        app.add_message::<crate::world::origin::Shifted>().add_systems(Update, move_along);
        app.insert_resource(Portals([Some(Portal::on(Vec3::new(500.0, 2.0, 30.0), Vec3::X, Vec3::X)), None]));
        app.world_mut().write_message(crate::world::origin::Shifted(Vec3::new(512.0, 0.0, 0.0)));
        app.update();
        app.update();
        let open = app.world().resource::<Portals>().0;
        assert_eq!(open[0].unwrap().at, Vec3::new(-12.0, 2.0, 30.0), "moved once, and not again");
        assert!(open[1].is_none());
    }

    #[test]
    fn the_wall_one_looks_out_of_is_cut_away_and_the_room_is_not() {
        let to = Portal::on(Vec3::new(8.0, 1.25, 3.0), Vec3::NEG_X, Vec3::X);
        let eye = Transform::from_xyz(10.0, 1.6, 3.4).looking_at(to.at, Vec3::Y);
        let plane = cut(&to, &eye);
        let side = |p: Vec3| plane.dot((eye.rotation.inverse() * (p - eye.translation)).extend(1.0));
        assert!(side(Vec3::new(6.0, 1.0, 3.0)) > 0.0, "the room is seen");
        assert!(side(to.at + to.out() * OFF) < 0.0, "nor its own sheet");
        assert!(side(Vec3::new(9.0, 1.0, 3.0)) < 0.0, "what is behind the wall is not");
        // As the engine wants it: the eye itself is on the far side.
        assert!(plane.w < 0.0, "{plane}");
        let lens = PerspectiveProjection { near_clip_plane: plane, aspect_ratio: 1.8, ..default() };
        let clip = |p: Vec3| lens.get_clip_from_view() * (eye.rotation.inverse() * (p - eye.translation)).extend(1.0);
        let (seen, hidden) = (clip(Vec3::new(5.0, 1.0, 3.0)), clip(Vec3::new(8.6, 1.3, 3.1)));
        assert!(seen.w > 0.0 && seen.z / seen.w < 1.0, "{seen}");
        assert!(hidden.z / hidden.w > 1.0, "nearer than near: {hidden}");
    }

    #[test]
    fn it_is_cut_also_when_one_looks_dead_straight_into_it() {
        let to = Portal::on(Vec3::new(0.0, 1.25, 0.0), Vec3::NEG_Z, Vec3::X);
        let lens = PerspectiveProjection { near_clip_plane: cut(&to, &Transform::from_xyz(0.0, 1.25, 3.0)), ..default() };
        let clip = lens.get_clip_from_view() * Vec4::new(0.1, 0.1, -2.0, 1.0);
        assert!(clip.z / clip.w > 1.0, "a metre before the wall: {clip}");
    }

    #[test]
    fn an_eye_draws_only_what_can_be_seen() {
        let portal = Portal::on(Vec3::new(0.0, 1.25, 0.0), Vec3::X, Vec3::X);
        let lens = PerspectiveProjection { fov: 1.2, aspect_ratio: 1.78, ..default() };
        let from = |x: f32, look: Vec3| in_view(&portal, &Transform::from_xyz(x, 1.6, 0.0).looking_to(look, Vec3::Y), &lens);
        assert!(from(5.0, Vec3::NEG_X));
        assert!(!from(5.0, Vec3::X), "behind one's back");
        assert!(!from(-5.0, Vec3::X), "from behind the wall");
        assert!(!from(80.0, Vec3::NEG_X), "too far");
        assert!(from(1.0, Vec3::X), "one stands in it");
    }
}

#[cfg(test)]
mod pieces {
    use super::*;

    #[test]
    fn only_the_opening_is_drawn_and_all_of_it() {
        let lens = PerspectiveProjection { fov: 1.0, aspect_ratio: 16.0 / 9.0, ..default() };
        let (picture, eye) = (UVec2::new(1440, 810), Transform::from_xyz(0.0, 1.6, 0.0));
        let clip = lens.get_clip_from_view() * eye.to_matrix().inverse();
        let ahead = |x: f32, z: f32| piece(&clip, corners(&Transform::from_xyz(x, 1.6, z)), picture);
        let (corner, wide) = ahead(0.0, -4.0).unwrap();
        // Right in the middle, and as high as the lens says.
        assert!(((corner * 2 + wide).as_ivec2() - picture.as_ivec2()).abs().max_element() <= 2, "{corner} {wide}");
        let high = HALF.y * 2.0 * 1.02 / (8.0 * 0.5f32.tan()) * 810.0;
        assert!((wide.y as f32 - high - 2.0 * SPARE).abs() < 3.0, "{wide} for {high}");
        assert!(wide.x * wide.y * 8 < picture.x * picture.y, "{wide}");
        assert_eq!(ahead(0.0, 0.0), Some((UVec2::ZERO, picture)), "one stands in it");
        assert_eq!(ahead(30.0, -4.0), None);
        let (corner, wide) = ahead(-4.0, -4.0).unwrap();
        assert!(corner.x == 0 && corner.x + wide.x < 400, "{corner} {wide}");
        for k in 0..200 {
            let (corner, wide) = ahead(k as f32 * 0.01, -2.0 - k as f32 * 0.05).unwrap();
            assert!(wide.x != wide.y && (corner + wide).cmple(picture).all(), "{corner} {wide}");
        }
    }
}

#[cfg(test)]
mod wet {
    use super::*;

    #[test]
    fn no_portal_looks_out_right_at_the_surface() {
        for under in [-6.0, -0.1, 0.0, 0.1, 4.0] {
            let told = so_deep(wholly(under)).0 * 10_000.0;
            assert!(told.abs() > 0.25, "{under} becomes {told}");
            assert_eq!(told > 0.0, under > 0.0);
        }
    }
}
