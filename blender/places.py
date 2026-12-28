"""Stones for the hill, a boardwalk for the dunes, steps for the headland (plans 4, 5, 6 of the
island), as one file for the game: assets/things/places.glb.

    scripts/mt spare --cap 3 blender --background --python blender/places.py

The models in blender/things/places are plain. Here the wood gets the game's materials, the grain
of its boards and the shade between them; the rock brings its own colours: R wet, G moss, B lighter
or darker, A how much sky it sees. `src/world/places.rs` puts each on the ground."""

import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import shade as shading
from grain import grain
from slim import slim

TO = HERE.parent / "assets/things/places.glb"
# Boards and posts wear the same grey: brown posts beside a grey deck looked like another place's.
GAME = {"Wood": "PBR_DockPlanks", "Board": "PBR_DockPlanks", "Iron": "Iron_Forged", "Rock_Wet": "Rock_Wet"}

bpy.ops.wm.read_factory_settings(use_empty=True)
for n, file in enumerate(sorted((HERE / "things/places").glob("*.glb"))):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(file))
    bpy.context.view_layer.update()
    for o in set(bpy.data.objects) - before:
        if o.type != "MESH":
            bpy.data.objects.remove(o)
            continue
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world.identity()
        o.location.x = n * 12  # so that none shades another
        for slot in o.material_slots:
            wanted = GAME[slot.material.name.split(".")[0]]
            m = bpy.data.materials.get(wanted)
            if m is None:
                m = slot.material.copy()
                m.name = wanted
            slot.material = m
bpy.context.view_layer.update()
built = [o for o in bpy.data.objects if o.type == "MESH"]
wooden = [o for o in built if o.name.startswith(("Boardwalk", "Old_Post"))]
print("grain on", sum(grain(o.data, ("PBR_DockPlanks",)) for o in wooden), "boards")
rock = [o for o in built if o not in wooden]
for o in rock:
    o.hide_set(True)
bpy.ops.mesh.primitive_plane_add(size=600, location=(0, 0, 0.05))
ground = bpy.context.object
ground.name = "Ground"  # the sand between the boards; it stays here
print("shaded", shading.shade([*wooden, ground]), "shapes")
for o in rock:
    o.hide_set(False)
for o in bpy.data.objects:
    o.select_set(o in built)
bpy.ops.export_scene.gltf(filepath=str(TO), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True,
                          export_materials="EXPORT", export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False)
slim(str(TO))
for o in built:
    print(o.name, [m.name for m in o.data.materials], [a.name for a in o.data.color_attributes])
seat = bpy.data.objects["Stone_Seat"].data
print("seat's back stands at y", sum(v.co.y for v in seat.vertices if v.co.z > 0.8) / max(1, sum(v.co.z > 0.8 for v in seat.vertices)))
print(f"{TO}: {len(built)} things, {TO.stat().st_size / 1e6:.1f} MB")
