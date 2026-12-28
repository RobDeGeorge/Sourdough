# Known blemishes

Worst first. Take one off the list when a picture shows it is gone.

1. On a slow computer (`Ease` above 0) the lantern in your hand still lights
   through things. Put down, it does not.
2. A long rock on the cove's beach has a thin, pinched end like a fin, and a line
   of small stitches along its lower edge: the view `d-rocks-low` in
   `tests/views/twinmoon_cove_weed.json`, lower middle. (Seen by claude-7.)
3. The lace of foam that a broken wave leaves in the shallows is too thick, too
   even and too bright: from the dock it looks like cracked glass. The view
   `s1-dock-stone` in `tests/views/twinmoon_cove_rings.json` at 17:00, right after
   a wave. It is `web` in `assets/shaders/ocean.wesl`. (Seen by claude-9.)
4. The pines at the far edge of the cove's wood are still plainly simple trees, with
   jagged crowns, once one stands 2 to 20 m from them: the views `far-9m`, `far-20m`
   and `edge-west` in `tests/views/twinmoon_cove_wood.json`. Real pines were tried
   there on 27 December and 71 of 284 floated; how to do it better is on the board
   under Next. Single tufts of their crowns hang without a branch: `far-2m`, upper
   middle. (Seen by claude-6 and Jr.)
5. Pushing a barrel along the dock lifts whoever pushes it by some 45 cm, once in
   about 20 times. On the board under Next, with a way to see it.
6. A bluish fringe where the trunks of the near pines meet the ground: `pines-3-note9-day`
   and `pines-4-note10-day` in `twinmoon_cove_wood.json`. (Seen by Jr.)
7. A greenish stone in the middle of the cove's beach looks like draped cloth: the view
   `models-01-boulder` in `tests/views/twinmoon_cove_models.json`. (Seen by Jr; claude-6
   looks at it with the new boulder.)
8. Once, and never again, the game's memory grew by 59 MB between minute 9 and 15 of a walk
   on zion (e6a6445, its very first start, 27 December: 3180 to 3239 MB). Not explained. A
   walk of 20 minutes in the same way was level (3234 to 3237 MB), so was live. A recorder
   that starts in minute 10 adds 38 MB by itself. If the game grows like that again: the
   tables are in `_MindtideJobs/results/sound-15min/`, `e6a6445` and `e6a6445-20min`.

**The ship's lamp shines through things.** It casts no shadow, so its light also falls on
what stands behind the lighthouse or a hill. And whoever looks straight into it is not dazzled.
- Stumps of dark weed stand upright in the air on the sea side of the stones by the beach (seen beside the great boulder, x -9 z -7, and just as much before it was there). Jr's guess: `on_hard_things` in `src/world/sea_life.rs`, roots on steep faces hanging straight down. Not looked into.
- The great boulder: on its shaded side, from two metres, a few straight-edged darker patches are left in the baked shade.
