"""The loose things of the cove that fell or leaned at every start, set down where they stay, in the file as it is:
what props.py and furnish.py do from their lists when the cove is built anew, for these few alone.

    scripts/mt spare --cap 3 blender --background blender/areas/twinmoon_cove.blend --python-exit-code 1 --python blender/set_down.py
"""

import ast
import math
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent


def listed(file, *names):
    """Lists and small functions out of a recipe, without running it."""
    space = {"bpy": bpy, "math": math, "Matrix": Matrix, "Vector": Vector}
    for node in ast.parse((HERE / file).read_text()).body:
        called = [t.id for to in node.targets for t in ast.walk(to) if isinstance(t, ast.Name)] if isinstance(node, ast.Assign) else [getattr(node, "name", None)]
        if set(called) & set(names):
            exec(compile(ast.Module([node], []), file, "exec"), space)
    return [space[n] for n in names]


PLACES, = listed("props.py", "PLACES")
for i in (2, 3, 10):
    what, x, y, z, turn = PLACES["twinmoon_cove"][i]
    o = bpy.data.objects[f"Prop_{what}_{i}"]
    o.location = (x, y, z - min(v.co.z for v in o.data.vertices) + 0.01)
    o.rotation_euler = (0, 0, turn)
_, HOUSE, LOOSE, AS_DRAWN, PADDED, padded, spot = listed("furnish.py", "HOUSE_AT", "HOUSE", "LOOSE", "AS_DRAWN", "PADDED", "padded", "spot")
_, name, x, y, z, turn, _ = LOOSE["book_loose"]
bpy.data.objects[name].matrix_world = HOUSE @ spot(x, y, z, turn)
for name in AS_DRAWN:
    bpy.data.objects[name]["solid"] = "mesh"
for name, high in PADDED.items():
    bpy.data.objects[name]["solid_as"] = padded(bpy.data.objects[name], high)
bpy.context.view_layer.update()
for name in ("Prop_crate3_2", "Prop_green_3", "Prop_crate2_10", "House_book_settle", "House_settle", "House_settle_back"):
    o = bpy.data.objects[name]
    at = [o.matrix_world @ Vector(c) for c in o.bound_box]
    print("SET", name, [round(min(p[i] for p in at), 3) for i in range(3)], [round(max(p[i] for p in at), 3) for i in range(3)], dict(o.items()))
me = bpy.data.meshes["Plain_Settle"]
print("SET Plain_Settle", [round(max((bpy.data.objects["House_settle"].matrix_world @ v.co)[i] for v in me.vertices), 3) for i in range(3)])
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_mainfile(compress=True)
