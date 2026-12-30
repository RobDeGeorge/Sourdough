"""The place by the door with everything on it, put together from the finished .glb files at the positions in bench.py: the test that it fits.

    python blender/oilskins/together.py [far]
"""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
import bench, kit
V = lambda *a: np.array(a, float); MODELS = HERE.parents[1] / "assets_src/models"; FAR = "-far" if "far" in sys.argv else ""
kit.LOOK = pathlib.Path(os.environ.get("LOOK", MODELS / "bench/pictures")); boxes = {}


def bring(folder, file, at):
    old = set(bpy.data.objects); f = next(p for p in (pathlib.Path(os.environ.get("OUT", "/nowhere")) / f"{file}{FAR}.glb", MODELS / folder / f"{file}{FAR}.glb") if p.exists()); bpy.ops.import_scene.gltf(filepath=str(f)); new = [o for o in bpy.data.objects if o not in old]
    for o in new:
        if o.parent is None: o.location = Vector(o.location) + Vector(at)
    bpy.context.view_layer.update(); q = np.concatenate([[o.matrix_world @ Vector(c) for c in o.bound_box] for o in new if o.type == "MESH"]); boxes[file] = (q.min(0), q.max(0)); say(file, q.min(0).round(2), q.max(0).round(2))


fresh(); H = bench.HIGH; bring("bench", "driftwood-bench", (0, 0, 0)); bring("bench", "hook-board", (0, 0, H))
for file, folder, key in (("oilskin-coat", "oilskins", "coat"), ("wool-scarf", "woollens", "scarf"), ("gansey", "woollens", "gansey"), ("knitted-cap", "woollens", "cap"), ("souwester", "oilskins", "souwester")):
    x, z = bench.HOOKS[key]; at = (x, bench.FRONT, H + z); bring(folder, file, at)
    if key != "coat": bring("woollens", "iron-hook", at)
bring("oilskins", "sea-boots", (.80, .24, 0)); seat = boxes["driftwood-bench"][1][2]
for k in ("oilskin-coat", "wool-scarf", "gansey"): say(k, "above the seat by", round(float(boxes[k][0][2] - seat), 3), "m")
day(wall=0., floor=-.0004); T = V(.10, .15, 1.02); shot("together" + FAR, T + V(.55, 4.1, .55), T, 55, (1100, 1300)); shot("together-side" + FAR, T + V(-2.6, 2.7, .55), T, 55, (1100, 1300))
