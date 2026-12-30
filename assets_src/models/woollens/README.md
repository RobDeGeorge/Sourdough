# Woollens: a gansey, a long scarf, a knitted cap, and the iron hook alone

For the hooks beside the oilskins at the fisherman's door. Our own work, made by `blender/oilskins/woollens.py`; no downloaded models or
textures. No photographs were looked at.

| File | Triangles | Textures |
|---|---|---|
| `gansey.glb` | 14,212 | 1024 x3, 1.23 MB |
| `gansey-far.glb` | 959 | 512 x2, 0.14 MB |
| `wool-scarf.glb` | 12,056 | 1024 x3, 1.30 MB |
| `wool-scarf-far.glb` | 960 | 512 x2, 0.22 MB |
| `knitted-cap.glb` | 10,684 | 1024 x3, 1.14 MB |
| `knitted-cap-far.glb` | 959 | 512 x2, 0.16 MB |
| `iron-hook.glb` | 1,668 | 512 x3, 0.15 MB |
| `iron-hook-far.glb` | 80 | 128 x2, 0.02 MB |

Metres, +Y up, the front faces -Z. **The origin is always where the hook goes into the wall**, so every piece fits on any hook.
The hook is not inside the wool files: put `iron-hook.glb` at the same place. It also carries the sou'wester from `models/oilskins`,
which came without one. The coat has its own.

- **Gansey**: 69 cm from hook to hem, 60 cm across the sleeves. Navy, faded at elbows and shoulders, cables on the chest and down the sleeves, rings round the upper
  arms, ribbed neck, cuffs and hem, salt low down. Hangs by the back of its neck, the chest broad and to the front.
- **Scarf**: 1.78 m long and 27 cm wide, thrown over the hook with one end lower. Red and grey stripes, tassels, one small hole.
  Hang it at 1.2 m or higher.
- **Cap**: rust-red, ribbed, folded edge, sun-faded at the crown, slumped to one side over the hook.

The knitting is real in the shape: every stitch is drawn where it was before the cloth fell, then baked into the textures.
The scarf fell in Blender's cloth. The gansey and the cap are posed by hand: dropped freely, the gansey's chest always fell into one deep
fold. All three shapes are kept in `blender/oilskins/hung-*.npz`.

    python blender/oilskins/woollens.py gansey|scarf|cap|hook [quick]

`pictures/` is rendered from the finished models.

## Not good enough yet

- Close up, the gansey is a little stiff: it has fewer small folds than a real one that hangs.
- Very close, the cap's ribs step a little where they are decreased.
- The far models show the outside's colours on their inside too, having only one sheet. The far scarf has few tassels.
- Not tried in the game: only looked at in Blender, on the processor.

Where they hang by the door: `assets_src/models/bench/README.md`.
