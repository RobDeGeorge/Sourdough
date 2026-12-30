# The place by the door: a driftwood bench and a board for the hooks

Our own work, made by `blender/oilskins/bench.py`; no downloaded models or textures. No photographs were looked at. Nothing see-through.

| File | Triangles | Textures | Origin |
|---|---|---|---|
| `driftwood-bench.glb` | 9,800 | 1024 x3, 1.1 MB | on the ground at the wall, in the middle |
| `driftwood-bench-far.glb` | 990 | 512 x2, 0.2 MB | the same |
| `hook-board.glb` | 4,200 | 1024 x3, 0.6 MB | on the wall, where the middle hook below goes |
| `hook-board-far.glb` | 480 | 512 x2, 0.1 MB | the same |

Metres, +Y up, the front faces -Z. Both are 110 cm wide.

- **Bench**: two planks on forked legs, 46 cm high, 40 cm deep. It stands on the ground with its back at the wall.
- **Board**: two planks on battens. Put its origin on the wall **1.80 m** above the ground, or the coat lies on the bench.

## Where the hooks go

In metres from the board's origin, in the axes of the .glb: +Y is up, -Z comes out of the wall, and **+X is on the left** for somebody who
stands before it. Put the thing and `woollens/iron-hook.glb` at the same place, without turning them.

| What | X | Y | Z | Hook |
|---|---|---|---|---|
| `oilskins/oilskin-coat` | -0.365 | +0.000 | -0.046 | its own |
| `woollens/wool-scarf` | +0.000 | +0.000 | -0.046 | iron-hook |
| `woollens/gansey` | +0.365 | +0.000 | -0.046 | iron-hook |
| `woollens/knitted-cap` | -0.185 | +0.225 | -0.046 | iron-hook |
| `oilskins/souwester` | +0.185 | +0.225 | -0.046 | iron-hook |

One row of 110 cm is too narrow for all five, so the coat, scarf and gansey hang below and the cap and the hat between them above.
The hooks are not in the board's file, because the coat brings its own.

`blender/oilskins/together.py` hangs everything from the finished files at these places; `pictures/together.jpg` is its picture.
Seen from the front, the gansey's sleeve reaches 15 cm past the left end of the board. The boots stand beside the bench on that side.

## Not good enough yet

- Very close, the ends of the planks are a little ragged.
- Not tried in the game: only looked at in Blender, on the processor.
