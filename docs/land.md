# Making land

Land is a short recipe, not a sculpture. `blender/land/<id>.py` says where the
coast, cliffs and paths go; `scripts/mt land <id>` builds the ground, the sea and
everything growing on it, puts them in `blender/areas/<id>.blend` and exports.
It takes a few seconds. Nothing you placed by hand is touched.

A recipe has `SIZE` (metres across), `STEP` (metres between points), `SEED`, and
`build(land)`. Coordinates are Blender's: x east, y towards the sea, z up. Look
at `blender/land/workshop.py` first; it is the short one (that place is no longer in the game).

## Shaping, in the usual order

| | |
|---|---|
| `land.water = 0.0` | there is a sea, at this height |
| `d = land.inland([(x, y), ...])` | metres from a coastline drawn west to east; negative at sea |
| `land.shore(d, [(metres, height), ...])` | beach and sea floor by distance from the water |
| `land.add(amount)` | rolling ground: `land.noise(size, octaves, seed) * height` |
| `area = land.inside([(x, y), ...])` | metres inside an outline |
| `land.bluff(area, height, lip, ledges)` | a cliff-edged headland |
| `land.erode(drops)` | rain cuts gullies. Do it before anything built |
| `land.level((x, y), radius, height, soft)` | somewhere flat to build |
| `land.path([(x, y, height), ...], width, shoulder, fade)` | a trodden way. Goes after `level`, or it gets a step in it |
| `land.bare((x, y), radius)` | no grass here, for floors and steps |

## Covering

`sand, grass, rock, path = land.materials().transpose(2, 0, 1)` gives how much
of each there is, 0 to 1. Multiply those to say where things may go:

    land.scatter("boulder", 44, rock * (land.z < 4), size=(0.5, 1.7), apart=1.5, sink=0.25, seed=1)
    land.paving(way)     # flat stones along a line, one a stride

Kinds: `boulder pebble slab pine bush driftwood stick`, all made in
`blender/lib/scenery.py`. Grass is not scattered: the game grows it wherever
the ground is grass, with beds of mallow and chickweed in it and straw under it
(`src/world/herbs.rs`). They like the edges of paths and rock.

`land.forest(700, where, clump=0.45, outside=60)` covers the far hills, which
nobody can walk to, with rough trees in one mesh. Call it when `land.near` is false.

Give an object the property `sit` (metres above ground) and it is put back on
the ground each time the land is rebuilt.

## Looking at it

`scripts/mt photo <id>` takes a picture from each place in
`tests/views/<id>.json`, all on `target/shots/photo-<id>/sheet.jpg`. Then walk
it: `scripts/mt walk`.
