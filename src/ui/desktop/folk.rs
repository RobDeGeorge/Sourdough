//! Somebody as a small file of choices (docs/people-kit.md). The one who plays is such a file, and so is everybody
//! else: the character page is its editor, `kit.rs` makes the shape of it, `figure.rs` draws it.
//!
//! No file is ever refused. What is missing is as it was modelled, what is unknown is left out, and what is too
//! much is brought back to the bound.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

use super::someone::{BEARDS, CUTS, HAIRS, HEADS, SKINS, Someone, Style, TOPS, Tone, named};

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
}

/// How the skin is: the name in a file, and how the page calls it. In the order of `skin.rs`.
pub const SKIN: [(&str, &str); 6] = [("redness", "Redness"), ("freckles", "Freckles"), ("wrinkles", "Wrinkles"), ("tired", "Tired eyes"), ("stubble", "Stubble"), ("moles", "Moles")];
pub const EYES: [Tone; 10] = [[52, 32, 22], [88, 56, 34], [122, 82, 44], [134, 104, 58], [108, 112, 68], [84, 116, 88], [92, 126, 128], [92, 128, 162], [66, 98, 144], [128, 138, 146]];

const fn style(id: &'static str, says: &'static str) -> Style {
    Style { id, says }
}

/// The cuts of this page: those of the page before it, and loose curls, which nobody in the world wears yet.
pub const HAIR: [Style; 8] = [CUTS[0], CUTS[1], CUTS[2], CUTS[3], style("loose", "Loose curls"), CUTS[4], CUTS[5], CUTS[6]];
pub const LEGS: [Style; 2] = [style("work_trousers", "Work pants"), style("oilskin_trousers", "Rain pants")];
pub const FEET: [Style; 2] = [style("sea_boots", "Rubber boots"), style("laced_boots", "Laced boots")];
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

pub const FACE: [Group; 9] = [
    Group { name: "Head", sliders: &[("age", "Age"), ("softness", "Softness"), ("head_long", "Height"), ("head_wide", "Width"), ("head_deep", "Depth"), ("fullness", "Fullness"), ("roundness", "Roundness"), ("forehead_high", "Forehead height"), ("forehead_slope", "Forehead slope"), ("temples", "Temples")] },
    Group { name: "Brow", sliders: &[("brow_height", "Height"), ("brow_ridge", "Ridge"), ("brow_tilt", "Tilt")] },
    Group { name: "Eyes", sliders: &[("eyes_size", "Size"), ("eyes_apart", "Distance"), ("eyes_height", "Height"), ("eyes_tilt", "Tilt"), ("eyes_open", "Openness"), ("eye_fold", "Fold"), ("eye_corner", "Inner corner"), ("eye_bags", "Bags")] },
    Group { name: "Nose", sliders: &[("nose_long", "Length"), ("nose_wide", "Width"), ("nose_big", "Size"), ("nose_bridge", "Bridge"), ("nose_hump", "Hump"), ("nose_tip", "Tip"), ("nose_tip_wide", "Tip width"), ("nostrils", "Nostrils")] },
    Group { name: "Cheeks", sliders: &[("cheekbones", "Cheekbones"), ("cheeks_full", "Fullness"), ("cheeks_hollow", "Hollows")] },
    Group { name: "Mouth", sliders: &[("mouth_wide", "Width"), ("mouth_height", "Height"), ("lip_upper", "Upper lip"), ("lip_lower", "Lower lip"), ("mouth_corners", "Corners"), ("lip_bow", "Lip bow"), ("mouth_lines", "Lines")] },
    Group { name: "Jaw", sliders: &[("jaw_wide", "Width"), ("jaw_drop", "Depth"), ("chin_long", "Chin length"), ("chin_forward", "Chin forward"), ("chin_cleft", "Chin cleft"), ("double_chin", "Double chin")] },
    Group { name: "Ears", sliders: &[("ears_size", "Size"), ("ears_out", "Stick out"), ("ear_lobes", "Lobes"), ("ears_pointed", "Points")] },
    Group { name: "Uneven", sliders: &[("uneven_brow", "Brow"), ("uneven_nose", "Nose"), ("uneven_mouth", "Mouth")] },
];
pub const BODY: Group = Group { name: "Body", sliders: &[("height", "Height"), ("build", "Build"), ("muscle", "Muscle"), ("figure", "Figure"), ("shoulders", "Shoulders"), ("chest", "Chest"), ("belly", "Belly"), ("hips", "Hips"), ("neck_thick", "Neck")] };

impl Garment {
    fn new(is: &str) -> Self {
        Self { is: is.into(), dye: None, worn: 0.5 }
    }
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
            face: BTreeMap::new(),
            body: BTreeMap::new(),
            skin: SKINS[who.skin],
            skin_is: BTreeMap::new(),
            eyes: None,
            hair: HAIRS[who.hair],
            cut: who.cut,
            beard: who.beard,
            top: Garment::new(&who.top),
            legs: Garment::new(LEGS[0].id),
            feet: Garment::new(feet),
            hands: Garment::new(HANDS[0].id),
        }
    }

    /// How much of `SKIN[which]` shows, 0 to 1.
    pub fn skin_part(&self, which: usize) -> f32 {
        self.skin_is.get(SKIN[which].0).copied().unwrap_or_else(|| super::skin::as_modelled(&self.from, which))
    }

    /// The nearest the page before this one can show: for a game from before that reads the same settings.
    pub fn someone(&self) -> Someone {
        let near = |tones: &[Tone], to: Tone| {
            let far = |t: &Tone| (0..3).map(|k| (t[k] as i32 - to[k] as i32).pow(2)).sum::<i32>();
            (0..tones.len()).min_by_key(|i| far(&tones[*i])).unwrap_or(0)
        };
        Someone { made: true, name: self.name.clone(), head: self.from.clone(), skin: near(&SKINS, self.skin), hair: near(&HAIRS, self.hair), cut: if self.cut == "loose" { "curls".into() } else { self.cut.clone() }, beard: self.beard.clone(), top: self.top.is.clone() }.within()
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
        let sliders = |v: &Value| -> BTreeMap<String, f32> {
            let all = v.as_object().into_iter().flatten();
            all.filter_map(|(name, v)| Some((name.clone(), (v.as_f64()? as f32).clamp(-1.0, 1.0)))).filter(|(_, v)| *v != 0.0).take(200).collect()
        };
        (who.face, who.body) = (sliders(&said["face"]), sliders(&said["body"]));
        who.skin = tone(&said["skin"]["tone"]).unwrap_or(who.skin);
        let parts = SKIN.iter().filter_map(|(name, _)| Some(((*name).to_owned(), (said["skin"][*name].as_f64()? as f32).clamp(0.0, 1.0))));
        who.skin_is = parts.collect();
        who.eyes = tone(&said["eyes"]["color"]);
        let hair = &said["hair"];
        who.hair = tone(&hair["color"]).unwrap_or(who.hair);
        who.cut = one_of(&hair["cut"], &HAIR).unwrap_or(who.cut);
        who.beard = one_of(&hair["beard"], &BEARDS).unwrap_or(who.beard);
        for worn in said["wears"].as_array().into_iter().flatten() {
            for (at, styles) in [(&mut who.top, &TOPS[..]), (&mut who.legs, &LEGS[..]), (&mut who.feet, &FEET[..]), (&mut who.hands, &HANDS[..])] {
                if let Some(is) = one_of(&worn["is"], styles) {
                    *at = Garment { is, dye: tone(&worn["dye"]), worn: worn["worn"].as_f64().map_or(0.5, |w| (w as f32).clamp(0.0, 1.0)) };
                }
            }
        }
        who
    }

    pub fn write(&self) -> Value {
        let sliders = |all: &BTreeMap<String, f32>| -> serde_json::Map<String, Value> { all.iter().filter(|(_, v)| **v != 0.0).map(|(n, v)| (n.clone(), json!((*v as f64 * 100.0).round() / 100.0))).collect() };
        let mut face = sliders(&self.face);
        face.insert("from".into(), json!(self.from));
        let wears: Vec<Value> = [&self.top, &self.legs, &self.feet, &self.hands]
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

    /// Anybody at all, but nobody odd: most sliders stay near the middle.
    pub fn anybody(dice: u64) -> Self {
        let mut old = Someone::default();
        old.anybody(dice);
        let mut who = Self::of(&old);
        let mut n = dice ^ 0x5DEE_CE66;
        let mut throw = || {
            // splitmix64, 0 to 1
            n = n.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 11) as f32 / (1u64 << 53) as f32
        };
        let face: Vec<_> = FACE.iter().flat_map(|g| g.sliders).collect();
        for (sliders, into, much) in [(face, &mut who.face, 1.5), (BODY.sliders.iter().collect(), &mut who.body, 1.3)] {
            for (name, _) in sliders {
                // Three throws together lie near the middle.
                let v = ((throw() + throw() + throw()) / 3.0 - 0.5) * much * if name.starts_with("uneven") || name.starts_with("ears_p") { 0.4 } else { 1.0 };
                into.insert((*name).into(), (v * 50.0).round() / 50.0);
            }
            into.retain(|_, v| *v != 0.0);
        }
        let pick = |t: f32, tones: &[Tone]| tones[((t * tones.len() as f32) as usize).min(tones.len() - 1)];
        who.skin = pick(throw(), &TONES);
        // Dark skin and light hair do meet, but seldom.
        let light = who.skin.iter().map(|c| *c as u32).sum::<u32>() > 480;
        who.hair = pick(throw(), if light || throw() > 0.9 { &MANES[..] } else { &MANES[..4] });
        if throw() < 0.45 {
            who.beard = "none".into();
        }
        // Red hair and freckles, dark skin and dark eyes go together more often than not.
        let dark = who.skin.iter().map(|c| *c as u32).sum::<u32>() < 400;
        who.eyes = Some(if dark { EYES[(throw() * 3.0) as usize] } else { pick(throw(), &EYES) });
        let two = |t: f32| (t * 50.0).round() / 50.0;
        let beard = who.beard == "none" && throw() > 0.55;
        for (name, v) in [("redness", 0.1 + 0.6 * throw()), ("freckles", throw().powi(3)), ("wrinkles", 0.05 + 0.5 * throw() * throw()), ("tired", 0.6 * throw() * throw()), ("stubble", if beard { throw() * 0.7 } else { 0.0 }), ("moles", (throw() - 0.7).max(0.0))] {
            who.skin_is.insert(name.into(), two(v));
        }
        for g in [&mut who.top, &mut who.legs] {
            g.dye = Some(pick(throw(), &DYES));
        }
        who.legs.is = LEGS[usize::from(throw() > 0.75)].id.into();
        who.feet.is = FEET[usize::from(throw() > 0.5)].id.into();
        who.hands.is = HANDS[usize::from(throw() > 0.8)].id.into();
        for g in [&mut who.top, &mut who.legs, &mut who.feet] {
            g.worn = (throw() * 20.0).round() / 20.0;
        }
        who
    }
}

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
        }
    }

    #[test]
    fn whoever_was_made_before_looks_the_same() {
        let mut old = Someone::default();
        for dice in 0..200 {
            old.anybody(dice);
            old.made = true;
            let who = Person::of(&old);
            assert!(who.face.is_empty() && who.body.is_empty());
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
