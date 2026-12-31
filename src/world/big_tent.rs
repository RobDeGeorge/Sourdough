//! The tent that is larger within than without (note 132). A little way inside its opening the tent ends, and a hall begins that
//! lies straight below it in the ground: whoever creeps past that line is let down by so many metres, turned by nothing, slowed
//! by nothing, and on the way out lifted again. In the opening hangs a sheet with the picture of an eye that stands as much lower as
//! the hall does; seen from within, one with the picture from above. Both are as sharp as the world, so no line shows.
//! Switch `big_tent`. Nothing of it is drawn while neither opening is in view.

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::camera::{CameraProjection, CameraUpdateSystems, Exposure, Hdr, RenderTarget, SubCameraView, Viewport};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, SimulationLightSystems};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, ScreenSpaceTransmission};
use bevy::prelude::*;
use bevy::render::camera::TemporalJitter;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureFormat};
use bevy::render::view::NoIndirectDrawing;
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use super::cellar::Bounce;
use super::layers::Layer;
use super::loose::Loose;
use super::origin::{Origin, Shifted};
use super::painted::{Painted, dressed};
use super::portal::Portal;
use super::see_through::{cut_by, piece};
use crate::area::{CurrentArea, InArea};
use crate::player::{CameraSystems, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// The tent's end and the hall's beginning, from the middle of the tent towards its opening.
pub(super) const DOOR: f32 = 1.18;
/// Half as wide as the cloth is at the ground, and how high: `Tent_Shell` in blender/camp.py.
const WIDE: f32 = 1.2;
const HIGH: f32 = 1.85;
/// The hall: half its width, how far it goes back from the opening, its walls and its ridge.
const HALF: f32 = 5.0;
const BACK: f32 = 9.0;
const EAVES: f32 = 2.2;
const RIDGE: f32 = 3.4;
/// So much earth stays above its roof. Behind the tent the land falls from 7.4 to 4 m, and no hall of 14 by 4.6 m found room there.
const EARTH: f32 = 0.45;
/// The sheet has sides so deep, or the eye would look past it in the moment it goes through.
const DEEP: f32 = 0.2;
/// Whoever stands right on the line is not to go up and down.
const SURE: f32 = 0.02;
/// Further off the opening is a few dots, and the tent dark within.
const SEEN: f32 = 40.0;

/// Where the tent stands, and how far below it the hall is.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Doorway(pub Option<(Vec3, f32)>);

/// Within the cloth, seen from the middle of the tent, and that much wider.
fn under_cloth(p: Vec3, spare: f32) -> bool {
    p.y > -0.6 && p.x.abs() < WIDE * (1.0 - p.y.max(0.0) / HIGH) + spare
}

impl Doorway {
    /// How far whoever is here is moved: down into the hall, up into the tent, or not at all.
    pub fn takes(&self, at: Vec3) -> Vec3 {
        let Some((tent, down)) = self.0 else { return Vec3::ZERO };
        let p = at - tent;
        if under_cloth(p, 0.1) && p.z > -1.4 && p.z < DOOR - SURE {
            return Vec3::NEG_Y * down;
        }
        let p = p + Vec3::Y * down;
        if under_cloth(p, 0.4) && p.z > DOOR + SURE && p.z < DOOR + 1.5 {
            return Vec3::Y * down;
        }
        Vec3::ZERO
    }

    /// Whether this is in the hall, or in its opening.
    pub fn holds(&self, at: Vec3) -> bool {
        self.0.is_some_and(|(tent, down)| {
            let p = at - tent + Vec3::Y * down;
            p.x.abs() < HALF + 0.3 && p.y > -1.0 && p.y < RIDGE + 0.3 && p.z < DOOR + 1.5 && p.z > DOOR - BACK - 0.3
        })
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct DoorMaterial {
    #[texture(0)]
    #[sampler(1)]
    seen: Handle<Image>,
}

impl Material for DoorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/doorway.wesl".into()
    }

    // After all that is solid, as the portals: then nothing is made ready for it beforehand.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The sheet in the tent, or the one in the hall.
#[derive(Component, Clone, Copy, PartialEq)]
enum Sheet {
    In,
    Out,
}

#[derive(Component)]
struct Eye;

/// All that is in the hall.
#[derive(Component)]
struct Hall;

pub struct BigTentPlugin;

impl Plugin for BigTentPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<DoorMaterial>::default())
            .init_resource::<Doorway>()
            .add_systems(OnEnter(AppState::Loading), |mut door: ResMut<Doorway>, mut bounce: ResMut<Bounce>| {
                *door = default();
                bounce.1 = default();
            })
            // Before the body takes its next step.
            .add_systems(PreUpdate, move_along)
            .add_systems(FixedUpdate, things_go_through.run_if(in_state(AppState::Playing)))
            .add_systems(Update, set_up.run_if(resource_exists::<CurrentArea>))
            .add_systems(PostUpdate, (
                look.after(CameraSystems).before(TransformSystems::Propagate).before(CameraUpdateSystems),
                whole_lens.after(CameraUpdateSystems).before(VisibilitySystems::UpdateFrusta).before(SimulationLightSystems::UpdateDirectionalLightCascades),
            ));
    }
}

fn move_along(mut door: ResMut<Doorway>, mut shifts: MessageReader<Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO
        && let Some((tent, _)) = &mut door.0
    {
        *tent -= off;
    }
}

/// A flat piece with its corners in a row, seen from the side `out` looks to. Every corner is open to all light: `alpha` 1.
#[derive(Default)]
struct Cloth {
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    faces: Vec<u32>,
}

impl Cloth {
    fn piece(&mut self, corners: &[Vec3], out: Vec3) {
        let first = self.at.len() as u32;
        let turned = (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) < 0.0;
        let side = if out.x.abs() > 0.7 { Vec3::Z } else { Vec3::X };
        let along = out.cross(side).normalize_or(Vec3::Z);
        for p in corners {
            self.at.push(p.to_array());
            self.up.push(out.normalize_or(Vec3::Y).to_array());
            self.uv.push([p.dot(side), p.dot(along)]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.faces.extend(if turned { [first, first + k + 1, first + k] } else { [first, first + k, first + k + 1] });
        }
    }

    fn mesh(self) -> Mesh {
        let many = self.at.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; many])
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// The hall's end beside the opening, on one side; both together leave the cloth's triangle free.
fn beside(side: f32) -> [Vec3; 6] {
    let p = |x: f32, y: f32| Vec3::new(x * side, y, DOOR);
    [p(HALF, 0.0), p(WIDE, 0.0), p(0.0, HIGH), p(0.0, RIDGE), p(HALF, EAVES), p(HALF, EAVES * 0.5)]
}

/// The sheet: the opening's triangle, set back by `deep`, and the sides that lead to it.
fn sheet(deep: f32) -> Mesh {
    let mut cloth = Cloth::default();
    let [a, b, c] = [Vec3::new(-WIDE, 0.0, 0.0), Vec3::new(WIDE, 0.0, 0.0), Vec3::new(0.0, HIGH, 0.0)];
    let back = Vec3::Z * deep;
    let out = Vec3::Z * -deep.signum();
    cloth.piece(&[a + back, b + back, c + back], out);
    for (p, q) in [(a, b), (b, c), (c, a)] {
        cloth.piece(&[p, q, q + back, p + back], Vec3::Y);
    }
    cloth.mesh()
}

/// How far down the hall must lie so that the land covers it, and above the highest tide (half a metre). None until the land there is known, or where the sea is too near.
pub(super) fn depth(tent: Vec2, high: f32, sea: f32, ground: impl Fn(Vec2) -> Option<f32>) -> Option<Option<f32>> {
    let mut floor = high - EARTH - RIDGE;
    for i in -8..=8 {
        for z in 0..=16 {
            let x = i as f32 * 0.125 * (HALF + 0.3);
            let land = ground(tent + Vec2::new(x, DOOR - z as f32 * 0.0625 * (BACK + 0.3)))?;
            // Under its eaves it needs less than under its ridge.
            floor = floor.min(land - EARTH - RIDGE + (RIDGE - EAVES) * (x.abs() / HALF).min(1.0));
        }
    }
    Some((floor > sea + 0.6).then_some(high - floor))
}

/// The plain hall, on `inside`, whose place is the tent's, only lower; `tent` stands above it.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, painted: &mut Assets<Painted>, area: &CurrentArea, door: &mut Doorway, bounce: &mut Bounce, origin: &Origin, inside: Entity, tent: Vec3, down: f32) {
    door.0 = Some((tent, down));
    let land = origin.here(IVec2::ZERO);
    let floor = tent - Vec3::Y * down - Vec3::new(land.x, 0.0, land.y);
    bounce.1 = [
        Vec3::new(floor.x - HALF - 0.1, floor.y - 0.3, floor.z + DOOR - BACK - 0.1).extend(1.0),
        Vec3::new(floor.x + HALF + 0.1, floor.y + RIDGE + 0.1, floor.z + DOOR + 0.1).extend(0.0),
    ];
    let far = DOOR - BACK;
    let mut walls = Cloth::default();
    for side in [-1.0, 1.0] {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
        walls.piece(&[p(HALF, 0.0, DOOR), p(HALF, EAVES, DOOR), p(HALF, EAVES, far), p(HALF, 0.0, far)], Vec3::NEG_X * side);
        walls.piece(&[p(HALF, EAVES, DOOR), p(0.0, RIDGE, DOOR), p(0.0, RIDGE, far), p(HALF, EAVES, far)], Vec3::new(-side * (RIDGE - EAVES), -HALF, 0.0));
        walls.piece(&beside(side), Vec3::NEG_Z);
    }
    walls.piece(&[Vec3::new(-HALF, 0.0, far), Vec3::new(HALF, 0.0, far), Vec3::new(HALF, EAVES, far), Vec3::new(0.0, RIDGE, far), Vec3::new(-HALF, EAVES, far)], Vec3::Z);
    let mut ground = Cloth::default();
    ground.piece(&[Vec3::new(-HALF, 0.0, DOOR), Vec3::new(HALF, 0.0, DOOR), Vec3::new(HALF, 0.0, far), Vec3::new(-HALF, 0.0, far)], Vec3::Y);
    let mut paint = |name: &str, color: Color| painted.add(dressed(name, StandardMaterial { base_color: color, perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() }, area));
    let (canvas, boards) = (paint("Hall_Canvas", Color::srgb(0.62, 0.54, 0.40)), paint("Hall_Floor", Color::srgb(0.30, 0.22, 0.15)));
    commands.entity(inside).insert(Hall);
    for (mesh, paint) in [(walls, canvas), (ground, boards)] {
        commands.spawn((Mesh3d(meshes.add(mesh.mesh())), MeshMaterial3d(paint), Transform::default(), super::lights::FIRELIT.with(0), NotShadowCaster, ChildOf(inside)));
    }
    // What holds one: the floor goes on under the opening, where one still stands while one is lifted.
    let slab = |a: Vec3, b: Vec3| (Collider::cuboid((b - a).x, (b - a).y, (b - a).z), Transform::from_translation((a + b) * 0.5));
    let mut solid = vec![
        slab(Vec3::new(-HALF, -0.4, far), Vec3::new(HALF, 0.0, DOOR + 1.0)),
        slab(Vec3::new(-HALF - 0.3, 0.0, far), Vec3::new(-HALF, EAVES, DOOR)),
        slab(Vec3::new(HALF, 0.0, far), Vec3::new(HALF + 0.3, EAVES, DOOR)),
        // The flap that hangs shut, as in the tent: `Tent_Shell`.
        slab(Vec3::new(-1.25, 0.0, 1.38), Vec3::new(-0.42, 1.0, 1.43)),
    ];
    // The roof is solid along its slopes: flat over the ridge it would stick out of the ground above, unseen, where the land falls.
    let mut hull = |corners: &[Vec3], thick: Vec3| {
        let corners: Vec<_> = corners.iter().flat_map(|p| [*p, *p + thick]).map(|p| p.real()).collect();
        solid.extend(Collider::convex_hull(&corners).map(|c| (c, Transform::default())));
    };
    hull(&[Vec3::new(-HALF, 0.0, far), Vec3::new(HALF, 0.0, far), Vec3::new(HALF, EAVES, far), Vec3::new(0.0, RIDGE, far), Vec3::new(-HALF, EAVES, far)], Vec3::NEG_Z * 0.3);
    for side in [-1.0, 1.0] {
        hull(&beside(side), Vec3::Z * 0.1);
        let (low, top) = (Vec3::new(side * HALF, EAVES, far), Vec3::new(0.0, RIDGE, far));
        let along = Vec3::Z * BACK;
        hull(&[low, top, low + along, top + along], Vec3::Y * 0.2);
    }
    for (shape, at) in solid {
        commands.spawn((RigidBody::Static, shape, Name::new("Tent_Hall"), at, ChildOf(inside)));
    }
    info!("the tent's hall lies {down:.2} m below it, its floor {:.2} m up", floor.y);
}

/// The eye and the two sheets, once there is a hall.
fn set_up(
    mut commands: Commands,
    door: Res<Doorway>,
    switches: Res<Switches>,
    there: Query<(), With<Sheet>>,
    player: Option<Single<(&Projection, Option<&Exposure>, Has<DepthPrepass>, Has<MotionVectorPrepass>, Option<&ScreenSpaceTransmission>), With<PlayerCamera>>>,
    (mut meshes, mut images, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<DoorMaterial>>),
) {
    let (Some(player), Some((tent, down))) = (player, door.0) else { return };
    if !there.is_empty() {
        return;
    }
    let (lens, light, depth, motion, behind) = *player;
    let seen = images.add(picture(UVec2::new(1280, 720)));
    // As the portals' eyes are made: `set_up` in see_through.rs says why.
    let mut eye = commands.spawn((
        (InArea, Layer::Things),
        Eye,
        Camera3d::default(),
        Camera { order: -8, is_active: false, ..default() },
        RenderTarget::Image(seen.clone().into()),
        (Hdr, Tonemapping::None, Msaa::Off),
        light.copied().unwrap_or_default(),
        lens.clone(),
        crate::player::light_grid(),
        RenderLayers::from_layers(&[0, super::lights::OTHERS]),
    ));
    if depth {
        eye.insert(DepthPrepass);
    }
    if motion {
        eye.insert((MotionVectorPrepass, TemporalJitter::default()));
    }
    if let Some(behind) = behind {
        eye.insert(behind.clone());
    }
    if super::blocks::lists(&switches) {
        eye.insert(NoIndirectDrawing);
    }
    let paint = paints.add(DoorMaterial { seen });
    for (which, deep, at) in [(Sheet::In, -DEEP, tent), (Sheet::Out, DEEP, tent - Vec3::Y * down)] {
        commands.spawn(((InArea, Layer::Things), which, Mesh3d(meshes.add(sheet(deep))), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::from_translation(at + Vec3::Z * DOOR), Visibility::Hidden));
    }
}

fn picture(size: UVec2) -> Image {
    Image::new_target_texture(size.x.max(1), size.y.max(1), TextureFormat::Rgba16Float, None)
}

/// What is to be seen from here: which sheet, and where its eye stands.
fn sees(door: &Doorway, eye: Vec3) -> Option<(Sheet, Vec3)> {
    let (tent, down) = door.0?;
    if door.holds(eye) {
        return Some((Sheet::Out, Vec3::Y * down));
    }
    let p = eye - tent;
    (p.z > DOOR - DEEP && p.length() < SEEN).then_some((Sheet::In, Vec3::NEG_Y * down))
}

/// Every frame: the sheet that can be seen, the eye behind it, and whether the hall is there at all.
fn look(
    door: Res<Doorway>,
    player: Option<Single<(&Transform, &Projection, &Camera), With<PlayerCamera>>>,
    mut sheets: Query<(&Sheet, &mut Transform, &mut Visibility, &MeshMaterial3d<DoorMaterial>), (Without<PlayerCamera>, Without<Eye>, Without<Hall>)>,
    mut eyes: Query<(&mut Transform, &mut Projection, &mut Camera), (With<Eye>, Without<PlayerCamera>)>,
    mut halls: Query<&mut Visibility, (With<Hall>, Without<Sheet>)>,
    (mut images, mut paints): (ResMut<Assets<Image>>, ResMut<Assets<DoorMaterial>>),
) {
    let (Some(player), Ok((mut place, mut glass, mut draws)), Some((tent, down))) = (player, eyes.single_mut(), door.0) else { return };
    let (eye, lens, camera) = *player;
    let Projection::Perspective(lens) = lens else { return };
    let within = door.holds(eye.translation);
    let now = sees(&door, eye.translation);
    let mut drawn = false;
    for (which, mut at, mut shown, paint) in &mut sheets {
        let stands = tent + Vec3::Z * DOOR - if *which == Sheet::Out { Vec3::Y * down } else { Vec3::ZERO };
        at.set_if_neq(Transform::from_translation(stands));
        let off = now.filter(|n| n.0 == *which).map(|n| n.1);
        shown.set_if_neq(if off.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let (Some(off), Some(size)) = (off, camera.physical_target_size()) else { continue };
        let clip = lens.get_clip_from_view() * eye.to_matrix().inverse();
        let corners = [Vec3::new(-WIDE, 0.0, 0.0), Vec3::new(WIDE, 0.0, 0.0), Vec3::new(-WIDE, HIGH, 0.0), Vec3::new(WIDE, HIGH, 0.0)].map(|c| stands + c);
        // From close by, or from aside, the whole picture: the sides of the sheet show as well.
        let near = eye.translation.distance(stands + Vec3::Y * 0.9) < 2.5;
        let Some((corner, wide)) = (if near { Some((UVec2::ZERO, size)) } else { piece(&clip, corners, size) }) else { continue };
        if near && eye.forward().dot((stands + Vec3::Y * 0.9 - eye.translation).normalize_or_zero()) < -0.5 {
            continue;
        }
        if let Some(seen) = paints.get(&paint.0).map(|p| p.seen.clone())
            && images.get(&seen).is_some_and(|now| now.size() != size)
        {
            _ = images.insert(&seen, picture(size));
            // Or the sheet keeps the picture that is gone. Asking for the paint is not enough, it must be written to: the opening stayed black.
            if let Some(mut paint) = paints.get_mut(&paint.0) {
                paint.seen = seen;
            }
        }
        *place = Transform { translation: eye.translation + off, ..*eye };
        // The line itself, as that eye sees it: what is on this side of it is not drawn.
        let out = if *which == Sheet::In { Vec3::NEG_Z } else { Vec3::Z };
        let line = Portal::on(stands + off, out, Vec3::X);
        let past = (place.translation - line.at).dot(out) > -0.01;
        *glass = Projection::Perspective(if past { lens.clone() } else { PerspectiveProjection { near_clip_plane: cut_by(&line, &place, 0.0), ..lens.clone() } });
        draws.viewport = Some(Viewport { physical_position: corner, physical_size: wide, ..default() });
        draws.sub_camera_view = Some(SubCameraView { full_size: size, offset: corner.as_vec2(), size: wide });
        drawn = true;
    }
    if draws.is_active != drawn {
        draws.is_active = drawn;
    }
    for mut hall in &mut halls {
        hall.set_if_neq(if within || drawn { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// As in see_through.rs: the engine makes a lens as wide as the piece it draws, and the sun's shadows go by the lens.
fn whole_lens(player: Option<Single<&Projection, With<PlayerCamera>>>, mut eyes: Query<(&mut Projection, &Camera), (With<Eye>, Without<PlayerCamera>)>) {
    let Some(Projection::Perspective(own)) = player.map(|p| p.into_inner()) else { return };
    for (mut lens, camera) in &mut eyes {
        if camera.is_active && let Projection::Perspective(lens) = &mut *lens {
            lens.aspect_ratio = own.aspect_ratio;
        }
    }
}

/// Whatever is thrown or carried in goes through as well.
fn things_go_through(door: Res<Doorway>, mut things: Query<&mut Position, With<Loose>>) {
    if door.0.is_none() {
        return;
    }
    for mut at in &mut things {
        let by = door.takes(at.f32());
        if by != Vec3::ZERO {
            at.0 = (at.f32() + by).real();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_goes_in_and_out_over_the_same_line_and_not_to_and_fro() {
        let door = Doorway(Some((Vec3::new(10.0, 8.0, 20.0), 6.0)));
        let creeps = |z: f32| Vec3::new(10.1, 8.55, 20.0 + z);
        assert_eq!(door.takes(creeps(DOOR + 0.1)), Vec3::ZERO, "before the line");
        let by = door.takes(creeps(DOOR - 0.05));
        assert_eq!(by, Vec3::NEG_Y * 6.0);
        let there = creeps(DOOR - 0.05) + by;
        assert!(door.takes(there) == Vec3::ZERO && door.holds(there), "in the hall, and stays there");
        let out = creeps(DOOR + 0.05) - Vec3::Y * 6.0;
        assert_eq!(door.takes(out), Vec3::Y * 6.0);
        assert_eq!(door.takes(out + Vec3::Y * 6.0), Vec3::ZERO, "outside again, once");
        for p in [creeps(-1.6), creeps(0.0) + Vec3::X * 1.4, creeps(0.0) + Vec3::Y * 2.0] {
            assert_eq!(door.takes(p), Vec3::ZERO, "beside, behind and above the tent it is only a tent: {p}");
        }
        assert_eq!(Doorway::default().takes(creeps(0.0)), Vec3::ZERO);
    }

    #[test]
    fn the_hall_lies_wholly_in_the_ground_or_there_is_none() {
        assert_eq!(depth(Vec2::ZERO, 8.0, 0.0, |_| None), None, "the land has not come");
        let sloping = |p: Vec2| Some(8.0 + p.y * 0.05);
        let down = depth(Vec2::ZERO, 8.0, 0.0, sloping).unwrap().unwrap();
        assert!(8.0 - down + RIDGE + 0.2 < 8.0 - 0.05 * (BACK - DOOR), "{down}");
        // The camp's own land (31 December): every two metres back from the opening, at 6 and 3 m to either side and in the middle.
        const CAMP: [[f32; 5]; 6] = [
            [7.33, 7.40, 7.40, 7.41, 7.33],
            [7.00, 7.40, 7.40, 7.40, 6.86],
            [6.19, 7.27, 7.34, 7.23, 5.88],
            [5.43, 6.24, 6.54, 6.23, 4.89],
            [5.08, 5.15, 5.28, 5.10, 4.44],
            [4.72, 4.63, 4.57, 4.53, 4.12],
        ];
        let camp = |p: Vec2| {
            let (x, z) = (p.x / 3.0 + 2.0, (DOOR - p.y) / 2.0);
            let (i, k) = ((x as usize).min(3), (z as usize).min(4));
            let row = |k: usize| CAMP[k][i] + (CAMP[k][i + 1] - CAMP[k][i]) * (x - i as f32);
            Some(row(k) + (row(k + 1) - row(k)) * (z - k as f32))
        };
        let down = depth(Vec2::ZERO, 7.4, 0.0, camp).unwrap().unwrap();
        assert!((6.3..6.8).contains(&down), "{down}");
        assert_eq!(depth(Vec2::ZERO, 8.0, 4.0, sloping), Some(None), "the sea would come in");
    }

    #[test]
    fn the_end_of_the_hall_leaves_the_opening_free() {
        for side in [-1.0, 1.0] {
            let end = beside(side);
            // Convex, or its solid shape would lie across the opening.
            for k in 0..6 {
                let (a, b, c) = (end[k], end[(k + 1) % 6], end[(k + 2) % 6]);
                assert!((b - a).cross(c - b).z * side < 1e-4, "{side} {k}");
            }
        }
    }
}
