//! Somebody as a small file of choices (docs/people-kit.md). The one who plays is such a file, and so is everybody
//! else: the character page is its editor, `kit.rs` makes the shape of it, `figure.rs` draws it.
//!
//! No file is ever refused. What is missing is as it was modelled, what is unknown is left out, and what is too
//! much is brought back to the bound.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

use super::someone::{BEARDS, CUTS, HAIRS, HEADS, SKINS, Someone, Style, TOPS, Tone, named};

/// The heads made anew, with a skin like life: whose they are, and what their files and their shape in the kit are called.
/// On a card stands the older name, so that a game without them reads it too. Switch `real_skins`.
pub const ANEW: [(&str, &str); 3] = [("mara", "mara2"), ("sailor", "sailor2"), ("fisher", "fisher2")];
/// Who came later: there is no older one of them, and hair, hats and body they have from the second named here.
pub const LATER: [(&str, &str); 8] = [("june", "mara"), ("edda", "mara"), ("ruth", "mara"), ("bram", "sailor"), ("silas", "sailor"), ("ines", "mara"), ("finn", "sailor"), ("otis", "fisher")];
/// Whether the switch is on: `real`.
pub static REAL_SKINS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether eyes stay clear some metres off: `skin.rs`.
pub static CLEAR_EYES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether one can have eyes, nose, mouth, ears or jaw of another head: `PARTS`.
pub static FACE_PARTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Which cuts are single strands on the page, a bit each in this order, and after them the beards; switched off they look as they did
/// before, there and in the world. Switches `strands_...`.
const STRANDED_CUTS: [&str; 3] = ["crop", "pony", "curls"];
static STRANDED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0b1111);

/// Whether this cut, or beard, is drawn strand by strand on the page.
pub fn stranded(cut: &str) -> bool {
    let cut = if cut == "ponylow" { "pony" } else { cut };
    let at = STRANDED_CUTS.iter().position(|c| *c == cut).unwrap_or(STRANDED_CUTS.len());
    STRANDED.load(std::sync::atomic::Ordering::Relaxed) >> at & 1 == 1
}

/// The switches, for whoever is not handed them.
pub fn real(switches: &crate::switches::Switches) {
    REAL_SKINS.store(switches.on("real_skins"), std::sync::atomic::Ordering::Relaxed);
    CLEAR_EYES.store(switches.on("clear_eyes"), std::sync::atomic::Ordering::Relaxed);
    crate::world::bones::LID_SHADE.store(switches.on("lid_shade"), std::sync::atomic::Ordering::Relaxed);
    FACE_PARTS.store(switches.on("face_parts"), std::sync::atomic::Ordering::Relaxed);
    crate::world::hollows::ON.store(switches.on("face_hollows"), std::sync::atomic::Ordering::Relaxed);
    crate::world::bones::SOFT_LASHES.store(switches.on("soft_lashes"), std::sync::atomic::Ordering::Relaxed);
    let strands = [switches.on("strands_crop"), switches.on("strands_pony"), switches.on("strands_curls"), switches.on("strands_beards")];
    STRANDED.store(strands.iter().enumerate().map(|(i, on)| u8::from(*on) << i).sum(), std::sync::atomic::Ordering::Relaxed);
}

/// The head our short hair, beard and brows were made on (`blender/people/kit`). All others made anew wear them too, carried over.
pub const GROWN_ON: &str = "mara2";

pub fn anew(head: &str) -> bool {
    ANEW.iter().any(|(_, new)| *new == head) || LATER.iter().any(|(new, _)| *new == head)
}

/// The older head a new one takes the place of: hair and hats were made for that one.
pub fn before(head: &str) -> &str {
    LATER.iter().find(|(new, _)| *new == head).map(|(_, like)| *like).or_else(|| ANEW.iter().find(|(_, new)| *new == head).map(|(id, _)| *id)).unwrap_or(head)
}

/// So many people are kept side by side.
pub const MOST: usize = 8;

/// Something one wears: which, the colour it was dyed if it is not as it was made, and how worn it is, 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Garment {
    pub is: String,
    pub dye: Option<Tone>,
    pub worn: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub name: String,
    /// `Head::id`: whose face the sliders begin from.
    pub from: String,
    /// Another head that is mixed in, by its shape, and how much of it: 0 none, 1 all. Empty: nobody.
    pub with: String,
    pub mix: f32,
    /// Parts of the face that are another head's, by their shape: `PARTS` and `Head::id`.
    pub parts: BTreeMap<String, String>,
    /// Sliders that are not in the middle, -1 to 1, by their names in the kit.
    pub face: BTreeMap<String, f32>,
    pub body: BTreeMap<String, f32>,
    pub skin: Tone,
    /// `SKIN`, 0 to 1, where it is not as the head was modelled.
    pub skin_is: BTreeMap<String, f32>,
    /// Of the eyes, if not as modelled.
    pub eyes: Option<Tone>,
    pub hair: Tone,
    pub cut: String,
    pub beard: String,
    pub top: Garment,
    pub legs: Garment,
    pub feet: Garment,
    pub hands: Garment,
    pub hat: Garment,
}

/// How the skin is: the name in a file, and how the page calls it. In the order of `skin.rs`.
pub const SKIN: [(&str, &str); 6] = [("redness", "Redness"), ("freckles", "Freckles"), ("wrinkles", "Wrinkles"), ("tired", "Tired eyes"), ("stubble", "Stubble"), ("moles", "Moles")];
pub const EYES: [Tone; 10] = [[52, 32, 22], [88, 56, 34], [122, 82, 44], [134, 104, 58], [108, 112, 68], [84, 116, 88], [92, 126, 128], [92, 128, 162], [66, 98, 144], [128, 138, 146]];

const fn style(id: &'static str, says: &'static str) -> Style {
    Style { id, says }
}

/// The cuts of this page: those of the page before it, and some that only this one has.
pub const HAIR: [Style; 8] = [CUTS[0], CUTS[1], style("bob", "Chin length"), style("back", "Combed back"), CUTS[2], CUTS[3], style("loose", "Loose curls"), style("pony", "Ponytail")];

/// Long hair and bun are not good enough yet (they lie on the branch work/jr-hair-parked): whoever has one wears a ponytail.
/// A cap was a cut once; now it is the beanie among the hats, over short hair.
fn offered(cut: &str) -> &str {
    match cut {
        "long" | "tied" => "pony",
        "cap" => "crop",
        cut => cut,
    }
}
pub const LEGS: [Style; 2] = [style("work_trousers", "Work pants"), style("oilskin_trousers", "Rain pants")];
pub const FEET: [Style; 2] = [style("sea_boots", "Rubber boots"), style("laced_boots", "Laced boots")];
pub const HATS: [Style; 6] = [style("no_hat", "None"), style("beanie", "Beanie"), style("flat_cap", "Flat cap"), style("felt_hat", "Felt hat"), style("straw_hat", "Straw hat"), style("souwester", "Rain hat")];
pub const HANDS: [Style; 2] = [style("bare_hands", "Bare"), style("leather_gloves", "Leather gloves")];

/// Of every age and place: between the six of the old page lie some more.
pub const TONES: [Tone; 10] = [[247, 224, 206], SKINS[0], [232, 192, 162], SKINS[1], SKINS[2], [179, 122, 86], SKINS[3], SKINS[4], [98, 62, 46], SKINS[5]];
pub const MANES: [Tone; 12] = [[20, 18, 18], HAIRS[0], HAIRS[1], HAIRS[2], HAIRS[3], [178, 122, 70], HAIRS[4], [226, 202, 150], HAIRS[6], [168, 74, 38], [128, 124, 120], HAIRS[5]];
/// What wool, cloth and leather can be dyed.
pub const DYES: [Tone; 12] = [[222, 212, 190], [150, 146, 138], [84, 84, 86], [38, 38, 42], [52, 64, 96], [66, 104, 122], [58, 84, 66], [104, 106, 62], [206, 158, 54], [170, 92, 44], [138, 48, 44], [92, 62, 44]];

/// Sliders that belong together: the name in the kit and how the page calls it.
pub struct Group {
    pub name: &'static str,
    pub sliders: &'static [(&'static str, &'static str)],
}

pub const FACE: [Group; 6] = [
    Group { name: "Face", sliders: &[("age", "Age"), ("softness", "Softness"), ("fullness", "Fullness"), ("roundness", "Roundness")] },
    Group { name: "Head, ears", sliders: &[("head_long", "Height"), ("head_wide", "Width"), ("head_deep", "Depth"), ("forehead_high", "Forehead height"), ("forehead_slope", "Forehead slope"), ("ears_size", "Ear size"), ("ears_out", "Ears stick out"), ("ears_pointed", "Pointed ears")] },
    Group { name: "Eyes", sliders: &[("brow_height", "Brow height"), ("brow_ridge", "Brow ridge"), ("brow_tilt", "Brow tilt"), ("eyes_size", "Eye size"), ("eyes_apart", "Eye distance"), ("eyes_height", "Eye height"), ("eyes_tilt", "Eye tilt"), ("eyes_open", "Eyes open")] },
    Group { name: "Nose", sliders: &[("nose_long", "Nose length"), ("nose_wide", "Nose width"), ("nose_big", "Nose size"), ("nose_hump", "Nose hump"), ("nose_tip", "Nose tip")] },
    Group { name: "Mouth", sliders: &[("mouth_wide", "Mouth width"), ("mouth_height", "Mouth height"), ("lip_upper", "Upper lip"), ("lip_lower", "Lower lip"), ("mouth_corners", "Mouth corners")] },
    Group { name: "Cheeks, jaw", sliders: &[("cheekbones", "Cheekbones"), ("cheeks_full", "Full cheeks"), ("jaw_wide", "Jaw width"), ("chin_long", "Chin length"), ("chin_forward", "Chin forward")] },
];
/// What one can have from another head: the name in a file, and how the page calls it. Where each one is: `kit.rs`.
pub const PARTS: [(&str, &str); 5] = [("eyes", "Eyes"), ("nose", "Nose"), ("mouth", "Mouth"), ("ears", "Ears"), ("jaw", "Jaw")];
/// What moves too little to be seen from two metres is not on the page. Who has it already keeps it, and chance still uses it.
pub const HIDDEN: [&str; 17] = ["cheeks_hollow", "chin_cleft", "double_chin", "ear_lobes", "eye_bags", "eye_corner", "eye_fold", "jaw_drop", "lip_bow", "mouth_lines", "nose_bridge", "nose_tip_wide", "nostrils", "temples", "uneven_brow", "uneven_mouth", "uneven_nose"];
/// How much further a slider goes on the heads made anew than it was made, to its lower and its upper end: measured in pictures, each at its end is to be seen from two metres.
pub const FURTHER: [(&str, f32, f32); 29] = [("fullness", 1.4, 1.4), ("head_deep", 1.5, 1.5), ("forehead_slope", 1.5, 1.5), ("ears_size", 1.4, 1.4), ("ears_out", 1.4, 1.4), ("ears_pointed", 1.0, 1.3), ("brow_height", 1.2, 1.2), ("brow_ridge", 1.7, 1.7), ("brow_tilt", 1.4, 1.4), ("eyes_size", 1.9, 1.35), ("eyes_apart", 2.0, 2.0), ("eyes_height", 1.6, 1.6), ("eyes_tilt", 1.0, 1.0), ("eyes_open", 1.8, 1.8), ("nose_long", 2.2, 2.2), ("nose_wide", 1.1, 2.0), ("nose_big", 1.8, 1.8), ("nose_hump", 2.4, 2.4), ("nose_tip", 2.2, 3.0), ("mouth_wide", 2.4, 2.4), ("mouth_height", 1.5, 1.5), ("lip_upper", 2.2, 2.2), ("lip_lower", 2.2, 1.5), ("mouth_corners", 2.0, 2.0), ("cheekbones", 2.2, 2.2), ("cheeks_full", 1.6, 1.6), ("jaw_wide", 3.0, 1.6), ("chin_long", 1.3, 1.3), ("chin_forward", 1.6, 1.6)];
pub const BODY: Group = Group { name: "Body", sliders: &[("height", "Height"), ("build", "Build"), ("muscle", "Muscle"), ("figure", "Figure"), ("shoulders", "Shoulders"), ("chest", "Chest"), ("belly", "Belly"), ("hips", "Hips"), ("neck_thick", "Neck"), ("frame", "Frame"), ("waist", "Waist"), ("legs", "Leg length"), ("trim", "Closer fit")] };

impl Garment {
    fn new(is: &str) -> Self {
        Self { is: is.into(), dye: None, worn: 0.5 }
    }
}

/// The head that is drawn for one of `HEADS`: the one made anew if there is one.
pub fn drawn(head: &str) -> &str {
    let real = REAL_SKINS.load(std::sync::atomic::Ordering::Relaxed);
    ANEW.iter().find(|(id, _)| real && *id == head).map_or(head, |(_, new)| new)
}

impl Default for Person {
    fn default() -> Self {
        Self::of(&Someone::default())
    }
}

impl Person {
    /// Whoever was made on the page before this one.
    pub fn of(who: &Someone) -> Self {
        let who = who.clone().within();
        let feet = if who.head == "sailor" { "laced_boots" } else { "sea_boots" };
        Self {
            name: who.name,
            from: who.head,
            with: String::new(),
            mix: 0.0,
            parts: BTreeMap::new(),
            face: BTreeMap::new(),
            body: BTreeMap::new(),
            skin: SKINS[who.skin],
            skin_is: BTreeMap::new(),
            eyes: None,
            hair: HAIRS[who.hair],
            cut: offered(&who.cut).into(),
            beard: who.beard,
            top: Garment::new(&who.top),
            legs: Garment::new(LEGS[0].id),
            feet: Garment::new(feet),
            hands: Garment::new(HANDS[0].id),
            hat: Garment::new(if who.cut == "cap" { "beanie" } else { HATS[0].id }),
        }
    }

    /// Which head is drawn: the one made anew if there is one.
    pub fn head(&self) -> &str {
        drawn(&self.from)
    }

    /// How much of `SKIN[which]` shows, 0 to 1.
    pub fn skin_part(&self, which: usize) -> f32 {
        let own = || {
            let (of, mix) = (super::skin::as_modelled(self.head(), which), self.mix.clamp(0.0, 1.0));
            if self.with.is_empty() { of } else { of + (super::skin::as_modelled(drawn(&self.with), which) - of) * mix }
        };
        self.skin_is.get(SKIN[which].0).copied().unwrap_or_else(own)
    }

    /// The nearest the page before this one can show: for a game from before that reads the same settings.
    pub fn someone(&self) -> Someone {
        let near = |tones: &[Tone], to: Tone| {
            let far = |t: &Tone| (0..3).map(|k| (t[k] as i32 - to[k] as i32).pow(2)).sum::<i32>();
            (0..tones.len()).min_by_key(|i| far(&tones[*i])).unwrap_or(0)
        };
        Someone { made: true, name: self.name.clone(), head: self.from.clone(), skin: near(&SKINS, self.skin), hair: near(&HAIRS, self.hair), cut: match self.cut.as_str() { "loose" => "curls", "back" => "swept", "pony" => "tied", "bob" => "long", cut => cut }.into(), beard: self.beard.clone(), top: self.top.is.clone() }.within()
    }

    pub fn read(said: &Value) -> Self {
        let mut who = Self::default();
        let word = |v: &Value| v.as_str().map(str::to_owned);
        let one_of = |v: &Value, styles: &[Style]| word(v).filter(|w| styles.iter().any(|s| s.id == w));
        who.name = named(&word(&said["name"]).unwrap_or_default());
        if let Some(head) = word(&said["face"]["from"]).and_then(|id| HEADS.iter().find(|h| h.id == id)) {
            let mut as_modelled = Someone::default();
            as_modelled.wear(head);
            who = Self { name: who.name, ..Self::of(&as_modelled) };
        }
        let other = word(&said["face"]["with"]).filter(|id| *id != who.from && HEADS.iter().any(|h| h.id == id));
        if let (Some(other), Some(much)) = (other, said["face"]["mix"].as_f64()) {
            (who.with, who.mix) = (other, (much as f32).clamp(0.0, 1.0));
        }
        let whose = |part: &str| word(&said["face"]["parts"][part]).filter(|id| *id != who.from && HEADS.iter().any(|h| h.id == id));
        who.parts = PARTS.iter().filter_map(|(part, _)| Some(((*part).to_owned(), whose(part)?))).collect();
        let sliders = |v: &Value| -> BTreeMap<String, f32> {
            let all = v.as_object().into_iter().flatten();
            all.filter_map(|(name, v)| Some((name.clone(), (v.as_f64()? as f32).clamp(-1.0, 1.0)))).filter(|(_, v)| *v != 0.0).take(200).collect()
        };
        (who.face, who.body) = (sliders(&said["face"]), sliders(&said["body"]));
        who.face.remove("mix");
        who.skin = tone(&said["skin"]["tone"]).unwrap_or(who.skin);
        let parts = SKIN.iter().filter_map(|(name, _)| Some(((*name).to_owned(), (said["skin"][*name].as_f64()? as f32).clamp(0.0, 1.0))));
        who.skin_is = parts.collect();
        who.eyes = tone(&said["eyes"]["color"]);
        let hair = &said["hair"];
        who.hair = tone(&hair["color"]).unwrap_or(who.hair);
        who.cut = one_of(&json!(offered(hair["cut"].as_str().unwrap_or(""))), &HAIR).unwrap_or(who.cut);
        who.beard = one_of(&hair["beard"], &BEARDS).unwrap_or(who.beard);
        for worn in said["wears"].as_array().into_iter().flatten() {
            for (at, styles) in [(&mut who.top, &TOPS[..]), (&mut who.legs, &LEGS[..]), (&mut who.feet, &FEET[..]), (&mut who.hands, &HANDS[..]), (&mut who.hat, &HATS[..])] {
                if let Some(is) = one_of(&worn["is"], styles) {
                    *at = Garment { is, dye: tone(&worn["dye"]), worn: worn["worn"].as_f64().map_or(0.5, |w| (w as f32).clamp(0.0, 1.0)) };
                }
            }
        }
        if hair["cut"] == "cap" && who.hat.is == HATS[0].id {
            who.hat = Garment::new("beanie");
        }
        who
    }

    pub fn write(&self) -> Value {
        let sliders = |all: &BTreeMap<String, f32>| -> serde_json::Map<String, Value> { all.iter().filter(|(_, v)| **v != 0.0).map(|(n, v)| (n.clone(), json!((*v as f64 * 100.0).round() / 100.0))).collect() };
        let mut face = sliders(&self.face);
        face.insert("from".into(), json!(self.from));
        if !self.with.is_empty() {
            face.insert("with".into(), json!(self.with));
            face.insert("mix".into(), json!((self.mix as f64 * 100.0).round() / 100.0));
        }
        if !self.parts.is_empty() {
            face.insert("parts".into(), json!(self.parts));
        }
        let wears: Vec<Value> = [&self.top, &self.legs, &self.feet, &self.hands, &self.hat]
            .iter()
            .map(|g| {
                let mut said = json!({ "is": g.is, "worn": (g.worn as f64 * 100.0).round() / 100.0 });
                if let Some(dye) = g.dye {
                    said["dye"] = json!(dye);
                }
                said
            })
            .collect();
        let mut skin = json!({ "tone": self.skin });
        self.skin_is.iter().for_each(|(name, v)| skin[name] = json!((*v as f64 * 100.0).round() / 100.0));
        json!({
            "kit": 1, "name": self.name, "face": face, "body": sliders(&self.body), "skin": skin, "eyes": { "color": self.eyes },
            "hair": { "cut": self.cut, "color": self.hair, "beard": self.beard }, "wears": wears,
        })
    }

    /// One of `BUILDS` in place of whatever body it was; how tall, and a woman or a man, stays.
    pub fn built(&mut self, kind: &str) {
        let Some(k) = BUILDS.iter().position(|b| b.0 == kind) else { return };
        for (name, v) in BUILT.iter().zip(build_of(k, &self.body)) {
            self.body.insert((*name).into(), v);
        }
        self.body.retain(|_, v| *v != 0.0);
    }

    /// Anybody at all, but nobody odd: two of `looks` that share a head, mixed, and a little of their own.
    pub fn anybody(dice: u64) -> Self {
        let mut n = dice ^ 0x5DEE_CE66;
        let mut throw = || {
            // splitmix64, 0 to 1
            n = n.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 11) as f32 / (1u64 << 53) as f32
        };
        let looks = looks();
        let of = |t: f32, many: usize| ((t * many as f32) as usize).min(many - 1);
        let one = &looks[of(throw(), looks.len())];
        let man = |p: &Self| p.body.get("figure").is_some_and(|f| *f < 0.0);
        let like: Vec<&Self> = looks.iter().filter(|p| p.from == one.from && man(p) == man(one)).collect();
        let other = like[of(throw(), like.len())];
        let much = throw() * 0.5;
        let mut who = one.clone();
        who.name.clear();
        let face: Vec<&str> = FACE.iter().flat_map(|g| g.sliders).map(|s| s.0).chain(HIDDEN).collect();
        for (sliders, a, b, into, own) in [(face, &one.face, &other.face, &mut who.face, 0.5), (BODY.sliders.iter().map(|s| s.0).collect(), &one.body, &other.body, &mut who.body, 0.7)] {
            for name in sliders {
                let at = |m: &BTreeMap<String, f32>| m.get(name).copied().unwrap_or(0.0);
                // Three throws together lie near the middle.
                let odd = name.starts_with("uneven") || name.starts_with("ears_p") || matches!(name, "figure" | "age" | "double_chin" | "eye_bags" | "mouth_lines");
                let v = at(a) * (1.0 - much) + at(b) * much + ((throw() + throw() + throw()) / 3.0 - 0.5) * own * if odd { 0.3 } else { 1.0 };
                into.insert(name.into(), (v.clamp(-1.0, 1.0) * 50.0).round() / 50.0);
            }
            into.retain(|_, v| *v != 0.0);
        }
        let old = one.skin_part(2) > 0.5;
        who.skin = TONES[of(throw(), TONES.len())];
        // Dark skin and light hair do meet, but seldom.
        let sum = who.skin.iter().map(|c| *c as u32).sum::<u32>();
        // The last three are white, grey and red: nobody young has the first two.
        who.hair = if old { MANES[of(throw(), 2) + 10] } else { MANES[of(throw(), if sum > 480 || throw() > 0.95 { 10 } else { 3 })] };
        let cuts: &[&str] = if man(one) { &["crop", "crop", "crop", "back", "curls", "loose", "shaved", "swept"] } else { &["pony", "pony", "bob", "bob", "back", "loose", "curls", "crop", "swept"] };
        who.cut = cuts[of(throw(), cuts.len())].into();
        who.beard = if man(one) { ["none", "stubble", "stubble", "short", "full"][of(throw(), 5)] } else { "none" }.into();
        // Red hair and freckles, dark skin and dark eyes go together more often than not.
        who.eyes = Some(EYES[of(throw(), if sum < 400 { 3 } else { EYES.len() })]);
        let two = |t: f32| (t * 50.0).round() / 50.0;
        let wrinkles = if old { 0.6 + 0.3 * throw() } else { 0.15 * throw() };
        for (name, v) in [("redness", 0.05 + 0.25 * throw()), ("freckles", throw().powi(3)), ("wrinkles", wrinkles), ("tired", 0.25 * throw() * throw()), ("moles", (throw() - 0.7).max(0.0))] {
            who.skin_is.insert(name.into(), two(v));
        }
        who.top.is = TOPS[of(throw(), TOPS.len())].id.into();
        for g in [&mut who.top, &mut who.legs] {
            g.dye = Some(DYES[of(throw(), DYES.len())]);
        }
        who.legs.is = LEGS[usize::from(throw() > 0.75)].id.into();
        who.feet.is = FEET[usize::from(throw() > 0.5)].id.into();
        who.hands.is = HANDS[usize::from(throw() > 0.8)].id.into();
        if throw() > 0.7 {
            who.hat = Garment::new(HATS[1 + of(throw(), HATS.len() - 1)].id);
            who.hat.dye = (throw() > 0.5).then(|| DYES[of(throw(), DYES.len())]);
        } else {
            who.hat = Garment::new(HATS[0].id);
        }
        for g in [&mut who.top, &mut who.legs, &mut who.feet] {
            g.worn = (throw() * 12.0).round() / 20.0;
        }
        // Two in three have something of another face.
        if throw() < 0.67 {
            let others: Vec<_> = HEADS.iter().filter(|h| h.id != who.from).collect();
            (who.with, who.mix) = (others[of(throw(), others.len())].id.into(), two(0.15 + 0.45 * throw()));
        }
        // Most are in good shape, each in their own way; whoever is old keeps the body of their years.
        if !old {
            let kinds: &[&str] = if man(one) { &["Athletic", "Athletic", "Athletic", "Lean", "Lean", "Strong", "Strong", "Broad", "Average"] } else { &["Athletic", "Athletic", "Athletic", "Lean", "Lean", "Curvy", "Curvy", "Strong", "Average"] };
            let kind = kinds[of(throw(), kinds.len())];
            for (name, v) in BUILDS.iter().find(|b| b.0 == kind).into_iter().flat_map(|b| BUILT.iter().zip(b.1)) {
                // Those of `looks` have such a body already: it may colour this one, not be added to it.
                let own = (who.body.get(*name).copied().unwrap_or(0.0) - v) * 0.2;
                who.body.insert((*name).into(), two((v + own).clamp(-1.0, 1.0)));
            }
            who.body.retain(|_, v| *v != 0.0);
        } else {
            BUILT.iter().filter(|name| **name != "build" && **name != "belly").for_each(|name| _ = who.body.remove(*name));
        }
        // And some have a nose or a jaw that is all another's: of somebody who is a man or a woman as they are.
        let others: Vec<&str> = HEADS.iter().map(|h| h.id).filter(|id| *id != who.from && looks.iter().any(|p| p.from == *id && man(p) == man(one))).collect();
        for (part, _) in PARTS {
            let (whether, whose) = (throw() < 0.35, throw());
            // With the switch off nothing is given to anybody unseen, and chance goes on as it would.
            if whether && !others.is_empty() && FACE_PARTS.load(std::sync::atomic::Ordering::Relaxed) {
                who.parts.insert(part.into(), others[of(whose, others.len())].into());
            }
        }
        who
    }
}

/// People to begin from (`looks.json`): mixed from many faces, nobody real.
pub fn looks() -> &'static [Person] {
    static ALL: std::sync::LazyLock<Vec<Person>> = std::sync::LazyLock::new(|| {
        let said: Value = serde_json::from_str(include_str!("looks.json")).unwrap_or_default();
        let all: Vec<Person> = said.as_array().into_iter().flatten().map(Person::read).collect();
        if all.is_empty() { vec![Person::default()] } else { all }
    });
    &ALL
}

/// A man with curves is a soft one, with a belly.
const SOFT: [f32; 11] = [0.3, 0.1, 0.05, 0.2, 0.5, 0.1, 0.0, 0.5, 0.0, 0.45, 0.6];

/// And a heavy one carries more of it in front than a woman does, in clothes that are looser on them.
const STOUT: [f32; 11] = [0.7, 0.1, 0.0, 0.0, 0.5, -0.5, 0.0, 0.5, 0.0, 0.5, 0.45];

/// What one of `BUILDS` is on this body.
pub fn build_of(k: usize, body: &BTreeMap<String, f32>) -> [f32; 11] {
    match BUILDS[k].0 {
        "Curvy" if body.get("figure").is_some_and(|f| *f < 0.0) => SOFT,
        "Heavy" if body.get("figure").is_some_and(|f| *f < 0.0) => STOUT,
        _ => BUILDS[k].1,
    }
}

/// How somebody is built: a few sliders of the body at once.
pub const BUILDS: [(&str, [f32; 11]); 9] = [
    ("Lean", [-0.35, 0.25, 0.1, 0.05, -0.3, -0.2, 0.0, 0.22, 0.4, 1.0, 0.7]),
    ("Athletic", [-0.1, 0.5, 0.3, 0.2, -0.3, -0.15, 0.1, 0.5, 0.5, 0.9, 0.7]),
    ("Strong", [0.1, 0.85, 0.5, 0.35, -0.3, -0.1, 0.5, 0.8, 0.45, 0.8, 0.75]),
    ("Broad", [0.3, 0.7, 0.6, 0.35, -0.1, 0.05, 0.7, 1.0, 0.3, 0.5, 0.6]),
    ("Curvy", [0.0, 0.2, 0.0, 0.55, -0.3, 0.55, 0.0, 0.25, 1.0, 0.9, 0.5]),
    ("Slim", [-0.5, 0.1, 0.0, 0.0, -0.2, -0.15, 0.0, 0.22, 0.25, 0.7, 0.7]),
    ("Average", [-0.05, 0.25, 0.1, 0.05, -0.1, -0.05, 0.0, 0.25, 0.3, 0.55, 0.7]),
    ("Sturdy", [0.4, 0.5, 0.2, 0.1, 0.0, -0.1, 0.1, 0.5, 0.1, 0.5, 0.6]),
    ("Heavy", [0.6, 0.1, 0.0, 0.0, 0.4, -0.5, 0.0, 0.5, 0.0, 0.5, 0.7]),
];
pub const BUILT: [&str; 11] = ["build", "muscle", "shoulders", "chest", "belly", "hips", "neck_thick", "frame", "waist", "legs", "trim"];

fn tone(v: &Value) -> Option<Tone> {
    let v = v.as_array().filter(|v| v.len() == 3)?;
    let mut tone = [0; 3];
    for (to, v) in tone.iter_mut().zip(v) {
        *to = v.as_f64()?.clamp(0.0, 255.0) as u8;
    }
    Some(tone)
}

impl Serialize for Person {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.write().serialize(to)
    }
}

/// All whom one has made, and which of them one is. Empty until the new page was used.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Folk {
    pub who: usize,
    pub all: Vec<Person>,
}

impl Folk {
    pub fn now(&self) -> Option<&Person> {
        self.all.get(self.who)
    }
}

/// What makes no sense costs only itself, not all that was kept.
pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Folk, D::Error> {
    let said = Value::deserialize(from)?;
    let all: Vec<Person> = said["all"].as_array().into_iter().flatten().filter(|p| p.is_object()).take(MOST).map(Person::read).collect();
    Ok(Folk { who: (said["who"].as_u64().unwrap_or(0) as usize).min(all.len().saturating_sub(1)), all })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_comes_back_from_their_file() {
        for dice in 0..200 {
            let who = Person::anybody(dice);
            assert_eq!(Person::read(&who.write()), who);
            // The page before this one can wear it.
            assert_eq!(who.someone().within(), who.someone());
        }
    }

    #[test]
    fn those_to_begin_from_are_as_they_are_written() {
        let all = looks();
        assert_eq!(all.len(), 10);
        let sliders: Vec<&str> = FACE.iter().chain([&BODY]).flat_map(|g| g.sliders).map(|s| s.0).chain(HIDDEN).collect();
        for who in all {
            assert!(!who.name.is_empty() && who.body.contains_key("figure"));
            assert!(who.face.keys().chain(who.body.keys()).all(|k| sliders.contains(&k.as_str())), "{who:?}");
            assert!(HAIR.iter().any(|h| h.id == who.cut));
        }
    }

    /// Whoever was saved before there were waist and frame has none, and looks as they did; a new one is mostly in good shape.
    #[test]
    fn only_new_people_get_the_new_shapes() {
        let new = ["frame", "waist", "legs", "trim"];
        let saved = Person::read(&json!({ "name": "x", "face": { "from": "june" }, "body": { "figure": 1.0, "build": 0.2 } }));
        assert!(new.iter().all(|n| !saved.body.contains_key(*n) && !Person::default().body.contains_key(*n)));
        let mut new = saved.clone();
        new.built("Athletic");
        assert!(new.body["trim"] > 0.5 && new.body["figure"] == 1.0);
        let fit = (0..300).filter(|d| Person::anybody(*d).body.get("trim").is_some_and(|v| *v > 0.3)).count();
        assert!((170..290).contains(&fit), "{fit} of 300");
    }

    #[test]
    fn whoever_was_made_before_looks_the_same() {
        let mut old = Someone::default();
        for dice in 0..200 {
            old.anybody(dice);
            old.made = true;
            let who = Person::of(&old);
            assert!(who.face.is_empty() && who.body.is_empty());
            // But for long hair, which waits: a ponytail there, tied here. And a cap is a beanie now, over short hair.
            assert_eq!(who.hat.is == "beanie", old.cut == "cap");
            old.cut = match old.cut.as_str() {
                "long" => "tied".into(),
                "cap" => "crop".into(),
                cut => cut.into(),
            };
            assert_eq!(who.someone(), old);
            assert_eq!(Person::read(&who.write()).someone(), old);
        }
    }

    /// The page before this one has no loose curls: there they are the old ones, and here they stay.
    #[test]
    fn loose_curls_are_only_on_this_page() {
        let who = Person { cut: "loose".into(), ..Person::anybody(3) };
        assert_eq!((Person::read(&who.write()).cut, who.someone().cut), ("loose".to_string(), "curls".to_string()));
    }

    #[test]
    fn a_second_face_is_kept_and_a_wrong_one_is_not() {
        let who = Person { with: "fisher".into(), mix: 0.35, ..Person { from: "mara".into(), ..Person::default() } };
        let again = Person::read(&who.write());
        assert_eq!((again.with.as_str(), again.mix, again.face.len()), ("fisher", 0.35, 0));
        for (with, mix) in [(json!("mara"), json!(0.5)), (json!("nobody"), json!(0.5)), (json!("fisher"), json!("much"))] {
            let who = Person::read(&json!({ "face": { "from": "mara", "with": with, "mix": mix } }));
            assert_eq!((who.with.as_str(), who.mix, who.face.len()), ("", 0.0, 0));
        }
    }

    #[test]
    fn parts_of_other_faces_are_kept_and_wrong_ones_are_not() {
        let said = json!({ "face": { "from": "mara", "parts": { "nose": "fisher", "jaw": "mara", "ears": "nobody", "tail": "sailor" } } });
        let who = Person::read(&said);
        assert_eq!(who.parts, [("nose".to_owned(), "fisher".to_owned())].into());
        assert!(who.face.is_empty());
        assert_eq!(Person::read(&who.write()), who);
    }

    #[test]
    fn hair_that_waits_is_worn_as_a_ponytail() {
        for cut in ["long", "tied"] {
            assert_eq!(Person::read(&json!({ "face": { "from": "sailor" }, "hair": { "cut": cut } })).cut, "pony");
        }
        assert_eq!(Person::default().cut, "pony");
        let capped = Person::read(&json!({ "hair": { "cut": "cap" }, "wears": [{ "is": "no_hat" }] }));
        assert_eq!((capped.cut.as_str(), capped.hat.is.as_str()), ("crop", "beanie"));
        let before = Person::of(&Someone { cut: "cap".into(), ..Someone::default() });
        assert_eq!((before.cut.as_str(), before.hat.is.as_str()), ("crop", "beanie"));
        for dice in 0..500 {
            assert!(HAIR.iter().any(|h| h.id == Person::anybody(dice).cut));
        }
    }

    #[test]
    fn no_file_is_refused() {
        for said in ["null", "[]", "3", "{}", r#"{"face":7,"body":[],"skin":{"tone":[1,2]},"wears":{"is":"crown"}}"#, r#"{"face":{"from":"nobody","nose_long":"much","chin":9e9},"wears":[{"is":"crown"},4]}"#] {
            let who = Person::read(&serde_json::from_str(said).unwrap());
            assert!(who.face.values().all(|v| v.abs() <= 1.0));
            assert_eq!((who.from.as_str(), who.top.is.as_str()), (HEADS[0].id, HEADS[0].top));
        }
        let two_lines = Person::read(&json!({ "name": "Old Tom", "face": { "from": "fisher" } }));
        assert_eq!((two_lines.name.as_str(), two_lines.beard.as_str(), two_lines.top.is.as_str()), ("Old Tom", "full", "oilskin"));
    }
}
