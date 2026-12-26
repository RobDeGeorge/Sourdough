# Light, views, story and sound for the keeper's house

Fitted to `architect.md` (tower at (17.07, -15.88), house centre (18.60, -33.60) turned 6 degrees, floor z 6.80) and to `furniture.json` as it stood at 18:10 on 25 December.

World coordinates are Blender's (x east, y north, z up). House coordinates are (hx, hy), heights above the floor. The game's own coordinates, used in `tests/views/*.json` and `lore.json` places, are (x, z, -y).

**What was checked.** Sun, moon and tower-shadow figures come from the formulas in `day.rs` (`lighting/sun.py`). The outside views were rendered in the architect's block model (`lighting/ext.png`), the inside ones in a block model with the six lamps (`lighting/inside.png`). Those are Blender pictures with bounced light, which the game does not have. Nothing here has been seen in the game.

## 1. The approach

| view | eye | target | must be in the frame |
|---|---|---|---|
| **1. Dock, arriving** | (-2.00, 13.50, 2.70) | (9.00, -9.00, 10.20) | Whole tower, ball included, left of centre. Porch at its foot. To the right: the house's roof, two gold windows (N1, N2), and the chimney as the last upright before the open meadow, with a thin smoke. The camp fire below. |
| **2. Hearth** | (3.60, -7.60, 5.00) | (14.50, -19.00, 14.50) | Porch and Mara in the middle, tower going up out of the frame, house stepping back at the right: front door between N2 and N3. Two warm places, hers and the house. |
| **3. Foot of the tower** | (10.50, -17.50, 8.00) | (18.20, -29.50, 9.60) | Tower wall as a dark edge on the left, close enough to touch. The whole front of the house, door lantern lit, sea on both sides of it. |
| 3b. The same place, looking up | (13.90, -24.20, 8.10) | (16.60, -17.50, 18.50) | The full height of the tower, gallery at the top, beam going out. This is the picture that proves its size. |
| **4. Opening the front door** | (17.48, -29.60, 8.42) | (14.59, -34.63, 7.95) | Fire at the right, seen over the low settle. Moonlight on the floor in front of it. Table under its lamp at the left, two dark blue windows behind. In house coordinates: eye (6.00, 8.60, 1.62), target (2.60, 3.90, 1.15). |
| 5. Down the hall | (17.50, -33.69, 8.42) | (24.87, -32.94, 8.10) | Drawing and lantern on the left, a lit room beyond, and the sea in a narrow window at the very end. **Needs window E3, below.** |

**Order of discovery.** Smoke first, then the two windows, then the door. From the dock the house should be the second thing noticed, never the first: keep its walls a step darker than the tower's.

**Start direction: agreed.** My figures are the same: from the start the light is 39.4 degrees up and the ball 43.1. Aim at (9, -9, 10.2), 16.7 degrees up at that target. The spawn arrow keeps its tilt (`look_along`, `src/player/input.rs:70`), so tilting the `start` empty in Blender is enough. A player who narrows the view below about 55 degrees still loses the lantern.

**Smoke direction.** The wind blows towards +x (`src/world/wind.rs:11`). From the dock that is left, so the plume leans behind the tower. Good: it joins the two buildings.

### Floor plan change asked for

**One added window, E3: east wall of the visitor's bedroom, centre hy 4.45, 0.60 wide, sill 0.85, head 2.20.** The hall has no window and both openings line up on hy 4.53, so a window there ends a 13 m line of sight from the great room in sea and sky. Without it the end of the hall is blank wall. The low chair at (12.50, 4.35) stands in front of it and is lower than the sill.

## 2. Lamps

Strength is Blender watts, on the scale of the present lamps: porch lantern 105, path lantern 40, camp fire 209.

| | name | where | hx, hy | height | world | colour (as in Blender) | watts | against the fire | flickers | notes |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | `house_fireplace` | great room: in the firebox | (0.62, 6.20) | 0.42 | (12.38, -32.54, 7.22) | 1.00 0.44 0.14 | 110 | 1.00 (253 with the game's 2.3 for fires) | yes, 1.0 | `embers` 3 |
| 2 | `house_table` | great room: hung from the beam over the kitchen table | (3.90, 2.45) | 1.72 | (16.03, -35.93, 8.52) | 1.00 0.68 0.28 | 75 | 0.30 | slightly, 0.4 | no `hang` tag: no wind indoors |
| 3 | `house_door` | outside: bracket, right of the front door as you face it | (5.15, 9.25) | 1.95 | (16.56, -29.04, 8.75) | 1.00 0.68 0.30 | 60 | 0.24 | yes, 1.0 | `hang`; it swings |
| 4 | `house_visitor` | visitor's bedroom: bedside table | (9.85, 3.46) | 0.86 | (21.84, -34.31, 7.66) | 1.00 0.70 0.32 | 40 | 0.16 | barely, 0.2 | always lit at night |
| 5 | `house_hall` | hall: lantern on a peg, under the drawing | (9.05, 4.93) | 1.42 | (20.89, -32.93, 8.22) | 1.00 0.65 0.25 | 30 | 0.12 | slightly, 0.5 | also reaches into the bathroom and Mara's room |
| 6 | `house_mara` | Mara's bedroom: mending table | (12.80, 5.45) | 1.05 | (24.57, -32.02, 7.85) | 1.00 0.68 0.28 | 40 | 0.16 | slightly, 0.5 | seen through N3 from the path |

- If slots run short, drop from the bottom. 1 to 3 make the approach and the first room; 4 is the story.
- **Keep the name prefix.** The first light with `embers` gets the moving shadows (`first_fire`, `src/area.rs:165`), and the present list is in name order. `house_fireplace` sorts after `hearth_campfire`; plain `fireplace` would come first and take them.
- Fire height is the light itself: flames start 0.34 below it (`src/world/fire.rs:56`), and shadows are baked from 0.22 above it (`export_area.py`, `read_lamps`), which is 0.64: under the 0.85 lintel.
- Lamps 1 to 6 need no moving shadows. Baked ones (`lamp_light`, `painted.wesl:61`) already stop at walls and wobble with the flame. Things that can be picked up are left out of that baking.
- The brass reflector over the mantel needs no lamp: it gets a highlight from lamp 2.

### Which windows light the ground outside

Six slots (`MAX_WINDOWS`, `air.rs:12`), one already the porch's.

**I agree with N1, N2, N3 and E2. I would leave S2 out:** the table lamp stands 2.4 m behind it and its real light already falls through the glass, so the ground there would be lit twice. Leave that slot free. N1 to N3 do need theirs: the lamps inside are so far back that their own light passes over the first 10 m of grass.

### What a pane must be

Seen from inside it must be clear; from outside it must glow, even when the lamps inside have lost their slots to nearer ones. `Emissive_WindowInterior` is an opaque painted room.

| material (new) | used for | seen from outside | casts light |
|---|---|---|---|
| `Emissive_WindowInterior`, as now | porch window | painted room | yes |
| `Emissive_WindowFar` | seven tower windows, porch door's round window | the same painted room | no |
| `Glass_HouseLit` | N1, N2, N3, E2 | nearly clear within 6 m, turning into the painted room by 16 m | yes |
| `Glass_House` | every other house pane, E3 too | the same | no |

- One flat pane facing out, not double-sided. From inside it is then not drawn at all, which is clear glass at no cost.
- Names must start with `Glass` or `Emissive`: both bakers let light through those (`reach.py` and `shade.py`, `CLEAR`).
- The panes must not cast shadows, or sun and moon stop at the glass. `Leaf_Far` shows how (`painted.rs:225`).

### Beacon: agreed, with one check and one number

The architect's aim (0, -9, -30) and range 125 are right. The beacon light has no shadows, so it would shine straight through a roof. I checked: its lower edge is 33.9 degrees down, so above the farthest house corner, 23 m away, it is still at z 15.9, over a 9.3 m eave and a 13.5 m ridge. **It never touches the house.** It first meets the sea 47 m out.
Power: about 1.8 million lumens instead of 1.1 (`lights.rs:182` and `:185`, aim `:167`) keeps the near part of the pool as bright as now.

## 3. The house at four hours

Lamps are lit from 18.1 to 7.0 hours; fires always burn (`day.rs:301`). "Floor" distances are from the outer face of the wall.

| hour | sun or moon | inside | seen from outside |
|---|---|---|---|
| **08:00** | Sun south-south-west, 18 degrees up | **The kitchen's hour.** S2 throws a long pale gold patch 2.5 to 5.9 m in, towards the dresser and hall; S1 one 3.2 to 5.6 m in, past the table to the open floor. S4 lights the visitor's desk and east wall. Living end cool and dim, fire small. Lamps are out. | No glow. White walls, smoke lit from the side. The pine at (11.0, -43.5) may dapple S1; worth keeping. |
| **13:00** | Sun nearly west, 67 degrees up | **The quiet hour.** No sun enters any window. Even, cool light, brightest at the sills, about a fifth of outdoors in the middle of the great room. The hall is dimmest, with the bright strip of E3 at its end. The fire is the only warm thing. | No glow; panes dark with a little sky. |
| **19:00**, the default | Luma north-north-east, 20 degrees up | **The best hour.** Moonlight through N2 lies 2.3 to 5.3 m in, across the settle and rug to the hearth. N3 lays the same on the floor by Mara's wardrobe. All lamps lit; shadows violet; windows deep blue. | N1, N2 and N3 gold, door lantern swinging, E2 a strip along the cliff edge. |
| **23:30** | Luma east, 68 degrees up | **The keeper is out.** Moon only on the east sills. Fire low and red, table lamp low, visitor's lamp still burning. | N1 and N2 dimmer than at 19:00. E1, E2 and E3 the only lights on the sea side. |

- **17:00 to 18:00 is worth a picture too.** The sun is north-north-west and passes the tower with 3 m to spare: through N1 and N2 gold reaches the kitchen table, 3 to 7 m in at 17:30. Mara's N3 is in the tower's shadow.
- At 19:00 the moon clears the tower beside N2 by only 0.7 m; N1 is in its shadow. Moving either building a metre changes this. Run `sun.py` again if that happens.
- For 23:30 the table lamp and fire should sink by half after 22:00. Lamps have no hours of their own today, so without that small addition 23:30 looks like 21:00.
- Mara is always on the porch. The house is always a house she has just left, and everything in it should say so.

## 4. Engine work, most important first

| | what | why, and where | how |
|---|---|---|---|
| 1 | **Rooms: indoor light.** New | Sky light is dimmed only by baked shade that looks 1.8 m (`FAR`, `shade.py`). The middle of a 2.6 m high room counts as open air and would glow blue all day; loose things and people see no walls at all. | List the five rooms as boxes in the house's turned frame. Inside one, `painted.wesl:1045` uses that room's own light instead of `sky_light`. Work it out in Rust each hour: sky through its windows, plus a little of its lamps and fire as bounce. |
| 1b | with it: bake indoors properly | Gives the fall-off from window to corner | In `shade.py`, for the house only, rays 15 m long that count only what leaves through a pane. Walls, floor and ceiling need corners every 0.4 m to hold it. |
| 2 | **Panes** | Section 2 | `painted.rs:188`, room paint at `painted.wesl:989`, `read_windows` in `export_area.py` |
| 3 | **Lamp slots** | 15 of 16 used; `take(MAX_LAMPS)` in `air.rs:85` drops the rest | Nearest first, with their baked squares. The engineer has this. |
| 4 | **Indoor fire** | Flames are fixed at up to 0.95 wide and 1.15 tall (`fire.rs:69`) and would come through the lintel. Smoke starts 0.55 above every fire (`smoke.rs:313`) and would fill the room. Wind blows indoors, and this fire is on the west wall: sparks would fly at the player. | A size per fire: 0.55 here. No wind inside a room box. |
| 5 | **Chimney smoke** | Smoke has no way to start anywhere but at the fire | An optional outlet: world (11.81, -32.60, 14.70), a third of the camp fire's rate. Every puff looks at every other (`mingle`), so a second full plume would cost about four times as much. |
| 6 | **Sound indoors** | Section 6 | One number in `ToUi::Air`, one filter in `sound.js` |
| 7 | **Sun without shadows on slow computers** | At `Ease` 3 the sun's shadows go off (`lights.rs:247`) and it would shine through the roof | Inside a room box, no sun when shadows are off |
| 8 | **Lamp halos through walls** | `lamp_glow` (`air.wesl:106`) knows nothing of walls: a lamp in the next room makes a bright smudge on this side | Skip lamps that belong to another room |
| 9 | Fireflies | Patches (22, 28, r 10), (24, 16, r 10) and (12, 24, r 9) in `area.json` cover the house, and flies pass through walls | No code: move them to the meadow and west bank |
| 10 | Feeding the hearth | Works already by name, but anything within about 0.6 m catches (`IN_IT`, `burning.rs:19`), and one blaze is shared: the camp fire flares too | 0.35 here; a blaze per fire |
| 11 | Doors that open | None exist. Until then leave them open, as the architect says: the front leaf stands clear of view 4. | later |
| 12 | Lamp hours | Section 3 | an optional `out` hour on a light |
| 13 | Beam in the room | The beam itself needs nothing: it will be seen through E1, E2, E3 and the south windows as it swings out, once every 28.6 seconds (`speed` 0.22). A faint lift of light on the wall as it passes is new, and optional. | last |

**Order that matters:** without 1 and 2 the house should not go live. Item 1 is also the first step of the bounced light the owner has already chosen on the board.

Also needed by the paint, for whoever builds the walls: `PBR_LighthouseStucco` has rain streaks and flaking (`painted.wesl:748`), and boards turn silver where they face up (`:844`). Both look wrong indoors; switch them off inside a room box.

## 5. What the rooms say

**Mara.** She keeps things going rather than keeping them nice. She expects someone, and would be embarrassed to be caught at it.
**The visitor.** Has been here before, is never explained, and has a place in every room that nobody else has used.

Rule: nothing to read beside another thing to read, nothing that needs doing, and no thing that explains another. These hang on pieces the decorator already has.

| | place (hx, hy, h) | what it is | words |
|---|---|---|---|
| 1 | Keeper's desk, west third (3.65, 8.35, 0.80) | The lamp book, open | "Lit at dusk. Fog till ten. No boat." / "Lit at dusk. Clear, Luma low and very orange. No boat. Not worried." / "Lit early. The stardust brightened before I'd found the matches. Put the kettle on." |
| 2 | Hall, north wall (9.17, 5.06, 2.06) | Her drawing of the cove, blank beyond the bay | "Every rock is inked in, down to the plank on the dock that rocks. Past the headland the paper is clean." / In pencil, very small, where the next shore would be: "Not yet. No hurry." |
| 3 | Great room side of the hall opening, north edge (7.20, 5.10, 1.30) | Pencil marks for height | "Mara, first winter." / "Mara, same day, in boots." / Higher up, much rubbed out: "You? Ask." |
| 4 | Kitchen shelf (3.25, 0.44, 1.55) | A tea tin with a paper label | "Yours—the smoky one. I can't stand it, so it keeps." |
| 5 | Visitor's bed, turned-down corner (10.50, 3.10, 0.62) | A folded note | "The window sticks. Lift, then push. Sheets are fresh. They're always fresh, so don't go reading anything into it." |
| 6 | Bathroom basin (7.55, 2.20, 0.86) | Two toothbrushes in one glass. One is worn flat; the other is still in its paper. | none |
| 7 | Barometer (9.00, 4.02, 1.60) | The needle stands at Fair. The varnish is worn through where she taps it anyway. | none |
| 8 | Mara's drawings (9.10, 8.63, 1.45) | Among the five sheets: the dock from high up in the tower, one small figure just stepping off the boat. | none |

- The visitor's lamp is the ninth, and needs no prompt. It burns every night in a room nobody sleeps in, and it is what you see from the cliff.
- **The E key.** A seat within 1.15 m takes it (`seats.rs:15`). **The desk chair must lose its `seat` tag for no. 1**; Mara's armchair also reaches the west side of the desk, so it is read from the east side. The other four are clear of seats.
- Nearest wins, measured from the eye, whichever way you look (`interaction.rs:46`). Radius 1.5 for nos. 1 and 5, 1.3 for the rest; no two overlap where you would stand.

For `lore.json` (each also needs an empty with `kind = "interact"`):

```json
"keeper_lamp_book": {"speaker": "The Lamp Book", "prompt": "Read the open page", "lines": [
  "'Lit at dusk. Fog till ten. No boat.'",
  "'Lit at dusk. Clear, Luma low and very orange. No boat. Not worried.'",
  "'Lit early. The stardust brightened before I'd found the matches. Put the kettle on.'"]},
"cove_drawing": {"speaker": "Mara's Drawing of the Cove", "prompt": "Look at the drawing", "lines": [
  "Every rock is inked in, down to the plank on the dock that rocks. Past the headland the paper is clean.",
  "In pencil, very small, where the next shore would be: 'Not yet. No hurry.'"]},
"height_marks": {"speaker": "Pencil Marks", "prompt": "Look at the pencil marks", "lines": [
  "'Mara, first winter.' And a thumb's width above it: 'Mara, same day, in boots.'",
  "Higher up, much rubbed out: 'You? Ask.'"]},
"tea_tin": {"speaker": "A Tea Tin", "prompt": "Read the label", "lines": [
  "'Yours—the smoky one. I can't stand it, so it keeps.'"]},
"pillow_note": {"speaker": "A Folded Note", "prompt": "Read the note", "lines": [
  "'The window sticks. Lift, then push. Sheets are fresh. They're always fresh, so don't go reading anything into it.'"]}
```

## 6. Sound

**Muffling is new code, and small.** There is no indoors today: wind, surf and crickets play at full strength in every room, and crickets count the grass under the floor. There is no rain in the game yet; when the weather comes it should go through the same filter.
Rust adds `indoors`, 0 to 1, to `ToUi::Air` (`messages.rs:78`, `hearing.rs`), easing over a metre at the open front door. In `sound.js`, `sea`, `wind`, `grass` and `crickets` pass through one shared low-pass filter: open at 0, about 500 Hz at 1.

| room | outside sounds, against outdoors | its own | underfoot |
|---|---|---|---|
| Great room, living | sea 0.35, wind 0.45, crickets 0.12 | `fire` as it is: `hearing.rs` takes the loudest fire, so the hearth works by itself. Wall clock (7.14, 5.52): `tick`, new | `step_wood`; softer on the rug |
| Kitchen | the same | Kettle (0.80, 2.50): `kettle`, new, a low simmer heard within 1.5 m. Fire faintly behind | `step_stone` on the slate |
| Hall | sea 0.20, wind 0.30 | The quietest place: clock behind, sea ahead | `step_wood` |
| Bathroom | sea 0.20, wind 0.35 | One drip every 5 to 12 seconds: `bubbles(to, 1, ...)`, already in `sound.js` | `step_stone` |
| Mara's room | sea 0.45, wind 0.55 | Now and then a gust hums in the sash: `wind`, its high band only | `step_wood` |
| Visitor's room | sea 0.55, the most in the house | Nothing else. You fall asleep to it | `step_wood` |

- New sounds: `tick` (two very quiet `ring`s, about 1900 and 1500 Hz, 0.03 s, a second apart) and `kettle` (a bed: `noise` through a band-pass near 1800 Hz, wandering). Both, and the drip, need a short list of places that make sounds; none exists.
- **Footsteps go by the object's name** (`hearing.rs:184`): anything not on the list sounds like stone. Slate and bathroom floors are right already. Wooden floors need a word added there, such as `Boards`.
- A gull (`gull`) heard through the wall in the morning costs nothing once the filter exists, if single sounds go through it too.

## 7. Not tested, and open

1. Lamp strengths are set from the porch's watts and a Blender picture with bounced light. Without item 1 the game will look harsher. Expect to change them once.
2. The cost of a room test on every pixel has not been measured. One box round the whole house first keeps it to a single test elsewhere.
3. New sounds are described, not made or heard.
4. If E3 is refused, view 5 goes, and E2 lights the visitor's room alone. Nothing else changes.
