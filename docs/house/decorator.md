# What is in the keeper's house

85 pieces: 11 to sit on, 12 loose, the rest fixed. The same list as data is `furniture.json`; both are written by one script, so they agree.

## 1. The idea

**One person's house, with room kept for a second.** Mara has lived here alone for years. Everything she uses is worn and close to hand. Beside most of it there is a place left empty on purpose for the Returning Friend: a second armchair, a gap on the boot bench, a mug with no chip, free pegs, an open drawer, a shelf made for ten bottles that holds two. The player should feel expected, without being told.

**Period.** A stone station house of about 1905, with a bathroom put in during the 1930s and nothing newer. No electricity: oil lamps, a fire, a range, a hand pump.

**Materials.** What the cove has: cliff stone, dock cedar, lime, wool, iron. Boards from the old dock turn up as a bench, a log box and a stool. Walls have narrow upright boarding (8 cm boards, bead between) to 1.10 m in sea paint, limewash above, the architect's flat board ceiling painted bone. Floors: wide old cedar boards; slate in the kitchen south of y 3.6 and in the bathroom.

**Colour.** Cool, greyed walls so the fire and lamps are the only warm light. Mara's amber appears as one cloth thing per room (a coat, a cosy, a throw, a flannel, one quilt patch, the key loop), so the eye finds her everywhere. Brass is only on small things that hands touch, plus the old reflector.

| name | colour | made with | for |
|---|---|---|---|
| limewash | `#E4DDCB` | PBR_LighthouseStucco | walls above the boarding |
| sea_paint | `#6F8A8C` | plain, rough 0.7 | boarding, dresser, painted joinery |
| sea_paint_dark | `#40585C` | plain, rough 0.6 | doors, tub outside, desk |
| bone_paint | `#D3CAB4` | plain, rough 0.6 | ceiling boards, bedsteads |
| cedar_old | `#8A7663` | PBR_DockPlanks | scrubbed or silvered wood, same as the dock |
| timber_dark | `#4A3527` | PBR_DarkTimber | beams, mantel, settle, case wood |
| cliff_stone | `#7C7672` | PBR_StoneSlates | fireplace, hearth, range plinth |
| slate | `#4B5058` | PBR_StoneSlates | sink, kitchen and bath floor |
| iron | `#25262A` | plain, rough 0.55, metal 0.8 | range, pump, hinges |
| brass | `#A9803F` | plain, rough 0.35, metal 1 | small, handled things only |
| copper | `#9A5B3C` | plain, rough 0.4, metal 1 | kettle, bath heater |
| enamel | `#E9E4D6` | plain, rough 0.25 | tub inside, basin, WC, mugs |
| wool_cream | `#C9B48F` | plain, rough 1 | knits, blankets |
| wool_teal | `#2F5257` | plain, rough 1 | Mara's hat colour: her chair, visitor's quilt |
| wool_plum | `#5C4358` | plain, rough 1 | the dusk: rug, settle cushion |
| amber_cloth | `#B4702A` | plain, rough 0.9 | Mara's coat colour: ONE thing per room |
| linen | `#D9D0BE` | plain, rough 0.95 | sheets, towels, curtains |
| sea_glass | `#7FB3A6` | plain, rough 0.2 | keepsake bottles |
| paper | `#CDBE9C` | plain, rough 0.95 | books, drawings |
| clay | `#96603F` | plain, rough 0.8 | crocks, pots |
| dried_plant | `#A08D55` | plain, rough 1 | mullein, mallow, marram |

The hex colours are sRGB; Blender's sliders want them converted to linear. They are starting values, not yet seen in the game's light.

**Avoid.** Anchors, ship's wheels, nets, ropes as ornament, life rings, model ships, signs with words, stripes of navy and white, starfish. No matching sets. No books or crockery in bright colours. No glass floats indoors: they belong to the beach. No clutter on every surface: the clear spaces are part of the idea.

**Taken from real houses.** A US National Park Service report on a 1907 keepers' dwelling describes 3-inch beaded boarding throughout, white on ceilings and blue on walls, ceilings of 8 ft 6 in (2.59 m, the same as ours), a fireplace and a cook stove, and a bathroom fitted into the old house in the 1930s. A furnished keepers' parlour of the 1880s shows picture frames and knitting made by the family from what the shore gave. The travelling library case is from general knowledge of lighthouse service, not checked against a source.
- https://www.nps.gov/calo/learn/management/upload/1907-Keepers-Dwelling_hsr_508_final.pdf
- https://www.nps.gov/places/old-point-loma-lighthouse-parlor.htm

## 2. How to read the lists

House metres, origin at the south-west outside corner, x east, y north. Position is the middle of the piece in plan, and the height of its underside above the floor. Size is width x depth x height before turning, with the front facing north. Turn is degrees anticlockwise: 0 faces north, 90 west, 180 south, -90 east. For beds the front is the foot. `P` is the pass to build it in.

### Doors and windows, from the architect

From `architect.md` section 4. The hall is y 3.98 to 5.08, the bathroom y 0.35 to 3.86. **W1 is left out: the range stands on the west wall.**

| door | hinge | opens to | leaf |
|---|---|---|---|
| D1 front | 6.475, 8.65 | south, into the great room | 0.95 |
| D3 | 7.55, 3.86 | south, into the bathroom | 0.90 |
| D4 | 7.85, 5.2 | north, into bedroom 1 | 0.90 |
| D5 | 9.7, 4.99 | east, into bedroom 2 | 0.92 |

Leaves stand open at 90 degrees, the front door at 95. The great room opens to the hall without a door.

| window | wall | along the wall | sill to head | what depends on it |
|---|---|---|---|---|
| N1 | north | x 1.43 to 2.38 | 0.85 to 2.20 | light behind Mara's chair |
| N2 | north | x 3.52 to 4.47 | 0.85 to 2.20 | keeper's desk under it; the tower fills it |
| N3 | north | x 9.72 to 10.68 | 0.85 to 2.20 | the tower, seen from Mara's pillow |
| E1 | east | y 6.42 to 7.38 | 0.85 to 2.20 | Mara's sea chair looks out of it |
| E2 | east | y 2.23 to 3.17 | 0.85 to 2.20 | the visitor wakes facing it |
| S1 | south | x 1.60 to 2.80 | 1.10 to 2.10 | sink under it |
| S2 | south | x 4.72 to 5.67 | 0.85 to 2.20 | kept clear, light on the table |
| S3 | south | x 8.15 to 8.75 | 1.45 to 2.20 | high, over the bath |
| S4 | south | x 10.93 to 11.88 | 0.85 to 2.20 | writing table under it |

**Curtains.** Two linen panels a window, gathered to 0.22 m wide each, 6 folds, 6 cm off the wall, on a cedar rod. S1 over the sink: half curtain on the lower sash only. S3 is frosted: none. N2 over the desk: none, so the tower always shows.

## 3. The rooms

### Living area

You come in at the north door and see the fire over the low settle. Two armchairs that do not match face it. Behind you, the keeper's desk looks up at the tower. The floor between door, hall and kitchen stays open. **Main piece: the fireplace.**

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Fireplace, stone surround** `fireplace` | 1.9 x 0.4 x 2.6 | 0.55, 6.2, 0 | -90 | cliff_stone | The architect's breast, dressed: 1.90 x 0.40 to the ceiling. Opening 1.00 wide, 0.85 high, back at x 0.10 (0.65 deep), under one long lintel stone 1.35 x 0.20. Stack 7 to 8 uneven courses of separate bevelled blocks like the headland cliff: long, thin, a few proud by 2 cm. Soot: darken vertex colours inside and 0.3 m above the opening. Low grate: 5 iron bars. | fixed |
| 1 | **Hearth slab** `hearth` | 1.7 x 0.5 x 0.03 | 1, 6.2, 0 | -90 | slate | Three flagstones side by side, 3 cm high, 1 cm bevel, outer corners worn round. | fixed |
| 1 | **Mantel beam** `mantel` | 1.84 x 0.2 x 0.12 | 0.81, 6.2, 1.28 | -90 | timber_dark | Shelf 0.15 deep in front of the stone, 0.05 let into it. One squared drift beam, corners wavering 1 cm, two old bolt holes, on two stone corbels. | fixed |
| 1 | **Settle facing the fire** `settle` | 1.6 x 0.62 x 0.95 | 3.9, 6, 0 | 90 | timber_dark, wool_plum | Low back so the fire shows over it from the door. Back of 5 upright boards 0.95 high, solid ends with one curved cut, plank seat at 0.43, box base. Seat cushion 1.5 x 0.5 x 0.07, rounded box, dented twice. | seat |
| 1 | **Mara's armchair** `mara_chair` | 0.78 x 0.8 x 1.02 | 2.4, 7.5, 0 | 130 | wool_teal, timber_dark | Wing chair, one side more worn. Sculpted clay: seat block 0.42 high, back tilted 10 degrees, two wings, rolled arms, turned feet 8 cm. Dent in seat; arms paler on top. | seat |
| 1 | **The visitor's armchair** `friend_chair` | 0.74 x 0.78 x 0.84 | 2.3, 4.85, 0 | 50 | cedar_old, wool_cream | Not a pair with hers: open wooden frame of 4 square legs, 2 flat arms and 5 back slats, tilted 12 degrees, with two loose cream cushions as rounded boxes. Less worn. | seat |
| 1 | **Rag rug** `rug` | 1.7 x 2.2 x 0.015 | 2.35, 6.2, 0 | 0 | wool_plum, wool_cream, wool_teal | Flat oval of 14 rings, colour changing ring by ring, edge wavering 2 cm. Not solid. | fixed |
| 1 | **Keeper's desk under the tower window** `desk` | 1.1 x 0.55 x 0.76 | 4, 8.375, 0 | 180 | sea_paint_dark, cedar_old | Top 1.1 x 0.55 x 0.03, four 5 cm square legs, one wide drawer with a wooden knob, cedar top unpainted. Raised pen rail at the back. | fixed |
| 1 | **Desk chair** `desk_chair` | 0.42 x 0.42 x 0.86 | 4, 7.84, 0 | 0 | cedar_old | Plain: seat at 0.45, 4 splayed round legs, 2 rungs, 3 slats bent 2 cm. Backs onto the room. | seat |
| 1 | **Log box** `woodbox` | 0.8 x 0.42 x 0.42 | 0.6, 4.62, 0 | -90 | cedar_old | Open box of dock-plank offcuts, 3 boards a side, filled with 9 fixed logs (use log_part from props.py), bark on some. | fixed |
| 1 | **Boot bench** `boot_bench` | 1.1 x 0.36 x 0.44 | 6.99, 6.75, 0 | 90 | cedar_old | Slab seat 4 cm on three plank legs, open shelf at 0.14. On the shelf: her rubber boots (clay, one fallen over) and a gap the width of another pair. | seat |
| 1 | **Fireside stool** `stool` | 0.38 x 0.34 x 0.36 | 3.92, 4.97, 0 | 8 | cedar_old | Three round legs, thick oval top with a hand slot. Carry it anywhere. Burns. | loose |
| 2 | **Keepsake shelf, mostly empty** `keepsake_shelf` | 0.95 x 0.18 x 0.03 | 0.44, 4.62, 1.25 | -90 | timber_dark | One board on two iron brackets above the log box. Room for ten bottles: leave the gaps, one is added for each story told. | fixed |
| 2 | **Two keepsake bottles** `keepsake_bottles` | 0.1 x 0.24 x 0.22 | 0.44, 4.33, 1.28 | 0 | sea_glass | Two lathe shapes, 0.22 and 0.15 high, one round one square-shouldered, no labels, standing at the south end only. | fixed |
| 2 | **Bookcase and wool** `bookcase` | 1.1 x 0.3 x 1.7 | 0.5, 7.95, 0 | -90 | sea_paint, paper, wool_cream, wool_teal | Carcass of 2 cm boards, 5 shelves. Top three: books as thin boxes in runs of 4 to 9, leaning at the end of a run, 6 dull colours. Lower two: 7 balls of wool and a folded half-knitted sleeve. | fixed |
| 2 | **Mara's side table** `side_table` | 0.44 x 0.44 x 0.56 | 2.38, 8.33, 0 | 0 | timber_dark | Round top 0.44, one turned post, three curved feet (lathe and 3 limbs). Mug ring stains. Nothing else: her mug lives here. | fixed |
| 2 | **Pegs with Mara's spare coat** `coat_pegs` | 1.1 x 0.14 x 0.85 | 7.13, 6.75, 0.95 | 90 | cedar_old, amber_cloth, wool_cream | Board 1.1 x 0.10 at 1.70 with 5 turned pegs. Amber oilskin on one (clay, hollow folds, 0.45 wide), knitted scarf on another, three pegs free. Not solid. | fixed |
| 2 | **Station library case** `library_case` | 0.7 x 0.3 x 1.05 | 7.03, 5.52, 0 | 90 | timber_dark, brass, paper | Travelling library box as sent from station to station: case 0.70 x 0.28 x 0.75 with two doors, one ajar 20 degrees, on a plain stand 0.30 high. Rope handles, 14 books inside. | fixed |
| 2 | **Wall clock, wound weekly** `wall_clock` | 0.3 x 0.12 x 0.62 | 7.14, 5.52, 1.45 | 90 | timber_dark, brass, bone_paint | Octagonal head 0.30 and a short pendulum box. Hands at ten past seven, near the default dusk hour. | fixed |
| 2 | **Old lamp reflector over the mantel** `reflector` | 0.56 x 0.12 x 0.56 | 0.81, 6.2, 1.62 | -90 | brass | Shallow dish turned on a lathe, 0.56 across, 0.12 deep, tarnished, with a small dent and an oil-lamp hole in the middle. It came out of the tower and catches the fire. The only thing on this wall. | fixed |
| 2 | **Poker and shovel** `fire_irons` | 0.18 x 0.16 x 0.66 | 0.86, 7.27, 0 | 0 | iron | Post on a small foot, two tools hanging. Thin rods. | fixed |
| 2 | **Mara's knitting basket** `wool_basket` | 0.36 x 0.3 x 0.26 | 2.98, 8.22, 0 | 20 | dried_plant, wool_cream, wool_teal | Bowl of 8 stacked woven rings (tubes), three balls of wool, two needles, a teal sleeve begun. | fixed |
| 2 | **On the desk** `desk_things` | 0.66 x 0.26 x 0.22 | 4.18, 8.47, 0.76 | 0 | paper, brass, sea_paint_dark | Tide table in a stack of 3 books, ink bottle, a jar of 4 pencils, spare round spectacles. Keep the left third clear for the storyteller's page. | fixed |
| 2 | **Split log** `log_a` | 0.42 x 0.13 x 0.11 | 0.95, 5.6, 0.03 | 85 | cedar_old | log_part, one flat split face. Name stick_house_a so it burns. | loose |
| 2 | **Split log** `log_b` | 0.38 x 0.12 x 0.1 | 1.11, 5.6, 0.03 | 95 | cedar_old | As above, stick_house_b. | loose |
| 2 | **Mara's mug** `mug_mara` | 0.12 x 0.09 x 0.1 | 2.44, 8.28, 0.56 | 30 | wool_teal | Lathe with a tube handle, teal glaze, chip in the rim. | loose |
| 3 | **On the mantel** `mantel_things` | 0.5 x 0.12 x 0.16 | 0.81, 5.65, 1.4 | -90 | clay, dried_plant | Clay jar of spills (12 thin sticks), 3 flat pebbles stacked, box of matches. South half only. | fixed |
| 3 | **Rope mat** `doormat` | 0.9 x 0.55 x 0.02 | 6, 8.02, 0 | 0 | dried_plant | Flat plait: 5 interlaced tubes squashed to 2 cm. Not solid. | fixed |
| 3 | **Cream blanket on the settle back** `blanket` | 0.5 x 0.08 x 0.52 | 4.17, 5.55, 0.45 | 90 | wool_cream | Folded cloth draped over the top edge: bent slab 1.5 cm, fringe of 16 short tubes. Not solid. | fixed |
| 3 | **Book left on the settle** `book_loose` | 0.15 x 0.21 x 0.035 | 3.86, 5.62, 0.5 | 20 | paper, wool_plum | Box with rounded spine, plum boards, a wool thread as a bookmark. | loose |

### Kitchen

A working kitchen round a scrubbed table laid for two. **Main piece: the range, with the kettle on.** Pots live near the range, plates by the table.

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Cooking range** `range` | 0.95 x 0.62 x 0.86 | 0.76, 2.3, 0 | -90 | iron, brass | Stands on the west wall, so W1 is left out. Box on 4 short curved legs. Front: oven door 0.38, fire door 0.22 with 5 slots, ash drawer, brass towel rail. Top 3 cm proud with 4 ring plates. Splashback of cliff stone 0.95 x 0.03 x 0.5 behind. | fixed |
| 1 | **Range flue** `range_flue` | 0.15 x 0.15 x 1.74 | 0.55, 2.3, 0.86 | 0 | iron | 15 cm pipe straight up from the back of the range through the ceiling; above it, out of sight, it leans over to the chimney's second pot. Collar at the ceiling, damper handle at 1.5. | fixed |
| 1 | **Kitchen counter** `counter` | 2.4 x 0.6 x 0.88 | 2.65, 0.65, 0 | 0 | sea_paint, cedar_old | Carcass 0.55 deep, scrubbed 4 cm top in 3 boards. Four plank doors with wooden turn-buttons, one curtain of linen under the sink instead of a door. | fixed |
| 1 | **Slate sink and pump** `sink` | 0.8 x 0.48 x 0.23 | 2.2, 0.67, 0.66 | 0 | slate, iron | Five slate slabs making a trough 0.18 deep, let into the counter top (cut the top there). Cast hand pump at the right end: lathe body 0.45 high, curved spout, long lever. | fixed |
| 1 | **Kitchen table** `table` | 1.6 x 0.85 x 0.76 | 3.9, 2.45, 0 | 0 | cedar_old, sea_paint | Scrubbed top of 5 boards with a crack between two, tapered painted legs 7 cm, one drawer. Knife marks and a scorched ring as darker vertex colour. | fixed |
| 1 | **Kitchen chair, hers** `kitchen_chair_w` | 0.44 x 0.44 x 0.88 | 2.82, 2.45, 0 | -90 | cedar_old | Same family as the desk chair, with 5 round spindles. | seat |
| 1 | **Kitchen chair, yours** `kitchen_chair_e` | 0.44 x 0.44 x 0.84 | 4.98, 2.45, 0 | 90 | sea_paint | Ladder back, 3 rungs, painted, paint worn off the front edge. | seat |
| 1 | **Dresser with the crockery** `dresser` | 1.4 x 0.45 x 1.95 | 6.975, 1.95, 0 | 90 | sea_paint, enamel, clay | Base 0.88 high with 2 drawers over 2 doors. Rack above 0.20 deep, 3 shelves, plank back. Nine plates standing, five bowls, six cup hooks holding four cups; no two alike. | fixed |
| 1 | **The kettle** `kettle` | 0.26 x 0.2 x 0.24 | 0.8, 2.5, 0.86 | -60 | copper, iron | Lathe body, tube spout, hoop handle, soot to a third of its height. Steam belongs to the lighting part. | loose |
| 2 | **Bench by the table** `kitchen_bench` | 1.35 x 0.28 x 0.45 | 3.9, 3.08, 0 | 180 | cedar_old | One plank 4 cm on two solid ends with a V cut, one stretcher. Made from the old dock: two filled bolt holes. | seat |
| 2 | **Food safe** `food_safe` | 0.8 x 0.5 x 1.55 | 6.25, 0.6, 0 | 0 | bone_paint, iron | Cupboard on legs with two doors of pierced tin: a dark panel with 6 rows of dots as vertex colour. A crock and a wrapped loaf on top. | fixed |
| 2 | **Kindling box** `coal_box` | 0.55 x 0.4 x 0.42 | 0.63, 1.28, 0 | -90 | cedar_old | One dock crate (crate() from props.py) fixed, full of pine sticks and cones. | fixed |
| 2 | **Drying rail over the range** `drying_rail` | 1.1 x 0.4 x 0.08 | 0.86, 2.3, 2.1 | 90 | cedar_old, linen | Two rods on iron brackets, two cloths and a pair of cream socks. Above head height. | fixed |
| 2 | **The visitor's mug** `mug_friend` | 0.12 x 0.09 x 0.1 | 4.45, 2.35, 0.76 | 0 | enamel, wool_plum | As Mara's, cream with a plum band, no chip. | loose |
| 2 | **Brown teapot** `teapot` | 0.24 x 0.15 x 0.15 | 4.18, 2.62, 0.76 | -25 | clay, amber_cloth | Lathe body, tube spout and handle, knitted amber cosy covering two thirds. | loose |
| 2 | **Bucket** `bucket` | 0.32 x 0.32 x 0.3 | 1.24, 0.62, 0 | 0 | cedar_old, iron | The dock's bucket from props.py, for the pump. Name Prop_bucket so it burns. | loose |
| 3 | **Shelf of crocks** `plate_shelf` | 0.6 x 0.18 x 0.3 | 3.25, 0.44, 1.45 | 0 | cedar_old, clay, enamel | One board, two brackets, 3 lathe crocks and a tea tin. | fixed |
| 3 | **Drying mallow and mullein** `herb_bunches` | 0.9 x 0.18 x 0.55 | 4.15, 0.5, 1.75 | 0 | dried_plant, cedar_old | Thin rail with 5 bunches hung head down: mallow leaves, mullein spikes, marram, all from the meadow. | fixed |
| 3 | **On the counter** `counter_things` | 0.44 x 0.34 x 0.3 | 3.52, 0.62, 0.88 | 0 | cedar_old, clay | Bread board with half a loaf, knife, crock of wooden spoons. | fixed |
| 3 | **Table set for two** `table_things` | 0.6 x 0.4 x 0.2 | 3.44, 2.55, 0.76 | 0 | clay, dried_plant, enamel | Jug with three stalks of mullein and marram, two plates, one bowl of small pine cones. No flowers from anywhere else. | fixed |

### Hall

Barely a metre wide, so everything is flat on the wall. **Main piece: Mara's drawing of the cove, blank beyond the bay.**

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Hall runner** `runner` | 1.9 x 0.65 x 0.015 | 8.45, 4.53, 0 | 0 | wool_plum, wool_cream | Flat strip with cross stripes, one corner turned up 2 cm. Not solid. | fixed |
| 1 | **Peg rail with the keys** `hall_pegs` | 0.7 x 0.08 x 0.2 | 9.17, 5.04, 1.55 | 180 | cedar_old, iron, brass | Board with 3 pegs: tower key on an iron ring, spare house key on an amber wool loop, one free. | fixed |
| 2 | **Barometer** `barometer` | 0.16 x 0.07 x 0.55 | 9, 4.015, 1.35 | 0 | timber_dark, brass, bone_paint | Stick barometer: narrow case, small ivory dial, brass cistern at the foot. She taps it on the way past; paint worn round it. | fixed |
| 2 | **Mara's drawing of the cove** `cove_map` | 0.6 x 0.03 x 0.42 | 9.17, 5.065, 1.85 | 180 | paper, timber_dark | Thin frame. Ink lines of dock, path, tower and house; past the bay the paper is left blank, washed in amber grey. | fixed |

### Bathroom

Fitted into an older room: pipes run on the wall. **Main piece: the roll-top bath with its wood-fired heater.**

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Bath** `bath` | 1.62 x 0.72 x 0.6 | 8.62, 0.75, 0 | 0 | sea_paint_dark, enamel, iron | Roll-top tub: clay shell 3 cm thick, inside 0.42 deep, rolled rim, four plain curved feet, painted outside. Taps from the heater end. | fixed |
| 1 | **Wash basin** `basin` | 0.55 x 0.45 x 0.24 | 7.545, 2.2, 0.62 | -90 | enamel, iron | Oval bowl in a square slab with a raised back, on two iron brackets; two taps, waste pipe showing. | fixed |
| 1 | **WC with a high cistern** `wc` | 0.4 x 0.66 x 0.42 | 9.25, 2.2, 0 | 90 | enamel, timber_dark | Lathe-and-clay pan, wooden seat. | fixed |
| 2 | **Wood-fired water heater** `bath_heater` | 0.36 x 0.36 x 1.6 | 7.56, 0.62, 0 | 0 | copper, iron | Upright copper drum 0.34 across on an iron firebox 0.35 high, swan-neck spout over the tub, 10 cm flue up and out through the south wall at 2.2. | fixed |
| 2 | **Mirror** `basin_mirror` | 0.4 x 0.03 x 0.52 | 7.335, 2.2, 1.35 | -90 | timber_dark, enamel | Frame round a flat pale grey panel, rough 0.15; no real reflection. Darker spots at the edge. | fixed |
| 2 | **High cistern** `wc_cistern` | 0.48 x 0.22 x 0.34 | 9.47, 2.2, 1.75 | 90 | bone_paint, iron | Iron box on brackets, 3 cm pipe down to the pan, chain with a sea-worn pebble for a handle. | fixed |
| 2 | **Towel shelves** `towel_shelf` | 0.7 x 0.36 x 1.2 | 9.4, 3.35, 0 | 90 | sea_paint, linen, wool_teal | Open shelves, 4 boards. Six folded towels, one teal, a jar of soap ends. | fixed |
| 2 | **Duckboard** `bath_mat` | 0.8 x 0.45 x 0.03 | 8.62, 1.42, 0 | 0 | cedar_old | Seven slats on two battens. Not solid. | fixed |
| 3 | **Board across the bath** `bath_tray` | 0.2 x 0.76 x 0.03 | 8.75, 0.75, 0.6 | 0 | cedar_old, amber_cloth | Plank over both rims with soap, brush and an amber flannel hung over the edge. | fixed |

### Mara's bedroom

The one untidy room. **Main piece: the bed, facing the tower light.** The mending table shows what she does with her days.

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Mara's bed** `mara_bed` | 1.4 x 2.05 x 1.1 | 10.9, 6.23, 0 | 0 | timber_dark, linen, wool_cream, amber_cloth | Head to the south wall, so she wakes facing the tower. Plank head 1.10 high, foot 0.55, mattress top at 0.52. Two pillows (one dented), cream blanket, amber knitted throw pulled aside, as if she had just got up. | fixed |
| 1 | **Bedside crate** `mara_nightstand` | 0.4 x 0.42 x 0.5 | 9.92, 5.42, 0 | 0 | cedar_old | Dock crate stood on end, one shelf inside with two books and a tin. | fixed |
| 1 | **Wardrobe** `mara_wardrobe` | 1.2 x 0.54 x 1.95 | 7.6, 7.55, 0 | -90 | timber_dark | Plain box, two plank doors, low plinth, simple cornice. One door open 5 degrees with an inch of cream wool caught in it. A hat box on top. | fixed |
| 1 | **Chest of drawers and washing jug** `mara_drawers` | 0.95 x 0.45 x 0.82 | 9.1, 8.42, 0 | 180 | sea_paint, enamel | Three long drawers, wooden knobs, bottom one not quite shut. Jug and bowl on top (lathe). | fixed |
| 1 | **Chair at the sea window** `mara_window_chair` | 0.6 x 0.62 x 0.78 | 12.55, 8.08, 0 | -150 | cedar_old, wool_teal | Turned to look out of E1. Low round-backed chair: hoop back with 7 spindles, seat at 0.42, teal knitted pad. | seat |
| 2 | **Trunk at the foot of the bed** `mara_trunk` | 0.95 x 0.44 x 0.44 | 10.9, 7.5, 0 | 0 | timber_dark, brass | Box with a slightly domed lid of 5 boards, two straps, worn corners. | fixed |
| 2 | **Sheepskin by the bed** `mara_rug` | 0.6 x 0.95 x 0.03 | 12.05, 6.1, 0 | 0 | wool_cream | Flat clay blob with a ragged edge, creamy, matted in the middle. Not solid. | fixed |
| 2 | **Mending table** `mara_bench` | 0.9 x 0.5 x 0.74 | 12.75, 5.75, 0 | 90 | cedar_old, brass | Small table, one shelf below. She mends lantern parts here: a wick holder, small screwdrivers in a roll, a rag, a tin of brass polish, all fixed. | fixed |
| 3 | **Pencil drawings** `mara_drawings` | 0.8 x 0.02 x 0.55 | 9.1, 8.63, 1.2 | 180 | paper | Five small sheets pinned askew: gull, boat, a crate, pines leaning one way, two moons. | fixed |
| 3 | **Slippers** `mara_slippers` | 0.24 x 0.26 x 0.09 | 10.02, 6.55, 0 | 0 | wool_teal | Two clay shapes, one turned out. Not solid. | fixed |
| 3 | **Book at her bedside** `mara_book` | 0.15 x 0.21 x 0.03 | 9.92, 5.4, 0.5 | 15 | paper | Open face down. | loose |

### The visitor's bedroom

The clearest room: made ready and waiting. **Main piece: the white iron bed with the patched quilt, its foot to the sea window.**

| P | piece | w x d x h | x, y, z | turn | materials | how to build it | kind |
|---|---|---|---|---|---|---|---|
| 1 | **Visitor's bed, foot to the sea window** `visitor_bed` | 1.2 x 2.06 x 1.05 | 10.74, 2.75, 0 | -90 | bone_paint, linen, wool_teal, wool_cream | Iron bedstead, head to the west wall, so the guest wakes facing the sea: 3 cm tube frame, 7 thin uprights at the head, 5 at the foot, no knobs. Mattress top at 0.54, bed turned down at one corner. Quilt of 6 x 9 patches in teal, cream, grey and plum with one amber patch. | fixed |
| 1 | **Bedside table** `visitor_nightstand` | 0.38 x 0.4 x 0.56 | 9.9, 3.57, 0 | -90 | sea_paint | Four legs, one drawer, open below. Top left clear: the guest puts something here. | fixed |
| 1 | **Writing table** `visitor_desk` | 0.88 x 0.46 x 0.75 | 11.35, 0.6, 0 | 0 | cedar_old | Top on four tapered legs, no drawer. Blank paper and one pencil. Otherwise bare: a place to start a story. | fixed |
| 1 | **Writing chair** `visitor_chair` | 0.42 x 0.42 x 0.86 | 11.35, 1.08, 0 | 180 | sea_paint | Same model as the kitchen ladder back. | seat |
| 1 | **Chest of drawers, one left open** `visitor_drawers` | 0.9 x 0.44 x 0.84 | 12.81, 1.57, 0 | 90 | bone_paint, linen | Three drawers, the top one pulled out 12 cm and empty but for a folded towel. She keeps it free. | fixed |
| 2 | **Low chair by the wall** `visitor_easy_chair` | 0.68 x 0.7 x 0.8 | 12.5, 4.35, 0 | 135 | timber_dark, wool_cream | Low nursing chair: seat at 0.38, tall soft back, short turned legs, cream cover with a darned patch. | seat |
| 2 | **Small rag rug** `visitor_rug` | 1.4 x 0.7 x 0.015 | 11.1, 3.8, 0 | 0 | wool_teal, wool_cream | As the big one, 8 rings. Not solid. | fixed |
| 2 | **Empty pegs** `visitor_pegs` | 0.6 x 0.1 x 0.12 | 9.76, 1.25, 1.6 | -90 | cedar_old | Four pegs, all free, a cedar sprig on one. | fixed |
| 3 | **Mirror over the drawers** `visitor_mirror` | 0.42 x 0.03 x 0.55 | 13.035, 1.57, 1.25 | 90 | cedar_old, enamel | As the bathroom one, with a frame of driftwood sticks. | fixed |
| 3 | **Stone hot-water bottle** `visitor_flask` | 0.28 x 0.13 x 0.13 | 11.52, 3.02, 0.55 | 80 | clay, wool_cream | Lathe on its side in a knitted sleeve, at the foot of the bed. | loose |
| 3 | **Jar of beach pebbles** `visitor_jar` | 0.12 x 0.12 x 0.16 | 9.82, 3.67, 0.56 | 0 | sea_glass, cliff_stone | Glass jar two thirds full of rounded pebbles, one rust red. | loose |

## 4. The check

`decorator/check.py` tested all 85 pieces against the architect's walls, ceiling, four door swings, the open leaves, nine windows, and each other in three dimensions (3570 pairs). It then walked the plan on a 2 cm grid with every door open and loose things in place.

- **Overlaps with walls, door swings, windows or each other: none.**
- **Every room, every piece you walk up to, and every seat can be reached along a way at least 0.8 m wide.** The desk is reached from its chair.
- There is no place where a body 0.6 m wide fits but 0.8 m does not, so no tight squeezes.
- Some neighbours stand closer than 0.8 m along one wall or in a group (a chair at its table, wardrobe and drawers in a corner). Those are not ways through. The largest: reflector / fire_irons 0.71, mara_wardrobe / mara_drawers 0.76, mara_chair / desk 0.79.
- As a test of the check, I moved the table into the front door's swing and pushed the bath through the wall; it reported both.
- Pieces meant to join are excused: flue and range, mantel, reflector and chimney breast, sink and counter, blanket and book on the settle, flask on the bed.

Boxes were checked, not finished shapes. Nothing has been modelled or seen in the game. `decorator/plan.png` is the plan from above.

## 5. Order of building

| pass | what it does | pieces |
|---|---|---|
| 1 | the room reads | 36 |
| 2 | somebody lives here | 34 |
| 3 | finishing touches | 15 |

Build down each list; `order` in `furniture.json` numbers all 85.

**1. Needed for the room to read:** fireplace, stone surround; hearth slab; mantel beam; settle facing the fire; Mara's armchair; the visitor's armchair; rag rug; keeper's desk under the tower window; desk chair; log box; boot bench; fireside stool; cooking range; range flue; kitchen counter; slate sink and pump; kitchen table; kitchen chair, hers; kitchen chair, yours; dresser with the crockery; the kettle; hall runner; peg rail with the keys; bath; wash basin; WC with a high cistern; Mara's bed; bedside crate; wardrobe; chest of drawers and washing jug; chair at the sea window; visitor's bed, foot to the sea window; bedside table; writing table; writing chair; chest of drawers, one left open.

**2. Makes it lived in:** keepsake shelf, mostly empty; two keepsake bottles; bookcase and wool; Mara's side table; pegs with Mara's spare coat; station library case; wall clock, wound weekly; old lamp reflector over the mantel; poker and shovel; Mara's knitting basket; on the desk; split log; split log; Mara's mug; bench by the table; food safe; kindling box; drying rail over the range; the visitor's mug; brown teapot; bucket; barometer; Mara's drawing of the cove; wood-fired water heater; mirror; high cistern; towel shelves; duckboard; trunk at the foot of the bed; sheepskin by the bed; mending table; low chair by the wall; small rag rug; empty pegs.

**3. Finishing touches:** on the mantel; rope mat; cream blanket on the settle back; book left on the settle; shelf of crocks; drying mallow and mullein; on the counter; table set for two; board across the bath; pencil drawings; slippers; book at her bedside; mirror over the drawers; stone hot-water bottle; jar of beach pebbles.

**Make once, use often:** ladder-back chair (2), spindle or slat chair (2), drawer front with knob, plank door, folded cloth, book run, lathe crock, iron bracket, peg. Merge fixed small things into the piece they stand on.

## 6. For the others

**Architect**
1. No further change to the floor plan.
2. The range is on the west wall at y 2.30, so leave W1 out. Its pipe goes up through the ceiling at x 0.55, y 2.30, then leans over in the roof space to the chimney's second pot. That run is about 3.4 m sideways and unseen; a straight pipe through the roof is the other choice.
3. The bath heater's 10 cm flue goes out through the south wall at x 7.56, height 2.2. It is not in the shell yet.
4. Sight lines worked out from the finished site: from the desk the whole width of the tower stands in N2; from Mara's pillow its middle stands in N3.
5. Skirtings and window frames were not in the check. Pieces against a wall have 0 to 7 cm to spare; let the furniture cut into the skirting.

**Lighting and story**
1. A seat within 1.15 m takes the E key from anything readable. So a page on the keeper's desk or the visitor's writing table cannot be read while its chair is a seat. Leave the `seat` tag off that chair if you put words there. Clear of every seat, standing in front: barometer, drawing of the cove, Mara's drawers, dresser, range, mending table, her bedside. The library case is just inside the boot bench's reach.
2. 12 loose things are used; about 8 are left for you.
3. Kept clear for a lamp: the middle of the kitchen table, west third of the keeper's desk, a peg in the hall, the visitor's bedside. None of my pieces gives light, so all six lamps are yours, the fire included.
4. Only the fire has flames. The range and bath heater are shown shut.

**Modeller and engine**
1. Loose wood burns only if its name starts with a word in `WOOD` in `src/world/burning.rs`. The logs and bucket do; the stool needs `Prop_stool` added there.
2. Pass 1 alone should already make each room recognisable. Take pictures then, before pass 2.
