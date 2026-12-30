# The sound bench

A synthesizer for the sounds that nature does not make: thrusters, laser rifles, portals, impacts. You turn the knobs in the browser, agents
turn the same ones over MCP, and both hear or see what the other does. Rain, wind, steps and animals stay with [`../rust`](../rust).

```bash
node sound/bench/server.js
```

Then open http://localhost:8811/. Node 20 or newer; nothing to install.

For Claude Code, once, from the project's folder:

```bash
claude mcp add sound-bench -- node sound/bench/mcp.js
```

`mcp.js` joins the bench that is open, or opens one for as long as the agent is there. Whoever opened it decides the folder where sounds are
saved: its own `sounds/`. With several working folders, start `server.js` in the one that counts.

## What a sound is
A small file in `sounds/`: only the knobs that were turned. Six layers (tone, noise, fm, struck, sparks, print, plaits, wave), each with a note that bends,
a shape in time, a filter and grit; then equalizer, crush, swirl, phaser, chorus, echo, depth, room, bands and out. *Wobbles* can be drawn by hand (`curves`), go round or run once. *Routes* let a wobble, an envelope, chance or the game turn a knob.
*Inputs* are what the game turns while it plays: `power` of a thruster, `charge` of a rifle.

Up to eight other whole sounds can lie *on top* (`stack`), each with its own layers and effects, level, pitch and delay. They are copied into the
file, so the game needs only the one. An input moves whatever has an input of that name. What goes on by itself ends with the sound it lies on.
On a sound that goes on, one can come again (`every` so many seconds, `loose` for chance in when and how loud, `roam` for how far to either side): that is how
an ambience is made, a bed with things that happen in it.

## By chance
*Random* (or X) invents a sound of the kind chosen beside it: `web/random.js` puts each kind together from parts that suit it. Undo brings back what was there.

## Songs
A file in `songs/` is notes for sounds in `sounds/`, no recording: `bpm`, `bars`, and `tracks`, each a `sound`, its `level` in dB and its `notes` as
`[step, semitones, loudness, steps it lasts, knobs]`, sixteen steps to a bar. The page lists them and plays them with the sounds as they are saved. `web/song.js` is all there is to it.

`wave` glides through one of twelve tables of single waves, warps it, and plays up to 16 voices of it. The tables are worked out from formulas in
`core/src/tables.rs` when a sound is loaded. The filters `ladder`, `comb`, `vowel` and `phaser` are in `core/src/filters.rs`. All of it is our own code.

`plaits` is the 24 engines of Mutable Instruments Plaits, borrowed: see [THIRD-PARTY.md](THIRD-PARTY.md).

A real-world *reference* is only measured, never played in the game and never put into git (`references/`). The bench says how near a sound is
to it, can turn the knobs towards it by itself, and can shape a layer of fresh noise like it (`print`). Use CC0 or public domain ones.

## In the game
`core/` is the player, in Rust, and the page runs the same code as WebAssembly, so the game sounds as the bench does. It is **not yet fitted into the game**.
See the top of `core/src/lib.rs`: `load`, `input`, `start`, `render`, `stop`. `render` never asks for memory. It could be one more node in
`src/ui/synth.rs`, as `nature.rs` is, with a switch of its own.

### Many at once
`Pool::new(rate, room, most)` holds up to `room` sounds and works out no more than `most` at any moment; `limit(n)` changes that while it plays.
The game says how loud each is at either ear (`ears(key, left, right)`: distance, direction, walls) and, if something must not be lost, that it
`matters` more. Whatever counts least (loudness of the sound × nearer ear × `matters`) fades within 12 ms. What goes on by itself sleeps, costs nothing, and comes back
softly when there is room, or when an input or a new start gives it a chance to be louder than it was; a shot that nobody would hear is dropped, not played late. Load a `Player` beside the audio thread, `add` it there; `ears`, `start`,
`input` and `render` ask for no memory. Letting go of what `remove` returns gives memory back, so do that beside the audio thread too. The pool's
output is not held under 1.

### What the game turns, and from what
All inputs go from 0 to 1 and glide by themselves (`ease`), so ten times a second is enough, except for a blade: every frame. Levels are the owner's to judge by ear.

| In the game | Sound | Turn | From what the game has |
|---|---|---|---|
| Ship's engines | `aether_drive`, `neon_drive`, `crystal_engine`, `dragon_heart`, `ion_drive`, `wind_spirit` or `thruster`: the owner chooses | `power` (all) | `Engine.power` as it is. `start` when it rises over 0.01, `stop` when it falls under |
| | `thruster` | `burn` | `Engine.burn` |
| | `ion_drive`, `dragon_heart` | `strain`, `rage` | `Engine.burn` |
| | `aether_drive` | `wonder` | `Engine.speed / 38`, at most 1, as `synth.rs` does for the rush of air |
| | `crystal_engine` | `crack` | `Ship.shaken` (not in `ToUi::Engine` yet); else leave it at 0 |
| | any | ears | `Engine.near` and `way`; `matters` 10 when `inside`. The dulling under the hood is a filter of the game's: keep it behind this |
| Laser rifle | `laser_rifle` | nothing | A shot is always whole: `start(0, 1)`. The game has no charge |
| | `laser_charged` | `charge` | Only if the rifle ever gets one: seconds held / seconds to full; `stop` fires it |
| Portal gun | `portal_blue`, `portal_orange` | nothing | `start(0, 1)` when shot |
| | `portal_open`, `deny` | ears | Where the ball lands: `heard(.., 16.0)`, `deny` at 0.8 of it |
| Open portal | `portal_hum` | `near` | `1 - distance / 4 m`, at least 0 (the hum's own reach is 1.8 m) |
| | | `stir` | 1 when `Motion.flung` begins or `portal_open` sounds, then down to 0 in about 0.6 s |
| Going through | `teleport` | nothing | When `Motion.flung` begins |
| Sword, axe, hammer | `blade` (a blade of light, for a sword that is one) | `swing` | Speed of the tip / 35 m/s, at most 1: `edge[3]` against `before[3]` over `dt` in `in_hand.rs`. By `swing.rs` a sword's tip reaches 33 to 39 m/s, an axe's 17 to 19, a hammer's 15 to 18 |
| | `sword_clash` | `start(semitones, loud)` | When it hits iron: semitones `-5 * (hard - 1)`, loud `0.6 * hard`, at most 1, with `Heft.hard` 1, 1.5 and 2.2 |
| Robots | `servo` | `speed` | The head's `turn.length() / 1.1` (1.1 rad/s is its limit). `start` over 0.5 rad/s, `stop` under 0.08, where `joint` is said now. Falling limbs: `Member.speed.length() / 9` |
| | `hull_clang`, `metal_groan` | `loud` | `clang` when a part comes off; `metal_groan` when it falls (`touchdown`) |
| Forge, coals | `campfire` | `size` | Forge 1. A robot's furnace: `fire * fire`, as `coals()` gives |
| Anvil | `hull_clang` | `start(semitones, loud)` | semitones about +12, loud `0.6 * hard`, at most 1 |

There is no steel whoosh, no bellows and no anvil among the sounds yet: for those `whoosh`, `forge` and `anvil` in `synth.rs` are nearer.

### What each costs
Percent of one core at 48 kHz, native, while it sounds, all inputs full (Ryzen 7 9700X; `cargo run --release --example price -- --readme` in `core/` writes this anew). A slower processor
takes more. `lean(n)` on a `Patch`, before `load`, is the cheaper setting: at most `n` voices a layer, nearly as loud (derelict_ship 1.4 dB quieter, the others within 0.7), less lush; shown for those over 2.5 %. With `lean(4)` no strong part of the
sound moved by more than 1.3 dB in the 14 that were dearest, with `lean(3)` by up to 3.2 dB (`dub_wobble`, `ion_drive` most). The last column also clears `patch.stack`, which takes away what lies on top: for what is far off.

<!-- prices -->
| Sound | on average | dearest 0.1 s | `lean(4)` | `lean(3)` | `lean(3)`, no stack |
|---|--:|--:|--:|--:|--:|
| neon_drive | 4.2 | 5.4 | 3.7 | 3.6 | 2.5 |
| aether_drive | 4.1 | 5.2 | 3.7 | 3.6 | 2.6 |
| dragon_heart | 3.8 | 5.0 | 3.5 | 3.3 | 2.4 |
| crystal_engine | 3.6 | 4.8 | 3.6 | 3.4 | 2.5 |
| cave | 3.2 | 4.1 | 3.2 | 3.2 | 1.0 |
| reactor_room | 3.1 | 4.1 | 3.1 | 3.0 | 1.7 |
| alien_jungle | 3.0 | 4.2 | 2.9 | 2.8 | 1.5 |
| black_hole | 2.8 | 3.0 | 2.5 | 2.4 |  |
| ion_drive | 2.7 | 2.9 | 1.9 | 1.8 |  |
| derelict_ship | 2.5 | 3.1 |  |  |  |
| portal_hum | 2.2 | 2.5 |  |  |  |
| dub_wobble | 2.1 | 2.4 |  |  |  |
| laser_charged | 2.1 | 2.3 |  |  |  |
| dub_growl | 1.9 | 2.1 |  |  |  |
| warp_core | 1.9 | 2.0 |  |  |  |
| time_stop | 1.8 | 2.5 |  |  |  |
| thruster | 1.8 | 2.0 |  |  |  |
| beast_roar | 1.8 | 2.6 |  |  |  |
| star_boost | 1.6 | 2.6 |  |  |  |
| plasma_cannon | 1.6 | 2.2 |  |  |  |
| heal | 1.6 | 2.9 |  |  |  |
| shield | 1.6 | 1.8 |  |  |  |
| boss_choir | 1.6 | 1.8 |  |  |  |
| treasure | 1.6 | 2.6 |  |  |  |
| wind_spirit | 1.5 | 1.6 |  |  |  |
| arc | 1.5 | 1.8 |  |  |  |
| calm_pad | 1.5 | 1.7 |  |  |  |
| giant_step | 1.4 | 1.7 |  |  |  |
| thunderstorm | 1.3 | 2.0 |  |  |  |
| star_ignite | 1.3 | 2.2 |  |  |  |
| ufo | 1.3 | 1.4 |  |  |  |
| blade | 1.3 | 1.4 |  |  |  |
| ice_spell | 1.3 | 2.3 |  |  |  |
| fireball | 1.3 | 2.0 |  |  |  |
| portal_open | 1.3 | 1.7 |  |  |  |
| plasma_hit | 1.3 | 1.9 |  |  |  |
| boss_taiko | 1.3 | 1.6 |  |  |  |
| teleport | 1.3 | 1.7 |  |  |  |
| dub_boom | 1.2 | 1.6 |  |  |  |
| dub_pad | 1.2 | 1.5 |  |  |  |
| dub_screech | 1.2 | 1.3 |  |  |  |
| hull_clang | 1.2 | 1.9 |  |  |  |
| laser_rifle | 1.2 | 1.6 |  |  |  |
| metal_groan | 1.2 | 1.6 |  |  |  |
| explosion | 1.2 | 1.7 |  |  |  |
| boss_brass | 1.2 | 1.7 |  |  |  |
| servo | 1.2 | 1.4 |  |  |  |
| ghost_wail | 1.2 | 1.6 |  |  |  |
| deny | 1.2 | 1.4 |  |  |  |
| lightning | 1.1 | 1.8 |  |  |  |
| boss_crash | 1.1 | 1.7 |  |  |  |
| alien_speech | 1.1 | 1.5 |  |  |  |
| dub_riser | 1.1 | 1.3 |  |  |  |
| portal_orange | 1.1 | 1.3 |  |  |  |
| portal_blue | 1.0 | 1.4 |  |  |  |
| airlock | 1.0 | 1.3 |  |  |  |
| sword_clash | 1.0 | 1.6 |  |  |  |
| calm_glass | 1.0 | 1.3 |  |  |  |
| glass_break | 0.9 | 1.6 |  |  |  |
| boss_strings | 0.9 | 1.6 |  |  |  |
| thunder | 0.9 | 1.2 |  |  |  |
| campfire | 0.9 | 0.9 |  |  |  |
| water_drip | 0.9 | 1.0 |  |  |  |
| dub_snare | 0.9 | 1.0 |  |  |  |
| dub_pluck | 0.8 | 1.2 |  |  |  |
| boss_lead | 0.8 | 1.5 |  |  |  |
| calm_keys | 0.8 | 1.0 |  |  |  |
| calm_pulse | 0.7 | 0.9 |  |  |  |
| tiny_critter | 0.7 | 0.8 |  |  |  |
| steam_burst | 0.7 | 0.8 |  |  |  |
| calm_shore | 0.7 | 0.8 |  |  |  |
| dub_lead | 0.7 | 1.2 |  |  |  |
| dub_robot | 0.7 | 0.8 |  |  |  |
| confirm | 0.7 | 0.8 |  |  |  |
| calm_brush | 0.6 | 0.8 |  |  |  |
| night_creature | 0.6 | 0.9 |  |  |  |
| dub_kick | 0.6 | 0.7 |  |  |  |
| calm_bass | 0.5 | 0.6 |  |  |  |
| boss_bass | 0.3 | 0.6 |  |  |  |
| dub_open_hat | 0.3 | 0.3 |  |  |  |
| dub_hat | 0.3 | 0.3 |  |  |  |
| dub_sub | 0.2 | 0.2 |  |  |  |
<!-- /prices -->

## Files
- `core/src/knobs.rs`: every knob, once. Page, tools and player all read this list. After a change in `core/`: `./build`, which makes `web/bench.wasm`.
- `web/`: the page. `bench.js` holds the sound, its log and undo; `measure.js` describes and compares; `match.js` tunes.
- `server.js`, `tools.js`, `mcp.js`: the server and the tools for agents.
- `licences.py`: writes `THIRD-PARTY-RUST.txt`, the notices of the crates in `web/bench.wasm`; `./build` runs it.

## Tests
`npm test` here, and `cargo test` in `core/`.

## Good to know
- It listens on this computer only. `--listen 0.0.0.0` opens it to the network: there is no password, so anybody there can change and save sounds.
  Agents can then only add references that lie in `references/` already.
- Over a plain network address browsers keep their audio thread to themselves; the page then plays by an older way that may stutter when the computer is busy.
- `web/outfit.ttf` is Outfit, under the OFL (`web/outfit-OFL.txt`).
