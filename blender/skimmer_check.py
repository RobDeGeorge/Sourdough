"""Looks at assets/things/skimmer.glb from all round and names every piece that shows its back, which the game would not draw.
    python blender/skimmer_check.py [plain]"""
import collections, math, pathlib, sys
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=str(pathlib.Path(__file__).resolve().parent.parent / "assets/things/skimmer.glb"))
plain = "plain" in sys.argv; P, F, who = [], [], []
for o in bpy.data.objects:
    if o.type != "MESH" or "Shade" in o.name or ("Plain" in o.name) != plain and o.name != "Skim_Glow": continue
    n = len(P); P += [o.matrix_world @ v.co for v in o.data.vertices]
    for p in o.data.polygons:
        m = o.data.materials[p.material_index]
        if m.use_backface_culling: F.append([n + i for i in p.vertices]); who.append((o.name, m.name))
        else: F.append([n + i for i in p.vertices]); who.append(None)
tree, bad, rays = BVHTree.FromPolygons(P, F), collections.defaultdict(list), 0
for turn in range(0, 360, 15):
    for up in (-25, 2, 20, 45, 75):
        a, b = math.radians(turn), math.radians(up); d = Vector((math.cos(a) * math.cos(b), math.sin(a) * math.cos(b), math.sin(b))); u = d.orthogonal().normalized(); w = d.cross(u)
        for i in range(-65, 66):
            for j in range(-65, 66):
                at, n, k, _ = tree.ray_cast(Vector((0, 0, .8)) + d * 8 + u * i * .04 + w * j * .04, -d)
                if k is None: continue
                rays += 1
                if who[k] and n.dot(d) < -.02: bad[who[k]].append(at)
print(rays, "looks at her,", sum(map(len, bad.values())), "at a back")
for k, L in sorted(bad.items(), key=lambda x: -len(x[1])):
    c = collections.Counter(tuple(round(x * 5) / 5 for x in p) for p in L); print(" ", k, len(L), "near", c.most_common(8))
