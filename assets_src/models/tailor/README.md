# Clothes for our three people

Everything needed to cut a garment for Mara, the sailor and the fisherman. The program that makes them (`tailor.py`) comes with the new people's kit; until then these files are the whole of it.

| file | what is in it |
|---|---|
| `dummy-<who>.glb` | `Dummy`, a tailor's dummy (53,000 triangles): head, hands and feet as they are, between them a smooth surface 3 mm over the skin; and `Suit_Example`, today's plain suit (8,300 to 8,600) as an example of a garment. 67 bones with weights |
| `dummy-<who>-3m.glb` | the light shape used from 3 m on; it ends at the ankles |
| `sizes.json` | girths by tape and lengths between joints, in millimeters |

**Scale and pose.** Meters, at the size they have in the game: everybody's eyes are at 1.62 m. In the file x is their right, y is up, they look towards -z; Blender turns that to z up when it loads. The pose is the makers' own, arms held away from the body. Cut and hand in in this pose; don't apply another one.

| mm | neck | chest | waist | seat | upper arm | wrist | thigh | calf | ankle | shoulder to elbow to wrist | hip to knee to ankle |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Mara | 314 | 885 | 685 | 1017 | 257 | 152 | 550 | 355 | 206 | 262, 260 | 405, 413 |
| sailor | 302 | 910 | 694 | 1004 | 267 | 150 | 552 | 354 | 205 | 265, 256 | 405, 413 |
| fisherman | 403 | 988 | 796 | 961 | 292 | 164 | 529 | 370 | 230 | 255, 263 | 434, 419 |

These are measures of the skin; the dummy is about 1 to 2 cm more around. Each person needs a cut of their own: same pattern, fitted three times. The fisherman has the thicker neck and waist, the women the wider seat.

## Handing in a garment

One file for each person: `<garment>-<who>.glb`, and `<garment>-<who>-3m.glb` for the light shape.

1. **One mesh, one material, same skeleton.** Keep the names and places of all bones; add none. Bake no movement.
2. **Weights.** At most four bones to a point, adding up to 1. Start by copying them from the nearest place on `Dummy` (Blender: Data Transfer, vertex groups, nearest face interpolated), then smooth them where cloth hangs free: skirt of a coat, wide sleeves, hood. Bones ending in `_half`, `_twist` and the ones called `muscle` keep elbows, knees and shoulders from caving in: don't drop their share. Finger bones only for gloves.
3. **Distance from the dummy.** Today's suit stands about 8 mm off it. Not under 2 mm anywhere; a jersey 5 to 12, outerwear over a jersey 17 or more. Raise an arm by 90 degrees, bend elbow and knee by 90, squat: nothing of the dummy may come through, no fold may turn inside out.
4. **Edges.** Collars, cuffs and hems have thickness and turn 2 to 3 cm inwards, so nobody looks into nothing. **Where two pieces meet, one goes at least 6 cm under the other,** and there it lies 5 mm or more closer to the body, all the way round: trousers down into the shaft of a boot or over a shoe, a jersey over the waistband, a glove over the cuff or under it. Edges that only touch cut through each other in jags. No skin, no hands and no feet in the file. We leave out the skin underneath ourselves: say in one line what the garment covers and where it ends.
5. **Triangles.** Near: 12,000 for a top, 10,000 for trousers, 8,000 for a pair of boots. From 3 m: 1,500, 1,200 and 600. Folds that never move belong in the shape, weave and stitching in the relief.
6. **Pictures.** One set of UVs without overlaps apart from left and right. At most 1024 x 1024: colour, relief (normal map, OpenGL, y up) and one for roughness. No light or shadow painted into the colour. The game paints wool, oilskin and leather itself, so plain colour with a good shape is worth more than a detailed picture.
7. **Origin.** Made by hand from photographs that are looked at only. Nothing downloaded, no brand, no likeness of a real person.

The limits in 5 and 6 are proposals that keep to what today's clothes cost; they have not been measured in the game with three garments on ten people.

## Before you send it

Load the garment and `dummy-<who>.glb` together, turn `upper_r`, `fore_r`, `thigh_r` and `shin_r`, and send four pictures: front, back, side, arms up.

The body is shaped from a CC0 base body (`docs/people.md`), changed by us to measured lengths and girths (`docs/people-facts.md`). The bare body itself is not handed out. There is no face skeleton in these files; hats and hair are made elsewhere.
