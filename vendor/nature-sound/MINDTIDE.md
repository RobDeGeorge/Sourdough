The owner's own SoundEngine, its Rust core: `sound/rust` in Sourdough at commit e69544508a5f6cb0733d9d4abfb24f7e046aa1fe, 29 December 2026.
Only `src` and `packs`; not its Bevy plugin, which opens a sound card stream of its own: ours is fed by `src/ui/nature.rs`.
Changed: `Cargo.toml` alone (no workspace, no profiles). Nothing in `src` or `packs`. Improve the engine in Sourdough, then copy it here again
and write the new commit above. Nothing is pushed there from here.
