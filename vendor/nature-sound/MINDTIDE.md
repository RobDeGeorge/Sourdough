The owner's own SoundEngine, its Rust core: `sound/rust` in Sourdough at commit f426371d0d29c057dfe266a477ff43525dea53fd, 29 December 2026.
Only `src` and `packs`; not its Bevy plugin, which opens a sound card stream of its own: ours is fed by `src/ui/nature.rs`.
Changed: `Cargo.toml` alone (no workspace, no profiles). Nothing in `src` or `packs`. Improve the engine in Sourdough, then copy it here again
and write the new commit above. Nothing is pushed there from here.
