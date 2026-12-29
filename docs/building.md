# Build mode: placing things while the game runs

Two pairs of hands work on one list, kept on kora: `scripts/build` there, and M in the game. A change stands in every game that
runs within about a second. Nothing is built.

**In the game.** M turns it on and off. Click takes up what you look at and puts it down again. E takes a new one in the hand; the
wheel chooses which while you look at nothing that was placed. The wheel turns, with Shift it changes the size, with Alt the
height. X takes away, Z takes back your own last change here since you started the game, Shift and Z bring it back, F5 saves, the right button lets go. The panel says it all.

**The ground.** G in Build mode takes the ground brush instead of things, and G again the things. Hold the button and the land
rises; with Shift it sinks. The wheel chooses raise, smooth or flatten (as high as where you begin), Alt and the wheel how wide. Undo
and save are the same as for things. What stands there goes along: things, trees, robots, the ship, you. Where the ring is red it does
nothing, and the panel says why: the cove (its ground is one piece), the cave, water, buildings and what else cannot move, the old
woods, too steep (43 degrees), too near the sea.

**From kora.** `scripts/build` alone explains itself. `where` says where the player stands and what they look at;
`place boulder --here --size 1.5 --as NAME` puts it there; `it` is the thing they look at. The last line says whether it
stands in the game, or what is wrong.

**What is kept where**

| what | where |
|---|---|
| the list, with what is not saved yet and the last changes for undo | kora, `/home/kora/mindtide-board/build/now.json` |
| what was saved | `<area>.things.json` there; the sixty saves before it in `saves/` |
| models handed out without a build | `models/<name>.glb` there: `scripts/build model FILE.glb` |
| the last list that came, and changes kora has not taken yet | beside the game, `~/.config/mindtide/build/` |
| what the game is shipped with | `assets/things/placed/<area>.json`: `scripts/build pack` brings the saved things and their models here, for the next build |

A thing is a name and a few words: `"log_1": {"model": "log", "at": [north, east], "turn": 30, "size": 1.5}`. `high` is the height of
its foot; without it, it stands on the ground. `solid` is `no`, `roughly` or `exactly` (if not said). 500 to an area. What makes
no sense is left out, and said; everything else stands.

A stroke of the ground stands in the same list, `"_ground_<time>_<n>"`: by how many millimetres each point of the land (every half
metre) is higher or lower than it was baked. They add up in any order. Past 240 kora puts the older ones together, and those can no
longer be taken back. A new bake of the land keeps them: they are laid on top of it, so look at the places afterwards.

**Models.** One thing per `.glb`, its foot at 0, in metres. The game paints by the names of the materials (`dressed` in
`src/world/painted.rs`). `X_Far` is drawn from some way off instead of `X`, `X_Farther` from further still. The pieces in
`assets/things/kit/` are lifted out of our own larger files by `scripts/pieces.py`; add a line there for another.

Nobody gets stuck: a thing stops people only once nobody stands in it. Not in this version: baked
shadows of what was placed, moving what belongs to the large scenes, things that do something.

The code: `src/world/things.rs` (what stands), `src/world/placing.rs` (the hands), `src/ui/desktop/build.rs` (the line to kora, the
panel), `src/world/tiles/brush.rs` (the ground), and `build.py` beside the server.
