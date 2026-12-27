"""The workshop yard of the island: shed, bench, timber, as one file for the game.

    scripts/mt spare --cap 3 blender --background --python blender/yard.py

The models in blender/things/yard are plain. Here they get the game's materials, the grain
of their boards and the shade in their corners, and stand where plan 1 has them: metres from
the middle of the yard, x north, y west, on level ground. `src/world/yard.rs` puts the lot down."""

import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import shade as shading
from grain import grain
from slim import slim

TO = HERE.parent / "assets/things/yard.glb"
# The shed looks west, to the yard and the evening sun. The bench stands in it, by the lantern's hook.
SHED = Matrix.Translation((-4.1, -7.2, 0)) @ Matrix.Rotation(math.radians(-90), 4, "Z")
PLACES = [
    ("open-shed", SHED),
    ("workbench", SHED @ Matrix.Translation((1.85, 1.3, 0))),
    # On the hook over the bench: `Hang_Lantern` of the shed. Its light is `LAMP` in src/world/yard.rs.
    ("lantern", SHED @ Matrix.Translation((0.58, 1.333, 2.045)) @ Matrix.Scale(1.7, 4)),
    ("timber-stack", Matrix.Translation((-10.4, -2.6, 0)) @ Matrix.Rotation(math.radians(84), 4, "Z")),
    ("grindstone", Matrix.Translation((1.9, -5.4, 0)) @ Matrix.Rotation(math.radians(12), 4, "Z")),
    ("handcart", Matrix.Translation((4.6, -7.6, 0)) @ Matrix.Rotation(math.radians(-62), 4, "Z")),
    ("paving", Matrix.Translation((6.9, 6.5, 0))),  # the trial spot: new things stand here first
    ("sawhorses", Matrix.Translation((-7.6, -1.2, 0)) @ Matrix.Rotation(math.radians(20), 4, "Z")),
]
GAME = {"Wood": "PBR_DarkTimber", "Tarred": "PBR_DarkTimber", "Board": "PBR_DockPlanks", "Stone": "Rock", "Iron": "Iron_Forged", "Rock_Wet": "Rock", "Slate": "Roof_SlateShingle"}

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


def cut(me, every):
    """Across, every so many metres along x, y, z. Shade is kept in the corners of faces, and
    over a board three metres long it would run in slanting wedges."""
    b = bmesh.new()
    b.from_mesh(me)
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-5)
    for axis, step in enumerate(every):
        if not step:
            continue
        along = [v.co[axis] for v in b.verts]
        n = [float(k == axis) for k in range(3)]
        for k in range(math.floor(min(along) / step) + 1, math.ceil(max(along) / step)):
            bmesh.ops.bisect_plane(b, geom=[*b.verts, *b.edges, *b.faces], dist=1e-4, plane_co=[k * step * c for c in n], plane_no=n)
    b.to_mesh(me)
    b.free()


for o in built:
    if o.name in ("Shed_Boards", "Shed_Frame", "Shed_Laths", "Shed_Roof"):
        cut(o.data, (0, 0, 0.45) if o.name == "Shed_Boards" else (0.8, 0.8, 0.8))
shading.FAR = 4.5  # under a roof the sky is further off than between two boards
print("grain on", sum(grain(o.data, ("PBR_DarkTimber", "PBR_DockPlanks")) for o in built), "boards")
bpy.ops.mesh.primitive_plane_add(size=60)
bpy.context.object.name = "Ground"  # darkens what is close above it, and stays here
print("shaded", shading.shade(list(bpy.data.objects)), "shapes")
for o in bpy.data.objects:
    o.select_set(o in built)
bpy.ops.export_scene.gltf(filepath=str(TO), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True,
                          export_materials="EXPORT", export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False)
slim(str(TO))
print(f"{TO}: {len(built)} things, {TO.stat().st_size / 1e6:.1f} MB")
