//! Where somebody sits for the character page and for the portrait on the card: a small dark room far under
//! the world with lamps of its own, on a layer nobody else sees. It is only there while somebody is looked at.
//!
//! The heads are `assets/things/people/*.glb`, as blender/people made them. They were painted in one colour of
//! skin each; another is that picture times the one over the other. Cap, scarf and long hair are Mara's.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use super::curtain::Waiting;
use super::someone::{HAIRS, SKINS, Someone, linear};

/// Under everything, where no lamp of the world reaches.
const ROOM: Vec3 = Vec3::new(0.0, -600.0, 0.0);
const LAYER: RenderLayers = RenderLayers::layer(13);
/// Dots of the large picture, and of the one on the card.
pub const LARGE: UVec2 = UVec2::new(1000, 1160);
const SMALL: UVec2 = UVec2::splat(192);
/// The dark behind them: `INSIDE` in card.wesl.
const DARK: Color = Color::linear_rgb(0.0085, 0.0068, 0.0105);
/// So long the camera looks for the card once all is loaded and the graphics card is ready.
const SITTING: f32 = 3.0;

/// What is to be drawn. The page sets it, and the card's portrait is asked for with `portrait`.
#[derive(Resource)]
pub struct Studio {
    pub large: Handle<Image>,
    pub small: Handle<Image>,
    /// Whoever sits there, while the page is open.
    pub sits: Option<Someone>,
    /// Radians they are turned from facing us.
    pub turn: f32,
    portrait: Option<Someone>,
    /// Whether the small picture shows anybody yet.
    pub taken: bool,
}

impl Studio {
    pub fn portrait(&mut self, who: &Someone) {
        self.portrait = Some(who.clone());
    }
}

/// What dyes a piece.
#[derive(Clone, Copy, PartialEq)]
enum Dye {
    Skin,
    Hair,
    None,
}

/// A piece of a file: the number of its shape and of its paint, how it is dyed, and its name there.
type Piece = (usize, usize, Dye, &'static str);

const HEAD: [Piece; 4] = [(0, 0, Dye::Skin, "Head"), (1, 1, Dye::None, "Eye_0"), (2, 1, Dye::None, "Eye_1"), (3, 2, Dye::None, "Lashes")];
/// What grows has a file each, by head and by `Someone::cut` or `beard`: a file is read whole, and all hair
/// together is four times the head. `blender/people/split.py` cuts them. Shaved or under the cap there is none.
const GROWN: [(&str, &str); 7] = [("crop", "Hair_Crop"), ("curls", "Hair_Curls"), ("long", "Hair_Long"), ("swept", "Hair_Swept"), ("tied", "Hair_Tied"), ("full", "Beard_Full"), ("short", "Beard_Short")];
const TOPS: [(&str, &[Piece]); 4] = [
    ("gansey", &[(0, 0, Dye::None, "Top_Gansey")]),
    ("oilskin", &[(1, 0, Dye::None, "Top_Oilskin")]),
    ("shirt", &[(2, 0, Dye::None, "Top_Shirt")]),
    ("waistcoat", &[(2, 0, Dye::None, "Top_Shirt"), (3, 0, Dye::None, "Top_Waistcoat")]),
];
/// Mara's, from her file.
const CAP: Piece = (0, 0, Dye::None, "");
/// What all hair was painted in: linear.
const HAIR: Vec3 = Vec3::new(0.115, 0.07, 0.045);

/// The room and all in it.
#[derive(Component)]
struct Room;
#[derive(Component)]
struct Eye;
#[derive(Component)]
struct Sitter;
/// Waits for its own paint, which is then dyed.
#[derive(Component)]
struct Undyed(Handle<StandardMaterial>, Vec3);

/// Both rooms in which somebody is drawn, this one and that of `figure.rs`: they sleep while nobody is in them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sitting;

fn somebody_sits(studio: Option<Res<Studio>>, figure: Option<Res<super::figure::Figure>>, mut awake: Local<crate::state::Awake>) -> bool {
    awake.while_(studio.is_some_and(|s| s.sits.is_some() || s.portrait.is_some()) || figure.is_some_and(|f| f.wanted()))
}

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (sit, dye, turn).chain().in_set(Sitting)).configure_sets(Update, Sitting.after(super::Pages).run_if(somebody_sits));
    }
}

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut picture = |size: UVec2| images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None));
    commands.insert_resource(Studio { large: picture(LARGE), small: picture(SMALL), sits: None, turn: 0.0, portrait: None, taken: false });
}

/// Every piece of somebody: its file and its place there, and what its paint is taken times.
fn pieces(who: &Someone) -> Vec<(String, Piece, Vec3)> {
    let head = who.head();
    let skin = linear(SKINS[who.skin]) / Vec3::from(head.tone);
    let hair = linear(HAIRS[who.hair]) / HAIR;
    let own = format!("page/{}", head.id);
    let mut all: Vec<_> = HEAD.iter().map(|p| (own.clone(), *p)).collect();
    // This older page has no stubble of its own.
    let beard = if who.beard == "stubble" { "short" } else { who.beard.as_str() };
    all.extend(GROWN.iter().filter(|(id, _)| *id == who.cut || *id == beard).map(|(id, name)| (format!("{own}-{id}"), (0, 0, Dye::Hair, *name))));
    all.extend(TOPS.iter().filter(|(id, _)| *id == who.top).flat_map(|(_, p)| p.iter()).map(|p| ("page/tops".into(), *p)));
    if who.cut == "cap" {
        all.push(("mara".into(), CAP));
    }
    all.into_iter()
        .map(|(file, p)| (file, p, match p.2 {
            Dye::Skin => skin,
            Dye::Hair => hair,
            Dye::None => Vec3::ONE,
        }))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn sit(
    mut commands: Commands,
    assets: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut studio: ResMut<Studio>,
    rooms: Query<Entity, With<Room>>,
    sitters: Query<Entity, With<Sitter>>,
    (waiting, programs): (Query<(), With<Undyed>>, Option<Res<Waiting>>),
    mut shown: Local<Option<(Someone, bool)>>,
    mut since: Local<f32>,
) {
    let large = studio.sits.is_some();
    let Some(who) = studio.sits.clone().or_else(|| studio.portrait.clone()) else {
        if shown.take().is_some() {
            rooms.iter().for_each(|e| commands.entity(e).despawn());
        }
        return;
    };
    // A name changes nobody's face.
    let who = Someone { name: String::new(), made: true, ..who };
    let same = |a: &Option<(Someone, bool)>, large| a.as_ref().is_some_and(|(_, was)| *was == large);
    if !same(&shown, large) {
        rooms.iter().for_each(|e| commands.entity(e).despawn());
        furnish(&mut commands, if large { studio.large.clone() } else { studio.small.clone() }, large);
    }
    if *shown != Some((who.clone(), large)) {
        sitters.iter().for_each(|e| commands.entity(e).despawn());
        let sitter = commands.spawn((Room, Sitter, Transform::from_translation(ROOM), Visibility::default())).id();
        for (file, (shape, paint, _, _), times) in pieces(&who) {
            let file = format!("things/people/{file}.glb");
            commands.spawn((
                ChildOf(sitter),
                LAYER,
                NotShadowCaster,
                Mesh3d(assets.load(GltfAssetLabel::Primitive { mesh: shape, primitive: 0 }.from_asset(file.clone()))),
                Undyed(assets.load(format!("{file}#Material{paint}/std")), times),
                Transform::default(),
            ));
        }
        *shown = Some((who, large));
        *since = time.elapsed_secs();
        return;
    }
    // Taken too early it would be an empty room, and stay so: right after a start the card is still busy.
    if !waiting.is_empty() || programs.is_some_and(|p| !p.over()) {
        *since = time.elapsed_secs();
    }
    if !large && time.elapsed_secs() - *since > SITTING {
        (studio.portrait, studio.taken) = (None, true);
    }
}

/// Camera and lamps: a warm one from the upper left, as on the drawn figure, a cool one from the other side,
/// and one behind that draws the outline of cap and shoulders.
fn furnish(commands: &mut Commands, picture: Handle<Image>, large: bool) {
    // The face looks to -Z. The large picture shows head and shoulders, the small one the face.
    let (from, at, fov) = if large { (Vec3::new(0.0, 1.52, -1.25), Vec3::new(0.0, 1.475, 0.0), 27.0_f32) } else { (Vec3::new(0.0, 1.60, -1.25), Vec3::new(0.0, 1.590, 0.0), 15.5) };
    commands.spawn((
        Room,
        Eye,
        LAYER,
        Camera3d::default(),
        Camera { order: -2, clear_color: ClearColorConfig::Custom(DARK), ..default() },
        RenderTarget::Image(picture.into()),
        Projection::Perspective(PerspectiveProjection { fov: fov.to_radians(), near: 0.1, far: 6.0, ..default() }),
        Tonemapping::AcesFitted,
        Msaa::Sample4,
        Transform::from_translation(ROOM + from).looking_at(ROOM + at, Vec3::Y),
    ));
    for (at, color, much, size) in [
        (Vec3::new(0.75, 2.05, -1.0), [1.0, 0.80, 0.60], 60_000.0, 0.10),
        (Vec3::new(-1.0, 1.55, -0.9), [0.55, 0.70, 1.0], 20_000.0, 0.20),
        (Vec3::new(-0.55, 2.0, 0.85), [1.0, 0.62, 0.30], 30_000.0, 0.05),
        (Vec3::new(0.70, 1.8, 0.80), [1.0, 0.66, 0.36], 16_000.0, 0.05),
    ] {
        commands.spawn((Room, LAYER, PointLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: much, range: 6.0, radius: size, shadow_maps_enabled: false, ..default() }, Transform::from_translation(ROOM + at)));
    }
}

fn dye(mut commands: Commands, undyed: Query<(Entity, &Undyed)>, assets: Res<AssetServer>, mut paints: ResMut<Assets<StandardMaterial>>) {
    for (piece, Undyed(paint, times)) in &undyed {
        if !assets.is_loaded_with_dependencies(paint) {
            continue;
        }
        let Some(mut own) = paints.get(paint).cloned() else { continue };
        let was = own.base_color.to_linear().to_vec3() * *times;
        own.base_color = Color::linear_rgb(was.x, was.y, was.z);
        let own = paints.add(own);
        commands.entity(piece).insert(MeshMaterial3d(own)).remove::<Undyed>();
    }
}

fn turn(studio: Res<Studio>, mut sitters: Query<&mut Transform, With<Sitter>>) {
    // The card shows them a little from the side, always the same.
    let to = if studio.sits.is_some() { studio.turn } else { 0.30 };
    for mut at in &mut sitters {
        at.set_if_neq(Transform::from_translation(ROOM).with_rotation(Quat::from_rotation_y(to)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::someone::{HEADS, OLDER};
    use super::*;

    /// The numbers here and the files are made by two programs: the names tell whether they still agree.
    #[test]
    fn every_piece_is_in_its_file() {
        use super::super::someone::{BEARDS, CUTS, TOPS};
        let styles = (0..7).map(|i| (CUTS[i].id, BEARDS[i % 3].id, TOPS[i % 4].id));
        for (head, (cut, beard, top)) in HEADS[..OLDER].iter().flat_map(|h| styles.clone().map(move |s| (h, s))) {
            let who = Someone { head: head.id.into(), cut: cut.into(), beard: beard.into(), top: top.into(), ..default() };
            let all = pieces(&who);
            let grown = usize::from(cut != "shaved") + usize::from(beard != "none");
            assert_eq!(all.len(), HEAD.len() + grown + if top == "waistcoat" { 2 } else { 1 }, "{cut} {beard} {top}");
            for (file, (shape, paint, dye, called), times) in all {
                let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/people/{file}.glb"))).unwrap();
                let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
                let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
                assert_eq!(said["meshes"][shape]["primitives"][0]["material"], paint, "{file} {shape}");
                assert!(called.is_empty() || said["nodes"].as_array().unwrap().iter().any(|n| n["name"] == called && n["mesh"] == shape), "{file} {called}");
                let name = said["materials"][paint]["name"].as_str().unwrap();
                assert_eq!(name.starts_with("PaintSkin"), dye == Dye::Skin, "{file} {name}");
                assert!(times.is_finite() && times.min_element() > 0.0);
            }
        }
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(setup).initialize(&mut world);
        _ = IntoSystem::into_system(sit).initialize(&mut world);
        _ = IntoSystem::into_system(dye).initialize(&mut world);
        _ = IntoSystem::into_system(turn).initialize(&mut world);
    }
}
