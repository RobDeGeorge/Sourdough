# A plain work shirt with rolled sleeves

Faded blue cotton: a pointed collar on a small stand, button band with six buttons, one breast pocket, a yoke across the back, sleeves rolled above the elbow, worn over the trousers. One pattern, cut and hung anew for **Mara**, the **sailor** and the **fisherman**.

| file | triangles | textures | size |
|---|---|---|---|
| `shirt-mara.glb` | 11,935 | 1024: colour, relief, shade/roughness | 1.09 MB |
| `shirt-sailor.glb` | 11,936 | the same | 1.08 MB |
| `shirt-fisher.glb` | 11,935 | the same | 1.11 MB |
| `shirt-mara-3m.glb`, `shirt-sailor-3m.glb`, `shirt-fisher-3m.glb` | 1,478, 1,478, 1,479 | 512, the same three | 0.26 to 0.33 MB |

One mesh, one material, the dummy's 67 bones under the same names, in the same places; at most four weights to a point; no movement baked in. The material is seen from both sides, so that nobody looks through the cloth when a hem lifts.

**What it covers:** the trunk from the collar to 8.5 cm below the hip joints in front and behind (4.5 cm higher at the sides), and the upper arms down to four fifths of the way to the elbow. Skin well inside those edges can be left out; leave the neck and throat, the arms from 8 cm above the rolls' lower edge, and everything from the hip joints down.

**Tried** on the dummies, in the pose as delivered and five more: standing, arms up, reaching with an elbow bent, seated, bent forward. The bones ending in `_half` go half the way. Points of the dummy that come through, of 2,500 to 2,900 each:

| | near | from 3 m |
|---|---|---|
| Mara | seated: 3, at most 7.5 mm | none |
| sailor | none | arms up: 1, 0.4 mm |
| fisherman | none | arms up: 2, at most 1.9 mm; seated: 4, at most 3.8 mm |

Left out of the count: points where the dummy's own skin is folded over and faces inwards. At rest one point of Mara's shirt and one of the fisherman's (near versions) lies inside the dummy; everything else keeps more than 2 mm away, about 20 in the middle.

**Not tried:** in the game, squatting, with trousers underneath, or with other clothes on top. It stands off further than a jersey needs, so a vest over it has to be cut wide.

**What could be better:** when seated the front hem bunches at the hips and does not spread over the thighs, and the fisherman's crinkles at the side; close up there are a few small dark nicks where folds cross, below the armpits and in the sleeves. The folds belong to the pose as delivered and turn with the arm.

Pictures are in `pictures/`, `all-three.jpg` has the three side by side, `<who>-0-sheet.jpg` everything of one; they were taken from the .glb files.

Made by our own hand, nothing downloaded, no reference photographs:

    python blender/clothes/shirt.py sailor           # or mara, fisher; `again` keeps the folds of last time, from blender/clothes/shirt-<who>.npz
    python blender/clothes/look.py shirt sailor      # the pictures

`blender/clothes/fit.py` is for every garment: weights, poses, the test, the export.
