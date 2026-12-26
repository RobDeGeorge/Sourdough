# Brief: a real-scale lighthouse and the keeper's house beside it

World: Mindtide, area Twinmoon Cove. One player walks it in first person in a browser (WebGL2). Realistic charm
under a painted-dusk style. Everything is modelled by our own Blender Python scripts from real photographs. No stock assets.
Project (READ ONLY for you): /home/kora/mindtide-dev . A test is running there: do not write, build, or run scripts/mt in it.
Useful: docs/art.md, docs/things.md, docs/areas.md, docs/land.md, blender/land/twinmoon_cove.py, world_bible/world_bible.md,
assets/areas/twinmoon_cove/lore.json, reference/lighthouse, reference/mine/README.md, target/best/*.png (how it looks now).

## The owner asked for
- The lighthouse much larger, to scale with a real lighthouse.
- A house near it: single story, 1300 sq ft, 2 bedrooms, 1 bathroom, a kitchen and a fireplace,
  staged by set designers to suit this lighthouse setting. The player walks inside.

## Facts measured today (Blender coordinates, metres: x east, y north towards the open bay, z up; sea level 0)
- Lighthouse now: centre (14,-14), ground about z 6.5, tower mesh 6.8 m across, finial at z 23.2 (about 17 m tall in all), beacon z 19.4.
  Porch with a door, window, table and logbook on its north-west side; the door opens a picture gallery, not a room.
- Headland top is about z 6.5, outline: (10.4,-4.2) (17,-0.5) (23.5,-3) (27,-12) (28,-24) (31,-38) (22,-50) (10,-42) (7,-28) (9,-19) (9.4,-10).
  Cliff edge and sea lie to the east. The path climbs from the dock (-2,0.6) past the hearth (5.5,-7.3) to the porch. Pines stand to the south and west.
- The land recipe can reshape the headland if there is a reason.
- Mara is the lighthouse keeper: knit jumper, amber coat, brass spectacles, kettle on. The visitor is the "Returning Friend".

## The working floor plan (13.4 x 9.0 m outside = 120.6 m2 = 1298 sq ft)
House coordinates: origin at the south-west outside corner, x east, y north. Outer walls 0.35, inner 0.12, ceiling 2.6.
- Great room: x 0.35-7.20, y 0.35-8.65. Kitchen in the south part (y below about 3.6), living in the north.
  Fireplace on the west gable wall, centred about y 6.2. Front door in the north wall, about x 6.0, facing the lighthouse.
- Hall: x 7.32-9.58, y 4.10-5.08, opening from the great room.
- Bathroom: x 7.32-9.58, y 0.35-3.98, door from the hall.
- Bedroom 1 (Mara's): x 7.32-13.05, y 5.20-8.65, door from the hall.
- Bedroom 2 (the visitor's): x 9.70-13.05, y 0.35-5.08, door from the east end of the hall.
Proposed site: south of the tower, house centre near (19,-29).
If something in the plan is plainly wrong, say so with the exact change; otherwise keep to it so the three parts fit together.

## Engine limits
- Lamps: 16 slots for the whole area, 15 used now. Assume the engineer makes the nearest ones count, so the house may have
  at most 6 lamps including the fireplace. Fixed-lamp shadows are baked. One shadow-casting fire at a time, near the player.
- Lit window panes: only the six largest cast light outside, and one exists at the porch already.
- Player is about 1.7 m eye height; doorways at least 0.9 m clear, walking gaps at least 0.8 m.
- Loose objects can be picked up, thrown, and burn if wooden. Seats can be sat on. Things can hold text to read.
- Keep separate movable objects to about 20 in the house; everything else is fixed.
- Surfaces are painted by code: whitewash, laid stone, slate, weathered boards, bark, metal, plus plain Blender colours.
