//! What is seen in a portal (note 56): the world drawn once more, from behind the other one. An eye stands there as the
//! player's stands here, and everything between it and that portal's wall is cut away. The arithmetic is in `portal.rs`.
//! Dear: whatever is in view there is drawn a second time. So an eye only draws while its portal is seen.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, ScreenSpaceTransmission};
use bevy::prelude::*;
use bevy::render::view::NoIndirectDrawing;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use super::portal::{HALF, Portal, Way};
use super::water::{Sea, so_deep};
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
        app.add_plugins(MaterialPlugin::<PortalMaterial>::default())
            .init_resource::<Portals>()
            .add_systems(OnEnter(AppState::Building), |mut open: ResMut<Portals>| *open = default())
            // Before the body takes its next step: `through.rs` asks where they are.
            .add_systems(PreUpdate, move_along)
            .add_systems(Update, set_up.run_if(resource_exists::<CurrentArea>))
            .add_systems(PostUpdate, (look.after(CameraSystems).before(TransformSystems::Propagate), wet_eyes.run_if(resource_exists::<CurrentArea>)));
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
    player: Option<Single<(&Projection, Option<&Exposure>, Has<DepthPrepass>, Option<&ScreenSpaceTransmission>), With<PlayerCamera>>>,
    (mut meshes, mut images, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<PortalMaterial>>),
) {
    let Some(player) = player else { return };
    if !there.is_empty() || open.0.iter().all(Option::is_none) || !switches.on("portals") {
        return;
    }
    let (lens, light, depth, behind) = *player;
    // A little larger than the opening: the glow goes past the rim.
    let lists = super::blocks::lists(&switches);
    let sheet = meshes.add(Rectangle::from_size(HALF * 2.0 * 1.25));
    for i in 0..2 {
        let seen = images.add(picture(UVec2::new(960, 540)));
        let mut eye = commands.spawn((
            InArea,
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
        if let Some(behind) = behind {
            eye.insert(behind.clone());
        }
        if lists {
            eye.insert(NoIndirectDrawing);
        }
        let rim = COLOURS[i].extend(0.0);
        commands.spawn((InArea, Opening(i), Mesh3d(sheet.clone()), MeshMaterial3d(paints.add(PortalMaterial { rim, seen })), NotShadowCaster, Visibility::Hidden));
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
        }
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
    let back = eye.rotation.inverse();
    // Towards what is to be seen.
    let mut n = back * to.out();
    // Seen dead straight the engine takes its own near side instead of this one: never quite straight, then.
    if n.xy().length_squared() < 1e-6 {
        n = (n + Vec3::X * 1e-3).normalize();
    }
    // Before its own sheet as well, or that is all one sees.
    let p = back * (to.at + to.out() * (OFF + 0.03) - eye.translation);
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
    use bevy::camera::CameraProjection;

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
