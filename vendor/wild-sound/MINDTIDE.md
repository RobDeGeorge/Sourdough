Ours, not published anywhere: voices the owner's sound engine has only in its JavaScript (`engine.js`), in Rust.
It builds them with the engine's own maker of sound: `src/lib.rs` compiles three files of `vendor/nature-sound/src` as they are,
because that crate keeps them to itself. Nothing in `vendor/nature-sound` is changed. When the engine has these voices itself, this goes.
`packs/falls.nspk`: measurements from the engine's `models.js` at a2e862279589c1430e478880726bcf9b156320ce, made by
`node tools/pack.js <folder of the engine>`.
