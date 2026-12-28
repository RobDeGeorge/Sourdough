# Areas

An area is one place in the world, such as Twinmoon Cove.

| file | made by |
|---|---|
| `blender/areas/<id>.blend` | you, in Blender. The master for what is built. |
| `blender/land/<id>.py` | you: the recipe for its ground, sea and plants. See `land.md`. |
| `assets/areas/<id>/area.json` | you: name, water level (`null` for no sea), how far from the edge to stop the player, and `look`: any colour or air setting in `Look` (`src/area.rs`) you want different from the usual dusk. It is how the place looks at 19:00; the other hours are in `src/world/day.rs` |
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
| `loose` | falls, rolls, floats, can be pushed and carried; see `things.md` |
| `boat` | rides the swell, and can be rowed |
| `trunk` | a tree: its bark is solid as it looks, up to 2.4 m, and its needles are not. With a `trunk_height` under 2.5 only an upright post is, sized by `trunk_radius` and `trunk_height`: people |

`solid_as = <mesh name>` makes a worn thing solid as a plainer mesh, which is kept in the file (with a fake
user) for that alone: the barrels, the crates and the deck of the dock. Whatever is said under `solid` still counts.

`ground = true` on the terrain sets the edges of the area.

`hang = true` swings the object from its origin in the wind, with any lamp in it.

`sit = <metres>` keeps an object that high above the ground when the land is rebuilt.

**What things are**, as `kind`:

| `kind` | put it on | other properties |
|---|---|---|
| `spawn` | an empty, green arrow facing the way the player looks | `id`; every area needs `start` |
| `light` | a point light | `embers` (above 0 makes it a fire: flames, smoke, and this much sparking), `flicker` (0 steady, 1 flame) |
| `beacon` | anything, at the lamp | |
| `interact` | an empty | `id` (its entry in `lore.json`), `radius` in metres |
| `seat` | an empty on the seat, green arrow the way you look out | `wide`: metres you can sit along it |
| `door` | an empty | `id`, `radius`, `to` (area), `at` (spawn there, usually `start`) |

A browser view has room for 17 lights, and a beacon counts as two.

## A place set into a larger one

The island (`island_cove`) holds the cove at the same coordinates. `scripts/island` makes it; its `area.json` says
`holds` (whose place lies in it), `own_ground` (how far that one's own ground reaches) and `made_with` (the number of
the cove's `scene.glb`). The island's `scene.glb` takes nearly all its numbers out of the cove's: **a changed cove needs
a new island**. The desktop version sees when the two do not belong together and opens the cove.

- The switch `island` opens the desktop version there instead of in the cove. Off until the island is ready.
- Whatever is left on the cove's ground is filed under the cove's name, from wherever one stands: `Held` in `src/area.rs`,
  `has` and `filed` in `src/ui/desktop/here.rs`. Notes, stakes, bookmarks, marks and the spot after a restart go by it.
- **The browser does not do this**, for it opens the cove. Before it opens the island, the same rule has to go
  into `web/notes.js`, and the check of `made_with` has to be made there too.

## Materials that mean something

The game paints these itself, by Blender material name; everything else keeps
its Blender colours and gets our light. See `src/world/painted.rs`.

| name | becomes |
|---|---|
| `Land`, `Sea` | made by the land tool |
| `Rock` | granite, mossy on top |
| `Leaf...` | sways in the wind, by the alpha of its vertex colours |
| `PBR_LighthouseStucco` | whitewashed stone |
| `PBR_StoneSlates` | laid stone |
| `PBR_DockPlanks`, `PBR_DarkTimber` | weathered boards, grain from `blender/props.py` |
| `Bark` | plated bark |
| `Emissive_WindowInterior` | a lamplit room seen through the pane. Each pane also lights the ground outside, by itself; the six largest count |

`gulls` in `area.json` gives the area birds: see `things.md`.
