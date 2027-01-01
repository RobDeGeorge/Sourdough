//! Draws somebody made of the kit (`folk.rs`, `kit.rs`) from head to foot, for the character page and the portrait
//! on the card. As in `studio.rs`, a small room far under the world that is only there while somebody is looked at.
//!
//! Shapes are worked out beside the game, never in the way of a picture: while a slider is drawn the newest wish
//! wins and those between are left out.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfAssetLabel;
use bevy::image::ImageLoaderSettings;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};

use super::cloths::{Cloths, cloth_of, weave};
use super::curtain::{QUIET, Waiting};
use super::folk::{GROWN_ON, Person, anew, before, stranded};
use super::flesh::{Grows, InSocket, SkinOf, LIGHTS, NEAR};
use super::skin::{Layers, Painted, Wish, layers_of, paint, skin_tone, strands};
use super::kit::{Follows, Kit, KitFile, KitLoader, Part};
use super::someone::{HEADS, linear, Tone};
use super::studio::Studio;

const ROOM: Vec3 = Vec3::new(0.0, -620.0, 0.0);
const LAYER: RenderLayers = RenderLayers::layer(14);
/// Only the sun of that room sees this: what throws a shadow for something finer.
const SHADE: usize = 15;
/// Dots of the picture on the page.
pub const LARGE: UVec2 = UVec2::new(1000, 1400);
const FOV: f32 = 24.0;
/// How high the picture is at the head when one looks at the face, in metres: head and hair, and hardly any collar.
const CLOSE: f32 = 0.35;
/// The dark behind them by lamp light, `INSIDE` in card.wesl, and an overcast day.
const DARK: Color = Color::linear_rgb(0.0085, 0.0068, 0.0105);
const DAY: Color = Color::linear_rgb(0.17, 0.20, 0.235);
/// So long the camera looks for the card once everything is there.
const SITTING: f32 = 3.0;

#[derive(Resource)]
pub struct Figure {
    pub picture: Handle<Image>,
    /// Whoever stands there, while the page is open.
    pub sits: Option<Person>,
    /// Radians they are turned from facing us.
    pub turn: f32,
    /// From 0, all of them, to 1, the face.
    pub near: f32,
    pub day: bool,
    portrait: Option<Person>,
    /// Who is seen now, and how many milliseconds their shape took.
    pub shown: Option<(Person, f32)>,
    /// Whether somebody is seen there, as far as can be told at once; `ready` waits some pictures more to be sure.
    pub stands: bool,
    /// Whether all of them can be seen: the first time the card needs a while.
    pub ready: bool,
}

impl Figure {
    pub fn wanted(&self) -> bool {
        self.sits.is_some() || self.portrait.is_some()
    }

    pub fn portrait(&mut self, who: &Person) {
        self.portrait = Some(who.clone());
    }
}

/// What gives a piece its colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Dye {
    Skin,
    Eye,
    Hair,
    Hat(Vec3),
    Top(Vec3),
    Legs(Vec3),
    Feet(Vec3),
    /// Bare: as the face is.
    Hand,
    None,
}

/// A piece: its file, the number of its shape and its paint there, its name there, what it follows, its colour,
/// and how rough it is if the paint does not say.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Piece {
    pub(super) file: String,
    pub(super) shape: usize,
    pub(super) paint: usize,
    pub(super) called: &'static str,
    pub(super) follows: Follows,
    pub(super) dye: Dye,
    pub(super) rough: Option<f32>,
}

const WARDROBE: &str = "page/wardrobe";
/// What was dyed how when it was made (blender/people/legs/bottoms.py, lib/tops.py): linear.
const WOOL: Vec3 = Vec3::new(0.030, 0.052, 0.088);
const LINEN: Vec3 = Vec3::new(0.52, 0.46, 0.36);
const TWEED: Vec3 = Vec3::new(0.105, 0.078, 0.050);
const OIL: Vec3 = Vec3::new(0.46, 0.235, 0.030);
const WORK: Vec3 = Vec3::new(0.036, 0.050, 0.082);
const RUBBER: Vec3 = Vec3::new(0.020, 0.021, 0.022);
/// Bare hands round a handle: the page offers them to nobody, only pictures of people ask for them (`grip`).
pub(super) const CLOSED: &str = "closed_hands";

/// Hats (blender/people/kit/hats.py): which, its name in its file, what the file is called after the head, what it was made in, how rough.
const HATTED: [(&str, &str, &str, Vec3, f32); 5] = [
    ("beanie", "Hat_Beanie", "hat-beanie", Vec3::new(0.10, 0.11, 0.14), 0.95),
    ("flat_cap", "Hat_Flatcap", "hat-flatcap", Vec3::new(0.115, 0.095, 0.070), 0.95),
    ("felt_hat", "Hat_Felt", "hat-felt", Vec3::new(0.070, 0.050, 0.036), 0.90),
    ("straw_hat", "Hat_Straw", "hat-straw", Vec3::new(0.52, 0.38, 0.18), 0.90),
    ("souwester", "Hat_Souwester", "hat-souwester", Vec3::new(0.42, 0.24, 0.035), 0.42),
];
const LEATHER: Vec3 = Vec3::new(0.105, 0.046, 0.019);
/// What bare hands were painted in, to be anybody's.
const HAND: Vec3 = Vec3::splat(0.4);
/// What all hair was painted in.
pub const HAIR: Vec3 = Vec3::new(0.115, 0.07, 0.045);
/// Hair and beards whose hairs are painted: which, its name in its file, what the file is called after the head, the picture
/// of its hairs, and how much more of them there are than its points can say. Locks are ribbons (blender/people/kit/curls.py),
/// most other hair ones that lie on the skin (lying.py). Beards are painted into the skin alone (beardskin.py).
const PAINTED: [(&str, &str, &str, &str, f32); 5] = [
    ("loose", "Hair_Loose", "loose", "strands", 1.0),
    ("crop", "Hair_Crop", "lying-crop", "streaks", 1.7),
    ("pony", "Hair_Pony", "lying-pony", "streaks", 1.7),
    // From under a hat, at the nape (ponylow.py): `dressed` puts it on, the page offers it to nobody.
    ("ponylow", "Hair_Pony", "lying-ponylow", "streaks", 1.7),
    ("back", "Hair_Back", "lying-back", "streaks", 1.7),
];

/// The same for the heads made anew, made on `GROWN_ON`: their cuts and beards, by claude-5. What is not here they take from `PAINTED`.
const OWN_HAIR: [(&str, &str, &str, &str, f32); 8] = [
    ("crop", "Hair", "own-crop-strands", "own-strands", 1.0),
    ("bob", "Hair", "own-bob", "own-hairs", 1.0),
    ("pony", "Hair", "own-pony-strands", "own-strands", 1.0),
    // Under a hat: tied below the lowest brim, and flat on the head above it. The older one was made for wider hats and came out through these.
    ("ponylow", "Hair", "own-ponylow-strands", "own-strands", 1.0),
    ("swept", "Hair", "own-swept", "own-hairs", 1.0),
    ("curls", "Hair", "own-curls-strands", "own-strands", 1.0),
    ("short", "Beard", "own-beard-strands", "own-strands", 1.0),
    ("full", "Beard", "own-full-strands", "own-strands", 1.0),
];

/// Their locks are painted half as light as the dye, dark at the root: so much lighter are they drawn, or the hair would not be the colour chosen.
const OWN_LIGHT: f32 = 1.55;

/// Whether the hair on somebody's head was made on it: the scalp beneath is then as dark as its roots.
pub(super) fn own_cut(who: &Person) -> bool {
    anew(&who.from) && OWN_HAIR.iter().any(|p| p.0 == who.cut)
}

/// The painted hairs somebody has on their head, and whether they were made on it.
fn grows(who: &Person) -> impl Iterator<Item = (&'static (&'static str, &'static str, &'static str, &'static str, f32), bool)> {
    let new = anew(&who.from);
    let has = |id: &str| id == who.cut || id == who.beard;
    let own = OWN_HAIR.iter().filter(move |p| new && has(p.0)).map(|p| (p, true));
    own.chain(PAINTED.iter().filter(move |p| has(p.0) && !(new && OWN_HAIR.iter().any(|o| o.0 == p.0))).map(|p| (p, false))).collect::<Vec<_>>().into_iter()
}

/// The picture of its hairs, if a piece has one, and how much more of them.
pub(super) fn painted_hairs(file: &str) -> Option<(&'static str, f32)> {
    let is = |name: &str| file.strip_suffix(name).is_some_and(|own| own.ends_with('-'));
    let strips = || OWN_HAIR.iter().find(|p| p.2.strip_suffix(STRANDS).is_some_and(is)).map(|p| (if p.0 == "curls" { "own-curls" } else { "own-locks" }, p.4));
    let old = || OWN_HAIR.iter().find(|p| is(&as_before(p.2.into()))).map(|p| ("own-hairs", p.4));
    PAINTED.iter().chain(&OWN_HAIR).find(|p| is(p.2)).map(|p| (p.3, p.4)).or_else(strips).or_else(old)
}

/// The cut as it was before the strands, for whoever has its switch off: on the page and in the world. Curls were strips already, and
/// what is worn under a hat stays so: the older one does not fit under it.
fn as_before(file: String) -> String {
    match file.strip_suffix(STRANDS) {
        Some(cut) if cut.ends_with("curls") || cut.ends_with("ponylow") => cut.to_owned(),
        Some(cut) => format!("{cut}-before"),
        None => file,
    }
}

/// Single strands are for the page alone, which has four samples to a dot. In the world a dot is wider than ten hairs, and they
/// stood there like cords: there the same cut is strips with strands pictured on them, in a file without this ending.
const STRANDS: &str = "-strands";

/// What is worn in the world instead of `file`.
pub(super) fn in_the_world(file: String) -> String {
    file.strip_suffix(STRANDS).map(str::to_owned).unwrap_or(file)
}
const GROWN: [(&str, &str); 2] = [("curls", "Hair_Curls"), ("swept", "Hair_Swept")];

/// Hands that are there only at times, beside those of `pieces`: closed round a handle; and, for whoever goes bare-handed,
/// a left glove for when a gloved right hand holds something.
pub(super) fn more_hands(who: &Person) -> Vec<Piece> {
    let hand = |shape, paint, called, dye, rough| Piece { file: WARDROBE.into(), shape, paint, called, follows: Follows::Dress, dye, rough: Some(rough) };
    if who.hands.is == "leather_gloves" {
        return vec![hand(5, 2, "Glove_Grip_L", Dye::None, 0.80), hand(6, 2, "Glove_Grip_R", Dye::None, 0.80)];
    }
    vec![hand(16, 3, "Hand_Grip_L", Dye::Hand, 0.55), hand(17, 3, "Hand_Grip_R", Dye::Hand, 0.55), hand(7, 2, "Glove_Rest_L", Dye::None, 0.80)]
}

pub(super) fn pieces(who: &Person) -> Vec<Piece> {
    let own = format!("page/{}", who.from);
    let head = |shape, paint, called, follows, dye| Piece { file: own.clone(), shape, paint, called, follows, dye, rough: None };
    let skin = || Follows::Skin(who.from.clone());
    let mut all = vec![
        head(0, 0, "Head", skin(), Dye::Skin),
        head(1, 1, "Eye_0", Follows::Eye(who.from.clone(), 0), Dye::Eye),
        head(2, 1, "Eye_1", Follows::Eye(who.from.clone(), 1), Dye::Eye),
        head(3, 2, "Lashes", skin(), Dye::None),
    ];
    let hair = || Follows::Hair(who.from.clone());
    let own = format!("page/{}", before(&who.from));
    for ((id, called, file, ..), own_hair) in grows(who) {
        let single = |file: String| if stranded(id) { file } else { as_before(file) };
        let (file, follows) = if own_hair { (single(format!("page/{GROWN_ON}-{file}")), if *id == "ponylow" { Follows::Tucked(who.from.clone()) } else { Follows::Own(who.from.clone()) }) } else { (format!("{own}-{file}"), hair()) };
        all.push(Piece { file, shape: 0, paint: 0, called, follows, dye: Dye::Hair, rough: None });
    }
    for (id, called) in GROWN.iter().filter(|(id, _)| *id == who.cut && !own_cut(who)) {
        all.push(Piece { file: format!("{own}-{id}"), shape: 0, paint: 0, called, follows: hair(), dye: Dye::Hair, rough: None });
    }
    for (_, called, file, made, rough) in HATTED.iter().filter(|h| h.0 == who.hat.is) {
        // The older ones have room for hair beneath and stood off a new head all round (blender/people/kit/hatfit.py).
        let (file, follows) = if anew(&who.from) { (format!("page/{GROWN_ON}-{file}"), Follows::Hat(who.from.clone())) } else { (format!("{own}-{file}"), hair()) };
        all.push(Piece { file, shape: 0, paint: 0, called, follows, dye: Dye::Hat(*made), rough: Some(*rough) });
    }
    let mut wear = |shape, paint, called, dye, rough| all.push(Piece { file: WARDROBE.into(), shape, paint, called, follows: Follows::Dress, dye, rough: Some(rough) });
    let boots = who.feet.is == "sea_boots";
    // Whatever another piece covers comes without what nobody sees there, or it shows through when one crouches: the
    // shapes `_Under` (blender/people/legs/layers/mend.py). Everybody wears a top, so trousers always end beneath one.
    let oilskins = who.legs.is == "oilskin_trousers";
    if oilskins {
        wear(18, 0, "Bottom_Oilskin_Under", Dye::Legs(OIL), 0.42);
    } else {
        // In high boots they end inside, and tighter, or a bent knee pushes them over the edge.
        if boots {
            wear(22, 1, "Bottom_Work_Tucked", Dye::Legs(WORK), 0.92);
        } else {
            wear(19, 1, "Bottom_Work_Under", Dye::Legs(WORK), 0.92);
            wear(2, 1, "Bottom_Work_Cuffs", Dye::Legs(WORK), 0.92);
        }
    }
    match (boots, oilskins) {
        (true, true) => wear(20, 0, "Feet_SeaBoot_Under", Dye::Feet(RUBBER), 0.40),
        (true, false) => wear(4, 0, "Feet_SeaBoot", Dye::Feet(RUBBER), 0.40),
        _ => wear(21, 2, "Feet_Laced_Under", Dye::Feet(LEATHER), 0.55),
    }
    if who.hands.is == "leather_gloves" {
        wear(7, 2, "Glove_Rest_L", Dye::None, 0.80);
        wear(8, 2, "Glove_Rest_R", Dye::None, 0.80);
    } else if who.hands.is == CLOSED {
        wear(16, 3, "Hand_Grip_L", Dye::Hand, 0.55);
        wear(17, 3, "Hand_Grip_R", Dye::Hand, 0.55);
    } else {
        wear(9, 3, "Hand_Bare_L", Dye::Hand, 0.55);
        wear(10, 3, "Hand_Bare_R", Dye::Hand, 0.55);
    }
    match who.top.is.as_str() {
        "oilskin" => wear(12, 1, "Top_Oilskin", Dye::Top(OIL), 0.42),
        "shirt" => wear(13, 1, "Top_Shirt", Dye::Top(LINEN), 0.92),
        "waistcoat" => {
            // Without what the waistcoat hides, or it comes through (under.py).
            wear(15, 1, "Top_Shirt_Under", Dye::None, 0.92);
            wear(14, 1, "Top_Waistcoat", Dye::Top(TWEED), 0.92);
        }
        _ => wear(11, 1, "Top_Gansey", Dye::Top(WOOL), 0.92),
    }
    all
}

/// Which shape it is, whatever colour it has.
type Key = (String, usize, Follows);

fn key(p: &Piece) -> Key {
    (p.file.clone(), p.shape, p.follows.clone())
}

/// A piece on its way from the file to somebody's body.
enum Slot {
    Comes(Handle<Mesh>, Handle<StandardMaterial>),
    Tied(Task<Option<(Part, Mesh)>>, Handle<StandardMaterial>),
    Ready(Arc<(Part, Mesh)>, Handle<StandardMaterial>),
    /// Not as it should be: left out, and said once.
    Lost,
}

enum Coat {
    Comes(Vec<Handle<Image>>),
    Ready(Arc<Layers>),
    /// Then it stays as it is painted in the file of the head.
    Lost,
}

/// The painted hairs of loose locks.
enum Locks {
    Come,
    Ready(Handle<Image>),
    Lost,
}

/// A piece as somebody wears it.
struct Worn {
    entity: Entity,
    shape: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
    /// Single strands: the few of them that throw their shadow.
    shade: Option<Handle<Mesh>>,
}

pub(super) struct Shaped {
    who: Person,
    pub(super) painted: Option<(Wish, Painted)>,
    /// None: its shape is as it was.
    pub(super) pieces: Vec<(Piece, Option<Mesh>)>,
    eyes: f32,
    high: f32,
    took: f32,
}

#[derive(Resource, Default)]
pub struct Bench {
    kit: Option<Handle<KitFile>>,
    slots: HashMap<Key, Slot>,
    worn: HashMap<Key, Worn>,
    /// The skin of a head in layers: on its way, and as bytes.
    layers: HashMap<String, Coat>,
    /// Pictures of hairs by their name: as they come from the file, and as the card gets them.
    strands: HashMap<&'static str, (Handle<Image>, Locks)>,
    /// Where the skin of a head shines and where not.
    shine: HashMap<String, Handle<Image>>,
    /// The heads looked at last, the newest at the end: only their skins are kept, each is some thirty megabytes.
    lately: Vec<String>,
    /// The single strands of whoever stands there and of the one before, the newest at the end. No others are kept: curls are 90 MB, for every head anew.
    strands_lately: Vec<Vec<Key>>,
    /// What skin and eyes look like now: the skin, its relief, the eyes.
    coat: Option<(Wish, [Handle<Image>; 3])>,
    work: Option<Task<Option<Shaped>>>,
    /// For whom the last work was begun, and whether that is what is seen.
    asked: Option<Person>,
    seen: bool,
    /// Pictures in a row since then in which the card had no program left to make.
    quiet: u32,
    large: Option<bool>,
    lit: bool,
    eyes: f32,
    high: f32,
    since: f32,
    /// Where the camera is on its way between far and near.
    near: Option<f32>,
    /// Since when nobody has stood in the room.
    left: Option<f32>,
}

/// So many seconds what was read for the page is kept once it is shut.
const KEPT: f32 = 300.0;

impl Bench {
    /// The next room is a new one, with everything in it.
    pub fn clear(&mut self) {
        self.large = None;
    }

    /// Everything that was read or painted, and nothing of what stood in the room.
    fn without_room(self, large: Option<bool>, now: f32) -> Self {
        let Self { kit, slots, layers, strands, shine, lately, strands_lately, coat, .. } = self;
        Self { kit, slots, layers, strands, shine, lately, strands_lately, coat, large, left: large.is_none().then_some(now), eyes: 1.604, high: 1.72, ..default() }
    }

    fn lost_hairs(&self) -> bool {
        self.strands.values().any(|(_, card)| matches!(card, Locks::Lost))
    }
}

#[derive(Component)]
struct Room;
#[derive(Component)]
struct Eye;
#[derive(Component)]
struct Lamp;
#[derive(Component)]
struct Sitter;

pub struct FigurePlugin;

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<KitFile>().init_asset_loader::<KitLoader>().init_resource::<Bench>().init_resource::<Cloths>().add_systems(Update, weave).add_systems(Startup, setup).add_systems(Update, (heads, open_room, fetch, shape, look).chain().in_set(super::studio::Sitting));
    }
}

fn heads(switches: Res<crate::switches::Switches>) {
    super::folk::real(&switches);
}

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let picture = images.add(Image::new_target_texture(LARGE.x, LARGE.y, TextureFormat::Bgra8UnormSrgb, None));
    commands.insert_resource(Figure { picture, sits: None, turn: 0.0, near: 0.0, day: false, portrait: None, shown: None, stands: false, ready: false });
}

/// A name changes nobody's shape.
pub(super) fn nameless(who: &Person) -> Person {
    Person { name: String::new(), ..who.clone() }
}

/// Without the pictures of hairs loose locks and beards would never come, and whoever chose them neither: they get the cut before it, and no beard.
pub(super) fn dressed(who: &Person, lost: bool) -> Person {
    let mut who = nameless(who);
    who.from = who.head().into();
    who.with = super::folk::drawn(&who.with).into();
    // Made for the new heads only.
    if who.cut == "bob" && !anew(&who.from) {
        who.cut = "pony".into();
    }
    let painted = |id: &str| lost && PAINTED.iter().any(|p| p.0 == id);
    if lost && own_cut(&who) {
        who.cut = "shaved".into();
    }
    if painted(&who.cut) {
        who.cut = if anew(&who.from) { "shaved" } else { "curls" }.into();
    }
    // There is no room under a hat: hair is seen as it is painted on the skin, and a ponytail hangs lower.
    if HATTED.iter().any(|h| h.0 == who.hat.is) {
        // The brim of a sou'wester lies on the neck: a tail is tucked away under it.
        who.cut = if (who.cut.starts_with("pony") || who.cut == "bob") && who.hat.is != "souwester" { "ponylow" } else { "shaved" }.into();
    }
    if painted(&who.beard) {
        who.beard = "none".into();
    }
    who
}

fn open_room(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    (figure, studio): (Res<Figure>, Res<Studio>),
    mut bench: ResMut<Bench>,
    rooms: Query<Entity, With<Room>>,
    lamps: Query<Entity, With<Lamp>>,
    (mut meshes, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let large = figure.sits.is_some();
    let wanted = (large || figure.portrait.is_some()).then_some(large);
    if bench.large != wanted {
        rooms.iter().for_each(|e| commands.entity(e).despawn());
        // What was read and painted stays from the page to the portrait, and a while after: whoever opens the page again waits for nothing.
        *bench = std::mem::take(&mut *bench).without_room(wanted, time.elapsed_secs());
        let Some(large) = wanted else { return };
        bench.kit.get_or_insert_with(|| assets.load("things/people/kit.folk"));
        commands.spawn((
            Room,
            Eye,
            LAYER,
            Camera3d::default(),
            Camera { order: -2, clear_color: ClearColorConfig::Custom(DARK), ..default() },
            RenderTarget::Image(if large { figure.picture.clone() } else { studio.small.clone() }.into()),
            Projection::Perspective(PerspectiveProjection { fov: if large { FOV } else { 15.5 }.to_radians(), near: 0.1, far: 9.0, ..default() }),
            Tonemapping::AcesFitted,
            Msaa::Sample4,
            Transform::from_translation(ROOM),
        ));
        commands.spawn((Room, Sitter, Transform::from_translation(ROOM), Visibility::default()));
        // Something to stand on. For the small picture too, though it is not in it: so the card has its program before the page opens.
        commands.spawn((
            Room,
            LAYER,
            NotShadowCaster,
            NoFrustumCulling,
            Mesh3d(meshes.add(Cylinder::new(0.46, 0.04).mesh().resolution(96))),
            MeshMaterial3d(paints.add(StandardMaterial { base_color: Color::linear_rgb(0.045, 0.036, 0.030), perceptual_roughness: 0.85, ..default() })),
            Transform::from_translation(ROOM - Vec3::Y * 0.021),
        ));
        light(&mut commands, large && figure.day);
        bench.lit = large && figure.day;
    } else if wanted == Some(true) && bench.lit != figure.day {
        lamps.iter().for_each(|e| commands.entity(e).despawn());
        light(&mut commands, figure.day);
        bench.lit = figure.day;
    } else if wanted.is_none() && bench.left.is_some_and(|left| time.elapsed_secs() - left > KEPT) {
        *bench = Bench::default();
    }
}

/// By lamp: a warm one from the upper left, a cool one from the other side, one behind that draws the outline, and
/// one low for the legs. By day: a wide white sky.
fn light(commands: &mut Commands, day: bool) {
    let lamps: &[(Vec3, [f32; 3], f32, f32)] = if day {
        &[
            (Vec3::new(1.9, 2.9, -1.5), [1.0, 0.95, 0.87], 480_000.0, 0.30),
            (Vec3::new(-1.6, 2.0, -1.7), [0.84, 0.92, 1.0], 150_000.0, 0.50),
            (Vec3::new(0.2, 0.8, -2.4), [0.94, 0.96, 1.0], 125_000.0, 0.50),
            (Vec3::new(-0.6, 2.4, 1.6), [0.85, 0.92, 1.0], 80_000.0, 0.30),
        ]
    } else {
        &[
            (Vec3::new(0.75, 2.05, -1.0), [1.0, 0.80, 0.60], 60_000.0, 0.10),
            (Vec3::new(-1.0, 1.55, -0.9), [0.55, 0.70, 1.0], 20_000.0, 0.20),
            (Vec3::new(-0.55, 2.0, 0.85), [1.0, 0.62, 0.30], 30_000.0, 0.05),
            (Vec3::new(0.70, 1.8, 0.80), [1.0, 0.66, 0.36], 16_000.0, 0.05),
            (Vec3::new(0.85, 0.75, -1.35), [1.0, 0.82, 0.64], 120_000.0, 0.25),
            (Vec3::new(-1.0, 0.6, 0.7), [0.70, 0.76, 1.0], 60_000.0, 0.10),
            (Vec3::new(-1.5, 1.1, -2.0), [0.62, 0.74, 1.0], 70_000.0, 0.35),
        ]
    };
    for (i, (at, color, much, size)) in lamps.iter().enumerate() {
        // The first one is the sun of this room: it alone throws shadows, under brow, chin and arms.
        if i == 0 {
            let to = Transform::from_translation(ROOM + *at).looking_at(ROOM + Vec3::Y * 1.0, Vec3::Y);
            let sun = SpotLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: *much, range: 7.0, radius: *size * 0.3, outer_angle: 0.62, inner_angle: 0.55, shadow_maps_enabled: true, shadow_depth_bias: 0.006, shadow_normal_bias: 1.2, ..default() };
            commands.spawn((Room, Lamp, LAYER.with(SHADE), sun, to));
            continue;
        }
        commands.spawn((Room, Lamp, LAYER, PointLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: *much, range: 7.0, radius: *size, shadow_maps_enabled: false, ..default() }, Transform::from_translation(ROOM + *at)));
    }
}

/// Numbers, not a picture to be drawn: they never go to the card.
pub(super) fn numbers(assets: &AssetServer, file: String) -> Handle<Image> {
    assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| (s.is_srgb, s.asset_usage) = (false, RenderAssetUsages::MAIN_WORLD)).load(file)
}

/// Where the skin of a head shines.
pub(super) fn shines(assets: &AssetServer, from: &str) -> Handle<Image> {
    assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false).load(format!("things/people/skin/{from}-s.png"))
}

/// Three, so that going back and forth between two faces and a third reads nothing again.
fn lately(heads: &mut Vec<String>, now: &str) {
    heads.retain(|h| h != now);
    heads.push(now.into());
    heads.drain(..heads.len().saturating_sub(3));
}

/// Lets go of the single strands that neither stand there, nor stood there before, nor are `busy`: being shaped just now.
fn let_go(slots: &mut HashMap<Key, Slot>, lately: &mut Vec<Vec<Key>>, now: Vec<Key>, busy: &[Key]) {
    if lately.last() == Some(&now) {
        return;
    }
    lately.retain(|worn| *worn != now);
    lately.push(now);
    lately.drain(..lately.len().saturating_sub(2));
    slots.retain(|k, _| !k.0.ends_with(STRANDS) || busy.contains(k) || lately.iter().flatten().any(|l| l == k));
}

/// Reads the pieces that are asked for and ties them to the body.
fn fetch(figure: Res<Figure>, assets: Res<AssetServer>, meshes: Res<Assets<Mesh>>, kits: Res<Assets<KitFile>>, mut images: ResMut<Assets<Image>>, mut bench: ResMut<Bench>) {
    let bench = &mut *bench;
    let Some(who) = figure.sits.as_ref().or(figure.portrait.as_ref()).map(|who| dressed(who, bench.lost_hairs())) else { return };
    let who = &who;
    if bench.lately.last() != Some(&who.from) {
        lately(&mut bench.lately, &who.from);
        let Bench { lately, layers, shine, .. } = &mut *bench;
        layers.retain(|head, _| lately.contains(head));
        shine.retain(|head, _| lately.contains(head));
    }
    let single = |who: &Person| pieces(who).iter().filter(|p| p.file.ends_with(STRANDS)).map(key).collect::<Vec<_>>();
    let busy = bench.asked.as_ref().map(single).unwrap_or_default();
    let_go(&mut bench.slots, &mut bench.strands_lately, single(who), &busy);
    let coat = bench.layers.entry(who.from.clone()).or_insert_with(|| Coat::Comes(layers_of(&who.from).map(|l| numbers(&assets, format!("things/people/skin/{}-{l}.png", who.from))).collect()));
    let shine = bench.shine.entry(who.from.clone()).or_insert_with(|| shines(&assets, &who.from));
    if let Coat::Comes(all) = coat {
        if all.iter().chain([&*shine]).any(|h| assets.load_state(h).is_failed()) {
            warn!("the skin of {} cannot be read: it stays as it was painted", who.from);
            *coat = Coat::Lost;
        } else if all.iter().chain([&*shine]).all(|h| images.contains(h)) {
            let read = Layers::read(&all.iter().filter_map(|h| images.get(h)).collect::<Vec<_>>());
            *coat = read.map_or(Coat::Lost, |l| Coat::Ready(Arc::new(l)));
        }
    }
    for name in ["strands", "streaks", "own-hairs", "own-curls", "own-locks", "own-strands"] {
        let (file, card) = bench.strands.entry(name).or_insert_with(|| (numbers(&assets, format!("things/people/page/{name}.png")), Locks::Come));
        if matches!(card, Locks::Come) {
            if let Some(read) = images.get(&*file) {
                *card = strands(read).map_or(Locks::Lost, |i| Locks::Ready(images.add(i)));
            } else if assets.load_state(&*file).is_failed() {
                *card = Locks::Lost;
            }
            if matches!(card, Locks::Lost) {
                warn!("{name}.png cannot be read: loose curls are the older ones, and nobody has a beard");
            }
        }
    }
    // Asked again, for a picture of hairs may just have been lost. Whoever is dressed already stays as they are.
    let who = &dressed(who, bench.lost_hairs());
    let kit = bench.kit.as_ref().and_then(|k| kits.get(k)).map(|k| k.0.clone());
    for piece in pieces(who) {
        let slot = bench.slots.entry(key(&piece)).or_insert_with(|| {
            let file = format!("things/people/{}.glb", piece.file);
            Slot::Comes(assets.load(GltfAssetLabel::Primitive { mesh: piece.shape, primitive: 0 }.from_asset(file.clone())), assets.load(format!("{file}#Material{}/std", piece.paint)))
        });
        match slot {
            Slot::Comes(mesh, paint) => {
                if assets.load_state(&*mesh).is_failed() || assets.load_state(&*paint).is_failed() {
                    warn!("{} {} cannot be read: left out", piece.file, piece.called);
                    *slot = Slot::Lost;
                } else if let (Some(kit), Some(mesh), true) = (&kit, meshes.get(&*mesh), assets.is_loaded_with_dependencies(&*paint)) {
                    let (kit, mesh, follows) = (kit.clone(), mesh.clone(), piece.follows.clone());
                    *slot = Slot::Tied(AsyncComputeTaskPool::get().spawn(async move {
                        let (begun, many) = (std::time::Instant::now(), mesh.count_vertices());
                        let done = tied(&kit, mesh, follows);
                        if many > 50_000 {
                            info!("page: {many} points of hair tied in {:.2} s", begun.elapsed().as_secs_f32());
                        }
                        done
                    }), paint.clone());
                }
            }
            Slot::Tied(task, paint) => {
                if let Some(done) = check_ready(task) {
                    if done.is_none() {
                        warn!("{} {} has no shape one could move: left out", piece.file, piece.called);
                    }
                    *slot = done.map_or(Slot::Lost, |part| Slot::Ready(Arc::new(part), paint.clone()));
                }
            }
            Slot::Ready(..) | Slot::Lost => {}
        }
    }
}

/// One in five of the strands as ribbons: as they lie on the head, half a millimetre wide, that is plenty for a shadow.
fn shade_of(strands: &Mesh) -> Option<Mesh> {
    let Some(VertexAttributeValues::Float32x2(says)) = strands.attribute(Mesh::ATTRIBUTE_UV_0) else { return None };
    let mut few: Vec<u32> = strands.indices()?.iter().map(|i| i as u32).collect();
    few = few.as_chunks::<3>().0.iter().filter(|t| (says[t[0] as usize][1] * 97.0).fract() < 0.2).flatten().copied().collect();
    // Only their own points: a whole copy of curls is 80 MB on the card.
    let (mut new, mut kept) = (vec![u32::MAX; says.len()], Vec::new());
    for i in &mut few {
        let at = &mut new[*i as usize];
        if *at == u32::MAX {
            *at = kept.len() as u32;
            kept.push(*i as usize);
        }
        *i = *at;
    }
    let mut mesh = Mesh::new(strands.primitive_topology(), strands.asset_usage);
    for (is, values) in strands.attributes() {
        let values = match values {
            VertexAttributeValues::Float32x2(all) => VertexAttributeValues::Float32x2(kept.iter().map(|i| all[*i]).collect()),
            VertexAttributeValues::Float32x3(all) => VertexAttributeValues::Float32x3(kept.iter().map(|i| all[*i]).collect()),
            VertexAttributeValues::Float32x4(all) => VertexAttributeValues::Float32x4(kept.iter().map(|i| all[*i]).collect()),
            _ => return None,
        };
        mesh.insert_attribute(*is, values);
    }
    mesh.insert_indices(Indices::U32(few));
    // Nothing turns these to the lamp, and so each has its width here.
    const HALF: f32 = 0.00025;
    let (Some(VertexAttributeValues::Float32x3(up)), Some(VertexAttributeValues::Float32x4(ways))) = (mesh.attribute(Mesh::ATTRIBUTE_NORMAL), mesh.attribute(Mesh::ATTRIBUTE_TANGENT)) else { return Some(mesh) };
    let aside: Vec<Vec3> = up.iter().zip(ways).map(|(n, w)| Vec3::from(*n).cross(Vec3::new(w[0], w[1], w[2])).normalize_or_zero() * (HALF * w[3])).collect();
    if let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        at.iter_mut().zip(aside).for_each(|(at, aside)| *at = (Vec3::from(*at) + aside).to_array());
    }
    Some(mesh)
}

/// Single strands come as points along each, all of one strand in a row with a number of its own (tufts6.py). For the card each
/// becomes a ribbon, which `page_skin.wesl` turns toward the eye; until then it lies on the head, as wide as its `LIES`.
fn unfolded(lines: &Mesh) -> Option<Mesh> {
    // Almost none: each edge follows what of the face is nearest to it, and 0.3 mm apart one went with the cheek and one with the jaw.
    const LIES: f32 = 0.00001;
    let threes = |name| match lines.attribute(name) {
        Some(VertexAttributeValues::Float32x3(all)) => Some(all),
        _ => None,
    };
    let (points, normals) = (threes(Mesh::ATTRIBUTE_POSITION)?, threes(Mesh::ATTRIBUTE_NORMAL)?);
    let Some(VertexAttributeValues::Float32x2(says)) = lines.attribute(Mesh::ATTRIBUTE_UV_0) else { return None };
    // Eight bits are few for what is dark: they hold the root of the colour.
    let colors: Vec<[f32; 4]> = match lines.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c.map(|v| (v as f32 / 255.0).powi(2))).collect(),
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| c.map(|v| v * v)).collect(),
        _ => return None,
    };
    let many = points.len() * 2;
    let (mut at, mut up, mut uv, mut paint, mut ways, mut flat) = (Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many * 3));
    for i in 0..points.len() {
        let same = |j: usize| j < points.len() && says[j][1] == says[i][1];
        let (from, to) = (if i > 0 && same(i - 1) { i - 1 } else { i }, if same(i + 1) { i + 1 } else { i });
        let way = (Vec3::from(points[to]) - Vec3::from(points[from])).normalize_or(Vec3::NEG_Y);
        let n = Vec3::from(normals[i]);
        let n = (n - way * n.dot(way)).normalize_or(way.any_orthonormal_vector());
        for side in [-1.0, 1.0] {
            at.push((Vec3::from(points[i]) + n.cross(way) * (LIES * side)).to_array());
            up.push(n.to_array());
            uv.push(says[i]);
            paint.push(colors[i]);
            ways.push(way.extend(side).to_array());
        }
        if to > i {
            let a = i as u32 * 2;
            flat.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
    let mut mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, lines.asset_usage);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, at);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, up);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, paint);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, ways);
    mesh.insert_indices(Indices::U32(flat));
    Some(mesh)
}

pub(super) fn tied(kit: &Kit, mut mesh: Mesh, follows: Follows) -> Option<(Part, Mesh)> {
    if mesh.primitive_topology() == bevy::mesh::PrimitiveTopology::PointList {
        mesh = unfolded(&mesh)?;
    }
    let threes = |name| match mesh.attribute(name) {
        Some(VertexAttributeValues::Float32x3(all)) => Some(all.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>()),
        _ => None,
    };
    let (points, normals) = (threes(Mesh::ATTRIBUTE_POSITION)?, threes(Mesh::ATTRIBUTE_NORMAL)?);
    let colors = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(c)) => c.iter().map(|c| Vec4::from(*c)).collect(),
        Some(VertexAttributeValues::Unorm16x4(c)) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 65535.0))).collect(),
        Some(VertexAttributeValues::Unorm8x4(c)) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 255.0))).collect(),
        _ => vec![Vec4::ONE; points.len()],
    };
    let dye = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(uv)) if follows == Follows::Dress => uv.iter().map(|v| Vec2::from(*v)).collect(),
        _ => vec![],
    };
    let flat: Vec<u32> = match mesh.indices()? {
        Indices::U16(all) => all.iter().map(|i| *i as u32).collect(),
        Indices::U32(all) => all.clone(),
    };
    if flat.iter().any(|i| *i as usize >= points.len()) {
        return None;
    }
    // The dye is read; what the card needs to know is where on its picture the cloth lies.
    if let Some(places) = mesh.remove_attribute(Mesh::ATTRIBUTE_UV_1) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, places);
    }
    // It stands still here: no bones.
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
    Some((Part::new(kit, follows, points, normals, colors, dye, flat.as_chunks::<3>().0.to_vec()), mesh))
}

/// Whether a piece looks the same on both, but for its paint: then what the card has of it can stay.
fn same_shape(of: &Piece, a: &Person, b: &Person) -> bool {
    // Years also bend a back, and whoever is stouter is so in the face.
    let body = a.body == b.body && a.face.get("age") == b.face.get("age");
    match of.follows {
        Follows::Dress => body && match of.dye {
            Dye::Top(_) => a.top == b.top,
            Dye::Legs(_) => a.legs == b.legs,
            Dye::Feet(_) => a.feet == b.feet,
            Dye::Hand => a.skin == b.skin,
            // The shirt under a waistcoat is the shirt that a moment ago was dyed.
            _ => a.top == b.top,
        },
        _ => body && a.from == b.from && a.with == b.with && a.mix == b.mix && a.face == b.face,
    }
}

pub(super) fn work_out(kit: &Kit, who: Person, parts: Vec<(Piece, Option<Arc<(Part, Mesh)>>)>, layers: Option<Arc<Layers>>, before: Option<Wish>) -> Option<Shaped> {
    let begun = std::time::Instant::now();
    let wish = Wish::of(&who);
    let painted = layers.filter(|_| before.as_ref() != Some(&wish)).map(|l| {
        let painted = paint(&l, &wish, before.as_ref());
        (wish, painted)
    });
    let goes = kit.goes(&who)?;
    let pieces: Vec<_> = parts
        .into_iter()
        .map(|(piece, part)| {
            let Some(part) = part else { return (piece, None) };
            let (part, was) = &*part;
            let (points, normals) = part.shaped(&goes);
            let mut mesh = was.clone();
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            if piece.follows == Follows::Dress {
                let (made, garment) = match piece.dye {
                    Dye::Top(made) => (made, Some(&who.top)),
                    Dye::Legs(made) => (made, Some(&who.legs)),
                    Dye::Feet(made) => (made, Some(&who.feet)),
                    _ => (Vec3::ONE, None),
                };
                let to = garment.and_then(|g| g.dye).map_or(made, linear);
                let (made, to) = if matches!(piece.dye, Dye::Hand) { (HAND, skin_tone(who.skin)) } else { (made, to) };
                mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, part.dyed(made, to, garment.map_or(0.5, |g| g.worn)));
            }
            (piece, Some(mesh))
        })
        .collect();
    Some(Shaped { eyes: goes.eyes_at(), high: goes.high(), who, painted, pieces, took: begun.elapsed().as_secs_f32() * 1000.0 })
}

/// Works out the newest wish, and puts on what was worked out.
#[allow(clippy::too_many_arguments)]
fn shape(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (mut figure, mut studio): (ResMut<Figure>, ResMut<Studio>),
    mut bench: ResMut<Bench>,
    (mut cloths, assets): (ResMut<Cloths>, Res<AssetServer>),
    kits: Res<Assets<KitFile>>,
    (mut meshes, mut paints, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
    sitter: Option<Single<Entity, With<Sitter>>>,
    programs: Option<Res<Waiting>>,
) {
    let (Some(who), Some(sitter)) = (figure.sits.as_ref().or(figure.portrait.as_ref()).map(|who| dressed(who, bench.lost_hairs())), sitter) else { return };
    let bench = &mut *bench;
    if let Some(task) = &mut bench.work
        && let Some(done) = check_ready(task)
    {
        bench.work = None;
        if let Some(done) = done {
            (bench.eyes, bench.high, bench.seen) = (done.eyes, done.high, true);
            bench.since = time.elapsed_secs();
            figure.shown = Some((done.who.clone(), done.took));
            put_on(&mut commands, (&mut cloths, &assets), bench, *sitter, done, &mut meshes, &mut paints, &mut images);
        }
    }
    if bench.work.is_none() && bench.asked.as_ref() != Some(&who) {
        let Some(kit) = bench.kit.as_ref().and_then(|k| kits.get(k)).map(|k| k.0.clone()) else { return };
        let mut parts = vec![];
        for piece in pieces(&who) {
            match bench.slots.get(&key(&piece)) {
                Some(Slot::Ready(part, _)) => {
                    let stays = bench.worn.contains_key(&key(&piece)) && figure.shown.as_ref().is_some_and(|(was, _)| same_shape(&piece, was, &who));
                    parts.push((piece, (!stays).then(|| part.clone())));
                }
                Some(Slot::Lost) => {}
                // Whoever stands there stays until all of the new one has come.
                _ => return,
            }
        }
        if hairs_of(&who).iter().any(|name| !matches!(bench.strands.get(name), Some((_, Locks::Ready(_))))) {
            return;
        }
        let layers = match bench.layers.get(&who.from) {
            Some(Coat::Ready(layers)) => Some(layers.clone()),
            Some(Coat::Lost) => None,
            _ => return,
        };
        let before = bench.coat.as_ref().map(|c| c.0.clone());
        bench.asked = Some(who.clone());
        bench.work = Some(AsyncComputeTaskPool::get().spawn(async move { work_out(&kit, who, parts, layers, before) }));
    }
    // The card is told of a new thing some pictures late: that it waits for nothing right after they were put there means
    // nothing yet, and an empty room would be called ready.
    bench.quiet = if bench.seen && programs.as_ref().is_none_or(|p| p.over()) { bench.quiet.saturating_add(1) } else { 0 };
    let ready = bench.quiet >= QUIET;
    if figure.stands != (bench.quiet > 0) {
        figure.stands = bench.quiet > 0;
    }
    if figure.ready != ready && (ready || !bench.seen) {
        figure.ready = ready;
        if ready {
            info!("page: somebody stands there and all of them can be drawn, {:.1} s after the start", time.elapsed_secs());
        }
    }
    // Taken too early it would be an empty room: right after a start the card is still busy.
    if !bench.seen || bench.work.is_some() || programs.is_some_and(|p| !p.over()) {
        bench.since = time.elapsed_secs();
    }
    if bench.large == Some(false) && time.elapsed_secs() - bench.since > SITTING {
        (figure.portrait, studio.taken) = (None, true);
    }
}

/// The paint of a piece as it came from its file, as this person has it. `coat` is their skin, its relief and their eyes,
/// `shine` where the skin shines, `hairs` the picture of its hairs, `cloth` of its cloth.
#[allow(clippy::too_many_arguments)]
pub(super) fn colour(piece: &Piece, who: &Person, paint: &mut StandardMaterial, coat: Option<&[Handle<Image>; 3]>, shine: Option<&Handle<Image>>, hairs: Option<&Handle<Image>>, cloth: Option<&Handle<Image>>) {
    match (piece.dye, coat) {
        (Dye::Skin, Some([skin, relief, _])) if piece.called == "Head" => {
            (paint.base_color_texture, paint.normal_map_texture) = (Some(skin.clone()), Some(relief.clone()));
            (paint.metallic_roughness_texture, paint.perceptual_roughness, paint.metallic) = (shine.cloned(), 1.18, 0.0); // its blue is how strong the shine is, for skin.wesl alone: `dressed` in painted.rs lets it through
            // Skin mirrors less than most things: else a lamp draws a white line down a dark nose.
            paint.reflectance = 0.34;
        }
        (Dye::Eye, Some([.., eye])) => paint.base_color_texture = Some(eye.clone()),
        _ => {}
    }
    let bright = cloth.and(cloth_of(piece.called)).map_or(1.0, |c| c.1);
    if let Some(cloth) = cloth {
        paint.base_color_texture = Some(cloth.clone());
    }
    let painted = painted_hairs(&piece.file);
    if painted.is_some() {
        paint.base_color_texture = hairs.cloned();
        (paint.alpha_mode, paint.cull_mode, paint.double_sided) = (AlphaMode::AlphaToCoverage, None, false);
        // A lamp behind them would else lie on the crown like snow.
        (paint.perceptual_roughness, paint.reflectance) = (0.66, 0.16);
    }
    let head = HEADS.iter().find(|h| h.id == who.from).unwrap_or(&HEADS[0]);
    let times = match piece.dye {
        Dye::Skin if coat.is_some() => Vec3::ONE,
        Dye::Skin => linear(who.skin) / Vec3::from(head.tone),
        // Over the painted brow single hairs are only a little darker than what lies between them.
        Dye::Hair => linear(who.hair) / HAIR * if painted.is_some_and(|p| p.0.starts_with("own")) { OWN_LIGHT } else { 1.0 },
        Dye::Hat(made) => who.hat.dye.map_or(Vec3::ONE, |d| linear(d) / made),
        _ => Vec3::ONE,
    };
    let color = paint.base_color.to_linear().to_vec3() * times * bright;
    paint.base_color = Color::linear_rgba(color.x, color.y, color.z, painted.map_or(1.0, |h| h.1));
    if let Some(rough) = piece.rough {
        (paint.perceptual_roughness, paint.double_sided, paint.cull_mode) = (rough, true, None);
    }
}

/// Which pictures of hairs somebody needs.
pub(super) fn hairs_of(who: &Person) -> Vec<&'static str> {
    let mut all: Vec<_> = pieces(who).iter().filter(|p| p.dye == Dye::Hair).filter_map(|p| painted_hairs(&p.file)).map(|(name, _)| name).collect();
    all.dedup();
    all
}

/// The strip of lashes as single ones. On the page `thick`er than in the world: thinner than a dot of the picture they are only dark specks.
pub(super) fn one_by_one(strip: &mut Mesh, thick: f32) {
    let Some(points) = strip.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) else { return };
    let points: Vec<Vec3> = points.iter().map(|p| Vec3::from(*p)).collect();
    if points.len() % 6 == 0 {
        *strip = crate::world::bones::apart(&points, points.len().min(crate::world::bones::UPPER), thick, strip.asset_usage).0;
    }
}

#[allow(clippy::too_many_arguments)]
fn put_on(commands: &mut Commands, (cloths, assets): (&mut Cloths, &AssetServer), bench: &mut Bench, sitter: Entity, done: Shaped, meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) {
    if let Some((wish, new)) = done.painted {
        let relief = new.relief.map(|r| images.add(r)).or_else(|| bench.coat.as_ref().map(|c| c.1[1].clone())).unwrap_or_default();
        bench.coat = Some((wish, [images.add(new.skin), relief, images.add(new.eye)]));
    }
    let coat = bench.coat.as_ref().filter(|_| matches!(bench.layers.get(&done.who.from), Some(Coat::Ready(_)))).map(|c| &c.1);
    let keys: Vec<Key> = done.pieces.iter().map(|(p, _)| key(p)).collect();
    bench.worn.retain(|k, worn| {
        let stays = keys.contains(k);
        if !stays {
            commands.entity(worn.entity).despawn();
        }
        stays
    });
    for (piece, mut mesh) in done.pieces {
        if piece.called == "Lashes" && let Some(mesh) = &mut mesh {
            one_by_one(mesh, 1.3);
        }
        let key = key(&piece);
        let Some(Slot::Ready(_, made)) = bench.slots.get(&key) else { continue };
        let Some(mut paint) = paints.get(made).cloned() else { continue };
        let hairs = painted_hairs(&piece.file).and_then(|(name, _)| match bench.strands.get(name) {
            Some((_, Locks::Ready(hairs))) => Some(hairs),
            _ => None,
        });
        colour(&piece, &done.who, &mut paint, coat, bench.shine.get(&done.who.from), hairs, cloths.of(piece.called, assets, images).as_ref());
        if let Some(worn) = bench.worn.get(&key) {
            if let Some(mesh) = mesh {
                if let Some((shade, few)) = worn.shade.as_ref().zip(shade_of(&mesh)) {
                    _ = meshes.insert(shade.id(), few);
                }
                _ = meshes.insert(worn.shape.id(), mesh);
            }
            if paints.get(&worn.paint).is_some_and(|was| was.base_color != paint.base_color || was.base_color_texture != paint.base_color_texture || was.normal_map_texture != paint.normal_map_texture) {
                _ = paints.insert(worn.paint.id(), paint);
            }
        } else if let Some(mesh) = mesh {
            let single = painted_hairs(&piece.file).is_some_and(|(name, _)| name == "own-strands");
            let shade = if single { shade_of(&mesh).map(|few| meshes.add(few)) } else { None };
            let (shape, paint) = (meshes.add(mesh), paints.add(paint));
            let entity = commands.spawn((ChildOf(sitter), LAYER, NoFrustumCulling, Mesh3d(shape.clone()), Transform::default())).id();
            match piece.dye {
                Dye::Skin => commands.entity(entity).insert(SkinOf(paint.clone())),
                Dye::Eye => commands.entity(entity).insert((SkinOf(paint.clone()), InSocket)),
                Dye::Hair if let Some((name, _)) = painted_hairs(&piece.file) => commands.entity(entity).insert((SkinOf(paint.clone()), Grows(name.starts_with("own"), if single { NEAR } else { 0.0 }))),
                _ => commands.entity(entity).insert(MeshMaterial3d(paint.clone())),
            };
            if let Some(few) = &shade {
                commands.entity(entity).insert(bevy::light::NotShadowCaster);
                commands.spawn((ChildOf(entity), LAYER, NoFrustumCulling, bevy::light::NotShadowCaster, Mesh3d(shape.clone()), Transform::default(), SkinOf(paint.clone()), Grows(true, LIGHTS)));
                commands.spawn((ChildOf(entity), RenderLayers::layer(SHADE), NoFrustumCulling, Mesh3d(few.clone()), MeshMaterial3d(paint.clone()), Transform::default()));
            }
            bench.worn.insert(key, Worn { entity, shape, paint, shade });
        }
    }
}

fn look(time: Res<Time<Real>>, figure: Res<Figure>, mut bench: ResMut<Bench>, mut sitters: Query<&mut Transform, With<Sitter>>, eye: Option<Single<(&mut Transform, &mut Camera), (With<Eye>, Without<Sitter>)>>) {
    let Some(eye) = eye else { return };
    let (mut at, mut camera) = eye.into_inner();
    let large = bench.large == Some(true);
    // The card shows them a little from the side, always the same.
    let turn = if large { figure.turn } else { 0.30 };
    for mut sitter in &mut sitters {
        sitter.set_if_neq(Transform::from_translation(ROOM).with_rotation(Quat::from_rotation_y(turn)));
    }
    if !large {
        let eyes = Vec3::Y * bench.eyes;
        at.set_if_neq(Transform::from_translation(ROOM + eyes - Vec3::new(0.0, 0.004, 1.25)).looking_at(ROOM + eyes - Vec3::Y * 0.014, Vec3::Y));
        return;
    }
    let was = bench.near.unwrap_or(figure.near);
    let near = if super::unattended() || (figure.near - was).abs() < 0.002 { figure.near } else { was + (figure.near - was) * (1.0 - (-9.0 * time.delta_secs()).exp()) };
    bench.near = Some(near);
    // All of them with some air around, or the face and the collar; how high the picture is grows evenly between.
    let whole = bench.high + 0.26;
    let high = whole * (CLOSE / whole).powf(near);
    let share = (whole - high) / (whole - CLOSE);
    let mid = Vec3::Y * (bench.high * 0.5 - 0.01).lerp(bench.eyes - 0.008, share);
    let far = high * 0.5 / (FOV.to_radians() * 0.5).tan() + 0.09 * share;
    at.set_if_neq(Transform::from_translation(ROOM + mid - Vec3::Z * far + Vec3::Y * 0.03 * (1.0 - share)).looking_at(ROOM + mid, Vec3::Y));
    let ground = if figure.day { DAY } else { DARK };
    if !matches!(camera.clear_color, ClearColorConfig::Custom(c) if c == ground) {
        camera.clear_color = ClearColorConfig::Custom(ground);
    }
}

#[cfg(test)]
mod tests {
    use super::super::folk::{FEET, Garment, HAIR, HANDS, HATS, LEGS};
    use super::super::someone::{BEARDS, TOPS};
    use super::*;

    fn glb(file: &str) -> (serde_json::Value, Vec<u8>) {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/people/{file}.glb"))).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        (serde_json::from_slice(&glb[20..20 + long]).unwrap(), glb[28 + long..].to_vec())
    }

    #[test]
    fn under_a_waistcoat_the_shirt_is_another_and_undyed() {
        let wears = |is: &str, dye| Person { top: Garment { is: is.into(), dye, worn: 0.5 }, ..default() };
        let (red, vest) = (wears("shirt", Some([138, 48, 44])), wears("waistcoat", None));
        let shirt = |who: &Person| pieces(who).into_iter().find(|p| p.called.starts_with("Top_Shirt")).unwrap();
        assert_ne!(key(&shirt(&red)), key(&shirt(&vest)));
        assert_eq!((shirt(&vest).dye, shirt(&red).dye), (Dye::None, Dye::Top(LINEN)));
        assert!(same_shape(&shirt(&red), &red, &Person { name: "Ann".into(), ..red.clone() }));
        // A face moves no cloth.
        let face = Person { face: [("nose_long".to_string(), 0.5)].into(), ..red.clone() };
        assert!(same_shape(&shirt(&red), &red, &face) && !same_shape(&pieces(&red)[0], &red, &face));
    }

    #[test]
    fn a_page_opened_again_still_has_the_skin_and_nobody_in_the_room() {
        let who = Person::default();
        let coat = (Wish::of(&who), [Handle::default(), Handle::default(), Handle::default()]);
        let page = Bench { coat: Some(coat), lately: vec!["ruth".into()], asked: Some(who), seen: true, quiet: 9, large: Some(true), ..default() };
        let shut = page.without_room(None, 7.0);
        assert!(shut.coat.is_some() && shut.lately == ["ruth"] && shut.left == Some(7.0));
        assert!(shut.asked.is_none() && !shut.seen && shut.quiet == 0 && shut.large.is_none() && shut.worn.is_empty());
        let open = shut.without_room(Some(true), 9.0);
        assert!(open.coat.is_some() && open.left.is_none());
    }

    #[test]
    fn only_the_last_three_heads_are_kept() {
        let mut heads = vec![];
        for now in ["a", "b", "a", "c", "b", "d"] {
            lately(&mut heads, now);
        }
        assert_eq!(heads, ["c", "b", "d"]);
    }

    #[test]
    fn loose_curls_without_their_picture_are_the_older_ones() {
        let who = Person { cut: "loose".into(), ..Person::anybody(5) };
        let older = Person { from: "mara".into(), ..who.clone() };
        assert_eq!(dressed(&who, false).cut, "loose");
        // Every cut of the new heads needs a picture.
        for who in [&who, &older] {
            let lost = dressed(who, true);
            assert_eq!(lost.cut, if anew(&lost.from) { "shaved" } else { "curls" });
        }
        let who = Person { cut: "swept".into(), beard: "short".into(), ..who };
        let lost = dressed(&who, true);
        assert_eq!((lost.cut.as_str(), lost.beard.as_str(), dressed(&who, false).beard.as_str()), (if anew(&lost.from) { "shaved" } else { "swept" }, "short", "short"));
        assert_eq!(painted_hairs("page/mara-lying-crop"), Some(("streaks", 1.7)));
        assert_eq!(painted_hairs("page/mara-long"), None);
        // Strands on the page, strips in the world.
        for cut in ["crop", "pony", "beard", "full"] {
            let page = format!("page/mara2-own-{cut}-strands");
            assert_eq!(painted_hairs(&page), Some(("own-strands", 1.0)));
            assert_eq!(painted_hairs(&in_the_world(page.clone())), Some(("own-locks", 1.0)));
            // Switched off it is the older file with the older picture, in the world too.
            let old = as_before(page);
            assert_eq!((old.as_str(), painted_hairs(&old)), (format!("page/mara2-own-{cut}-before").as_str(), Some(("own-hairs", 1.0))));
            assert_eq!(in_the_world(old.clone()), old);
            assert!(!glb(&old).0["meshes"].as_array().unwrap().is_empty(), "{old}");
        }
        assert_eq!(as_before("page/mara2-own-curls-strands".into()), "page/mara2-own-curls");
        assert_eq!(painted_hairs("page/mara2-own-curls"), Some(("own-curls", 1.0)));
        // Under a hat it is the same hair with the switch off, in strips.
        assert_eq!(as_before("page/mara2-own-ponylow-strands".into()), "page/mara2-own-ponylow");
        assert_eq!(painted_hairs("page/mara2-own-ponylow"), Some(("own-locks", 1.0)));
        assert_eq!(in_the_world("page/mara-long".into()), "page/mara-long");
    }

    #[test]
    fn short_hair_has_no_room_under_a_hat() {
        let who = |cut: &str, hat: &str| Person { cut: cut.into(), hat: Garment { is: hat.into(), dye: None, worn: 0.5 }, ..default() };
        assert_eq!((dressed(&who("crop", "felt_hat"), false).cut, dressed(&who("crop", "no_hat"), false).cut, dressed(&who("pony", "beanie"), false).cut), ("shaved".to_string(), "crop".to_string(), "ponylow".to_string()));
        assert_eq!(dressed(&who("pony", "souwester"), false).cut, "shaved");
        assert!(pieces(&who("crop", "straw_hat")).iter().any(|p| p.called == "Hat_Straw"));
    }

    /// The numbers here and the files are made by two programs: the names tell whether they still agree.
    #[test]
    fn every_piece_is_in_its_file() {
        for (h, i) in (0..HEADS.len()).flat_map(|h| (0..22).map(move |i| (h, i))) {
            let wears = |is: &str| Garment { is: is.into(), dye: None, worn: 0.5 };
            let who = Person { from: HEADS[h].id.into(), cut: HAIR[i % HAIR.len()].id.into(), beard: BEARDS[i % 4].id.into(), top: wears(TOPS[i % 4].id), legs: wears(LEGS[i % 2].id), feet: wears(FEET[i / 11].id), hands: wears(HANDS[i % 2].id), hat: wears(HATS[i % 6].id), ..default() };
            let all = pieces(&who);
            assert!(all.len() >= 9);
            for piece in all {
                let (said, _) = glb(&piece.file);
                assert_eq!(said["meshes"][piece.shape]["primitives"][0]["material"], piece.paint, "{piece:?}");
                assert!(piece.called.is_empty() || said["nodes"].as_array().unwrap().iter().any(|n| n["name"] == piece.called && n["mesh"] == piece.shape), "{piece:?}");
            }
        }
    }

    /// Files are fetched for one who is dressed already: were they other ones than are put on, the page would wait for ever.
    #[test]
    fn whoever_is_dressed_already_stays_so() {
        for (cut, beard, hat) in HAIR.iter().flat_map(|c| BEARDS.iter().flat_map(move |b| HATS.iter().map(move |h| (c.id, b.id, h.id)))) {
            for (from, lost) in [("mara", false), ("mara", true), ("mara2", false), ("fisher", false), ("fisher2", false)] {
                let once = dressed(&Person { from: from.into(), cut: cut.into(), beard: beard.into(), hat: Garment { is: hat.into(), dye: None, worn: 0.5 }, ..default() }, lost);
                assert_eq!(dressed(&once, lost), once, "{from} {cut} {beard} {hat}");
            }
        }
    }

    #[test]
    fn a_head_made_anew_wears_its_own_hair_and_hats() {
        for (cut, beard, hat, many) in [("crop", "short", "no_hat", 2), ("bob", "full", "no_hat", 2), ("pony", "none", "no_hat", 1), ("swept", "none", "no_hat", 1), ("curls", "none", "no_hat", 1), ("shaved", "none", "felt_hat", 1)] {
            let who = Person { from: "mara2".into(), cut: cut.into(), beard: beard.into(), hat: Garment { is: hat.into(), dye: None, worn: 0.5 }, ..default() };
            let all = pieces(&who);
            assert_eq!(all.iter().filter(|p| matches!(p.follows, Follows::Own(_) | Follows::Tucked(_) | Follows::Hair(_) | Follows::Hat(_))).count(), many, "{cut} {beard} {hat}");
            for piece in all {
                assert_eq!(glb(&piece.file).0["meshes"][piece.shape]["primitives"][0]["material"], piece.paint, "{piece:?}");
            }
            assert_eq!(hairs_of(&who).contains(&"own-strands"), !["shaved", "swept"].contains(&cut), "{cut}");
        }
    }

    /// The few strands that throw the shadow bring only their own points along.
    #[test]
    fn a_shadow_is_a_small_part_of_the_hair() {
        // 500 ribbons of four points, each with a number of its own.
        let points: Vec<[f32; 3]> = (0..2000).map(|i| [i as f32, 0.0, 0.0]).collect();
        let says: Vec<[f32; 2]> = (0..2000).map(|i| [0.1, ((i / 4) as f32 * 0.618).fract()]).collect();
        let mut hair = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::MAIN_WORLD);
        hair.insert_attribute(Mesh::ATTRIBUTE_POSITION, points.clone());
        hair.insert_attribute(Mesh::ATTRIBUTE_UV_0, says.clone());
        hair.insert_indices(Indices::U32((0..500).flat_map(|s| [0, 1, 3, 0, 3, 2].map(|i| s * 4 + i)).collect()));
        let few = shade_of(&hair).unwrap();
        let (kept, many) = (few.count_vertices(), few.indices().unwrap().len());
        assert!((200..800).contains(&kept), "{kept}");
        assert_eq!((kept / 4 * 6, few.indices().unwrap().iter().max()), (many, Some(kept - 1)));
        // Each is where it was, and still of its own strand.
        let (Some(VertexAttributeValues::Float32x3(at)), Some(VertexAttributeValues::Float32x2(said))) = (few.attribute(Mesh::ATTRIBUTE_POSITION), few.attribute(Mesh::ATTRIBUTE_UV_0)) else { panic!() };
        assert!(at.iter().zip(said).all(|(p, s)| says[p[0] as usize] == *s));
        // Folded open on the head a strand is next to nothing wide; its shadow is half a millimetre.
        let mut line = Mesh::new(bevy::mesh::PrimitiveTopology::LineList, bevy::asset::RenderAssetUsages::MAIN_WORLD);
        line.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 1.6, 0.0], [0.0, 1.5, 0.0]]);
        line.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 2]);
        line.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.1, 0.0]; 2]);
        line.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0; 4]; 2]);
        let wide = |m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).map(|p| (p[0][0] - p[1][0]).abs()).unwrap();
        let strand = unfolded(&line).unwrap();
        assert!(wide(&strand) < 0.0001 && (wide(&shade_of(&strand).unwrap()) - 0.0005).abs() < 0.00005);
    }

    #[test]
    fn strands_are_kept_for_two_people_only() {
        let of = |head: &str, cut: &str| (format!("page/mara2-own-{cut}{STRANDS}"), 0, Follows::Own(head.into()));
        let hat = ("hats".to_string(), 0, Follows::Own("a".into()));
        let (mut slots, mut lately) = (HashMap::default(), vec![]);
        slots.insert(hat.clone(), Slot::Lost);
        for head in ["a", "b", "b", "c", "d"] {
            let now = of(head, "curls");
            // What is being shaped for `b` stays until that is done.
            let_go(&mut slots, &mut lately, vec![now.clone()], &[of("b", "curls")]);
            slots.insert(now, Slot::Lost);
        }
        let left = |head| slots.contains_key(&of(head, "curls"));
        assert_eq!((left("a"), left("b"), left("c"), left("d"), slots.contains_key(&hat)), (false, true, true, true, true));
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(setup).initialize(&mut world);
        _ = IntoSystem::into_system(open_room).initialize(&mut world);
        _ = IntoSystem::into_system(fetch).initialize(&mut world);
        _ = IntoSystem::into_system(shape).initialize(&mut world);
        _ = IntoSystem::into_system(look).initialize(&mut world);
    }
}
