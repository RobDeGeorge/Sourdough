# Making things

Everything is built by script from photographs in `reference/`, so it can be
improved and rebuilt. Coordinates are metres, z up.

| file | makes |
|---|---|
| `blender/props.py` | crates, buckets, glass floats, lanterns; and the grain on every board |
| `blender/people.py` | Mara |
| `blender/lib/scenery.py` | rocks, trees, driftwood: whatever `scatter` plants |
| `blender/lib/sculpt.py` | clay: soft shapes melted together. For people, roots, carving |
| `blender/lib/grain.py` | the direction every board was sawn in |

`props.py` runs on an area: `blender --background blender/areas/<id>.blend
--python blender/props.py`, then `scripts/mt export <id>`. `PLACES` in it says
what goes where. Run it again after `scripts/mt land`, or after building
anything out of wood by hand.

## Wood

Give a board the material `PBR_DockPlanks` (pale) or `PBR_DarkTimber`. Model
each board as its own separate piece; its longest side becomes the grain.

## Things that move

`solid = "loose"` makes an object fall, roll, float, and lets the player push,
carry and throw it. `density` is in kilograms per cubic metre: below 1000 it
floats, and it sets how heavy the thing is. No parents.

`solid = "boat"` moors it: it rides the swell and dips when stepped into. Its
origin is the waterline. Put a floor above that, or the sea shows inside.

## Sounds

`web/sound.js` makes them from noise and tones; `src/world/hearing.rs` decides
when. A new sound is one entry in `makes` and one `ToUi::Sound`.
