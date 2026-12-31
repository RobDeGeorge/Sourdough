# The Skimmer: a sledge that rides a metre over ground and sea

Our own work, made by `blender/skimmer.py` with the Petrel's tools and the Petrel's paint (`assets_src/petrel`); no downloaded models or
textures. No photographs were looked at. After sketch B of the second ship. It goes in the place of the stand-in in `src/world/skimmer.rs`.

`assets/things/skimmer.glb`, 3.8 MB. Metres, +Y up, bow at -Z, zero on the ground under her middle, standing on her skids, engine off.
4.9 m long, 2.9 m wide, 1.9 m high. No collision shapes in the file: those in `skimmer.rs` still fit, the numbers were taken from there.

| Mesh | Triangles | Afar (`Skim_Plain_...`) | What the game may do with it |
|---|---|---|---|
| `Skim_Hull` | 52,587 | 7,979 | hull, saddle, arms, floats, dials, engine housing, fin; 11 materials |
| `Skim_Skids` | 4,240 | 1,028 | a part of its own: hide it, or draw it up, when she flies |
| `Skim_Bar` | 3,280 | 628 | the handlebar; zero at the post (0, 0.70, -0.62), turn about its own Y |
| `Skim_Screen` | 628 | 187 | the windscreen and its frame |
| `Skim_Fan` | 384 | 108 | thirteen blades behind the grille; turn about its own Z |
| `Skim_Glow` | 1,056 | none | the fire in the nozzle, material `Petrel_Glow` as in the Petrel |
| `Skim_Shade` | 3,047 | none | only for the shadow; never to be seen |

62,175 near, 9,930 afar, shadow not counted. The Petrel has about 83,000 near. A plain mesh hangs under its near one, as in the Petrel.

## Places (empties, in metres of the game: x right, y up, z back)

| Name | Where | |
|---|---|---|
| `Skim_Spring_1` .. `_4` | (0, 0, -1.9), (0, 0, 1.6), (1.1, 0, 0.15), (-1.1, 0, 0.15) | as SPRINGS in `skim.rs` |
| `Skim_Jet` | (0, 0.98, 2.42) | points backwards |
| `Skim_Lamp` | (0, 0.548, -2.455) | points forwards |
| `Skim_Eye` | (0, 1.62, 0.25) | the rider's eye |
| `Skim_Seat`, `Skim_Seat_2` | (0, 0.945, 0.42), (0, 0.998, 0.88) | on the leather; the second for a passenger |
| `Skim_Step` | (-0.52, 0.392, 0.02) | on the left running board |
| `Skim_Grip_R`, `Skim_Grip_L` | (0.34, 1.12, -0.42), (-0.34, 1.12, -0.42) | hang on the bar and turn with it |

## What was looked at

- `blender/skimmer_check.py` looks at the finished file from 120 sides: 120 of 322,923 looks meet the back of a face (0.04 %), scattered
  over the lift mouths, the blades and the nozzle; no whole piece is the wrong way round. Before the mending the mouth of the engine, the nozzle and the seams would have been holes in the game.
- The dummy of the clothes (1.72 m) sits with wrists at the grips and feet over the running boards: `pictures/ride.jpg`, `sea.jpg`.
- `blender/skimmer_look.py` makes the pictures from the finished file. In `sea.jpg` the skids are hidden and the bar is turned by hand.

## Not good enough yet

- Not tried in the game; nothing loads this file yet. How fast it draws there is not measured.
- The passenger was not tried with a dummy. The place is short: the engine's grille begins 40 cm behind it.
- The dials' needles are fixed, and the skids do not fold.
- The fire was only seen as it looks when off.
