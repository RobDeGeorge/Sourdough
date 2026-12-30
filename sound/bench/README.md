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

## Files
- `core/src/knobs.rs`: every knob, once. Page, tools and player all read this list. After a change in `core/`: `./build`, which makes `web/bench.wasm`.
- `web/`: the page. `bench.js` holds the sound, its log and undo; `measure.js` describes and compares; `match.js` tunes.
- `server.js`, `tools.js`, `mcp.js`: the server and the tools for agents.

## Tests
`npm test` here, and `cargo test` in `core/`.

## Good to know
- It listens on this computer only. `--listen 0.0.0.0` opens it to the network: there is no password, so anybody there can change and save sounds.
- Over a plain network address browsers keep their audio thread to themselves; the page then plays by an older way that may stutter when the computer is busy.
- `web/outfit.ttf` is Outfit, under the OFL (`web/outfit-OFL.txt`).
