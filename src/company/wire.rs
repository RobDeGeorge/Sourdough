//! What is said between games, one line of JSON each. A line from elsewhere is never trusted: it is short, its numbers are
//! numbers, and its names are plain letters, or it is dropped.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read};

/// Games that say another number here do not understand each other.
pub const VERSION: u32 = 1;
/// No line is longer than this, in bytes.
pub const LONGEST: usize = 2048;
/// Nobody is further from the middle of the world than this, in metres.
const EDGE: f32 = 1.0e6;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Said {
    /// A guest, first of all.
    Hello { v: u32, name: String },
    /// The host's answer: the guest's number from now on, and what the host is called. The host itself is number 0.
    Welcome { v: u32, id: u32, name: String },
    /// The host's other answer, with the reason in words.
    No { why: String },
    /// What somebody is called.
    Named { id: u32, name: String },
    /// Where somebody's soles are, which way they look (`turn` from +z towards +x round y, `nod` up from level, both in radians),
    /// and how they move: what `MoveMode::label` says. A guest's own `id` counts for nothing: the host writes it.
    At {
        #[serde(default)]
        id: u32,
        area: String,
        feet: [f32; 3],
        turn: f32,
        nod: f32,
        mode: String,
        #[serde(default)]
        low: bool,
    },
    Gone { id: u32 },
    /// The host's hour and night: they count for everybody.
    Clock { hour: f32, day: i32 },
    /// Still there, though there is nothing to say: while an area is being built, for one.
    Alive,
}

impl Said {
    /// As it goes over the line.
    pub fn line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }

    /// Nothing in it that could not be: a number that is none, a place out of the world, a name with more than letters.
    fn sound(&self) -> bool {
        let plain = |name: &str| name == clean(name);
        match self {
            Self::Hello { name, .. } | Self::Welcome { name, .. } | Self::Named { name, .. } => plain(name),
            Self::No { why } => why.len() <= 200,
            Self::At { area, feet, turn, nod, mode, .. } => {
                let word = |w: &str| !w.is_empty() && w.len() <= 64 && w.chars().all(|c| c.is_ascii_alphanumeric() || "_- ".contains(c));
                word(area) && word(mode) && feet.iter().all(|f| f.is_finite() && f.abs() < EDGE) && turn.is_finite() && nod.is_finite()
            }
            Self::Gone { .. } | Self::Alive => true,
            Self::Clock { hour, day } => hour.is_finite() && (0.0..=24.0).contains(hour) && (0..=100_000).contains(day),
        }
    }
}

/// A line as it came, if it says something.
pub fn read(line: &str) -> Option<Said> {
    serde_json::from_str::<Said>(line.trim()).ok().filter(Said::sound)
}

/// A name as it may be shown and said on: letters, digits, spaces, `-` and `_`, 24 at most. Whoever has none is somebody.
pub fn clean(name: &str) -> String {
    let kept: String = name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(24).collect();
    let kept = kept.trim();
    if kept.is_empty() { "somebody".into() } else { kept.into() }
}

/// The next line, without its end. Nothing when the other end is gone, was silent too long, or sent a line longer than any of ours.
pub fn next_line(from: &mut impl BufRead) -> Option<String> {
    let mut line = Vec::new();
    let read = from.take(LONGEST as u64 + 1).read_until(b'\n', &mut line).ok()?;
    if read == 0 || line.last() != Some(&b'\n') {
        return None;
    }
    String::from_utf8(line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_comes_back_the_same() {
        let all = [
            Said::Hello { v: VERSION, name: "zion".into() },
            Said::Welcome { v: VERSION, id: 3, name: "kora".into() },
            Said::No { why: "full".into() },
            Said::Named { id: 2, name: "rhea".into() },
            Said::At { id: 1, area: "twinmoon_cove".into(), feet: [1.5, -0.25, 300.0], turn: 1.0, nod: -0.5, mode: "Free-Fly".into(), low: true },
            Said::Gone { id: 1 },
            Said::Clock { hour: 19.0, day: 12 },
            Said::Alive,
        ];
        for said in all {
            let line = said.line();
            assert!(line.ends_with('\n') && line.len() < LONGEST / 4, "{line}");
            assert_eq!(read(&line), Some(said));
        }
    }

    #[test]
    fn what_cannot_be_is_dropped() {
        for line in [
            "",
            "hello",
            "{\"t\":\"dance\"}",
            // Serde's JSON has no word for a number that is none, so it is said as null: and that is no place.
            "{\"t\":\"at\",\"area\":\"cove\",\"feet\":[null,0,0],\"turn\":0,\"nod\":0,\"mode\":\"Walk\"}",
            "{\"t\":\"at\",\"area\":\"cove\",\"feet\":[1e30,0,0],\"turn\":0,\"nod\":0,\"mode\":\"Walk\"}",
            "{\"t\":\"at\",\"area\":\"../cove\",\"feet\":[0,0,0],\"turn\":0,\"nod\":0,\"mode\":\"Walk\"}",
            "{\"t\":\"named\",\"id\":1,\"name\":\"<b>zion</b>\"}",
            "{\"t\":\"clock\",\"hour\":99,\"day\":1}",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
        assert!(read("{\"t\":\"at\",\"area\":\"cove\",\"feet\":[0,0,0],\"turn\":0,\"nod\":0,\"mode\":\"Walk\"}").is_some());
    }

    #[test]
    fn names_are_plain() {
        assert_eq!(clean("  zion\n"), "zion");
        assert_eq!(clean("<script>"), "script");
        assert_eq!(clean("\u{1b}[31m"), "31m");
        assert_eq!(clean(""), "somebody");
        assert_eq!(clean(&"a".repeat(80)).len(), 24);
    }

    #[test]
    fn a_line_without_end_is_no_line() {
        let long = vec![b'a'; LONGEST * 3];
        assert_eq!(next_line(&mut &long[..]), None);
        assert_eq!(next_line(&mut &b"half"[..]), None);
        let mut two = &b"one\ntwo\n"[..];
        assert_eq!((next_line(&mut two).as_deref(), next_line(&mut two).as_deref(), next_line(&mut two)), (Some("one\n"), Some("two\n"), None));
    }
}
