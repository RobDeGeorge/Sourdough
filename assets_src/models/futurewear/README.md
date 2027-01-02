# Future wear: first sheet, three outfits to choose from

`pictures/sheet.jpg` has all three, from the front, the side and behind; `pictures/<outfit>-<view>.jpg` are the single pictures.

| | outfit | on | what it is |
|---|---|---|---|
| A | **Courier** | Mara | cropped hooded shell with a high collar, sling bag across the chest, cargo trousers that narrow to the ankle with a pocket on each thigh, high boots, fingerless gloves; graphite and slate, teal tape |
| B | **Drift** | the sailor | long coat split behind and open in front, belt with two pouches and straps that cross on the back, close top, wide pale trousers into tall boots, a visor; olive and graphite, orange bands |
| C | **Rigger** | the fisherman | padded vest with four pouches and a pack, close long-sleeved top, bracers, wide trousers cut off below the knee over wrapped shins, a gaiter over the nose, low boots; olive, graphite and bone, acid yellow edges |

**These are sketches in three dimensions, not garments.** They show cut, layers, colours and where the gear sits. Nothing has weights, a texture or a .glb yet, and nothing has been tried in a pose or in the game.

**What is rough and would be made properly:** hems and cuffs are jagged, because the cloth is cut along the dummy's own triangles; cloth lies closer and smoother than real cloth would, with no folds; the colour fields have soft ragged borders; boots are a plain rounded shape; straps are flat bands. The dummies stand in the makers' pose, arms held away.

**To choose:** an outfit as a whole, or pieces from several (say B's coat over C's trousers), the colours, and who wears what. Each chosen piece is then cut for all three people as the shirt was: near and 3 m versions, the dummy's 67 bones, tried in six poses (`assets_src/models/tailor/README.md`).

Made by our own hand on the tailor's dummies; nothing downloaded, no photographs, no brand.

    python blender/clothes/futurewear.py            # all three and the sheet; or courier, drift, rigger; `quick` for small pictures
