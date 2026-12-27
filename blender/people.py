"""Mara, who keeps the light. Rebuilds her in place in the open .blend.

    blender --background blender/areas/twinmoon_cove.blend --python blender/people.py

Her face is in blender/people/mara.json, numbers all; lib/head.py makes it from the base body (docs/people.md), which lies
outside git: MINDTIDE_BODY says where.
"""

import json

import os
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
import body
import dress
import head as heads
from sculpt import paint_material

BODY = os.environ.get("MINDTIDE_BODY", str(Path.home() / "mindtide-work/basebody/mpfb/src/mpfb/data"))
LOWER = Matrix.Translation((0, 0, -0.026))  # the head was sculpted standing this much too high


def somebody(name):
    base, who = body.Base(BODY), json.loads((Path(__file__).resolve().parent / "people" / f"{name}.json").read_text())
    return heads.Head(base, who, *body.person(base, who))


def mara(whose):
    """Head from lib/head.py, clothes and hands from lib/dress.py."""
    cloth, clay, shape = dress.coat()
    parts = [cloth, dress.buttons(clay, shape), dress.scarf(), *dress.hands(), *dress.legs()]
    del clay, shape
    skin = whose.skin()
    for me in (skin, *whose.eyeballs(), whose.lashes(), whose.brows(), dress.cap(), *dress.hair()):
        me.transform(LOWER)
        parts.append(me)
    return parts


NECK = np.array((0.0, -0.010, 1.47))  # what the head turns about


def one(name, parts, about=(0, 0, 0)):
    """Join meshes into one, measured from a point."""
    objects = []
    for me in parts:
        o = bpy.data.objects.new(me.name, me)
        bpy.context.scene.collection.objects.link(o)
        objects.append(o)
    with bpy.context.temp_override(active_object=objects[0], object=objects[0], selected_objects=objects, selected_editable_objects=objects):
        bpy.ops.object.join()
    me = objects[0].data
    bpy.data.objects.remove(objects[0])
    me.name = name
    me.transform(Matrix.Translation(-Vector(about)))
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    return me


def lids(whose):
    """Closed eyes, shown for a moment now and then."""
    me = whose.shut_lids()
    me.transform(LOWER)
    return me


def build():
    """Body, head and eyelids. The head and lids are measured from the neck."""
    for name, rough in (("PaintWet", 0.22), ("PaintSkin", 0.66), ("PaintBoot", 0.42), ("PaintWool", 0.98), ("Paint", 0.6)):
        paint_material(name, rough)
    whose = somebody("mara")
    parts = mara(whose)
    above = {"lashes", "head", "eyes", "brows", "cap", "hair"}
    split = lambda up: [m for m in parts if (m.name.split(".")[0] in above) == up]
    return one("Mara", split(False)), one("Mara_Head", split(True), NECK), one("Mara_Lids", [lids(whose)], NECK)


FAR = 0.17  # of her triangles, for the copy that is seen from further off


def fewer(me, share):
    """A plainer copy: it stands in from some way off, and throws her shadow always."""
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0004)
    plain = bpy.data.meshes.new(me.name + "_Far")
    for m in me.materials:
        plain.materials.append(m)
    bm.to_mesh(plain)
    bm.free()
    o = bpy.data.objects.new(plain.name, plain)
    bpy.context.scene.collection.objects.link(o)
    cut = o.modifiers.new("fewer", "DECIMATE")
    cut.ratio, cut.use_collapse_triangulate = share, True
    done = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    done.validate()
    done.name = plain.name
    done.color_attributes.active_color_index = done.color_attributes.render_color_index = 0
    return done


if __name__ == "__main__":
    try:
        body, head, shut = build()
        old = bpy.data.objects["Mara_Keeper"]
        old.data = body
        far = fewer(body, FAR), fewer(head, FAR)
        for name, me in (("Mara_Head", head), ("Mara_Lids", shut), ("Mara_Keeper_Far", far[0]), ("Mara_Head_Far", far[1])):
            o = bpy.data.objects.get(name)
            if o is None:
                o = bpy.data.objects.new(name, me)
                bpy.data.collections["World"].objects.link(o)
            o.data = me
            o["solid"] = "none"
            o.matrix_world = old.matrix_world @ Matrix.Translation(Vector((0, 0, 0) if "Keeper" in name else NECK))
        bpy.ops.outliner.orphans_purge(do_recursive=True)
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_mainfile(compress=True)
        size = lambda *all: sum(len(p.vertices) - 2 for me in all for p in me.polygons)
        print(f"created Mara: {size(body, head)} triangles, {size(*far)} from further off")
    except Exception:
        traceback.print_exc()
        print("PROBLEM: Mara was not rebuilt")
        sys.stdout.flush()
        os._exit(1)
