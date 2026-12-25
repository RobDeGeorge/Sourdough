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

## People

Three objects: `X_Keeper` (the body), `X_Head`, whose origin is the neck, and
`X_Lids`, closed eyes. `src/world/people.rs` makes them breathe, blink and look
at whoever comes near.

## Light

Lamps are Blender point lights with `kind = "light"`. A lamp with `embers` is a
fire; the first one casts shadows from what stands within 9 m, and only while
somebody is near, because that is the costliest light there is. Lamp colours
are set in Blender; `window_light` and `lamp_glow` in an area's `look` set how
strong windows and halos are.

## Gulls

`gulls` in an area's `area.json`: how many, what they circle over, and rough
places to perch (they stand on whatever is just below). Their shape is a table
of rings in `src/world/birds.rs`; there is no Blender file.

## The boat

`src/world/boat.rs`. E takes the oars, W A S D rows, E steps out where there is
ground or dock beside it. `blender/props.py` finds the object whose name holds
`Rowboat`, lays `Oar_L` and `Oar_R` in it, and covers the hull with `Dry_Boat`:
a lid nobody sees, drawn before the sea so that no wave shows through the floor.
Mind the bow: it is the +Y end in Blender.

## Shade

Every built thing carries how much sky each corner sees, in the alpha of its
vertex colours. `blender/lib/shade.py` works it out whenever `props.py` runs, so
run that after building or moving anything. Lamps and the moon ignore it.
