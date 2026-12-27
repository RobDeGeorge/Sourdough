"""Turn an area's .blend into what the game loads.

    blender --background blender/areas/<id>.blend --python blender/export_area.py

Meshes in the "World" collection become scene.glb. Anything with a `kind`
custom property becomes an entry in layout.json. docs/areas.md lists the tags.
Mistakes stop the export with a plain message and leave the old files alone.
"""

import json
import os
import re
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from reach import reach
from slim import slim

ROOT = Path(__file__).resolve().parent.parent
AREAS = ROOT / "assets" / "areas"
KINDS = {"seat", "spawn", "light", "beacon", "interact", "door"}
SHAPES = {"mesh", "hull", "trunk", "none", "loose", "boat"}
PAINTED = {"PBR_DockPlanks", "PBR_DarkTimber", "PBR_LighthouseStucco", "PBR_StoneSlates"}
MAX_LAMPS = 24

problems = []
warnings = []


def game(v):
    """Blender is Z-up, the game Y-up."""
    return [round(v[0], 4), round(v[2], 4), round(-v[1], 4)]


def tag(obj, key, default=None):
    value = obj.get(key, default)
    if value is None:
        problems.append(f'"{obj.name}" needs a "{key}" property')
    return value


def world_meshes():
    world = bpy.data.collections.get("World")
    if world is None:
        problems.append('there is no "World" collection to export')
        return []
    return [o for o in world.all_objects if o.type == "MESH" and not o.hide_render]


def read_solids(meshes):
    solids = {}
    for o in meshes:
        shape = o.get("solid", "mesh")
        if shape not in SHAPES:
            problems.append(f'"{o.name}": solid = "{shape}" is not one of {sorted(SHAPES)}')
        elif shape == "trunk":
            solids[o.name] = {
                "shape": "trunk",
                "radius": round(float(o.get("trunk_radius", 0.25)), 3),
                "height": round(float(o.get("trunk_height", 3.0)), 3),
            }
        elif shape == "loose":
            if o.parent:
                problems.append(f'"{o.name}" is loose, so it cannot have a parent')
            solids[o.name] = {"shape": "loose", "density": round(float(o.get("density", 350)), 1)}
        elif shape != "mesh":
            solids[o.name] = {"shape": shape}
    return solids


def read_shells(meshes):
    """Plain meshes that worn things are solid as: `solid_as` names one, kept in the file for this alone."""
    shells, wears = {}, {}
    for o in meshes:
        name = o.get("solid_as")
        if not name:
            continue
        me = bpy.data.meshes.get(name)
        if me is None:
            problems.append(f'"{o.name}" is to be solid as "{name}", and there is no such mesh')
            continue
        wears[o.name] = name
        if name not in shells:
            me.calc_loop_triangles()
            parts = {}
            for t in me.loop_triangles:
                parts.setdefault(t.material_index, []).append(list(t.vertices))
            shells[name] = []
            for tris in parts.values():
                used = {v: i for i, v in enumerate(sorted({v for t in tris for v in t}))}
                shells[name].append({"points": [game(me.vertices[v].co) for v in used], "faces": [[used[v] for v in t] for t in tris]})
        if len(shells[name]) > len({p.material_index for p in o.data.polygons}):
            problems.append(f'"{o.name}" is drawn in fewer materials than "{name}" has pieces: some would be lost')
    return shells, wears


def read_bounds(meshes):
    ground = [o for o in meshes if o.get("ground")]
    if not ground:
        problems.append('nothing is tagged ground = true, so the area has no edges')
        return None
    corners = [o.matrix_world @ Vector(c) for o in ground for c in o.bound_box]
    xs, zs = [c.x for c in corners], [-c.y for c in corners]
    return {k: round(v, 2) for k, v in
            {"min_x": min(xs), "max_x": max(xs), "min_z": min(zs), "max_z": max(zs)}.items()}


def read_things():
    out = {"spawns": {}, "lights": [], "beacons": [], "interactables": [], "seats": []}
    for o in sorted(bpy.context.scene.objects, key=lambda o: o.name):
        kind = o.get("kind")
        if kind is None:
            continue
        if kind not in KINDS:
            problems.append(f'"{o.name}": kind = "{kind}" is not one of {sorted(KINDS)}')
            continue
        at = o.matrix_world.translation
        if kind == "spawn":
            name = tag(o, "id", "start")
            if name in out["spawns"]:
                problems.append(f'two spawns are called "{name}"')
            facing = o.matrix_world.to_3x3() @ Vector((0, 1, 0))
            out["spawns"][name] = {"pos": game(at), "facing": game(facing.normalized())}
        elif kind == "light":
            if o.type != "LIGHT" or o.data.type != "POINT":
                problems.append(f'"{o.name}": kind = "light" goes on a point light')
                continue
            out["lights"].append({
                "name": o.name, "pos": game(at),
                "color": [round(c, 4) for c in o.data.color],
                "watts": round(o.data.energy, 2),
                "embers": int(o.get("embers", 0)),
                "flicker": round(float(o.get("flicker", 1.0)), 2),
            })
        elif kind == "beacon":
            out["beacons"].append({"pos": game(at)})
        elif kind == "seat":
            facing = o.matrix_world.to_3x3() @ Vector((0, 1, 0))
            facing.z = 0
            out["seats"].append({"pos": game(at), "facing": game(facing.normalized()), "wide": round(float(o.get("wide", 0.0)), 2)})
        else:
            entry = {"id": tag(o, "id"), "pos": game(at), "radius": round(float(tag(o, "radius", 2.5)), 2)}
            if kind == "door":
                entry["to"] = tag(o, "to")
                entry["at"] = o.get("at", "start")
            out["interactables"].append(entry)
    return out


def read_windows(meshes):
    """Every pane of Emissive_WindowInterior, found by itself: it lights the ground outside."""
    found = []
    for o in meshes:
        lit = {i for i, m in enumerate(o.data.materials) if m and m.name in ("Emissive_WindowInterior", "Glass_HouseLit")}
        if not lit:
            continue
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bm.transform(o.matrix_world)
        middle = sum((o.matrix_world @ Vector(c) for c in o.bound_box), Vector()) / 8
        todo = dict.fromkeys(f for f in bm.faces if f.material_index in lit)
        while todo:
            pane = [todo.popitem()[0]]
            for f in pane:
                for g in [g for e in f.edges for g in e.link_faces]:
                    if g not in todo:
                        continue
                    del todo[g]
                    pane.append(g)
            points = dict.fromkeys(v.co.copy().freeze() for f in pane for v in f.verts)
            n = max(pane, key=lambda f: f.calc_area()).normal.copy()
            n.z = 0
            if n.length < 0.5:
                continue
            n.normalize()
            centre = sum(points, Vector()) / len(points)
            if n.dot(centre - middle) < 0:
                n = -n
            side = Vector((-n.y, n.x, 0))
            across, up = [p.dot(side) for p in points], [p.z for p in points]
            found.append((-(max(across) - min(across)) * (max(up) - min(up)), {
                "pos": game(centre), "out": game(n),
                "size": [round(max(across) - min(across), 3), round(max(up) - min(up), 3)]}))
        bm.free()
    return [w for _, w in sorted(found, key=lambda f: (f[0], f[1]["pos"]))]


def read_lamps(out, meshes):
    """Beacons, then lights, as the game counts them. One you can carry is None."""
    blend = lambda p: Vector((p[0], -p[2], p[1]))
    carried = [o.matrix_world.translation for o in meshes if o.name.startswith("Prop_lantern")]
    lamps = [(blend(b["pos"]), 36.0, 0.9) for b in out["beacons"]]
    for l in out["lights"]:
        at = blend(l["pos"])
        l["fixed"] = not any((at - c).length < 0.7 for c in carried)
        l["swings"] = any((at - o.matrix_world.translation).length < 0.6 for o in meshes if o.get("hang"))
        fire = l["embers"] > 0
        lamps.append((at + Vector((0, 0, 0.22 * fire)), 16.0, 0.22) if l["fixed"] else None)
    return lamps


def check(area_id, out, glb_names):
    if "start" not in out["spawns"]:
        problems.append('there is no spawn with id = "start"')
    ids = [i["id"] for i in out["interactables"]]
    for repeated in {i for i in ids if ids.count(i) > 1}:
        problems.append(f'two things share the id "{repeated}"')

    folder = AREAS / area_id
    for name in ("area.json", "lore.json"):
        if not (folder / name).is_file():
            problems.append(f"{folder / name} is missing")
            return
    said = json.loads((folder / "lore.json").read_text())["interactables"]
    for i in out["interactables"]:
        if i["id"] not in said:
            problems.append(f'"{i["id"]}" has no entry in {area_id}/lore.json')
        if "to" in i:
            target = AREAS / str(i["to"]) / "layout.json"
            if i["to"] == area_id:
                spawns = out["spawns"]
            elif (AREAS / str(i["to"]) / "area.json").is_file():
                spawns = json.loads(target.read_text())["spawns"] if target.is_file() else None
            else:
                problems.append(f'door "{i["id"]}" leads to "{i["to"]}", which does not exist')
                continue
            if spawns is None:
                warnings.append(f'door "{i["id"]}": "{i["to"]}" is not exported yet, so not checked')
            elif i["at"] not in spawns:
                problems.append(f'door "{i["id"]}": "{i["to"]}" has no spawn "{i["at"]}"')
    for spare in sorted(set(said) - set(ids)):
        warnings.append(f'lore.json talks about "{spare}", which is not in the scene')

    lights = len(out["lights"]) + len(out["beacons"])
    if lights > MAX_LAMPS:
        warnings.append(f"{lights} lamps: the game lights the first {MAX_LAMPS}")


def main():
    area_id = Path(bpy.data.filepath).stem
    if not re.fullmatch(r"[a-z0-9_]{1,64}", area_id):
        sys.exit(f'the file name "{area_id}" should be lower case letters, digits and _')
    meshes = world_meshes()
    out = read_things()
    out["bounds"] = read_bounds(meshes)
    out["solids"] = read_solids(meshes)
    out["shells"], out["solid_as"] = read_shells(meshes)
    out["hangs"] = sorted(o.name for o in meshes if o.get("hang"))
    out["windows"] = read_windows(meshes)
    out["reach"] = reach(meshes, read_lamps(out, meshes))
    check(area_id, out, {o.name for o in meshes})

    for w in warnings:
        print(f"note: {w}")
    if problems:
        for p in problems:
            print(f"PROBLEM: {p}")
        sys.stdout.flush()
        os._exit(1)

    # The game draws these itself, so their pictures need not be downloaded.
    for m in bpy.data.materials:
        if m.name in PAINTED and m.node_tree:
            for node in [n for n in m.node_tree.nodes if n.type in {"TEX_IMAGE", "NORMAL_MAP"}]:
                m.node_tree.nodes.remove(node)

    folder = AREAS / area_id
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in meshes:
        o.hide_set(False)
        o.select_set(True)
    fresh = folder / "scene.new.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(fresh), export_format="GLB", use_selection=True, export_yup=True,
        export_apply=True, export_texcoords=True, export_normals=True,
        export_materials="EXPORT", export_attributes=True,
        export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True,
        export_all_vertex_colors=False,
        export_image_format="AUTO", export_image_quality=84,
    )
    slim(fresh)
    os.replace(fresh, folder / "scene.glb")
    # Three numbers belong on one line.
    text = re.sub(r"\[\s+(-?[\d.e-]+),\s+(-?[\d.e-]+),\s+(-?[\d.e-]+)\s+\]", r"[\1, \2, \3]", json.dumps(out, indent=1))
    (folder / "layout.json").write_text(text + "\n")

    # What the menu offers. A world goes on that list by hand, when it is fit to be visited.
    listed = AREAS / "index.json"
    index = json.loads(listed.read_text()) if listed.is_file() else {}
    index = {a: json.loads((AREAS / a / "area.json").read_text())["name"] for a in sorted(index)}
    listed.write_text(json.dumps(index, indent=1) + "\n")
    if area_id not in index:
        print(f"note: the menu does not offer {area_id}; assets/areas/index.json is the list")

    size = (folder / "scene.glb").stat().st_size / 1e6
    print(f"exported {area_id}: {len(meshes)} objects, {size:.1f} MB, {len(out['lights'])} lights, "
          f"{len(out['interactables'])} things to use, spawns: {', '.join(out['spawns'])}")


try:
    main()
except SystemExit as e:
    print(f"PROBLEM: {e}")
    sys.stdout.flush()
    os._exit(1)
except Exception:
    import traceback
    traceback.print_exc()
    print("PROBLEM: the export script itself failed")
    sys.stdout.flush()
    os._exit(1)
