# What a fisherman hangs up at the door

Sea boots, an oilskin coat on an iron hook, a sou'wester. Made by the scripts in `blender/oilskins/`; no downloaded models or
textures. Real sizes in metres, +Y up, the front towards -Z in the `.glb` (+y in Blender, as our people face).

| File | Triangles | Textures | Origin |
|---|---|---|---|
| `sea-boots.glb` | 14,696 | 1024 x3, 1.2 MB | on the ground between the two |
| `sea-boots-far.glb` | 999 | 512 x2, 0.2 MB | the same |
| `oilskin-coat.glb` | 14,352 | 1024 x3, 1.3 MB | where the hook goes into the wall |
| `oilskin-coat-far.glb` | 979 | 512 x2, 0.2 MB | the same |
| `souwester.glb` | 13,430 | 1024 x3, 1.3 MB | where its hook goes into the wall |
| `souwester-far.glb` | 983 | 512 x2, 0.2 MB | the same |

Each near file has colour, normal and shade/roughness (JPEG inside the `.glb`). The far ones have no normal map. The far coat and hat
are one sheet, drawn from both sides. Nothing is see-through.

- **Boots:** for a foot of 26.5 cm, 39 cm high, the pair in one file. The left one has a patch of inner tube and more salt; the right one gives way
  at the ankle and leans on it.
- **Coat:** laid out as it is worn, cut open down the front, then really hung up with Blender's cloth. Two clasps are done up.
  Mended: the left elbow, and a tear low on the right front, closed with a sailor's stitches. The hook is part of the file.
  129 cm from hook to hem: hang it at 1.5 m or higher.
- **Sou'wester:** hangs on the same kind of hook by the inside of its crown. That hook is only in the pictures, not in the file: without
  one the hat floats. Its back brim is bent where it meets the wall, so it wants a wall at its origin.

Pictures by day are in `pictures/`, rendered from the finished models, not from the fine shapes.

## Make them again

    python blender/oilskins/boots.py      # also coat.py and hat.py; add `quick` for a fast rough one

With Blender as a Python module (made with 5.3.1), on the processor.

## What I looked at

`docs/art.md`, the four pictures in `reference/coat`, and our people's own oilskins and sea boots (`tops.py`, `bottoms.py`) for
colours and how things are put together. **No photographs of sea boots, an oilskin or a sou'wester:** Wikimedia Commons refused this
machine every time (too many requests), so nothing here has been held beside a photograph of the real thing yet.

## What I am not happy with

- The elbow's patch hangs towards the wall, so hardly anybody will see it.
- The coat looks a little like leather in full sun: its big folds are soft where stiff oiled cotton would break sharper.
- The hat's crown is round and tidy, nearer to a cap than an old sou'wester that has been sat on.
- A few dark specks along the inner edge of the coat's collar, seen only from half a metre.
- The far coat and hat show the outside's colours on their inside too, having only one sheet.
- The far hat has no tapes, the far boots no pull straps: the outline differs by that much.
- Not tried in the game: only looked at in Blender, on the processor.
