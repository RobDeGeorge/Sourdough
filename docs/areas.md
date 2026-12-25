# Areas

An area is one place in the world, such as Twinmoon Cove.

| file | made by |
|---|---|
| `blender/areas/<id>.blend` | you, in Blender. The master. |
| `assets/areas/<id>/area.json` | you: name, water level (`null` for no sea), how far from the edge to stop the player, moons |
| `assets/areas/<id>/lore.json` | you: what people and things say |
| `assets/areas/<id>/scene.glb`, `layout.json` | `scripts/mt export <id>`. Do not edit. |

## Changing an area

1. Open the `.blend`, change it, save.
2. `scripts/mt export <id>`. A mistake prints `PROBLEM:` and leaves the game's files as they were.
3. `scripts/mt walk`, or `scripts/mt check` before a deploy.

## Starting a new one

`scripts/mt new-area <id> "<Name>"` makes flat ground, a lamp, a spawn and a
door back to the cove. Open it directly with `?area=<id>` in the address.

## Tags

Only meshes in the `World` collection are exported. Tags are custom properties
(Object Properties, Custom Properties), on any object in the file.

**What is solid**, on a mesh. Untagged means solid exactly as drawn.

| `solid` | |
|---|---|
| `none` | walk through it: grass, lanterns |
| `hull` | a smooth shell around it: boulders, barrels |
| `trunk` | only a post is solid, sized by `trunk_radius` and `trunk_height`: trees |

`ground = true` on the terrain sets the edges of the area.

**What things are**, as `kind`:

| `kind` | put it on | other properties |
|---|---|---|
| `spawn` | an empty, green arrow facing the way the player looks | `id`; every area needs `start` |
| `light` | a point light | `embers` (number of sparks), `flicker` (0 steady, 1 flame) |
| `beacon` | anything, at the lamp | |
| `interact` | an empty | `id` (its entry in `lore.json`), `radius` in metres |
| `door` | an empty | `id`, `radius`, `to` (area), `at` (spawn there, usually `start`) |

A browser view has room for 17 lights, and a beacon counts as two.
