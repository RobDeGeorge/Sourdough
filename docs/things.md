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
Crickets sing where there is grass all round and hush when you walk near them.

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

Window light has no shadow map. `window_screens` in `area.json` lists what stands
in it, as eggs: middle x, y, z, then reach sideways and up. Move Mara or the porch
table and these must move too.

## Gulls

`gulls` in an area's `area.json`: how many, what they circle over, and rough
places to perch (they stand on whatever is just below). Their shape is a table
of rings in `src/world/birds.rs`; there is no Blender file.

## Fireflies

`fireflies` in `area.json`: how many, and the patches they keep to (x, z, radius).
They live with the smoke and sparks in `src/world/smoke.rs`, and shy away from you.

## The boat

`src/world/boat.rs`. E takes the oars, W A S D rows, E steps out where there is
ground or dock beside it. `blender/props.py` finds the object whose name holds
`Rowboat`, lays `Oar_L` and `Oar_R` in it, and covers the hull with `Dry_Boat`:
a lid nobody sees, drawn before the sea so that no wave shows through the floor.
Mind the bow: it is the +Y end in Blender.

Take the oars with something in your hands and it is set down in the bow
(`Cargo`, `PLACES`). It rides there until somebody picks it up.

## The ship
The Petrel is built by `blender/petrel.py`, painted by `blender/petrel_paint.py`,
after the flying boats in `reference/flying-boat/`. She is a file of her own,
`assets/things/petrel.glb`, not part of any area. Where she stands is `ship` in
`area.json`: `at` is x and z, `facing` is degrees, 0 north and 90 east.
`src/world/flight.rs` is how she flies, with tests and all the numbers to tune;
`src/world/ship.rs` is everything else. Parts are found by name (`Ship_Hood`,
`Ship_Pod_L`), so another ship needs the same names. `ship` in the console
fetches her home.

## The lantern to carry

`HAND_LAMPS` in `blender/props.py` places one; `src/world/hand_lamp.rs` makes its
light, glow and shadows go where it goes. Water puts it out, and any flame within
90 cm lights it again. Only one light can cast shadows: near the camp fire, that
is the fire.

## Seats

An empty with `kind = "seat"`: `docs/areas.md`. The logs by the fire get theirs
from `log_seats()` in `blender/props.py`; `SEATS` there lists the rest. While a
seat is within reach it takes the E key from anything else nearby.

## The camp fire

`lay_fire()` in `blender/props.py` builds it round the first light with `embers`:
a ring of the area's own boulders, split logs, and a bed of coals. `Charred_Log`
and `Coals` are materials the game paints: black wood with fire in its cracks.

## Feeding the fire

Loose things made of wood (`WOOD` in `src/world/burning.rs`) burn when they lie
in a fire. The bigger the thing, the longer and higher. Once burnt it waits out
of sight, and is back where it began when nobody is looking there.

## Shade

Every built thing carries how much sky each corner sees, in the alpha of its
vertex colours. `blender/lib/shade.py` works it out whenever `props.py` runs, so
run that after building or moving anything. Lamps and the moon ignore it.

Loose things move, so theirs is not baked: `src/world/contact.rs` tells the shader
where the nearest twelve are, and it darkens whatever is just beside or under them.
