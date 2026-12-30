# Last Boat

![The warehouse at night, the pallets by the gate](../../docs/pictures/last_boat.jpg)

A small game in the Sourdough engine. A night shift in a warehouse that stands in the sea: the boat calls out five
orders, and you find each thing on the racks and put it on the pallets by the gate before her time is up.

Play it with `scripts/last_boat/play`.

- The clock starts with your first steps. It stands still while a menu is open.
- **G** picks up and puts down, **F** throws. For the high shelves step back and look up.
- Things look alike on purpose. A wrong one comes back at you and costs 8 seconds.
- When a third of the time has gone, the slip says how far each missing thing is, and whether it lies high.
- 10 points for each thing, one for each second left over. **R** starts another shift.

Every model is NVIDIA's, from <https://horrd.com/nvidia>, under CC BY 4.0: `assets/areas/last_boat/CREDITS.md`. The sea, the
sky, the light, the sounds and the letters are the engine's.

| file | what it is |
|---|---|
| `src/world/last_boat.rs`, `src/ui/desktop/slip.rs` | the rules, and the slip of paper on the right |
| `assets/areas/last_boat/orders.json` | orders, times and points. Nothing is compiled after a change |
| `tests/routes/last_boat.json` | a whole night for the walker, every thing fetched on foot |

## Making the place again

The warehouse is laid out in `build.mjs`, not in Blender. Needs Node, and Python with `trimesh`, `embreex` and `numpy`.

    cd scripts/last_boat && npm install && cd ../..
    scripts/last_boat/fetch.py raw                         # 1.5 GB, checked against models.json
    mkdir -p slim                                          # smaller: triangles and pixels are in models.json
    python3 -c 'import json; [print(m["name"], m["triangles"], m["pixels"]) for m in json.load(open("scripts/last_boat/models.json"))]' |
      while read -r n t p; do node scripts/last_boat/slim.mjs raw/$n.glb slim/$n.glb $t $p </dev/null; done
    node scripts/last_boat/build.mjs slim assets/areas/last_boat
    scripts/last_boat/reach.py assets/areas/last_boat      # how far each lamp shines; always after build.mjs
    scripts/last_boat/route.py assets/areas/last_boat > tests/routes/last_boat.json
