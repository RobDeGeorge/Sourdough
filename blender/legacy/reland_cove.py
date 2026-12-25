"""Ran once, 2026-12-25: cleared the cove's downloaded land and plants, ready
for blender/land/twinmoon_cove.py."""

import bmesh
import bpy
from mathutils import Vector

D = bpy.data.objects
gone = ("BeachRocks", "Cliff_West", "Coastal", "ShoreRocks", "TwinmoonCove_Terrain", "CliffPath_SteppingStones")
for o in list(D):
    if o.name.startswith(gone):
        D.remove(o)

# One plinth per lantern, so each can find its own ground.
plinths = D["CliffPath_LanternPlinths"]
lamps = [D[f"path_lantern_{i}"] for i in range(1, 7)]
for i, lamp in enumerate(lamps):
    bm = bmesh.new()
    bm.from_mesh(plinths.data)
    at = lamp.matrix_world.translation
    far = [v for v in bm.verts if min(range(6), key=lambda k: (lamps[k].matrix_world.translation.xy - v.co.xy).length) != i]
    bmesh.ops.delete(bm, geom=far, context="VERTS")
    low = min(v.co.z for v in bm.verts)
    bmesh.ops.translate(bm, verts=bm.verts, vec=(-at.x, -at.y, -low))
    me = bpy.data.meshes.new(f"Plinth_{i + 1}")
    bm.to_mesh(me)
    bm.free()
    for m in plinths.data.materials:
        me.materials.append(m)
    o = D.new(f"Plinth_{i + 1}", me)
    o.location = (at.x, at.y, low)
    o["sit"] = -0.06
    bpy.data.collections["World"].objects.link(o)
    for n in (f"Path_Lantern_{i + 1}", f"Path_Lantern_{i + 1}_Bulb", f"path_lantern_{i + 1}"):
        D[n]["sit"] = round(D[n].matrix_world.translation.z - low - 0.06, 3)
D.remove(plinths)
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.outliner.orphans_purge(do_recursive=True)
bpy.ops.wm.save_mainfile(compress=True)
