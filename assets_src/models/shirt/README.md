# A plain work shirt with rolled sleeves

Faded blue cotton: fold-down collar, button band with six buttons, one breast pocket, a yoke across the back, sleeves rolled above the elbow, worn over the trousers. So far for the **sailor** only; Mara and the fisherman follow once this one is approved.

| file | triangles | textures | size |
|---|---|---|---|
| `shirt-sailor.glb` | 11,935 | 1024: colour, relief, shade/roughness | 1.04 MB |
| `shirt-sailor-3m.glb` | 1,478 | 512, the same three | 0.33 MB |

One mesh, one material, the dummy's 67 bones under the same names, in the same places; at most four weights to a point; no movement baked in. The material is seen from both sides, so that nobody looks through the cloth when a hem lifts.

**What it covers:** the trunk from the collar to 8.5 cm below the hip joints in front and behind (4.5 cm higher at the sides), and the upper arms down to four fifths of the way to the elbow. Skin well inside those edges can be left out; leave the neck and throat, the arms from 8 cm above the rolls' lower edge, and everything from the hip joints down.

**Tried** on the dummy from the finished shape, in the pose as delivered and five more: standing, arms up, reaching with an elbow bent, seated, bent forward. The bones ending in `_half` go half the way. Near: no point of the dummy comes through. From 3 m: one point, by 0.3 mm, when seated. Distance from the dummy at rest: 3 mm at the least, 20 mm in the middle.

**Not tried:** in the game, squatting, with trousers underneath, or with other clothes on top. It stands off further than a jersey needs, so a vest over it has to be cut wide.

**What could be better:** when seated the front hem bunches at the hips and does not spread over the thighs; the stitching is a little ragged seen from closer than half a meter. The folds belong to the pose as delivered and turn with the arm.

Pictures are in `pictures/`, `sailor-0-sheet.jpg` has all of them; they were taken from the .glb files.

Made by our own hand, nothing downloaded, no reference photographs:

    python blender/clothes/shirt.py sailor           # `again` keeps the folds of last time, from blender/clothes/shirt-sailor.npz
    python blender/clothes/look.py shirt sailor      # the pictures

`blender/clothes/fit.py` is for every garment: weights, poses, the test, the export.
