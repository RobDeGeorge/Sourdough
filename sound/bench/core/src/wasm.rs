//! The same player for the page and the MCP server, by plain numbers and pointers: no glue, no packages.
#![allow(unsafe_code)]
use crate::{Patch, Player, schema};
use std::cell::RefCell;

const MOST: usize = 4096;

pub struct Desk {
    player: Player,
    out: Vec<f32>,
}

thread_local! {
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn say(text: String) -> usize {
    TEXT.with_borrow_mut(|t| {
        *t = text.into_bytes();
        t.len()
    })
}

/// Room for a text of so many letters: write there, then call `load`.
#[unsafe(no_mangle)]
pub extern "C" fn text(len: usize) -> *mut u8 {
    TEXT.with_borrow_mut(|t| {
        t.clear();
        t.resize(len, 0);
        t.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn text_at() -> *const u8 {
    TEXT.with_borrow(|t| t.as_ptr())
}
/// How long the list of knobs is; it lies at `text_at`.
#[unsafe(no_mangle)]
pub extern "C" fn knobs() -> usize {
    say(schema())
}
#[unsafe(no_mangle)]
pub extern "C" fn open(rate: f32, seed: u32) -> *mut Desk {
    Box::into_raw(Box::new(Desk { player: Player::new(rate, seed), out: vec![0.0; MOST * 2] }))
}
/// # Safety
/// `d` comes from `open` and is closed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn close(d: *mut Desk) {
    drop(unsafe { Box::from_raw(d) });
}
/// Reads the sound that was written at `text`. 0 if all is well, else the length of what is wrong with it. With no `d` it only looks.
/// # Safety
/// `d` comes from `open`, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(d: *mut Desk) -> usize {
    // Taken away from there: a long recording need not lie here twice.
    let text = String::from_utf8(TEXT.take()).unwrap_or_default();
    let read = Patch::read(&text);
    drop(text);
    match read {
        Ok(patch) => {
            if let Some(d) = unsafe { d.as_mut() } {
                d.player.load(&patch);
            }
            0
        }
        Err(e) => say(e),
    }
}
/// One round of a warped wave in 256 samples, to be drawn.
#[unsafe(no_mangle)]
pub extern "C" fn picture(table: usize, place: f32, warp: u32, by: f32) -> *const f32 {
    thread_local!(static DRAWN: RefCell<[f32; 256]> = const { RefCell::new([0.0; 256]) });
    let (table, haste) = (crate::tables::make(table), crate::tables::haste(warp, by));
    DRAWN.with_borrow_mut(|d| {
        for (i, v) in d.iter_mut().enumerate() {
            let (x, loud) = crate::tables::warped(warp, by, haste, i as f32 / 256.0);
            *v = table.between(2, place).at(x) * loud;
        }
        d.as_ptr()
    })
}
/// Where a value stands on its knob, 0 to 1, and the other way round.
#[unsafe(no_mangle)]
pub extern "C" fn turned(at: usize, value: f32) -> f32 {
    crate::knob(at).turn(value)
}
#[unsafe(no_mangle)]
pub extern "C" fn valued(at: usize, turn: f32) -> f32 {
    crate::knob(at).value(turn)
}
macro_rules! desk {
    ($($name:ident($($a:ident: $t:ty),*) $(-> $r:ty)? = $f:expr;)*) => {$(
        /// # Safety
        /// `d` comes from `open`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(d: *mut Desk, $($a: $t),*) $(-> $r)? {
            let d = unsafe { &mut *d };
            #[allow(clippy::redundant_closure_call)]
            ($f)(d)
        }
    )*};
}
desk! {
    turn(at: usize, value: f32) = |d: &mut Desk| d.player.turn(at, value);
    input(at: usize, value: f32) = |d: &mut Desk| d.player.input_at(at, value);
    start(semitones: f32, loud: f32) = |d: &mut Desk| d.player.start(semitones, loud);
    skip(seconds: f32) = |d: &mut Desk| d.player.skip(seconds);
    tempo(bpm: f32) = |d: &mut Desk| d.player.tempo(bpm);
    stop() = |d: &mut Desk| d.player.stop();
    cut() = |d: &mut Desk| d.player.cut();
    heard(layer: usize) -> f32 = |d: &mut Desk| d.player.heard(layer);
    sounds() -> u32 = |d: &mut Desk| d.player.sounds() as u32;
    // Every knob as it stands now, and what moves them.
    seen() -> *const f32 = |d: &mut Desk| d.player.seen().as_ptr();
    movers() -> *const f32 = |d: &mut Desk| d.player.movers().as_ptr();
    // At most 4096: all of the left, then all of the right.
    render(many: usize) -> *const f32 = |d: &mut Desk| {
        let many = many.min(MOST);
        let (left, right) = d.out.split_at_mut(many);
        d.player.render(left, &mut right[..many]);
        d.out.as_ptr()
    };
}
