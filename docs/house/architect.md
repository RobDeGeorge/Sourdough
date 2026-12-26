# Lighthouse, site and house shell

Metres. World coordinates are Blender's (x east, y north, z up, sea 0). House coordinates (hx, hy) start at the south-west outside corner; heights in the house are above the finished floor (FF).
**S** = sourced figure, **P** = already in the project, **C** = calculated here, **J** = my judgement.

## 1. Real lighthouses

| tower | total height | base dia. | top dia. | other | page |
|---|---|---|---|---|---|
| **Yaquina Head, Oregon (1910 inspection)** | **95 ft = 28.96**, base to ventilator ball | octagon **26 ft = 7.92** outside, 13.5 ft inside | **15 ft 6 in = 4.72** outside, 12 ft inside | lantern 16 sides, 12 ft 1/2 in to glass = 3.67, glazed height 9 ft 8 in = 2.95, copper 16-sided roof; 7 windows 27 x 54 in = 0.69 x 1.37; white paint; detached dwelling 70 ft = 21.3 away; iron gallery floor and rail | [report 1395](https://uslhs.org/gr/inventory/light_station_report.php?id=1395) |
| same tower, 1881 inspection | 81 ft = 24.7 | 28 ft = 8.53, called circular | 16 ft = 4.88 | about 20 ft from the cliff edge; oil house within 6 ft, joined by a passage; gravel walk from dwelling to tower | [report 1396](https://uslhs.org/gr/inventory/light_station_report.php?id=1396) |
| Ocracoke, North Carolina | 75 ft = 22.9 | 25 ft = 7.62 | 12 ft = 3.66 | walls 5 ft to 2 ft | [NPS](https://www.nps.gov/places/000/ocracoke-lighthouse.htm) |
| same, 1927 inspection | - | - | - | door **2 ft 4.5 in x 6 ft 4 in = 0.72 x 1.93**; lantern 6 ft to glass; oil house inside 6 ft 6 in x 9 ft 9 in x 6 ft 9 in high; whitewashed brick dwelling 135 ft away | [report 874](https://uslhs.org/gr/inventory/light_station_report.php?id=874) |
| Petite Pointe au Sable, Michigan (1873) | 100 ft = 30.5 | 18 ft 8 in = 5.69 | 12 ft 8 in = 3.86 | lantern 8 ft to glass, 5 ft 9 in glazed; dwelling joined by a 12 ft gallery | [report 933](https://uslhs.org/gr/inventory/light_station_report.php?id=933) |
| Au Sable, Michigan | 86 ft = 26.2 | 16 ft = 4.88 | not found | - | [NPS](https://www.nps.gov/piro/learn/historyculture/ausablelightstation.htm) |

The two Yaquina reports disagree. I use 1910: it is the more detailed, and it separates the octagonal base from the round tower. No page gave gallery width, rail height or height of the light above ground, so those are J.

**Choice: Yaquina Head, 1910.** Now about 17 m tall, ours becomes 29 m: plainly much larger, with the light at z 31.5.
- Ocracoke is only 1.35 times the present height, which would not read as "much larger".
- The two Michigan towers are almost as slim as ours is now, and would look thin close up.
- A 45-60 m coastal tower would swamp a 6.5 m headland and a 120 m area.
- Its 7.9 m base fits, with 3 m of level ground left on the sea side. The real one also stood near its cliff.

## 2. The tower

**The porch stays exactly where it is; the tower moves back 3.6 m behind it.** Enlarging it in place would bury the porch, and pushing the porch out would hang it over the slope (ground at (8,-10) is 2.9).

| | value | |
|---|---|---|
| Tower centre | **(17.07, -15.88)**; was (14, -14) | C |
| Ground | 6.50 | P |
| Level ground from centre to edge (z 6.0) | E 7.1, SE 10.7, NE 8.7, N 12.2, W 8.2 | C |
| Walkway between octagon and edge, east | about 3 | C |
| Porch direction, `d` | unit vector (-0.853, 0.522), angle 148.5 deg | P |

### Profile (all on the tower centre)

| part | z from | z to | diameter bottom / top | finish | |
|---|---|---|---|---|---|
| Octagonal plinth, one flat facing `d` | 4.30 (buried) | 7.10 | 7.92 across flats (8.57 across corners) | `PBR_StoneSlates`, 0.05 chamfer on top | dia. S, height J |
| Round tower, straight taper, 64 sides | 7.10 | 28.20 | 7.40 / 4.72 | `PBR_LighthouseStucco` | top S, bottom J |
| Corbel ring, 16 brackets 0.22 wide | 28.20 | 28.80 | 4.80 / 6.40 | stone | J |
| Gallery deck | 28.80 | 29.00 | 6.70 (walkway 1.4 clear of lantern) | stone, iron edge | J |
| Rail: 16 posts, 3 rails, at radius 3.22 | 29.00 | 30.07 | posts 0.04 | iron | J |
| Lantern base wall, 16 sides | 29.00 | 30.05 | 3.90 | iron, dark | J |
| Lantern glass, 16 sides, 3 panes high | 30.05 | 33.00 | 3.67 | glass, bars 0.04 | S |
| Cornice | 33.00 | 33.15 | 4.20 | iron | J |
| Roof, 16-sided, slightly curved | 33.15 | 34.55 | 4.20 / 0.60 | green copper as now | shape S, height J |
| Ventilator neck and ball | 34.55 | **35.46** | 0.36, ball 0.54 | copper | total S |
| Lightning spindle | 35.46 | 36.66 | 0.04 | copper | exists S, length J |
| Lens | 30.25 | 32.85 | 1.95 | as now, scaled | inside dia. 1.84 S, rest J |
| **Beacon point** | **31.50** | | | | J |

Tower radius at height z: `3.70 - 1.34 * (z - 7.1) / 21.1`. Drop the three stone belts of the present tower, keep only the plinth and corbels.

### Tower windows (sash 0.69 x 1.37, S; 0.25 recess, stone sill)

| no. | angle, deg anticlockwise from east | centre z |
|---|---|---|
| 1 | 238.5 | 10.2 |
| 2 | 328.5 | 13.0 |
| 3 | 58.5 | 15.8 |
| 4 | 148.5 (above the porch) | 18.6 |
| 5 | 238.5 | 21.4 |
| 6 | 328.5 | 24.2 |
| 7 | 148.5 (watch room) | 27.0 |

Seven windows S; spiral placing J. Use a pane that does **not** count as a light-casting window (section 5).

### Porch and entry room

`along` = metres from the OLD centre (14, -14) towards `d`; `side` = metres towards (0.522, 0.853).

| part | what to do | |
|---|---|---|
| Porch deck, steps, posts, braces, rail, table, logbook, bottle, barrel, lanterns, Mara, door, window | **unchanged, same world positions**; so `window_screens`, interact points and lamps there stay right | P |
| Front wall with door and window | unchanged: outer face at along 2.925, side -2.05 to 2.05 | P |
| Entry room (keeper's workroom, closed) | lengthen the box back to along -0.50, so it runs into the tower. Walls to z 9.60. Real precedent: the 1881 oil house joined to the tower | J |
| Its roof | slate gable, ridge running along `d`, eaves at z 9.60, ridge z 11.04 (35 deg), 0.25 side overhang, 0.17 front overhang; ends inside the tower, lead flashing 0.15 wide | J |
| Porch lean-to roof | keep, but cut off everything behind along 2.92. It meets the front wall at about z 9.83-9.91, below the gable | C |
| Terracotta beam at along 1.62 | remove | J |
| Door | stays 1.02 x 2.10 (real one 0.72 x 1.93: ours needs the width to match the player) | P |
| Lower crate `Prop_crate2_10` | move from (9.05, -14.10) to (9.75, -14.55), out of the new path | C |
| Old path to the porch | unchanged; its last points lie under the deck and beside the steps as now | P |

### Things in the game that follow from the height

| item | change | |
|---|---|---|
| Start view | from the start, eye z 2.7, the ball is **43 deg** up and the light 39 deg. The present view (6 deg up, 60 deg field) ends at 36 deg and cuts the lantern off. **Turn the start to look at about (9, -9), 14-15 deg up**: whole tower, house and shore are in frame | C |
| Pictures `01-arrival`, `05-night`, `06-from-the-water` | re-aim the same way | J |
| Beam's light on the ground (`setup_beacon`) | aims 9.5 deg down with range 105; from z 31.5 it would meet the sea at 189 m (today 116), so the moving pool of light mostly fades out before it lands. Aim (0, -9, -30), range about 125, more power | C |
| Test route "into the lighthouse wall" (14, 14) | still solid (entry room); add one leg at the new centre | C |

## 3. The site

| | value | |
|---|---|---|
| **House centre** | **(18.60, -33.60)**; moved 4.6 m south of the brief's (19, -29) to give the larger tower room | C |
| **Rotation** | **6 deg anticlockwise**, so the front looks at the tower | C |
| House to world | x = 18.60 + 0.9945 (hx-6.7) - 0.1045 (hy-4.5); y = -33.60 + 0.1045 (hx-6.7) + 0.9945 (hy-4.5) | C |
| Corners SW, SE, NE, NW | (12.41, -38.78) (25.73, -37.38) (24.79, -28.42) (11.47, -29.82) | C |
| Finished floor | **z 6.80**, 0.30 above ground; ceiling z 9.40 | J |
| Nearest house wall to tower wall | 9.2 (the real pair: 21.3) | C |
| Front door to tower centre | 13.3 | C |
| Level ground beyond walls to z 6.0 edge | W gable 3.9, E gable 3.8, S 8.6; at corners NW 1.9, SW 1.9, NE 1.7, SE 2.1 | C |
| Headland outline | **no change** | C |

At (19, -29) the gap to the new tower would be only about 5 m, with the tower filling every front window.

### Changes to `blender/land/twinmoon_cove.py`

I ran these on a copy of the recipe: ground under the house and 0.6 around it is 6.44-6.50, the beach and hearth do not change at all, and the path to the porch stays within 0.04 of now. The bank beside its top bend rises up to 0.36 and the slope west of the house up to 0.77. The full copy is `/tmp/claude-1000/s/536395023913/scratchpad/house/architect/recipe_new.py`.

    # instead of land.level((14, -14), 4.6, 6.5, 2.2)
    land.level((17.07, -15.88), 5.8, 6.5, 1.6)   # tower; also fills the gully at (22,-18)
    land.level((13.0, -13.4), 3.6, 6.5, 2.0)     # porch
    for at in [(14.42, -34.04), (18.60, -33.60), (22.78, -33.16)]:   # house
        land.level(at, 5.8, 6.5, 1.6)

    # after land.path(way, ...)
    to_house = [(8.6,-14.5,5.6), (9.9,-16.2,6.2), (11.6,-18.6,6.5), (13.6,-21.8,6.5), (17.06,-25.62,6.5), (17.25,-27.4,6.5)]
    land.path(to_house, width=1.3, shoulder=1.4, fade=0)
    for at in [(14.54,-36.14), (14.10,-31.96), (18.82,-35.69), (18.38,-31.51), (23.10,-35.24), (22.66,-31.06)]:
        land.bare(at, 3.4)      # or grass grows up through the floor
    land.paving(to_house, every=0.78)      # beside the other paving line

    # planting: replace the (14, -14) distances
    clear:    smooth(5, 7, along_xy(17.07,-15.88)) * smooth(9, 10.5, along_xy(18.6,-33.6)) * (the rest as now)
    open_sky: smooth(13, 17, along_xy(17.07,-15.88)) * smooth(11, 13, along_xy(18.6,-33.6)) * (the rest as now)
    bushes:   smooth(5.5, 7, along_xy(17.07,-15.88))

| | |
|---|---|
| Path | leaves the old one below the porch at (8.6, -14.5), passes west of the tower, 16.5 long, climbs 0.9 in the first 5 m |
| Trees cleared | pines at (21.4, -29.3) and (21.3, -39.0); the changed recipe removes them itself |
| Trees kept near | pine at (11.0, -43.5) behind the house. The recipe also moved one to (6.0, -26.9), below the west bank |
| Bushes cleared | (16.4, -25.7), (18.7, -37.3), (15.2, -22.1), (12.3, -35.4); one now comes up at (13.6, -24.1), beside the path |

From the dock the house shows to the right of the tower, on its cliff: roof, chimney and most of the west part of the front (checked in a block model, `architect/sheet.png`).

## 4. The shell

### Main sizes

| part | size | |
|---|---|---|
| Outside | 13.40 x 9.00; walls 0.35, inner walls 0.12 | P |
| Plinth | laid stone, 0.06 proud all round, z 5.90 to 6.80 | J |
| Walls | whitewashed stone; top at FF + 2.75 | J |
| Ceiling | FF + 2.60, flat, boarded | P |
| Roof | gable, ridge east-west at hy 4.5; **40 deg**; `slate` | J |
| Ridge | FF + 6.53 structure, + 0.15 covering: top z 13.48 | C |
| Overhang | eaves 0.30 (underside z about 9.30), gables 0.20 | J |
| Ridge and verge | stone ridge tiles 0.25 wide; dark timber bargeboards 0.18 deep | J |
| Gutters | half-round iron 0.12, downpipe at each north corner; rain barrel at the north-east one (keepers drank roof water: S, report 1395) | J |

### Chimney (west gable)

| part | position and size | |
|---|---|---|
| Breast, inside | hx 0.35-0.75, hy 5.25-7.15, floor to ceiling | J |
| Firebox opening | centred hy 6.20, 1.00 wide, 0.85 high, back at hx 0.10 (0.65 deep) | J |
| Hearthstone | hx 0.75-1.25, hy 5.35-7.05, 0.03 high | J |
| Breast, outside | hx -0.30-0, hy 5.25-7.15, plinth to FF + 3.30, then slopes in over 0.40 | J |
| Stack | hx -0.30-0.40, hy 5.72-6.68, top FF + 7.55 (z 14.35), 0.87 above the ridge | J |
| Pots | two, 0.25 dia. x 0.35, z 14.35-14.70. Smoke leaves at world (11.81, -32.60, 14.70) | C |
| Kitchen range | second pot serves it only if it stands on the west wall. Elsewhere: iron pipe 0.15 dia. straight up through the roof, 0.60 above it | J |

### Outside door and windows (centre along wall; w x h; sill above FF)

| id | wall | room | centre | w x h | sill | |
|---|---|---|---|---|---|---|
| D1 | north | great room | hx 6.00 | clear 0.95 x 2.05, wall opening 1.10 x 2.15 | 0 | front door, boards |
| N1 | north | living | hx 1.90 | 0.95 x 1.35 | 0.85 | sash, 3 x 4 panes |
| N2 | north | living | hx 4.00 | 0.95 x 1.35 | 0.85 | tower seen from here |
| N3 | north | bedroom 1 | hx 10.20 | 0.95 x 1.35 | 0.85 | |
| E1 | east | bedroom 1 | hy 6.90 | 0.95 x 1.35 | 0.85 | sea |
| E2 | east | bedroom 2 | hy 2.70 | 0.95 x 1.35 | 0.85 | sea, sunrise |
| S1 | south | kitchen | hx 2.20 | 1.20 x 1.00 | 1.10 | above the sink |
| S2 | south | kitchen | hx 5.20 | 0.95 x 1.35 | 0.85 | table |
| S3 | south | bathroom | hx 8.45 | 0.60 x 0.75 | 1.45 | frosted |
| S4 | south | bedroom 2 | hx 11.40 | 0.95 x 1.35 | 0.85 | |
| W1 | west | kitchen | hy 2.00 | 0.60 x 0.90 | 1.20 | leave out if the range stands here |

All J. Heads line up at 2.20 except W1 (2.10) and S1 (2.10). Glass 0.10 behind the outer face; stone sill 0.08 thick, 0.06 proud; deep boarded inner sill 0.22. Dark timber frames 0.06; no shutters.

### Inside doors

| id | wall | centre | clear | leaf |
|---|---|---|---|---|
| D2 | great room to hall, hx 7.20-7.32 | hy 4.53 | 1.10 x 2.20 | none, open |
| D3 | hall to bathroom, hy 3.86-3.98 | hx 8.00 | 0.90 x 2.05 | into bathroom, hinge west |
| D4 | hall to bedroom 1, hy 5.08-5.20 | hx 8.30 | 0.90 x 2.05 | into bedroom, hinge west |
| D5 | hall to bedroom 2, hx 9.58-9.70 | hy 4.53 | 0.92 x 2.05 | into bedroom, hinge north |

D1 opens inward, hinge at hx 6.48. I found no opening-door mechanism in the project notes: build every leaf as a separate piece with its origin on the hinge, set open at 90 deg (D1 at 95), until doors work. Keep furniture out of their swings.

### Front step and extras

| part | hx, hy | height |
|---|---|---|
| Stone landing | 4.90-7.10, 9.00-10.40 | top FF - 0.02 (z 6.78) |
| Lower step | 4.90-7.10, 10.40-10.75 | top z 6.65 |
| Hood over the door, slate on two timber brackets | 5.10-6.90, 9.00-10.00 | FF + 2.95 at wall, 2.45 at front; just under the eaves |
| Wood store against the south wall, open front, slate lean-to | 2.90-4.60, -0.80-0 | 1.90 at wall, 1.60 at front |

Rises are 0.13-0.15; the player steps up to 0.42. No full porch: the tower already has one, and posts would stand in the view of it. The wood store is worthwhile (it explains the fire). No oil house or yard wall in the first build: the level ground is needed for walking.

## 5. Floor plan check

| finding | action |
|---|---|
| **Hall is 0.98 wide.** Bedroom 2's door fills its east end, leaving 0.04 each side of a 0.90 doorway for the frame | **Widen the hall to 1.10: hall hy 3.98-5.08, bathroom hy 0.35-3.86** (3.51 long). Nothing else moves |
| Everything else | works. Rooms: great room 56.9 m2, hall 2.5, bathroom 7.9, bedroom 1 19.8, bedroom 2 15.8 |
| Window light | only six panes in the area cast light outside and the porch window (1.06 x 1.08) needs one. **Let N1, N2, N3, S2 and E2 cast; every other house pane, the tower windows and the door's round window must use a pane material that does not**, or the size ranking will drop the porch |
| Seeing out | `Emissive_WindowInterior` is a painted room, not glass. Here the player goes inside, so it may face outward only, with clear glass from inside. For whoever does the lighting |

## 6. Risks

1. **Height against the start view.** Without the new start direction the lantern is out of the picture on arrival.
2. **Beacon range.** Unless `setup_beacon` changes too, the beam's moving pool of light mostly fades out before it lands.
3. **East cliff.** Level ground is about 3 m beside the tower and 1.7-2.1 m at the house corners. It passed on a copy of the recipe, not in the game; walk it after building.
4. **Baked shadows and speed.** A walkable house and a 29 m tower add walls to the shadow baking and to what is drawn. Not measured.

Not tested: collision, the browser, lighting, or the look of finished surfaces.
