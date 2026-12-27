"""The workshop yard of the island: shed, bench, timber, as one file for the game.

    scripts/mt spare --cap 3 blender --background --python blender/yard.py

The models in blender/things/yard are plain. Here they get the game's materials, the grain
of their boards and the shade in their corners, and stand where plan 1 has them: metres from
the middle of the yard, x north, y west, on level ground. `src/world/yard.rs` puts the lot down."""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
from grain import grain
from shade import shade
from slim import slim

TO = HERE.parent / "assets/things/yard.glb"
# The shed looks west, to the yard and the evening sun. The bench stands in it, by the lantern's hook.
SHED = Matrix.Translation((-4.1, -7.2, 0)) @ Matrix.Rotation(math.radians(-90), 4, "Z")
PLACES = [
    ("open-shed", SHED),
    ("workbench", SHED @ Matrix.Translation((1.85, 1.3, 0))),
    ("timber-stack", Matrix.Translation((-10.4, -2.6, 0)) @ Matrix.Rotation(math.radians(84), 4, "Z")),
    ("sawhorses", Matrix.Translation((-7.6, -1.2, 0)) @ Matrix.Rotation(math.radians(20), 4, "Z")),
]
GAME = {"Wood": "PBR_DarkTimber", "Tarred": "PBR_DarkTimber", "Board": "PBR_DockPlanks", "Stone": "Rock", "Iron": "Iron_Forged", "Slate": "Roof_SlateShingle"}

bpy.ops.wm.read_factory_settings(use_empty=True)
for name, at in PLACES:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(HERE / f"things/yard/{name}.glb"))
    bpy.context.view_layer.update()
    for o in set(bpy.data.objects) - before:
        if o.type != "MESH":
            print("place", o.name, [round(v, 3) for v in (at @ o.matrix_world).translation])
            bpy.data.objects.remove(o)
            continue
        o.data.transform(at @ o.matrix_world)
        o.matrix_world = Matrix()
        for slot in o.material_slots:
            known = slot.material.name.split(".")[0]
            wanted = GAME.get(known, known)
            m = bpy.data.materials.get(wanted)
            if m is None:
                m = slot.material.copy()
                m.name = wanted
            slot.material = m
        low, high = ([f(c[k] for c in o.bound_box) for k in range(3)] for f in (min, max))
        print(o.name, [round(v, 2) for v in low], [round(v, 2) for v in high], len(o.data.loop_triangles) or len(o.data.polygons))

built = [o for o in bpy.data.objects if o.type == "MESH"]
print("grain on", sum(grain(o.data, ("PBR_DarkTimber", "PBR_DockPlanks")) for o in built), "boards")
bpy.ops.mesh.primitive_plane_add(size=60)
bpy.context.object.name = "Ground"  # darkens what is close above it, and stays here
print("shaded", shade(list(bpy.data.objects)), "shapes")
for o in bpy.data.objects:
    o.select_set(o in built)
bpy.ops.export_scene.gltf(filepath=str(TO), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True,
                          export_materials="EXPORT", export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False)
slim(str(TO))
print(f"{TO}: {len(built)} things, {TO.stat().st_size / 1e6:.1f} MB")
