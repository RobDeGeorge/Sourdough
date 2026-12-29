The owner's own SoundEngine, its Rust core (`rust/` there) at commit a2e862279589c1430e478880726bcf9b156320ce, 28 December 2026.
Only `src` and `packs`; not its Bevy plugin, which opens a sound card stream of its own: ours is fed by `src/ui/nature.rs`.
Changed: `Cargo.toml` alone (no workspace, no profiles). Nothing in `src` or `packs`. Improve the engine in its own repository, then copy it here again
and write the new commit above. Nothing is pushed there from here.
