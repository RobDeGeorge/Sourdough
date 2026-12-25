"""Ran once, 2026-12-25: turned the generated cove scene into an area file."""

import json
import sys
from pathlib import Path

if "--i-know-this-replaces-everything" not in sys.argv:
    sys.exit("Retired: this would overwrite blender/areas/twinmoon_cove.blend.")

import bmesh
import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE.parent / "lib"))
import mindtide as mt

old = json.loads((ROOT / "assets/biomes/twinmoon_cove_meta.json").read_text())
folder = ROOT / "assets/areas/twinmoon_cove"
folder.mkdir(parents=True, exist_ok=True)
B = lambda p: Vector((p[0], -p[2], p[1]))

world = bpy.data.collections["Biome_TwinmoonCove"]
world.name = "World"
things = mt.collection("Things")
D = bpy.data.objects

# --- what is solid
for o in world.objects:
    n = o.name
    if n.startswith(("CoastalGrass", "CoastalFern")) or n in ("Porch_VisitorLogbook",) or \
            any(p in n for p in ("Lantern_", "WallLantern", "HangingLantern", "Pinnace_Lantern")):
        o["solid"] = "none"
    elif n.startswith("CoastalPine"):
        o["solid"], o["trunk_radius"], o["trunk_height"] = "trunk", 0.22, 4.0
    elif n == "Mara_Keeper":
        o["solid"], o["trunk_radius"], o["trunk_height"] = "trunk", 0.3, 1.7
    elif n.startswith(("CoastalBoulder", "Hearth_WoodenBench")):
        o["solid"] = "hull"
D["TwinmoonCove_Terrain"]["ground"] = True

# --- lights: the ones Cycles already uses
for o in list(D):
    if o.type == "LIGHT" and any(p in o.name for p in ("lantern", "campfire")):
        o["kind"] = "light"
        o.name = o.name.replace("Light_", "")
        if "campfire" in o.name:
            o["embers"] = 10
        for c in list(o.users_collection):
            c.objects.unlink(o)
        things.objects.link(o)
D["Light_BeaconCore"]["kind"] = "beacon"

# --- places
s = old["spawn"]
mt.spawn("Spawn", B(s["pos"]), B(s["look_at"]), things)
for i in old["interactables"]:
    mt.empty(f"Use_{i['id']}", B(i["pos"]), things, "SPHERE", i["radius"], kind="interact", id=i["id"], radius=i["radius"])

# --- blemish: door leaf and stone surround shared a front face
details = D["Cove_Lighthouse_Details"]
fwd = Vector((-0.85, 0.52, 0)).normalized()
right = Vector((fwd.y, -fwd.x, 0))
door = Vector((14, -14, 6.5 + 1.18)) + fwd * 2.94 - right * 0.58
bm = bmesh.new()
bm.from_mesh(details.data)
bm.verts.ensure_lookup_table()
seen, moved = set(), 0
for v in bm.verts:
    if v.index in seen:
        continue
    part, todo = [], [v]
    seen.add(v.index)
    while todo:
        x = todo.pop()
        part.append(x)
        for e in x.link_edges:
            y = e.other_vert(x)
            if y.index not in seen:
                seen.add(y.index)
                todo.append(y)
    local = [((p.co - door).dot(fwd), (p.co - door).dot(right), p.co.z - door.z) for p in part]
    lo = [min(c[k] for c in local) for k in range(3)]
    hi = [max(c[k] for c in local) for k in range(3)]
    inside = lo[0] > -0.3 and hi[0] < 0.35 and lo[1] > -0.75 and hi[1] < 0.75 and lo[2] > -1.3 and hi[2] < 1.3
    is_surround = hi[1] - lo[1] > 1.2
    if inside and not is_surround:
        for p in part:
            p.co += fwd * 0.035
        moved += 1
bm.to_mesh(details.data)
bm.free()
print("door parts moved forward:", moved)

# --- borrowed props replaced by our own
M = bpy.data.materials
planks, timber, iron = M["PBR_DockPlanks"], M["PBR_DarkTimber"], M["Iron_Forged"]
barrel = mt.barrel_mesh(planks, iron)
for n in ("Dock_Barrel_1", "Dock_Barrel_2", "Porch_Barrel"):
    o = D[n]
    o.data = barrel
    o.scale = (1, 1, 1)
    o["solid"] = "hull"
ship = D["Moored_CoastalPinnace"]
ship.data = mt.rowboat_mesh(planks, timber, iron)
ship.name = "Moored_Rowboat"
ship.scale = (1, 1, 1)
ship.location = (0.55, 13.6, 0.0)
ship.rotation_mode = "XYZ"
ship.rotation_euler = (0, 0, 3.05)
D.remove(D["Pinnace_MooringRope"])
for n in ("Pinnace_Lantern", "Pinnace_Lantern_Bulb"):
    D.remove(D[n])
D.remove(D["rowboat_lantern"])
D["Use_rowboat"].location = (0.55, 13.6, 0.8)
D["Use_rowboat"]["radius"] = 3.2

# --- which rocks and plants hover?
bpy.context.view_layer.update()
ground = D["TwinmoonCove_Terrain"]
inv = ground.matrix_world.inverted()
for o in world.objects:
    if not o.name.startswith(("Coastal", "ShoreRocks", "BeachRocks", "Cliff_West")):
        continue
    pts = [o.matrix_world @ v.co for v in o.data.vertices]
    low = min(p.z for p in pts)
    base = [p for p in pts if p.z < low + 0.12 * (max(q.z for q in pts) - low) + 0.02]
    gaps = []
    for p in base[:: max(1, len(base) // 60)]:
        hit, at, *_ = ground.ray_cast(inv @ Vector((p.x, p.y, 60)), Vector((0, 0, -1)))
        if hit:
            gaps.append(p.z - (ground.matrix_world @ at).z)
    if gaps:
        gap = sorted(gaps)[len(gaps) // 2]
        if gap > 0.03:
            print(f"HOVER {o.name}: typical gap {gap:.2f}, worst {max(gaps):.2f}")
            if not o.name.startswith("Cliff_West"):
                o.location.z -= gap + 0.05

# The untracked downloads (the HDR) exist only in the live copy.
for image in bpy.data.images:
    if image.filepath.startswith("//../") and not image.packed_file:
        image.filepath = "/home/kora/mindtide/" + image.filepath[5:]
        image.reload()
bpy.ops.file.pack_all()
bpy.ops.outliner.orphans_purge(do_recursive=True)
(folder / "area.json").write_text(json.dumps({
    "name": "Twinmoon Cove", "water_level_y": 0.0, "edge_margin": 7.0, "moons": old["moons"],
}, indent=2) + "\n")
out = ROOT / "blender/areas/twinmoon_cove.blend"
bpy.ops.wm.save_as_mainfile(filepath=str(out), compress=True)
print("SAVED", out, round(out.stat().st_size / 1e6, 1), "MB")
