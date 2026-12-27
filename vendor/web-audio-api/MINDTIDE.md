web-audio-api 1.8.0 from crates.io (MIT, see LICENSE), with one thing taken out:
`resources/IRC_1003_C.bin`, a measured head from Ircam, whose terms we could not make sure of.
It was built into the program whether used or not. So `PanningModelType::HRTF` does nothing here.
Also, a context that is dropped lets go of its card (`src/context/online.rs`); it used to play
on for ever, and span at a full core when the card had been pulled out.
Changed: `src/node/panner.rs` (no `load_hrtf_processor`), `src/context/concrete_base.rs` (which loaded it), `src/lib.rs` (no warnings), `Cargo.toml`
(no tests, benches or examples). A newer version: do the same again, or drop this folder if the file is optional by then.
