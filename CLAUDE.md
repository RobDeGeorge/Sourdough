# Mindtide

**Start with `BOARD.md`: where the last session left off.**

A world to walk around in: Rust and Bevy 0.20, Avian physics, scenes from
Blender. It runs in the browser; a desktop build exists for testing. For now
it is a sandbox: no quests, combat, inventory or multiplayer.

## Where things are

| | |
|---|---|
| `~/mindtide` | the live copy, branch `main`. `mindtide.service` serves it on port 8800. Do not edit here. |
| `~/mindtide-dev` | where work happens, a git worktree. Commit here, then `scripts/mt deploy`. |
| `~/mindtide-backups` | full copies, including files git leaves out |
| git tag `handover-20261224` | the project before the rebuild |

The web server itself is `_MyServer/_Mindtide/server.py`; its rules are in that folder.

## Commands

`scripts/mt` is the only build tool; run it bare for the list. Run
`scripts/mt check` before every deploy. It walks a real player through the real
area and drives the web build in a real browser. Look at the pictures in
`target/shots/` too: a test cannot tell that the world looks wrong.

## How the code is laid out

| file | job |
|---|---|
| `src/state.rs` | Loading, Building, Playing; whether a panel is open |
| `src/messages.rs` | everything the game and the interface say to each other |
| `src/area.rs` | loads an area, and travels between them |
| `src/world/painted.rs` | how every surface is lit and what it is made of (`painted.wesl`) |
| `src/world/air.rs` | sky colour, haze and lamp glow, shared by all shaders (`air.wesl`) |
| `src/world/water.rs`, `ripples.rs` | the sea; a wave simulation around the player |
| `src/world/smoke.rs`, `fire.rs`, `wind.rs` | smoke, sparks, spray, flames, and the wind that moves them |
| `src/world/day.rs` | the clock: what every hour looks like, sun, moons, when lamps burn |
| `src/world/grass.rs`, `herbs.rs` | grass, mallow, chickweed and straw, grown on the ground when an area is built |
| `src/world/merge.rs` | small fixed things drawn as one |
| `src/world/lights.rs` | moon, camp fire, beacon; lamps that stay put are lit in `painted.wesl` |
| `src/world/loose.rs` | things to push, carry, throw and float |
| `src/world/boat.rs` | the boat you can row |
| `src/world/burning.rs` | wood on the camp fire: catches, flares, crumbles |
| `src/world/hand_lamp.rs` | the lantern you can carry |
| `src/world/seats.rs` | places to sit |
| `src/world/contact.rs` | shade where loose things touch the ground |
| `src/world/stones.rs`, `footprints.rs` | things the player does to the place |
| `src/world/hearing.rs` | what can be heard here; `web/sound.js` makes the sounds |
| `src/world/people.rs`, `birds.rs` | people breathing, blinking, looking at you; gulls |
| `src/world/hanging.rs` | lanterns that swing in the wind |
| `src/world/` | also scene, collision, lights, sky |
| `src/player/input.rs` | keys and mouse into `PlayerIntent` |
| `src/player/motion.rs` | how a body moves through solid things, with tests |
| `src/player/camera.rs` | the view |
| `src/ui/` | `web.rs` talks to `web/index.html`; `desktop.rs` is a plain stand-in |
| `src/autotest.rs` | walks `tests/routes/*.json` (feature `autotest`) |

## Rules

- Plugins meet through `AppState`, `PlayerIntent` and `messages.rs`. Do not
  reach from one into another.
- Change `messages.rs` and `web/index.html` together: they are two ends of one thing.
- Anything new in a scene is solid unless tagged otherwise in Blender: `docs/areas.md`.
- Everything spawned for an area needs `InArea` (or a parent with it), or it stays
  behind when the player leaves.
- Things that change with the hour read `Now` (`day.rs`). `Now::at` lists the colours of the day; the one at 19:00 is the area's own `look`. Tests and photos stand still at 19:00; a view in `tests/views/` can say `"hour"`, and the page takes `?hour=12`.
- `CurrentArea` is gone while travelling: a system that needs it outside `Playing` must say so in its `run_if`, or the game stops.
- Telling every surface the hour is dear, so they take turns (`paint_the_air`).
- Colours and air are settings: `Look` in `src/area.rs`, changed per area by `look` in `area.json`.
- A Rust struct sent to a shader and its WESL twin must match field for field.
- Anything timed in both Rust and a shader uses `elapsed_secs_wrapped`, or they drift apart.
- `swell` in `water.rs` and in `ocean.wesl` are the same sum, so boats ride what is drawn.
- In a shader, guard every `normalize` that could get zero: one bad pixel turns the whole view black through bloom.
- `scripts/mt photo` says nothing if a shader breaks; look for "failed to process" and missing things.
- Sky and glow meshes need `NotShadowCaster`, or they put the world in shadow.
- The browser is WebGL2: one directional light, one shadow cascade, no compute.
  Extra lights vanish with only a warning. See `FULL_LIGHTING` in `lights.rs`.
- Lamps that stay put have their shadows worked out at export (`blender/lib/reach.py`). Move a lamp or a wall, export again.
- When frames run late the page draws less sharply, or leaves out shadows (`Ease` in `src/state.rs`). `?sharp=0.6` and `?ease=2` set them by hand.
- Export rounds the numbers in `scene.glb` (`blender/lib/slim.py`), and `scripts/mt` puts a `.gz` beside big files for the server to send.
- The page asks again for files the server fails to send: `window.fetch` in `web/index.html`.
- Sounds were shaped by comparing pictures of them with real recordings. Nobody has judged them by ear yet.
- 16 lamps to an area: `MAX_LAMPS` in `air.rs`.
- Changed where you can walk? Add or update a leg in `tests/routes/`.
- `blender/areas/<id>.blend` is the master for an area. Edit it by hand, then
  `scripts/mt export <id>`. Never edit `layout.json` or `scene.glb`.
- `blender/legacy/` is how the cove was first made. Do not run it: it would
  overwrite the master.
- Ground, sea and plants come from `blender/land/<id>.py`: `docs/land.md`. `scripts/mt land <id>` replaces them, so never sculpt `Ground` by hand.
- After changing anything built in Blender, run `blender/props.py` on the area: it redoes wood grain and baked shade.
- Build new things from photographs in `reference/`, by our own hand: `docs/art.md`, `docs/things.md`. No more downloaded models.

## The board

`BOARD.md` says where the work stands, what is next and what the owner has
decided. Read it first. Keep it true as you go, not at the end, because a
session can stop at any moment:

- Starting something: put it under "Doing now", with what is left to do.
- Every step that works, and before every long check: update "Where I left off".
- The owner asks for or decides something: write it down before starting on it.
- Finished and live: move it to "Done", one dated line. Drop old lines when it passes twenty.

Commit it with the work it describes. It shows at http://192.168.0.165:8800/board,
read straight from this folder, so it needs no deploy. Write it in plain words:
the owner reads it too.

Known blemishes are in `docs/blemishes.md`.
