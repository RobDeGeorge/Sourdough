# Woollens: a gansey, a long scarf, a knitted cap, and the iron hook alone

For the hooks beside the oilskins at the fisherman's door. Our own work, made by `blender/oilskins/woollens.py`; no downloaded models or
textures. No photographs were looked at.

| File | Triangles | Textures |
|---|---|---|
| `gansey.glb` | 14,124 | 1024 x3, 1.45 MB |
| `gansey-far.glb` | 959 | 512 x2, 0.18 MB |
| `wool-scarf.glb` | 12,056 | 1024 x3, 1.30 MB |
| `wool-scarf-far.glb` | 960 | 512 x2, 0.22 MB |
| `knitted-cap.glb` | 10,692 | 1024 x3, 1.12 MB |
| `knitted-cap-far.glb` | 960 | 512 x2, 0.19 MB |
| `iron-hook.glb` | 1,668 | 512 x3, 0.15 MB |
| `iron-hook-far.glb` | 80 | 128 x2, 0.02 MB |

Metres, +Y up, the front faces -Z. **The origin is always where the hook goes into the wall**, so every piece fits on any hook.
The hook is not inside the wool files: put `iron-hook.glb` at the same place. It also carries the sou'wester from `models/oilskins`,
which came without one. The coat has its own.

- **Gansey**: 81 cm from hook to hem. Navy, faded at elbows and shoulders, cables on the chest and down the sleeves, rings round the upper
  arms, ribbed neck, cuffs and hem, salt low down. Hangs by the back of its neck.
- **Scarf**: 1.78 m long and 27 cm wide, thrown over the hook with one end lower. Red and grey stripes, tassels, one small hole.
  Hang it at 1.2 m or higher.
- **Cap**: rust-red, ribbed, folded edge, sun-faded at the crown.

The knitting is real in the shape: every stitch is drawn where it was before the cloth fell, then baked into the textures.
The gansey and the scarf fell in Blender's cloth; the falls we kept are `blender/oilskins/hung-*.npz`. The cap is shaped by hand.

    python blender/oilskins/woollens.py gansey|scarf|cap|hook [quick]

`pictures/` is rendered from the finished models.

## Not good enough yet

- The gansey falls into a deep fold in front, so its chest cables are mostly hidden.
- Very close, the cap's ribs step a little where they are decreased, and the ball of the hook just shows through its crown, more so on the far one.
- The far models show the outside's colours on their inside too, having only one sheet. The far scarf has few tassels.
- Not tried in the game: only looked at in Blender, on the processor.
