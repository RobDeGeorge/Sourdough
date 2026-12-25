# Mindtide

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
| `src/world/` | scene, collision, lights, sky, water |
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
- The sky colours are in `sky.rs`; `ocean.wesl` has a copy of the formula. Change both.
- Sky and glow meshes need `NotShadowCaster`, or they put the world in shadow.
- The browser is WebGL2: one directional light, one shadow cascade, no compute.
  Extra lights vanish with only a warning. See `FULL_LIGHTING` in `lights.rs`.
- The browser has room for 17 lights in view: see `light_grid` in `camera.rs`.
- Changed where you can walk? Add or update a leg in `tests/routes/`.
- `blender/areas/<id>.blend` is the master for an area. Edit it by hand, then
  `scripts/mt export <id>`. Never edit `layout.json` or `scene.glb`.
- `blender/legacy/` is how the cove was first made. Do not run it: it would
  overwrite the master.
- Prefer scenery of our own (`blender/lib/mindtide.py`) over more downloaded models.

## Next

Phase 4: load areas as you walk, distant detail, compressed downloads.
Phase 5: the look of an area in one live-reloading file.
Also: our own way of making terrain. Known blemishes are in `docs/blemishes.md`.
The desktop version is on hold; only the tests use that build.
