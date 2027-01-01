//! Who one is: what the character page asks, and what of it is kept. It knows nothing of how the page looks
//! (`person.rs`) nor of how somebody is drawn (`studio.rs`).

use bevy::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Someone {
    /// Whether anybody has pressed Done yet.
    pub made: bool,
    pub name: String,
    /// `Head::id`, so that the list may be put in another order.
    pub head: String,
    /// One of `SKINS`, one of `HAIRS`.
    pub skin: usize,
    pub hair: usize,
    /// `Cut::id`, `Beard::id` and `Top::id`.
    pub cut: String,
    pub beard: String,
    pub top: String,
}

impl Default for Someone {
    fn default() -> Self {
        let mut who = Self { made: false, name: String::new(), head: String::new(), skin: 0, hair: 0, cut: String::new(), beard: String::new(), top: String::new() };
        who.wear(&HEADS[0]);
        who
    }
}

/// Names are no longer than fits on the card.
pub const LETTERS: usize = 16;

/// The colour of a skin or of hair as one chooses it: sRGB.
pub type Tone = [u8; 3];

pub const SKINS: [Tone; 6] = [[241, 211, 189], [221, 176, 146], [198, 143, 104], [160, 107, 72], [118, 76, 57], [78, 48, 36]];
pub const HAIRS: [Tone; 7] = [[34, 29, 26], [74, 50, 34], [96, 75, 59], [152, 101, 56], [201, 165, 106], [196, 192, 186], [138, 76, 44]];

/// Something one wears or lets grow: how it is kept, and how the page calls it.
#[derive(Clone, Copy)]
pub struct Style {
    pub id: &'static str,
    pub says: &'static str,
}

const fn style(id: &'static str, says: &'static str) -> Style {
    Style { id, says }
}

pub const CUTS: [Style; 7] = [style("shaved", "Shaved"), style("crop", "Crop"), style("swept", "Swept"), style("curls", "Curls"), style("tied", "Tied"), style("long", "Long"), style("cap", "Cap")];
pub const BEARDS: [Style; 4] = [style("none", "None"), style("stubble", "Stubble"), style("short", "Short"), style("full", "Full")];
pub const TOPS: [Style; 4] = [style("gansey", "Sweater"), style("oilskin", "Raincoat"), style("shirt", "Shirt"), style("waistcoat", "Vest")];

/// A head as it was modelled (blender/people), with the colours it was painted in: linear.
pub struct Head {
    pub id: &'static str,
    pub tone: [f32; 3],
    /// What suits it when it is chosen.
    pub skin: usize,
    pub hair: usize,
    pub cut: &'static str,
    pub beard: &'static str,
    pub top: &'static str,
}

/// Whom one can begin from. The first `OLDER` are in the game of before too, with files of hair and hats of their own.
pub const HEADS: [Head; 11] = [
    Head { id: "mara", tone: [0.5, 0.298, 0.205], skin: 1, hair: 2, cut: "long", beard: "none", top: "gansey" },
    Head { id: "fisher", tone: [0.47, 0.255, 0.17], skin: 1, hair: 5, cut: "swept", beard: "full", top: "oilskin" },
    Head { id: "sailor", tone: [0.155, 0.074, 0.043], skin: 4, hair: 0, cut: "curls", beard: "short", top: "waistcoat" },
    Head { id: "june", tone: [0.26941, 0.09299, 0.04676], skin: 3, hair: 0, cut: "tied", beard: "none", top: "shirt" },
    Head { id: "edda", tone: [0.38448, 0.20358, 0.12733], skin: 1, hair: 5, cut: "swept", beard: "none", top: "gansey" },
    Head { id: "ruth", tone: [0.06093, 0.03431, 0.02821], skin: 5, hair: 0, cut: "curls", beard: "none", top: "oilskin" },
    Head { id: "bram", tone: [0.41047, 0.24095, 0.17729], skin: 0, hair: 6, cut: "crop", beard: "short", top: "gansey" },
    Head { id: "silas", tone: [0.12194, 0.05416, 0.03917], skin: 4, hair: 5, cut: "crop", beard: "stubble", top: "waistcoat" },
    Head { id: "ines", tone: [0.44679, 0.26114, 0.19926], skin: 0, hair: 1, cut: "long", beard: "none", top: "shirt" },
    Head { id: "finn", tone: [0.35973, 0.17978, 0.11354], skin: 1, hair: 3, cut: "swept", beard: "none", top: "shirt" },
    Head { id: "otis", tone: [0.36879, 0.18649, 0.11931], skin: 1, hair: 2, cut: "shaved", beard: "short", top: "oilskin" },
];
pub const OLDER: usize = 3;

/// Somebody for whoever has no name in mind.
const NAMES: [&str; 20] = ["Rowan", "Wren", "Marlow", "Perrin", "Skye", "Robin", "Quill", "Juno", "Tamsin", "Edda", "Corin", "Finch", "Sable", "Isla", "Bram", "Nerys", "Linden", "Osk", "Thea", "Jory"];

pub fn linear(tone: Tone) -> Vec3 {
    Color::srgb_u8(tone[0], tone[1], tone[2]).to_linear().to_vec3()
}

impl Someone {
    pub fn head(&self) -> &'static Head {
        HEADS.iter().find(|h| h.id == self.head).unwrap_or(&HEADS[0])
    }

    /// Another face, with the colours, hair and clothes that suit it.
    pub fn wear(&mut self, head: &Head) {
        (self.head, self.skin, self.hair) = (head.id.into(), head.skin, head.hair);
        (self.cut, self.beard, self.top) = (head.cut.into(), head.beard.into(), head.top.into());
    }

    /// Anybody at all. `dice` is another number each time.
    pub fn anybody(&mut self, dice: u64) {
        let mut n = dice;
        let mut throw = |sides: usize| {
            // splitmix64
            n = n.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % sides as u64) as usize
        };
        let before = self.name.clone();
        self.head = HEADS[throw(OLDER)].id.into();
        (self.skin, self.hair) = (throw(SKINS.len()), throw(HAIRS.len()));
        self.cut = CUTS[throw(CUTS.len())].id.into();
        self.beard = BEARDS[throw(BEARDS.len())].id.into();
        self.top = TOPS[throw(TOPS.len())].id.into();
        while self.name == before {
            self.name = NAMES[throw(NAMES.len())].into();
        }
    }

    /// Nothing the game could not live with, whoever wrote the file.
    pub fn within(mut self) -> Self {
        self.head = self.head().id.into();
        self.skin = self.skin.min(SKINS.len() - 1);
        self.hair = self.hair.min(HAIRS.len() - 1);
        self.name = named(&self.name);
        let head = self.head();
        for (is, may, or) in [(&mut self.cut, &CUTS[..], head.cut), (&mut self.beard, &BEARDS[..], head.beard), (&mut self.top, &TOPS[..], head.top)] {
            if !may.iter().any(|s| s.id == is.as_str()) {
                *is = or.into();
            }
        }
        self
    }
}

/// A name as it is kept: one line, no longer than the card.
pub fn named(typed: &str) -> String {
    typed.trim().chars().filter(|c| !c.is_control()).take(LETTERS).collect::<String>().trim_end().into()
}

/// What makes no sense costs only the person, not all that was kept.
pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Someone, D::Error> {
    let said = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value::<Someone>(said).unwrap_or_default().within())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_person_is_somebody_all_the_same() {
        let who = Someone { head: "nobody".into(), skin: 99, hair: 99, cut: "none".into(), top: "crown".into(), name: "  A name\nfar too long for any card ".into(), ..default() }.within();
        assert_eq!((who.head.as_str(), who.skin, who.hair), (HEADS[0].id, SKINS.len() - 1, HAIRS.len() - 1));
        assert_eq!((who.cut.as_str(), who.top.as_str()), (HEADS[0].cut, HEADS[0].top));
        assert_eq!(who.name, "A namefar too lo");
        assert_eq!(named(" \n "), "");
    }

    #[test]
    fn anybody_is_somebody_else_each_time() {
        let mut who = Someone::default();
        let mut heads = std::collections::HashSet::new();
        for dice in 0..60 {
            let before = who.name.clone();
            who.anybody(dice);
            assert!(who.name != before && who.name.chars().count() <= LETTERS);
            assert_eq!(who.clone().within(), who);
            heads.insert(who.head.clone());
        }
        assert_eq!(heads.len(), OLDER);
    }
}
