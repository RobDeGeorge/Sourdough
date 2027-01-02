The player of the owner's sound bench: `sound/bench/core/src` in Sourdough at commit bd52da42 (the engine as of 8fa317d0), 30 December 2026, and of `sound/bench/sounds` what the game plays.
Changed: `src/wasm.rs`, which is for the bench's page, is not here, nor its two lines in `src/lib.rs`; `Cargo.toml` (no workspace, mi-plaits-dsp from beside it). Nothing else.
All 48 sounds of the game were played through this and the one before, 576 plays: the same bits, the same cost, no memory asked for while playing.
It can also play recordings (`sample`) and songs. The game uses neither.
Make and change sounds on the bench, then copy them here again and write the new commit above. `src/ui/bench.rs` plays them.
In `sounds/bellows.json` the coals under it crackle less than on the bench: beside a hearth 37 clicks a second lay over everything else.
Layer 3: level -13 to -17, rate 5 to 3, color 0.9 to 0.6. Layer 4: level -26 to -33, rate 28 to 9, color 1 to 0.7. Copying the sound anew brings the old ones back.
The guns and portals (`portal_*`, `laser_rifle`; `portal_through` is the bench's `teleport`, `portal_no` is made from `portal_blue`) are tuned to the ship's chord,
G and D, and have her choir and glass in the tail. They are only here so far, not on the bench: copying the bench's anew loses that.
The switches and the menu (`lamp_click`, `relay_click`, `lantern_wheel`, `ui_*`) are made here too, for notes 112 and 113.
`tree_crack`, `tree_falls` and `tree_lands` are note 99. `wolf_breath`, `wolf_growl` and `wolf_snarl` are the werewolf, told how close one is. `break_barrel`, `break_crate`, `break_bucket`, `break_float`, `break_bottle` and `break_ware` (note 110) are made here, and told how hard the blow was. `aether_under` takes the place of the fire while she dives. `aether_fire` (note 97) is her fire, burner and all, and `aether_ground` the weight under it, below some 200 Hz; made here to go under and over `aether_drive`. That one lost its own push
(`star_boost`) and its hiss, has fewer voices, and its lowest note is three that drift: alone it stood 18 dB over all beside it and boomed.
The spell book (note 150): `earth_spike`, `earth_wall`, `earth_sinks`, `earth_dull`, `fire_cast`, `fire_burst`, `ice_cast`, `ice_hits`, `gust_cast`, `gust_hits` and `page_turns` are made here, told how large or how full it is.
The ring of spells (note 177): `wheel_rises`, `wheel_taken` and one small note for each spell, `wheel_fire`, `wheel_ice`, `wheel_wind` and `wheel_earth`, made here.
The Skimmer (note 155): `skimmer_fan` is told how fast her fan turns, how hard it pulls, how far she leans and how deep she is pressed; `skimmer_air` is the wind past her rider and the spray; `skimmer_hop`, `skimmer_lands` and `skimmer_boost` (note 170) sound once. All five are made here.
