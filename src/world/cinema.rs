//! The cinema in the rock (note 145): where its door stands, and where the land is left out for it.
//! The room is `assets/things/cinema.glb` from blender/cinema.py; its corners know how much light they get of the lamps and
//! of each screen, so the pictures color the room for next to nothing (`cinema.wesl`). It is drawn only while its door is
//! open or somebody is in there. The lamps go down when somebody sits, or has been in there a while.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::collision;
use super::day::Now;
use super::doors::Door;
use super::layers::Layer;
use super::merge::Alone;
use super::origin::Origin;
use super::painted::Painted;
use super::seats::Seat;
use super::tiles::Land;
use super::yard;
use crate::area::{CurrentArea, InArea};
use crate::player::{MoveMode, PlayerCamera};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/cinema.glb";
/// What is shown, one after the other, from blender/cinema_pictures.py: all of it our own world.
const SHOWN: [&str; 12] = ["tower", "sunset", "skimmer", "dawn", "crystal", "house", "bow", "tent", "wolf", "gallery", "dock", "moon"];
/// Seconds that a picture stays, and that the next one takes to come.
const STAYS: f32 = 9.0;
const COMES: f32 = 1.6;
/// Seconds in the room until the lamps go down by themselves.
const WAITS: f32 = 6.0;
/// The lamp over the door by night: how much light, and how far it goes.
const NIGHT: (f32, f32) = (9_000.0, 8.0);
/// How strong lamps and screens light the room, and what is left of the lamps while something runs.
const LAMPS: Vec3 = Vec3::new(2.3, 1.55, 1.0);
const LEFT: f32 = 0.10;
const SCREENS: f32 = 15.0;
/// How bright a screen itself is.
const BRIGHT: f32 = 1.25;

/// The middle of the door's sill, on its floor, and which way one goes in, in the world's x and z.
/// The land rises there from 1.6 to 5 m within a metre and a half; as high as this, nothing of it is left standing before the door.
const DOOR: Vec3 = Vec3::new(-175.2, 1.65, -13.3);
const IN: Vec2 = Vec2::new(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
/// The land is left out so far before the sill and behind it, and so far to each side. The frame of rock covers the edge,
/// which goes in steps as wide as the ground's.
const CUT: [f32; 3] = [1.4, 1.0, 1.3];

/// Whether the land is left out here for the door.
pub(super) fn mouth(at: Vec2) -> bool {
    let to = at - DOOR.xz();
    (-CUT[0]..CUT[1]).contains(&to.dot(IN)) && to.dot(IN.perp()).abs() < CUT[2]
}

/// The passage and the hall in the model's own metres: x to the right, -z the way in.
const PASSAGE: (Vec3, Vec3) = (Vec3::new(-1.0, -0.5, -7.4), Vec3::new(1.0, 2.7, 0.35));
const HALL: (Vec3, Vec3) = (Vec3::new(-1.2, -1.0, -20.2), Vec3::new(15.2, 5.6, -6.9));

/// Whether that, in the model's own metres, is in the hall and not in the passage, which is bare rock.
pub(super) fn in_hall(at: Vec3) -> bool {
    within(HALL, at) && at.z < PASSAGE.0.z
}

fn within(room: (Vec3, Vec3), at: Vec3) -> bool {
    at.cmpge(room.0).all() && at.cmple(room.1).all()
}

fn stands(origin: Vec3) -> Transform {
    Transform::from_translation(DOOR + origin).looking_to(Vec3::new(IN.x, 0.0, IN.y), Vec3::Y)
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct Told {
    paint: Vec4,
    lamps: Vec4,
    big: Vec4,
    left: Vec4,
    right: Vec4,
    what: Vec4,
}

/// Its twin is assets/shaders/cinema.wesl.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Paint {
    #[uniform(0)]
    told: Told,
    #[texture(1)]
    #[sampler(2)]
    now: Option<Handle<Image>>,
    #[texture(3)]
    #[sampler(4)]
    next: Option<Handle<Image>>,
}

impl Material for Paint {
    fn fragment_shader() -> ShaderRef {
        "shaders/cinema.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.told.what.x == BEAM { AlphaMode::Premultiplied } else { AlphaMode::Opaque }
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// `what.x` in the shader.
const WALL: f32 = 0.0;
const SCREEN: f32 = 1.0;
const POSTER: f32 = 2.0;
const GLOWS: f32 = 3.0;
const BEAM: f32 = 4.0;

/// What a part of the model is; none for what is not painted here.
fn sort(name: &str) -> Option<Part> {
    Some(match name {
        "Cinema_Room" => Part::Wall,
        "Screen_Main" => Part::Screen(0),
        "Screen_Left" => Part::Screen(1),
        "Screen_Right" => Part::Screen(2),
        "Poster_Island" | "Poster_Skimmer" => Part::Poster,
        "Cinema_Window" => Part::Window,
        "Cinema_Bulbs" => Part::Bulbs,
        "Cinema_Step_Lights" => Part::Steps,
        "Cinema_Night_Bulb" => Part::Night,
        "Cinema_Beam" => Part::Beam,
        _ => return None,
    })
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Part {
    Wall,
    Screen(usize),
    Poster,
    Window,
    Bulbs,
    /// Small ones under the edges of the steps, that never go down.
    Steps,
    /// Over the door outside.
    Night,
    Beam,
}

impl Part {
    fn number(self) -> f32 {
        match self {
            Part::Wall => WALL,
            Part::Screen(_) => SCREEN,
            Part::Poster => POSTER,
            Part::Window | Part::Bulbs | Part::Steps | Part::Night => GLOWS,
            Part::Beam => BEAM,
        }
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// All that lies behind the door.
#[derive(Component)]
struct Room;
#[derive(Component)]
struct Leaf;

/// Who else may have the screens: `ui/desktop/crew.rs`. Somebody is in the hall and wants to see it; then it says what is to be seen on
/// the big one, the left and the right, and the color of each on the whole. Nothing, and the pictures run.
#[derive(Resource, Default)]
pub struct Billing {
    pub asked: bool,
    pub on: Option<[(Handle<Image>, Vec3); 3]>,
}

/// What runs on the screens. The big one shows picture `at`, the two others those a third and two thirds further on.
#[derive(Resource, Default)]
struct Show {
    pictures: Vec<Handle<Image>>,
    /// The color of each on the whole, once it is there.
    colors: Vec<Option<Vec3>>,
    at: usize,
    since: f32,
    /// How long somebody has been in there, and how far the lamps are down, 0 to 1.
    inside: f32,
    down: f32,
    /// Somebody has struck the projector: the pictures, and not who builds all this.
    pictures_only: bool,
}

impl Show {
    fn picture(&self, screen: usize, on: usize) -> usize {
        (self.at + on + screen * SHOWN.len() / 3) % SHOWN.len()
    }

    /// How far the next one has come.
    fn turning(&self) -> f32 {
        let t = ((self.since - STAYS) / COMES).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn color(&self, screen: usize) -> Vec3 {
        let of = |on| self.colors.get(self.picture(screen, on)).copied().flatten().unwrap_or(Vec3::ZERO);
        of(0).lerp(of(1), self.turning())
    }

    fn pass(&mut self, dt: f32, inside: bool, sits: bool) {
        self.inside = if inside { self.inside + dt } else { 0.0 };
        let runs = inside && (sits || self.inside > WAITS) && !self.colors.is_empty() && self.colors.iter().all(Option::is_some);
        let step = dt / 2.5;
        self.down = (self.down + if runs { step } else { -step }).clamp(0.0, 1.0);
        if self.down > 0.0 {
            self.since += dt;
        }
        if self.since > STAYS + COMES {
            (self.at, self.since) = ((self.at + 1) % SHOWN.len(), 0.0);
        }
    }
}

/// The color of a picture on the whole, as light: every 61st point of it is enough.
pub fn color_of(image: &Image) -> Option<Vec3> {
    let data = image.data.as_ref()?;
    let mut sum = Vec3::ZERO;
    let mut count = 0;
    for point in data.chunks_exact(4).step_by(61) {
        let c = Color::srgb_u8(point[0], point[1], point[2]).to_linear();
        sum += Vec3::new(c.red, c.green, c.blue);
        count += 1;
    }
    Some(sum / count.max(1) as f32)
}

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<Paint>::default())
            .init_resource::<Show>()
            .init_resource::<Billing>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| {
                commands.remove_resource::<Coming>();
                commands.insert_resource(Show::default());
                commands.insert_resource(Billing::default());
            })
            .add_systems(OnEnter(AppState::Building), |mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, switches: Res<Switches>| {
                if area.def.tiles && switches.on("cinema") {
                    commands.insert_resource(Coming(assets.load(MODEL)));
                }
            })
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>).and_then(resource_exists::<Land>)))
            .add_systems(Update, (strike, run.after(strike), night.run_if(resource_exists::<Now>)).in_set(crate::state::Playing));
    }
}

/// A screen has four corners and no picture places of its own: worked out from where they are, seen from its front.
fn picture_places(mesh: &Mesh) -> Option<Vec<[f32; 2]>> {
    let (Some(VertexAttributeValues::Float32x3(at)), Some(VertexAttributeValues::Float32x3(normals))) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL)) else { return None };
    let right = Vec3::Y.cross(Vec3::from(*normals.first()?)).normalize_or(Vec3::X);
    let places: Vec<Vec2> = at.iter().map(|p| Vec2::new(Vec3::from(*p).dot(right), -p[1])).collect();
    let (low, high) = places.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    Some(places.iter().map(|p| ((*p - low) / (high - low).max(Vec2::splat(1e-4))).to_array()).collect())
}

#[allow(clippy::too_many_arguments)]
fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (area, origin, land): (Res<CurrentArea>, Res<Origin>, Res<Land>),
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut meshes, mut painted, mut own): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, ResMut<Assets<Paint>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let off = origin.here(IVec2::ZERO);
    let place = stands(Vec3::new(off.x, 0.0, off.y));
    let whole = commands.spawn(((InArea, Layer::Buildings), Name::new("Cinema"), super::rain::Shelter(HALL.0, HALL.1.with_z(0.4)), Switch::new("cinema"), place, Visibility::default())).id();
    let room = commands.spawn((Name::new("Cinema_Behind_The_Door"), Room, Transform::default(), Visibility::Hidden, ChildOf(whole))).id();
    let (mut seats, mut parts) = (0, 0);
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        if name.starts_with("Sit_") {
            // From there one looks at the big screen.
            let at = Transform::from_translation(node.transform.translation).looking_to(Vec3::X, Vec3::Y);
            commands.spawn((Name::new(name.to_owned()), Seat { wide: 0.3, reach: 1.0 }, at, ChildOf(whole)));
            seats += 1;
            continue;
        }
        let Some(shape) = node.mesh.as_ref().and_then(|m| shapes.get(m)) else { continue };
        // The door turns by itself, so it hangs from nothing.
        let leaf = (name == "Cinema_Door").then(|| {
            let shut = place * node.transform;
            commands.spawn(((InArea, Layer::Buildings), Name::new("Cinema_Door"), Leaf, Switch::new("cinema"), Door::hung(shut.rotation, 95.0, Vec3::X * 1.22), shut, Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::new(0.61, 1.08, 0.0), Quat::IDENTITY, Collider::cuboid(1.22, 2.13, 0.07))]))).id()
        });
        for part in &shape.primitives {
            if name == "Cinema_Solid" {
                if let Some(shell) = meshes.get(&part.mesh).and_then(|mesh| collision::collider(None, mesh)) {
                    commands.spawn((Name::new("Cinema_Solid"), RigidBody::Static, shell, node.transform, ChildOf(whole)));
                }
                continue;
            }
            let Some(sort) = sort(name) else {
                let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                // The rock round the door is the cliff's own, so it wears what the land wears; its corners say what a piece of land says.
                let rock = gltf.named_materials.iter().any(|(kind, its)| &**kind == "Rock" && part.material.as_ref() == Some(its));
                let paint = if rock { &land.paint } else { paint };
                let mut piece = commands.spawn((Name::new(name.to_owned()), Alone, Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), VisibilityRange::abrupt(0.0, 140.0), ChildOf(leaf.unwrap_or(whole))));
                if leaf.is_none() {
                    piece.insert(node.transform);
                    if let Some(shell) = meshes.get(&part.mesh).and_then(|mesh| collision::collider(None, mesh)) {
                        piece.insert((RigidBody::Static, shell));
                    }
                }
                continue;
            };
            if matches!(sort, Part::Screen(_)) && let Some(uvs) = meshes.get(&part.mesh).and_then(picture_places) && let Some(mut mesh) = meshes.get_mut(&part.mesh) {
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            }
            let look = part.material.as_ref().and_then(|m| gltf.materials.iter().position(|its| its == m)).and_then(|i| assets.get_handle::<StandardMaterial>(format!("{MODEL}#Material{i}/std"))).and_then(|h| looks.get(&h));
            let color = look.map_or(Vec3::splat(0.4), |l| {
                let c = l.base_color.to_linear();
                Vec3::new(c.red, c.green, c.blue)
            });
            let color = if sort.number() == GLOWS { Vec3::new(1.0, 0.66, 0.34) } else { color };
            let told = Told { paint: color.extend(look.map_or(0.8, |l| l.perceptual_roughness)), lamps: LAMPS.extend(0.0), big: Vec4::ZERO, left: Vec4::ZERO, right: Vec4::ZERO, what: Vec4::new(sort.number(), 0.0, 0.0, 0.0) };
            let now = (sort == Part::Poster).then(|| assets.load(format!("cinema/{}.jpg", name.to_lowercase())));
            commands.spawn((Name::new(name.to_owned()), sort, NotShadowCaster, Mesh3d(part.mesh.clone()), MeshMaterial3d(own.add(Paint { told, now, next: None })), node.transform, ChildOf(if sort == Part::Night { whole } else { room })));
            if sort == Part::Night {
                // Just before the bulb, or the arm it hangs from would be in its way.
                let at = shape_middle(meshes.get(&part.mesh)) + Vec3::new(0.0, -0.05, 0.12);
                commands.spawn((Name::new("Cinema_Night_Light"), NightLight, PointLight { color: Color::linear_rgb(1.0, 0.62, 0.28), intensity: 0.0, range: NIGHT.1, radius: 0.06, shadow_maps_enabled: false, ..default() }, Transform::from_translation(node.transform * at), ChildOf(whole)));
            }
            parts += 1;
        }
    }
    info!("cinema: {parts} parts behind the door, {seats} seats");
}

fn shape_middle(mesh: Option<&Mesh>) -> Vec3 {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)) else { return Vec3::ZERO };
    at.iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / at.len().max(1) as f32
}

#[derive(Component)]
struct NightLight;

/// The lamp over the door burns when the fires out of doors do.
fn night(now: Res<Now>, mut lights: Query<&mut PointLight, With<NightLight>>, bulbs: Query<(&Part, &MeshMaterial3d<Paint>)>, mut paints: ResMut<Assets<Paint>>) {
    let lit = now.camp_fire().clamp(0.0, 1.0);
    for mut light in &mut lights {
        if (light.intensity - NIGHT.0 * lit).abs() > 20.0 || (lit == 0.0 && light.intensity > 0.0) {
            light.intensity = NIGHT.0 * lit;
        }
    }
    for (_, handle) in bulbs.iter().filter(|(part, _)| **part == Part::Night) {
        // By day it is only a pale glass.
        let bright = 0.25 + 3.2 * lit;
        if paints.get(handle).is_some_and(|p| (p.told.what.z - bright).abs() > 0.01) && let Some(mut paint) = paints.get_mut(handle) {
            paint.told.what.z = bright;
        }
    }
}

/// So near the window of the projector a blow counts, metres.
const STRUCK: f32 = 0.9;

/// The player's own blow or shot at the projector's window, and the other kind of show runs.
fn strike(mut blows: MessageReader<super::Blow>, windows: Query<(&Part, &GlobalTransform, &Mesh3d)>, meshes: Res<Assets<Mesh>>, switches: Res<Switches>, mut show: ResMut<Show>, time: Res<Time>, mut rests: Local<f32>) {
    *rests = (*rests - time.delta_secs()).max(0.0);
    for blow in blows.read().filter(|b| matches!(b.by, super::By::Sword | super::By::Hammer | super::By::Shot | super::By::Thrown)) {
        let near = || windows.iter().filter(|(part, ..)| **part == Part::Window).any(|(_, at, mesh)| at.transform_point(shape_middle(meshes.get(mesh))).distance(blow.at) < STRUCK);
        if *rests == 0.0 && switches.on("cinema_crew") && near() {
            // One swing may strike more than once.
            *rests = 0.5;
            show.pictures_only = !show.pictures_only;
            info!("cinema: the projector was struck, {}", if show.pictures_only { "the pictures run" } else { "who builds it runs" });
        }
    }
}

#[allow(clippy::type_complexity)]
fn run(
    time: Res<Time>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    (mut show, mut billing, switches): (ResMut<Show>, ResMut<Billing>, Res<Switches>),
    (eye, mode): (Single<&GlobalTransform, With<PlayerCamera>>, Single<&MoveMode>),
    door: Query<&Door, With<Leaf>>,
    mut room: Query<(&GlobalTransform, &mut Visibility), With<Room>>,
    parts: Query<(&Part, &MeshMaterial3d<Paint>)>,
    mut paints: ResMut<Assets<Paint>>,
) {
    let (Ok((at, mut seen)), Ok(door)) = (room.single_mut(), door.single()) else { return };
    let eye = at.affine().inverse().transform_point3(eye.translation());
    let hall = within(HALL, eye);
    let open = door.ajar() || hall || within(PASSAGE, eye);
    seen.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
    let asked = hall && !show.pictures_only && switches.on("cinema_crew");
    if billing.asked != asked {
        billing.asked = asked;
    }
    if !open {
        // Nobody there: the pictures need not be kept.
        if !show.pictures.is_empty() {
            *show = Show { at: show.at, pictures_only: show.pictures_only, ..default() };
        }
        return;
    }
    if show.pictures.is_empty() {
        show.pictures = SHOWN.iter().map(|name| assets.load(format!("cinema/{name}.jpg"))).collect();
        show.colors = vec![None; SHOWN.len()];
    }
    // One a frame: it is a big sum.
    if let Some(i) = show.colors.iter().position(Option::is_none)
        && let Some(color) = images.get(&show.pictures[i]).and_then(color_of)
    {
        show.colors[i] = Some(color);
    }
    show.pass(time.delta_secs(), hall, **mode == MoveMode::Sit);
    let lamps = LAMPS * (1.0 - (1.0 - LEFT) * show.down);
    let other = billing.on.as_ref().filter(|_| asked);
    let light = |screen: usize| (other.map_or_else(|| show.color(screen), |on| on[screen].1) * SCREENS * show.down).extend(0.0);
    for (part, handle) in parts.iter().filter(|(part, _)| **part != Part::Night) {
        let Some(was) = paints.get(handle) else { continue };
        let mut told = Told { lamps: lamps.extend(0.0), big: light(0), left: light(1), right: light(2), ..was.told };
        told.what.z = match part {
            Part::Screen(_) => BRIGHT * show.down,
            Part::Window => 0.5 + 1.8 * show.down,
            Part::Bulbs => 3.0 * lamps.x / LAMPS.x,
            Part::Steps => 0.8,
            Part::Beam => 0.0022 * show.down,
            _ => 1.0,
        };
        told.what.y = if matches!(part, Part::Screen(_)) && other.is_none() { show.turning() } else { 0.0 };
        told.what.w = if *part == Part::Beam && show.down > 0.0 { time.elapsed_secs_wrapped() } else { 0.0 };
        let shown = if let Part::Screen(k) = part { Some([0, 1].map(|on| other.map_or_else(|| show.pictures[show.picture(*k, on)].clone(), |o| o[*k].0.clone()))) } else { None };
        let same = shown.as_ref().is_none_or(|[now, next]| was.now.as_ref() == Some(now) && was.next.as_ref() == Some(next));
        // Looked at first: whatever is taken to be changed goes to the card again.
        if (told == was.told && same) || (show.colors.iter().any(Option::is_none) && shown.is_some()) {
            continue;
        }
        if let Some(mut paint) = paints.get_mut(handle) {
            paint.told = told;
            if let Some([now, next]) = shown {
                (paint.now, paint.next) = (Some(now), Some(next));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_goes_in_through_the_door_and_the_hall_lies_to_the_right() {
        let at = stands(Vec3::ZERO);
        let into = at * Vec3::new(0.0, 0.0, -3.0) - DOOR;
        assert!((into.xz().normalize() - IN).length() < 1e-3, "{into}");
        assert!(within(PASSAGE, Vec3::new(0.0, 1.6, -3.0)) && !within(HALL, Vec3::new(0.0, 1.6, -3.0)) && within(HALL, Vec3::new(5.0, 1.0, -13.0)));
        assert!(!within(PASSAGE, Vec3::new(0.0, 1.6, 1.5)), "before the door one is outside");
    }

    #[test]
    fn the_lamps_go_down_when_somebody_sits_and_up_when_they_leave() {
        let mut show = Show { colors: vec![Some(Vec3::ONE); SHOWN.len()], ..default() };
        (0..60).for_each(|_| show.pass(0.05, true, false));
        assert_eq!(show.down, 0.0, "one has just come in");
        (0..60).for_each(|_| show.pass(0.05, true, true));
        assert_eq!(show.down, 1.0);
        (0..1000).for_each(|_| show.pass(0.05, true, true));
        assert!(show.at > 0 && show.at < SHOWN.len());
        (0..60).for_each(|_| show.pass(0.05, false, false));
        assert_eq!(show.down, 0.0);
    }

    #[test]
    fn three_screens_show_three_pictures_and_all_are_there() {
        let show = Show { at: 7, ..default() };
        let on = [0, 1, 2].map(|k| show.picture(k, 0));
        assert!(on[0] != on[1] && on[1] != on[2] && on[0] != on[2]);
        for name in SHOWN.iter().copied().chain(["poster_island", "poster_skimmer"]) {
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cinema/{name}.jpg")).exists(), "{name}");
        }
    }

    #[test]
    fn a_picture_hangs_upright_and_not_mirrored() {
        // Looking along -z at a screen that looks along +z: right is +x.
        let mesh = Mesh::from(Rectangle::new(4.0, 2.0));
        let places = picture_places(&mesh).unwrap();
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        for (p, uv) in at.iter().zip(places) {
            assert_eq!(uv, [if p[0] > 0.0 { 1.0 } else { 0.0 }, if p[1] > 0.0 { 0.0 } else { 1.0 }]);
        }
    }

    #[test]
    fn the_mouth_lies_along_the_way_in_and_not_square_to_the_map() {
        let at = |along: f32, aside: f32| mouth(DOOR.xz() + IN * along + IN.perp() * aside);
        assert!(at(0.0, 0.0) && at(0.9, 1.2) && at(0.9, -1.2) && at(-1.2, 0.0));
        assert!(!at(1.1, 0.0) && !at(-1.5, 0.0) && !at(0.5, 1.4) && !at(0.5, -1.4));
    }
}
