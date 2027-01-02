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
use super::folk::{FEET, GROWN_ON, HAIR as CUTS, HANDS, HATS, LEGS, Person, anew, before, stranded};
use super::flesh::{Grows, InSocket, SkinOf, LIGHTS, NEAR};
use super::skin::{Layers, Painted, Wish, layers_of, paint, skin_tone, strands};
use super::kit::{Follows, Goes, Kit, KitFile, KitLoader, Part};
use super::strands::{Hung, Strands, StrandsFile, StrandsLoader};
use super::someone::{BEARDS, HEADS, Style, TOPS, linear, Tone};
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
/// the right one round a ball and a left glove for when a gloved right hand holds something.
pub(super) fn more_hands(who: &Person) -> Vec<Piece> {
    let hand = |shape, paint, called, dye, rough| Piece { file: WARDROBE.into(), shape, paint, called, follows: Follows::Dress, dye, rough: Some(rough) };
    if who.hands.is == "leather_gloves" {
        return vec![hand(5, 2, "Glove_Grip_L", Dye::None, 0.80), hand(6, 2, "Glove_Grip_R", Dye::None, 0.80)];
    }
    vec![hand(16, 3, "Hand_Grip_L", Dye::Hand, 0.55), hand(17, 3, "Hand_Grip_R", Dye::Hand, 0.55), hand(23, 3, "Hand_Ball_R", Dye::Hand, 0.55), hand(7, 2, "Glove_Rest_L", Dye::None, 0.80)]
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
        let (file, follows) = if own_hair { (single(format!("page/{GROWN_ON}-{file}")), Follows::Own(who.from.clone())) } else { (format!("{own}-{file}"), hair()) };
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
            wear(WAISTCOAT, 1, "Top_Waistcoat", Dye::Top(TWEED), 0.92);
        }
        _ => wear(11, 1, "Top_Gansey", Dye::Top(WOOL), 0.92),
    }
    all
}

/// Its place among the shapes of the wardrobe.
const WAISTCOAT: usize = 14;

/// Which shape it is, whatever colour it has.
type Key = (String, usize, Follows);

fn key(p: &Piece) -> Key {
    (p.file.clone(), p.shape, p.follows.clone())
}

/// A piece on its way from the file to somebody's body.
enum Slot {
    /// And what lies over it, if that hides a good part of it.
    Comes(Handle<Mesh>, Handle<StandardMaterial>, Option<Handle<Mesh>>),
    Tied(Task<Option<(Part, Mesh)>>, Handle<StandardMaterial>),
    Ready(Fit, Handle<StandardMaterial>),
    /// Not as it should be: left out, and said once.
    Lost,
}

/// A piece as it fits anybody.
#[derive(Clone)]
enum Fit {
    Whole(Arc<(Part, Mesh)>),
    Strands(Arc<Strands>),
}

/// Single strands for the card: the heaps of them, and the few that throw their shadow.
#[derive(Clone)]
struct Heaps(Vec<Handle<Mesh>>, Handle<Mesh>);

/// Somebody shaped, whose hair is on its way to the card, some of it with each picture. Until all of it is there, whoever stood there stays.
struct Hanging {
    done: Shaped,
    /// What is still here, the last first.
    left: Vec<(Handle<Mesh>, Mesh)>,
    hair: HashMap<Key, Heaps>,
    /// Which of it is new: it counts as lying on the card once all of it does. The page may be shut before.
    new: Vec<Key>,
}

/// So many bytes of it go to the card in one picture: two milliseconds or so.
const AT_ONCE: usize = 6 << 20;
/// So many heads of hair stay on the card, the one that is seen among them: who goes back to a style of before sees it at once.
const HEADS_OF_HAIR: usize = 3;
/// Megabytes free in the whole machine: from so many on other heads are read ahead, and under so many they are let go.
const AMPLE: u64 = 2048;
const SHORT: u64 = 1024;
/// So many painted skins, some fourteen megabytes each.
const COATS: usize = 4;

enum Coat {
    /// From the files, and those that were taken from there already: some of them with each picture, for they are large.
    Comes(Vec<Handle<Image>>, Vec<Image>),
    Read(Task<Option<Layers>>),
    Ready(Arc<Layers>),
    /// Then it stays as it is painted in the file of the head.
    Lost,
}

/// The painted hairs of loose locks.
enum Locks {
    Come,
    Made(Task<Option<Image>>),
    Ready(Handle<Image>),
    Lost,
}

/// A piece as somebody wears it.
struct Worn {
    entity: Entity,
    shape: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
}

pub(super) struct Shaped {
    who: Person,
    pub(super) painted: Option<(Wish, Painted)>,
    /// None: its shape is as it was.
    pub(super) pieces: Vec<(Piece, Option<Mesh>)>,
    /// Single strands, which have no one shape.
    hair: Vec<(Key, Hung)>,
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
    /// The heads looked at last, the newest at the end: once the page is shut only their skins are kept, each is some thirty megabytes.
    lately: Vec<String>,
    /// The styles of single strands that were read: they are the same on every head.
    styles: HashMap<String, Handle<StrandsFile>>,
    /// Hair that is on the card, and on whom it lies there as it should: the newest at the end.
    hung: Vec<(Key, Person, Heaps)>,
    hanging: Option<Hanging>,
    /// How many of `ahead` have been fetched, and for which head and cut.
    ahead: (String, String, usize),
    /// How many megabytes the whole machine has free, and when that was asked.
    free: Option<(std::time::Instant, u64)>,
    /// What skin and eyes look like now: the skin, its relief, the eyes.
    coat: Option<(Wish, [Handle<Image>; 3])>,
    /// The last ones, that one among them: who takes a hat off again waits for no paint.
    coats: Vec<(Wish, [Handle<Image>; 3])>,
    /// The color their hair was given at once, while the skin beneath is still being painted to match.
    dyed: Option<Tone>,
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
        let Self { kit, slots, layers, strands, shine, lately, styles, hung, ahead, coat, coats, .. } = self;
        Self { kit, slots, layers, strands, shine, lately, styles, hung, ahead, coat, coats, large, left: large.is_none().then_some(now), eyes: 1.604, high: 1.72, ..default() }
    }

    /// Whether there is room for heads nobody has asked for yet.
    fn has_room(&self) -> bool {
        self.free.is_some_and(|(_, free)| free >= AMPLE)
    }

    /// When the machine runs short, only the skin of the head that is seen stays: another is read when it is clicked.
    fn make_room(&mut self, head: &str) {
        if self.free.is_some_and(|(_, free)| free < SHORT) {
            self.layers.retain(|h, _| h == head);
            self.shine.retain(|h, _| h == head);
        }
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
        app.init_asset::<KitFile>().init_asset_loader::<KitLoader>().init_asset::<StrandsFile>().init_asset_loader::<StrandsLoader>().init_resource::<Bench>().init_resource::<Cloths>().add_systems(Update, weave).add_systems(Startup, setup).add_systems(Update, (heads, open_room, fetch, shape, look).chain().in_set(super::studio::Sitting));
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
    who.parts.values_mut().for_each(|head| *head = super::folk::drawn(head).into());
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
        if wanted != Some(true) {
            let Bench { lately, layers, shine, .. } = &mut *bench;
            layers.retain(|head, _| lately.contains(head));
            shine.retain(|head, _| lately.contains(head));
            bench.ahead = default();
        }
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

/// Megabytes the whole machine has free. None where it does not say.
fn free() -> Option<u64> {
    let said = std::fs::read_to_string("/proc/meminfo").ok()?;
    Some(said.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.split_whitespace().next()?.parse::<u64>().ok())? / 1024)
}

/// What somebody else would wear whom one click makes of this one: read while nobody waits for it. The other heads come last: they are the most.
fn ahead(who: &Person, n: usize) -> Option<Person> {
    let mut who = who.clone();
    let mut n = n;
    let mut of = |all: &[Style], into: &mut String| {
        let there = n < all.len();
        if there {
            *into = all[n].id.into();
        }
        n = n.wrapping_sub(all.len());
        there
    };
    let found = of(&CUTS, &mut who.cut) || of(&BEARDS, &mut who.beard) || of(&HATS, &mut who.hat.is) || of(&TOPS, &mut who.top.is) || of(&LEGS, &mut who.legs.is) || of(&FEET, &mut who.feet.is) || of(&HANDS, &mut who.hands.is);
    if let Some(head) = HEADS.get(n).filter(|_| !found) {
        who.from = head.id.into();
        return Some(who);
    }
    found.then_some(who)
}

/// Reads the skin of a head, a step further with every picture. Whether it is there, or will never be.
fn skin_of(bench: &mut Bench, head: &str, assets: &AssetServer, images: &Assets<Image>) -> bool {
    let coat = bench.layers.entry(head.to_owned()).or_insert_with(|| Coat::Comes(layers_of(head).map(|l| numbers(assets, format!("things/people/skin/{head}-{l}.png"))).collect(), vec![]));
    let shine = bench.shine.entry(head.to_owned()).or_insert_with(|| shines(assets, head));
    if let Coat::Read(task) = coat {
        if let Some(read) = check_ready(task) {
            *coat = read.map_or(Coat::Lost, |l| Coat::Ready(Arc::new(l)));
        }
    } else if let Coat::Comes(all, taken) = coat {
        if all.iter().chain([&*shine]).any(|h| assets.load_state(h).is_failed()) {
            warn!("the skin of {} cannot be read: it stays as it was painted", head);
            *coat = Coat::Lost;
        } else if all.iter().chain([&*shine]).all(|h| images.contains(h)) {
            let mut much = 0;
            while much < AT_ONCE && let Some(next) = all.get(taken.len()).and_then(|h| images.get(h)) {
                much += next.data.as_ref().map_or(0, Vec::len);
                taken.push(next.clone());
            }
            if taken.len() == all.len() {
                let taken = std::mem::take(taken);
                *coat = Coat::Read(AsyncComputeTaskPool::get().spawn(async move { Layers::read(&taken.iter().collect::<Vec<_>>()) }));
            }
        }
    }
    matches!(coat, Coat::Ready(_) | Coat::Lost)
}

/// Reads the pieces that are asked for and ties them to the body.
fn fetch(figure: Res<Figure>, assets: Res<AssetServer>, (meshes, styles): (Res<Assets<Mesh>>, Res<Assets<StrandsFile>>), (kits, mut paints): (Res<Assets<KitFile>>, ResMut<Assets<StandardMaterial>>), mut images: ResMut<Assets<Image>>, mut bench: ResMut<Bench>) {
    let bench = &mut *bench;
    let Some(who) = figure.sits.as_ref().or(figure.portrait.as_ref()).map(|who| dressed(who, bench.lost_hairs())) else { return };
    let who = &who;
    if bench.lately.last() != Some(&who.from) {
        lately(&mut bench.lately, &who.from);
    }
    if bench.free.is_none_or(|(asked, _)| asked.elapsed().as_secs_f32() > 1.0) {
        bench.free = Some((std::time::Instant::now(), free().unwrap_or(u64::MAX)));
        bench.make_room(&who.from);
    }
    skin_of(bench, &who.from, &assets, &images);
    for name in ["strands", "streaks", "own-hairs", "own-curls", "own-locks", "own-strands"] {
        let busy = bench.strands.values().any(|(_, card)| matches!(card, Locks::Made(_)));
        let (file, card) = bench.strands.entry(name).or_insert_with(|| (numbers(&assets, format!("things/people/page/{name}.png")), Locks::Come));
        if let Locks::Made(task) = card {
            if let Some(made) = check_ready(task) {
                *card = made.map_or(Locks::Lost, |i| Locks::Ready(images.add(i)));
            }
        }
        if matches!(card, Locks::Come) {
            if let Some(read) = images.get(&*file) {
                if !busy {
                    let read = read.clone();
                    *card = Locks::Made(AsyncComputeTaskPool::get().spawn(async move { strands(&read) }));
                }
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
    let mut all = pieces(who);
    // Once they stand there and nothing is being made, what the next click may want: one after the other.
    let idle = bench.large == Some(true) && bench.seen && bench.work.is_none() && bench.hanging.is_none() && all.iter().all(|p| matches!(bench.slots.get(&key(p)), Some(Slot::Ready(..) | Slot::Lost)));
    if (&bench.ahead.0, &bench.ahead.1) != (&who.from, &who.cut) {
        bench.ahead = (who.from.clone(), who.cut.clone(), 0);
    }
    if idle && let Some(other) = ahead(who, bench.ahead.2).map(|other| dressed(&other, bench.lost_hairs())).filter(|other| other.from == who.from || bench.has_room()) {
        all = pieces(&other);
        if skin_of(bench, &other.from, &assets, &images) && all.iter().all(|p| matches!(bench.slots.get(&key(p)), Some(Slot::Ready(..) | Slot::Lost))) {
            bench.ahead.2 += 1;
        }
    }
    for piece in all {
        if piece.file.ends_with(STRANDS) {
            let read = bench.styles.entry(piece.file.clone()).or_insert_with(|| assets.load(format!("things/people/{}.glb", piece.file)));
            let slot = bench.slots.entry(key(&piece));
            if let Some(strands) = styles.get(&*read) {
                // As it is in the file, where nothing else is said of it.
                slot.or_insert_with(|| Slot::Ready(Fit::Strands(strands.0.clone()), paints.add(StandardMaterial { perceptual_roughness: 0.5, ..default() })));
            } else if assets.load_state(&*read).is_failed() {
                slot.or_insert_with(|| {
                    warn!("{} {} cannot be read: left out", piece.file, piece.called);
                    Slot::Lost
                });
            }
            continue;
        }
        let slot = bench.slots.entry(key(&piece)).or_insert_with(|| {
            let file = format!("things/people/{}.glb", piece.file);
            let shape = |mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(file.clone()));
            Slot::Comes(shape(piece.shape), assets.load(format!("{file}#Material{}/std", piece.paint)), (piece.called == "Top_Shirt_Under").then(|| shape(WAISTCOAT)))
        });
        match slot {
            Slot::Comes(mesh, paint, over) => {
                if assets.load_state(&*mesh).is_failed() || over.as_ref().is_some_and(|o| assets.load_state(o).is_failed()) || assets.load_state(&*paint).is_failed() {
                    warn!("{} {} cannot be read: left out", piece.file, piece.called);
                    *slot = Slot::Lost;
                } else if let (Some(kit), Some(mesh), true) = (&kit, meshes.get(&*mesh), assets.is_loaded_with_dependencies(&*paint)) {
                    let over = match over {
                        Some(over) => match meshes.get(&*over) {
                            Some(over) => Some(over.clone()),
                            None => continue,
                        },
                        None => None,
                    };
                    let (kit, mut mesh, follows, called) = (kit.clone(), mesh.clone(), piece.follows.clone(), piece.called);
                    *slot = Slot::Tied(AsyncComputeTaskPool::get().spawn(async move {
                        if let Some(over) = over {
                            super::layers::leave_out((called, &mut mesh), ("Top_Waistcoat", &over));
                        }
                        tied(&kit, mesh, follows)
                    }), paint.clone());
                }
            }
            Slot::Tied(task, paint) => {
                if let Some(done) = check_ready(task) {
                    if done.is_none() {
                        warn!("{} {} has no shape one could move: left out", piece.file, piece.called);
                    }
                    *slot = done.map_or(Slot::Lost, |part| Slot::Ready(Fit::Whole(Arc::new(part)), paint.clone()));
                }
            }
            Slot::Ready(..) | Slot::Lost => {}
        }
    }
}

pub(super) fn tied(kit: &Kit, mut mesh: Mesh, follows: Follows) -> Option<(Part, Mesh)> {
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

/// Whether all that lies on a head lies the same on both.
fn same_shape_as(a: &Person, b: &Person) -> bool {
    a.body == b.body && a.from == b.from && a.with == b.with && a.mix == b.mix && a.parts == b.parts && a.face == b.face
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
        _ => same_shape_as(a, b),
    }
}

pub(super) fn work_out(kit: &Kit, who: Person, parts: Vec<(Piece, Option<Arc<(Part, Mesh)>>)>, layers: Option<Arc<Layers>>, before: Option<Wish>) -> Option<Shaped> {
    fitted(kit, who, parts.into_iter().map(|(piece, part)| (piece, part.map(Fit::Whole))).collect(), layers, before)
}

fn fitted(kit: &Kit, who: Person, parts: Vec<(Piece, Option<Fit>)>, layers: Option<Arc<Layers>>, before: Option<Wish>) -> Option<Shaped> {
    let begun = std::time::Instant::now();
    let wish = Wish::of(&who);
    let new = layers.filter(|_| before.as_ref() != Some(&wish));
    // The skin is painted beside the shaping: one click waits for the slower of them, not for both.
    let (painted, shaped) = std::thread::scope(|s| {
        let painted = new.map(|l| {
            let (wish, before) = (&wish, before.as_ref());
            s.spawn(move || paint(&l, wish, before))
        });
        let shaped = shapes(kit, &who, parts);
        (painted.map(|p| p.join().expect("skin should be painted")), shaped)
    });
    let (goes, pieces, hair) = shaped?;
    Some(Shaped { eyes: goes.eyes_at(), high: goes.high(), who, painted: painted.map(|p| (wish, p)), pieces, hair, took: begun.elapsed().as_secs_f32() * 1000.0 })
}

/// Each piece as it lies on this person, and their hair.
#[allow(clippy::type_complexity)]
fn shapes(kit: &Kit, who: &Person, parts: Vec<(Piece, Option<Fit>)>) -> Option<(Goes, Vec<(Piece, Option<Mesh>)>, Vec<(Key, Hung)>)> {
    let goes = kit.goes(who)?;
    let mut hair = vec![];
    let pieces: Vec<_> = parts
        .into_iter()
        .map(|(piece, part)| {
            let part = match part {
                Some(Fit::Whole(part)) => part,
                Some(Fit::Strands(strands)) => {
                    hair.push((key(&piece), strands.hung(kit, &goes, &piece.follows)));
                    return (piece, None);
                }
                None => return (piece, None),
            };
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
    Some((goes, pieces, hair))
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
        if let Some(mut done) = done {
            let (mut left, mut hair, mut new) = (vec![], HashMap::new(), vec![]);
            // What lies on the card as it should from before is only put on again.
            for (key, who, heaps) in &bench.hung {
                if done.pieces.iter().any(|(p, _)| self::key(p) == *key && same_shape(p, who, &done.who)) {
                    hair.insert(key.clone(), heaps.clone());
                }
            }
            for (key, hung) in std::mem::take(&mut done.hair) {
                let mut add = |mesh| {
                    let place = meshes.reserve_handle();
                    left.push((place.clone(), mesh));
                    place
                };
                let heaps = Heaps(hung.heaps.into_iter().map(&mut add).collect(), add(hung.shade));
                new.push(key.clone());
                hair.insert(key, heaps);
            }
            bench.hanging = Some(Hanging { done, left, hair, new });
        }
    }
    if let Some(hanging) = &mut bench.hanging {
        let mut sent = 0;
        while sent < AT_ONCE && let Some((place, mesh)) = hanging.left.pop() {
            sent += mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
            _ = meshes.insert(place.id(), mesh);
        }
    }
    if let Some(Hanging { done, hair, new, .. }) = bench.hanging.take_if(|h| h.left.is_empty()) {
        for key in new {
            // One of each style and head: a slider that is drawn makes many.
            bench.hung.retain(|h| h.0 != key);
            bench.hung.push((key.clone(), done.who.clone(), hair[&key].clone()));
        }
        (bench.eyes, bench.high, bench.seen) = (done.eyes, done.high, true);
        bench.since = time.elapsed_secs();
        figure.shown = Some((done.who.clone(), done.took));
        // Two heads of hair of one person, on the head and on the chin, count as one.
        while bench.hung.len() > HEADS_OF_HAIR && let Some(i) = bench.hung.iter().position(|h| !hair.contains_key(&h.0)) {
            bench.hung.remove(i);
        }
        put_on(&mut commands, (&mut cloths, &assets), bench, *sitter, (done, hair), &mut meshes, &mut paints, &mut images);
    }
    // Another color of hair is only paint: the strands have it in this picture, the scalp beneath them when it is painted.
    // After `put_on`: what was worked out for the click before has the color of then.
    if let Some((was, _)) = &figure.shown {
        let now = bench.dyed.unwrap_or(was.hair);
        if who.hair != now && who.from == was.from {
            let times = linear(who.hair) / linear(now).max(Vec3::splat(1e-4));
            for worn in pieces(was).iter().filter(|p| p.dye == Dye::Hair).filter_map(|p| bench.worn.get(&key(p))) {
                if let Some(mut paint) = paints.get_mut(&worn.paint) {
                    let c = paint.base_color.to_linear();
                    paint.base_color = Color::linear_rgba(c.red * times.x, c.green * times.y, c.blue * times.z, c.alpha);
                }
            }
            bench.dyed = Some(who.hair);
        }
    }
    if bench.work.is_none() && bench.hanging.is_none() && bench.asked.as_ref() != Some(&who) {
        let Some(kit) = bench.kit.as_ref().and_then(|k| kits.get(k)).map(|k| k.0.clone()) else { return };
        let mut parts = vec![];
        for piece in pieces(&who) {
            match bench.slots.get(&key(&piece)) {
                Some(Slot::Ready(part, _)) => {
                    let stays = bench.worn.contains_key(&key(&piece)) && figure.shown.as_ref().is_some_and(|(was, _)| same_shape(&piece, was, &who))
                        || bench.hung.iter().any(|(k, was, _)| *k == key(&piece) && same_shape(&piece, was, &who));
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
        let wish = Wish::of(&who);
        let before = if bench.coats.iter().any(|c| c.0 == wish) { Some(wish) } else { bench.coat.as_ref().map(|c| c.0.clone()) };
        bench.asked = Some(who.clone());
        bench.work = Some(AsyncComputeTaskPool::get().spawn(async move { fitted(&kit, who, parts, layers, before) }));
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
fn put_on(commands: &mut Commands, (cloths, assets): (&mut Cloths, &AssetServer), bench: &mut Bench, sitter: Entity, (done, hair): (Shaped, HashMap<Key, Heaps>), meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) {
    if let Some((wish, new)) = done.painted {
        let relief = new.relief.map(|r| images.add(r)).or_else(|| bench.coat.as_ref().map(|c| c.1[1].clone())).unwrap_or_default();
        let coat = (wish, [images.add(new.skin), relief, images.add(new.eye)]);
        bench.coats.push(coat.clone());
        bench.coats.drain(..bench.coats.len().saturating_sub(COATS));
        bench.coat = Some(coat);
    } else if let Some(i) = bench.coats.iter().position(|c| c.0 == Wish::of(&done.who)) {
        // The newest at the end.
        let coat = bench.coats.remove(i);
        bench.coats.push(coat.clone());
        bench.coat = Some(coat);
    }
    bench.dyed = None;
    let coat = bench.coat.as_ref().filter(|_| matches!(bench.layers.get(&done.who.from), Some(Coat::Ready(_)))).map(|c| &c.1);
    let keys: Vec<Key> = done.pieces.iter().map(|(p, _)| key(p)).collect();
    bench.worn.retain(|k, worn| {
        // Strands that come anew are other things on the card, those of before go with their heaps.
        let stays = keys.contains(k) && hair.get(k).is_none_or(|h| h.1 == worn.shape);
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
                _ = meshes.insert(worn.shape.id(), mesh);
            }
            if paints.get(&worn.paint).is_some_and(|was| was.base_color != paint.base_color || was.base_color_texture != paint.base_color_texture || was.normal_map_texture != paint.normal_map_texture) {
                _ = paints.insert(worn.paint.id(), paint);
            }
        } else if let Some(Heaps(heaps, few)) = hair.get(&key) {
            let paint = paints.add(paint);
            let entity = commands.spawn((ChildOf(sitter), Transform::default(), Visibility::default())).id();
            for heap in heaps {
                for round in [NEAR, LIGHTS] {
                    commands.spawn((ChildOf(entity), LAYER, NoFrustumCulling, NotShadowCaster, Mesh3d(heap.clone()), Transform::default(), SkinOf(paint.clone()), Grows(true, round)));
                }
            }
            commands.spawn((ChildOf(entity), RenderLayers::layer(SHADE), NoFrustumCulling, Mesh3d(few.clone()), MeshMaterial3d(paint.clone()), Transform::default()));
            bench.worn.insert(key, Worn { entity, shape: few.clone(), paint });
        } else if let Some(mesh) = mesh {
            let (shape, paint) = (meshes.add(mesh), paints.add(paint));
            let entity = commands.spawn((ChildOf(sitter), LAYER, NoFrustumCulling, Mesh3d(shape.clone()), Transform::default())).id();
            match piece.dye {
                Dye::Skin => commands.entity(entity).insert(SkinOf(paint.clone())),
                Dye::Eye => commands.entity(entity).insert((SkinOf(paint.clone()), InSocket)),
                Dye::Hair if let Some((name, _)) = painted_hairs(&piece.file) => commands.entity(entity).insert((SkinOf(paint.clone()), Grows(name.starts_with("own"), 0.0))),
                _ => commands.entity(entity).insert(MeshMaterial3d(paint.clone())),
            };
            bench.worn.insert(key, Worn { entity, shape, paint });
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

    /// The page with a person whose hair, four heaps of four megabytes and a shadow, is just worked out, and goes to the card.
    fn sending(who: &Person, asks: &Person) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<KitFile>().init_resource::<Cloths>();
        app.add_systems(Startup, super::super::studio::setup).add_systems(Update, shape);
        let long = |points: usize| Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; points]);
        let made = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let hair: Vec<_> = pieces(who).into_iter().filter(|p| p.dye == Dye::Hair).collect();
        let hung = hair.iter().map(|p| (key(p), Hung { heaps: (0..4).map(|_| long(350_000)).collect(), shade: long(3) })).collect();
        let slots = hair.iter().map(|p| (key(p), Slot::Ready(Fit::Strands(Arc::new(Strands::default())), made.clone()))).collect();
        let done = Shaped { who: who.clone(), painted: None, pieces: hair.into_iter().map(|p| (p, None)).collect(), hair: hung, eyes: 1.6, high: 1.7, took: 0.0 };
        app.insert_resource(Bench { slots, hanging: None, work: Some(AsyncComputeTaskPool::get().spawn(async move { Some(done) })), asked: Some(who.clone()), ..default() });
        app.insert_resource(Figure { picture: default(), sits: Some(asks.clone()), turn: 0.0, near: 1.0, day: true, portrait: None, shown: None, stands: false, ready: false });
        app.world_mut().spawn(Sitter);
        app
    }

    fn cropped(hair: Tone) -> Person {
        dressed(&Person { from: "mara".into(), cut: "crop".into(), beard: "none".into(), hair, ..default() }, false)
    }

    #[test]
    fn a_page_shut_while_hair_is_sent_does_not_take_it_for_sent() {
        let who = cropped([20, 17, 15]);
        let mut app = sending(&who, &who);
        while app.world().resource::<Bench>().hanging.is_none() {
            app.update();
        }
        let all_there = |app: &App| app.world().resource::<Bench>().hung.iter().all(|(.., h)| h.0.iter().chain([&h.1]).all(|m| app.world().resource::<Assets<Mesh>>().contains(m)));
        assert!(!app.world().resource::<Bench>().hanging.as_ref().unwrap().left.is_empty(), "some of it waits for the next picture");
        assert!(all_there(&app));
        let mut bench = app.world_mut().resource_mut::<Bench>();
        *bench = std::mem::take(&mut *bench).without_room(Some(false), 1.0);
        assert!(bench.hung.is_empty() && bench.hanging.is_none() && bench.asked.is_none());
        // Left alone it is there, and counts.
        let mut app = sending(&who, &who);
        while app.world().resource::<Figure>().shown.is_none() {
            app.update();
        }
        assert!(all_there(&app) && app.world().resource::<Bench>().hung.len() == 1);
    }

    #[test]
    fn another_color_is_not_lost_when_the_click_before_is_done() {
        let (black, red) = (cropped([20, 17, 15]), cropped([150, 62, 30]));
        let mut app = sending(&black, &red);
        while app.world().resource::<Figure>().shown.is_none() {
            app.update();
        }
        // In the very picture in which the black hair is put on.
        let bench = app.world().resource::<Bench>();
        let piece = pieces(&red).into_iter().find(|p| p.dye == Dye::Hair).unwrap();
        let is = app.world().resource::<Assets<StandardMaterial>>().get(&bench.worn[&key(&piece)].paint).unwrap().base_color.to_linear().to_vec3();
        let mut should = StandardMaterial::default();
        colour(&piece, &red, &mut should, None, None, None, None);
        let should = should.base_color.to_linear().to_vec3();
        assert!(is.distance(should) < 1e-3 * should.length(), "{is} and not {should}");
    }

    #[test]
    fn other_heads_are_read_only_while_there_is_room() {
        let with = |free: u64| {
            let mut bench = Bench { free: Some((std::time::Instant::now(), free)), ..default() };
            for head in ["mara2", "ruth2", "bram2"] {
                bench.layers.insert(head.into(), Coat::Lost);
                bench.shine.insert(head.into(), default());
            }
            bench.make_room("ruth2");
            (bench.has_room(), bench.layers.len(), bench.shine.len(), bench.layers.contains_key("ruth2"))
        };
        assert_eq!(with(9000), (true, 3, 3, true));
        assert_eq!(with(1500), (false, 3, 3, true));
        assert_eq!(with(900), (false, 1, 1, true));
        assert!(!Bench::default().has_room(), "nobody has asked yet");
        assert!(free().is_some_and(|mb| mb > 10 && mb < 10_000_000));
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
            assert_eq!(all.iter().filter(|p| matches!(p.follows, Follows::Own(_) | Follows::Hair(_) | Follows::Hat(_))).count(), many, "{cut} {beard} {hat}");
            for piece in all {
                assert_eq!(glb(&piece.file).0["meshes"][piece.shape]["primitives"][0]["material"], piece.paint, "{piece:?}");
            }
            assert_eq!(hairs_of(&who).contains(&"own-strands"), !["shaved", "swept"].contains(&cut), "{cut}");
        }
    }

    /// Everything one click can ask for is read ahead, and then there is an end to it.
    #[test]
    fn what_the_next_click_wants_is_read_ahead() {
        let who = Person { from: "mara2".into(), ..default() };
        let all: Vec<_> = (0..).map_while(|n| ahead(&who, n)).collect();
        assert_eq!(all.len(), CUTS.len() + BEARDS.len() + HATS.len() + TOPS.len() + LEGS.len() + FEET.len() + HANDS.len() + HEADS.len());
        assert!(all.iter().any(|w| w.cut == "curls") && all.iter().any(|w| w.beard == "full") && all.iter().any(|w| w.hat.is == "straw_hat") && all.iter().any(|w| w.hands.is == "leather_gloves"));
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
