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

## A MIDI keyboard
The MIDI button at the top connects one (Chrome, Brave, Edge, Firefox; the browser asks once, and only on this computer or over https). Middle C plays the sound as it was made, harder is louder, the
sustain pedal holds. A sound that ends by itself plays up to six keys at once, one that goes on plays the last. The mod wheel turns the first thing the game turns (`power`), 7 the volume. *Map a knob*:
click a knob or slider on the page, then turn one on the keyboard. A layer's knob goes along with the layer that is chosen. The map stays in the browser (`web/midi.js`).

## Sounding like an old keyboard
Three things make a synthesizer sound like a costly one, and none is on unless a sound asks for it. *Drift* (tone and wave layers) lets each voice wander out of tune by itself. *Glide* slides from the note before, if that
still sounds. *Touch* is how hard it is played: route it to a cutoff and a hard stroke opens the filter, from a MIDI keyboard too. `mono_lead`, `mono_bass`, `eighties_pad` and `crystal_keys` show how.

## Writing a song
*Score*, at the top, is where songs are written (`web/score.js`). Above are the bars: tracks downwards, bars to the right. Drag over some to choose them; *Repeat* (Ctrl+D) lays them down once more, *Fill*
to the end of the song. Below are the notes: *Steps* is a grid for beats, *Piano roll* has every pitch and length (click writes, drag moves, the right end stretches, right-click wipes, Shift-drag chooses).
A click on a sound at the left adds a track. *Rec* writes down what is played on the keys or a MIDI keyboard. Space plays, L goes round in the chosen bars. *Pumps* lets a kick push the others down, each by its
*Gives way*. *Save* writes `songs/<name>.json`, the file the game plays. It is worked out beside the page, a quarter of a second ahead (`score-worker.js`, `tape.js`), so a change is heard that much later.

*+ Recording*, or a file dropped on the score, makes a track of a whole recording: `web/tempo.js` guesses how fast it goes and where its first beat is, and asks. *Mic* writes down what is sung while the
song plays, from the chosen bar on. Both follow the song's BPM from then on, and their bars are copied, moved and cleared like any others. They lie in `sounds/rec_*.json`, which git leaves out.
Agents have `add_recording` for it.

## What a sound is
A small file in `sounds/`: only the knobs that were turned. Six layers (tone, noise, fm, struck, sparks, print, plaits, wave, sample), each with a note that bends,
a shape in time, a filter and grit; then equalizer, crush, swirl, phaser, chorus, echo, depth, room, bands and out. *Wobbles* can be drawn by hand (`curves`), go round or run once. *Routes* let a wobble, an envelope, chance or the game turn a knob.
*Inputs* are what the game turns while it plays: `power` of a thruster, `charge` of a rifle.

Up to eight other whole sounds can lie *on top* (`stack`), each with its own layers and effects, level, pitch and delay. They are copied into the
file, so the game needs only the one. An input moves whatever has an input of that name. What goes on by itself ends with the sound it lies on.
On a sound that goes on, one can come again (`every` so many seconds, `loose` for chance in when and how loud, `roam` for how far to either side): that is how
an ambience is made, a bed with things that happen in it. With `when` it does not play at the start, but each time the input of that name is switched on (goes over a half, and
under a quarter before the next time): the boost of `aether_drive`. One that goes on by itself lasts as long as the input is on.

## By chance
*Random* (or X) invents a sound of the kind chosen beside it: `web/random.js` puts each kind together from parts that suit it. Undo brings back what was there.

## Songs
A file in `songs/` is notes for sounds in `sounds/`, no recording: `bpm`, `bars`, and `tracks`, each a `sound`, its `level` in dB and its `notes` as
`[step, semitones, loudness, steps it lasts, knobs]`, sixteen steps to a bar. The page lists them, plays them with the sounds as they are saved, and is where they are written. `web/song.js` is all there is to it.

`wave` glides through one of twelve tables of single waves, warps it, and plays up to 16 voices of it. The tables are worked out from formulas in
`core/src/tables.rs` when a sound is loaded. The filters `ladder`, `comb`, `vowel` and `phaser` are in `core/src/filters.rs`. All of it is our own code.

`sample` plays recorded takes: `"samples": {"1": [{"rate", "note", "stereo", "round", "from", "licence", "data"}]}`, 16 bits as base64. The take nearest to the note is
played, several of one note by turns, so that no two hits are the same. `from` and `licence` have to say whose it is and by what right it is here; a test refuses anything in git that is
not free. `sounds/real_*.json` (drums, guitar, bass, piano, vibraphone) come from CC0 libraries: `node samples/make.mjs <folder>` makes them again, [THIRD-PARTY.md](THIRD-PARTY.md) names them.
Other sounds hold no recording.

A take that says its `bpm` follows the tempo of the song it plays in, and keeps its pitch (`core/src/stretch.rs`). `N.way` says what it is: `voice` and `drums` stay as they were recorded, and
now and then a little is left out or said twice where it fits; `music` is taken apart into its tones. What strikes passes at its own speed in all three. `N.from` is where in it a note begins,
`N.stretch` makes any take longer or shorter. At its own tempo it is played as it is, bit for bit. A sound holds ten minutes of recording at most, a stereo one counted twice.

A song can have up to four `moods`, `{name, at, rise}`: what the game turns while it plays, 0 to 1, `rise` seconds from one end to the other. A track says which it follows, as
`"moods": {"danger": [0.3, 0.6]}`: silent under 0.3, all there from 0.6; `[0.6, 0.3]` leaves as the mood comes, and one that follows two is only there if both let it. All tracks run on in time,
so what comes in is on the beat. Short notes of a track that is away are not worked out. `"round": true` runs the end into the beginning, without a fade, for music that goes on and on.
In Score, *+ Mood* makes one, its slider plays it, and each track has its choice below. An agent has `list_songs`, `read_song`, `save_song` and `listen_to_song`, which measures a song with its moods turned.

A song's `polish` is `[lows, highs]` in dB for the whole of it: under 150 Hz, over 3 kHz.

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

A sleeper counts as loud as it was when its inputs last stood where they are now, and as a new sound where they never stood; so turned up it comes back,
and one that trembles in silence takes nobody's place.

### Songs in the game
`Song::read` a file of `songs/`, then `Band::new(rate, &song, |file| ..)` with the sounds it names. It does what `web/song.js` does. A song is dear, so it does not belong in the
audio thread: `band.ahead(seconds)` splits it in two. A thread of low priority calls `fill` now and then and works it out ahead; the audio thread calls `render` on the other
half, which only copies, without a lock and without asking for memory. Should the first come too late, the sound dies away without a click, and `missed` counts it.

| Song | Length | Percent of a core, average / dearest 10 ms | Memory to play it | plus 4 s ahead | or plus all of it |
|---|--:|--:|--:|--:|--:|
| Still water | 124 s | 10 / 21 | 36 MB | 1.5 MB | 48 MB |
| Dubstep | 60 s | 11 / 30 | 70 MB | 1.5 MB | 23 MB |
| Boss battle | 72 s | 15 / 40 | 62 MB | 1.5 MB | 28 MB |

Worked out once whole (`ahead` with a little more than its length, `fill` until it says false), the memory to play it can be let go and only the last column stays, but it plays once.

- **Stays live:** `level(to, seconds)` on the copying half. Before the first sample, `level(0.0, 0.0)` and then `level(1.0, 3.0)` brings it in softly.
- **Comes late:** `input` on the band (`ahead.band()`), by as much as lies ahead, so 4 s with 4 s; with less ahead sooner. None of the three songs has a sound with inputs.
- **Is lost** when it is worked out whole: inputs, and the small differences from one time to the next. Random hats are then the same each time round.
- **Moods:** `band.mood("danger", 0.7)`, or `ahead.band().mood(..)`; `song.moods()` names them. It glides there by itself, and comes late by what lies ahead: half a second to one is plenty for a thread that
  is seldom kept waiting. *What follows you* (cave: `danger`), *Above the weather* (ship: `speed`, `under`), *Lanterns on the pier* (harbour: `night`, `company`) and *Weather coming* (sea: `storm`) are made for it
  and go round without a seam. They take 8 to 15 % of a core on average and 50 to 62 MB.
- `again(true)` before `ahead` plays it round and round; another song is another band.

### Memory
A `Player` holds about 4 MB, as it has room for six notes at once and long echoes, and each sound stacked on it about 2.5 MB more: `neon_drive` 7, `thunderstorm` 10, `derelict_ship` 19.
`Player::with_voices(rate, seed, 2)` is enough for what goes on by itself and takes 2.3 instead of 4. So a pool of 64 sounds is some 250 MB: put in it what the place needs, not all there is.

### What the game turns, and from what
All inputs go from 0 to 1 and glide by themselves (`ease`), so ten times a second is enough, except for a blade: every frame. Levels are the owner's to judge by ear.

| In the game | Sound | Turn | From what the game has |
|---|---|---|---|
| Ship's engines | `aether_drive`, `neon_drive`, `crystal_engine`, `dragon_heart`, `ion_drive`, `wind_spirit` or `thruster`: the owner chooses | `power` (all) | `Engine.power` as it is. `start` when it rises over 0.01, `stop` when it falls under |
| | `thruster` | `burn` | `Engine.burn` |
| | `ion_drive`, `dragon_heart` | `strain`, `rage` | `Engine.burn` |
| | `aether_drive` | `wonder` | `Engine.speed / 38`, at most 1, as `synth.rs` does for the rush of air |
| | `aether_drive` | `boost` | 1 while the burner is asked for (`hurry`, with something asked of her, off the ground), else 0; the push of `star_boost` comes by itself, at its loudest 0.4 s later |
| | `crystal_engine` | `crack` | `Ship.shaken` (not in `ToUi::Engine` yet); else leave it at 0 |
| | any | ears | `Engine.near` and `way`; `matters` 10 when `inside`. The dulling under the hood is a filter of the game's: keep it behind this |
| Laser rifle | `laser_rifle` | nothing | A shot is always whole: `start(0, 1)`. The game has no charge |
| | `laser_charged` | `charge` | Only if the rifle ever gets one: seconds held / seconds to full; `stop` fires it |
| Portal gun | `portal_blue`, `portal_orange` | nothing | `start(0, 1)` when shot |
| | `portal_open`, `deny` | ears | Where the ball lands: `heard(.., 16.0)`, `deny` at 0.8 of it |
| Open portal | `portal_hum` | `near` | `1 - distance / 4 m`, at least 0 (the hum's own reach is 1.8 m) |
| | | `stir` | 1 when `Motion.flung` begins or `portal_open` sounds, then down to 0 in about 0.6 s |
| Going through | `teleport` | nothing | When `Motion.flung` begins |
| Sword, axe, hammer | `steel_whoosh` | `swing` | Speed of the tip against its fastest, at most 1: `edge[3]` against `before[3]` over `dt` in `in_hand.rs`. By `swing.rs` a sword's tip reaches 33 to 39 m/s, an axe's 17 to 19, a hammer's 15 to 18: divide by 35, 18 and 17. Keep it going while the thing is in the hand; still, it is silent |
| | | `weight` | 0 sword, 0.5 axe, 1 hammer, set before `start` |
| | `blade` | `swing` | The same, for a sword of light |
| | `sword_clash` | `start(semitones, loud)` | When it hits iron: semitones `-5 * (hard - 1)`, loud `0.6 * hard`, at most 1, with `Heft.hard` 1, 1.5 and 2.2 |
| Robots | `servo` | `speed` | The head's `turn.length() / 1.1` (1.1 rad/s is its limit). `start` over 0.5 rad/s, `stop` under 0.08, where `joint` is said now. Falling limbs: `Member.speed.length() / 9` |
| | `hull_clang`, `metal_groan` | `loud` | `clang` when a part comes off; `metal_groan` when it falls (`touchdown`) |
| Forge, coals | `coals` | `press` | 0.2 when left alone. A robot's furnace: `fire * fire`, as `coals()` gives |
| Anvil | `anvil` | `heat` | 0 cold, 1 white hot: how hot the piece on it is, set before `start`; the bare anvil is 0. `start(0, loud)`, loud `0.6 * hard`, at most 1 |
| Bellows | `bellows` (its coals are in it: not `coals` as well) | `press`, `draw` | How fast they are pressed shut and drawn open, against the fastest; only one of them over 0. The game has no bellows yet |

### What each costs
Percent of one core at 48 kHz, native, while it sounds, all inputs full (Ryzen 7 9700X; `cargo run --release --example price -- --readme` in `core/` writes this anew). A slower processor
takes more. `lean(n)` on a `Patch`, before `load`, is the cheaper setting: at most `n` voices a layer, nearly as loud (derelict_ship 1.4 dB quieter, the others within 0.7), less lush; shown for those over 2.5 %. With `lean(4)` no strong part of the
sound moved by more than 1.3 dB in the 14 that were dearest, with `lean(3)` by up to 3.2 dB (`dub_wobble`, `ion_drive` most). `outside()` is `lean(3)` without what lies on top (`stack`): a
ship heard from outside, without its ignition. All that would be over 3 % stay under it so. To go from one to the other, hold both in
the pool, since `load` asks for memory: when somebody boards, set the inputs of the inside one, `join` it (that is `start` without the ignition), and turn
the outside one down over about a second, for the inside one comes up as softly as its attacks say; then `stop` that.

<!-- prices -->
| Sound | on average | dearest 0.1 s | `lean(4)` | `lean(3)` | `outside()` |
|---|--:|--:|--:|--:|--:|
| neon_drive | 4.2 | 5.4 | 3.8 | 3.6 | 2.6 |
| aether_drive | 4.1 | 5.3 | 3.8 | 3.7 | 2.6 |
| dragon_heart | 3.8 | 5.1 | 3.5 | 3.4 | 2.4 |
| crystal_engine | 3.8 | 5.0 | 3.6 | 3.5 | 2.5 |
| cave | 3.3 | 4.6 | 3.3 | 3.2 | 1.0 |
| reactor_room | 3.0 | 4.2 | 3.1 | 3.0 | 1.6 |
| alien_jungle | 2.9 | 4.2 | 2.8 | 2.9 | 1.5 |
| black_hole | 2.8 | 3.0 | 2.4 | 2.4 | 2.4 |
| ion_drive | 2.7 | 2.9 | 1.9 | 1.8 | 1.8 |
| derelict_ship | 2.5 | 3.1 | 2.4 | 2.4 | 1.3 |
| portal_hum | 2.2 | 2.5 |  |  |  |
| laser_charged | 2.2 | 2.4 |  |  |  |
| dub_wobble | 2.1 | 2.3 |  |  |  |
| bellows | 2.0 | 2.1 |  |  |  |
| dub_growl | 1.9 | 2.2 |  |  |  |
| warp_core | 1.9 | 2.1 |  |  |  |
| thruster | 1.8 | 2.0 |  |  |  |
| time_stop | 1.8 | 2.5 |  |  |  |
| beast_roar | 1.8 | 2.6 |  |  |  |
| plasma_cannon | 1.7 | 2.3 |  |  |  |
| shield | 1.6 | 1.8 |  |  |  |
| star_boost | 1.6 | 2.7 |  |  |  |
| heal | 1.6 | 2.9 |  |  |  |
| treasure | 1.6 | 2.6 |  |  |  |
| arc | 1.5 | 1.9 |  |  |  |
| wind_spirit | 1.5 | 1.8 |  |  |  |
| calm_pad | 1.4 | 1.6 |  |  |  |
| boss_choir | 1.4 | 1.8 |  |  |  |
| thunderstorm | 1.4 | 2.0 |  |  |  |
| ice_spell | 1.3 | 2.3 |  |  |  |
| blade | 1.3 | 1.5 |  |  |  |
| plasma_hit | 1.3 | 1.9 |  |  |  |
| ufo | 1.3 | 1.5 |  |  |  |
| star_ignite | 1.3 | 2.2 |  |  |  |
| dub_boom | 1.3 | 1.7 |  |  |  |
| portal_open | 1.3 | 1.7 |  |  |  |
| fireball | 1.3 | 2.1 |  |  |  |
| teleport | 1.3 | 1.8 |  |  |  |
| dub_screech | 1.2 | 1.4 |  |  |  |
| dub_pad | 1.2 | 1.5 |  |  |  |
| explosion | 1.2 | 1.7 |  |  |  |
| giant_step | 1.2 | 1.7 |  |  |  |
| servo | 1.2 | 1.4 |  |  |  |
| boss_taiko | 1.2 | 1.5 |  |  |  |
| boss_crash | 1.2 | 1.8 |  |  |  |
| ghost_wail | 1.2 | 1.6 |  |  |  |
| laser_rifle | 1.2 | 1.5 |  |  |  |
| alien_speech | 1.2 | 1.5 |  |  |  |
| boss_brass | 1.1 | 1.7 |  |  |  |
| hull_clang | 1.1 | 1.8 |  |  |  |
| dub_riser | 1.1 | 1.4 |  |  |  |
| metal_groan | 1.1 | 1.6 |  |  |  |
| lightning | 1.1 | 1.7 |  |  |  |
| portal_orange | 1.1 | 1.4 |  |  |  |
| portal_blue | 1.1 | 1.4 |  |  |  |
| airlock | 1.0 | 1.3 |  |  |  |
| sword_clash | 1.0 | 1.7 |  |  |  |
| thunder | 0.9 | 1.5 |  |  |  |
| deny | 0.9 | 1.1 |  |  |  |
| calm_glass | 0.9 | 1.3 |  |  |  |
| boss_strings | 0.9 | 1.6 |  |  |  |
| campfire | 0.9 | 1.0 |  |  |  |
| anvil | 0.9 | 1.5 |  |  |  |
| glass_break | 0.9 | 1.7 |  |  |  |
| dub_snare | 0.9 | 1.0 |  |  |  |
| steel_whoosh | 0.9 | 1.0 |  |  |  |
| coals | 0.8 | 1.0 |  |  |  |
| boss_lead | 0.8 | 1.6 |  |  |  |
| dub_pluck | 0.8 | 1.2 |  |  |  |
| water_drip | 0.8 | 0.9 |  |  |  |
| calm_keys | 0.8 | 1.0 |  |  |  |
| tiny_critter | 0.7 | 0.8 |  |  |  |
| steam_burst | 0.7 | 0.9 |  |  |  |
| calm_pulse | 0.7 | 0.8 |  |  |  |
| calm_shore | 0.7 | 0.8 |  |  |  |
| dub_robot | 0.7 | 0.9 |  |  |  |
| dub_lead | 0.7 | 1.2 |  |  |  |
| confirm | 0.7 | 0.8 |  |  |  |
| calm_brush | 0.7 | 0.9 |  |  |  |
| night_creature | 0.6 | 0.9 |  |  |  |
| dub_kick | 0.6 | 0.7 |  |  |  |
| calm_bass | 0.5 | 0.6 |  |  |  |
| boss_bass | 0.3 | 0.6 |  |  |  |
| dub_open_hat | 0.3 | 0.3 |  |  |  |
| dub_hat | 0.2 | 0.3 |  |  |  |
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
