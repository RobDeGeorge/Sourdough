"""Bottles, cans and a funnel for the lamps, at the foot of the lighthouse stair.
Replaces what an earlier run set there.

    blender --background blender/areas/twinmoon_cove.blend --python blender/kerosene.py

The things were made by themselves: blender/models/kerosene.blend, whose middle is the
middle of the tower's floor. Run it after props.py: the colour of a vertex is the colour
of the thing here, and what src/world/glass.rs reads, so no shade may be baked over it.
"""

import os
import sys
import traceback
from pathlib import Path

import bpy
from mathutils import Vector

MODEL = Path(__file__).resolve().parent / "models/kerosene.blend"
FLOOR = Vector((17.07, -15.88, 6.5475))  # measured: flat there to 2.4 mm
SPILL = Vector((17.07, -15.88, 6.5488))
MINE = "Kerosene_"


def clear():
    for o in [o for o in bpy.data.objects if o.name.startswith(MINE)]:
        me = o.data
        bpy.data.objects.remove(o)
        if me and not me.users:
            bpy.data.meshes.remove(me)
    for kind in (bpy.data.materials, bpy.data.images):
        for it in [m for m in kind if "Kerosene" in m.name and not m.users]:
            kind.remove(it)


def main():
    clear()
    with bpy.data.libraries.load(str(MODEL)) as (inside, wanted):
        wanted.objects = [n for n in inside.objects if n.startswith(MINE)]
    assert len(wanted.objects) == 8, [o.name for o in wanted.objects]
    home = bpy.data.objects["Porch_Bottle"].users_collection[0]
    for o in wanted.objects:
        assert "." not in o.name, o.name
        home.objects.link(o)
        o.location += SPILL if o.name == "Kerosene_Spill" else FLOOR
        if o.name == "Kerosene_Rag":
            o["solid"] = "none"
    print("KEROSENE", sorted(o.name for o in wanted.objects))
    bpy.ops.wm.save_mainfile()


try:
    main()
except BaseException:
    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)
