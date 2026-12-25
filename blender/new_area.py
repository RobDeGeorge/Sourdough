"""Start a new area: blender --background --python blender/new_area.py -- <id> "<Name>" """

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
import mindtide as mt

area_id, name = sys.argv[sys.argv.index("--") + 1:][:2]
ROOT = Path(__file__).resolve().parent.parent
blend = ROOT / "blender" / "areas" / f"{area_id}.blend"
folder = ROOT / "assets" / "areas" / area_id
if blend.exists() or folder.exists():
    sys.exit(f"{area_id} already exists")

bpy.ops.wm.read_factory_settings(use_empty=True)
world, things = mt.collection("World"), mt.collection("Things")

bm = bmesh.new()
bmesh.ops.create_grid(bm, x_segments=40, y_segments=40, size=20, calc_uvs=True)
ground = bpy.data.objects.new("Ground", mt.finish("Ground", bm, [mt.material("Plain_Ground", (0.16, 0.17, 0.14), 0.95)]))
ground["ground"] = True
world.objects.link(ground)

mt.spawn("Spawn", (0, -6, 0), (0, 0, 1.5), things)
lamp = bpy.data.objects.new("Lamp", bpy.data.lights.new("Lamp", "POINT"))
lamp.location, lamp.data.energy, lamp.data.color = (2.5, 0, 2.6), 90, (1.0, 0.72, 0.4)
lamp["kind"] = "light"
things.objects.link(lamp)
mt.empty("Way back", (0, -9, 1), things, "SPHERE", 2.0, kind="door", id="way_back", to="twinmoon_cove", at="start", radius=2.0)

folder.mkdir(parents=True)
cove = json.loads((ROOT / "assets/areas/twinmoon_cove/area.json").read_text())
(folder / "area.json").write_text(json.dumps({**cove, "name": name, "water_level_y": None}, indent=2) + "\n")
(folder / "lore.json").write_text(json.dumps({"interactables": {
    "way_back": {"speaker": name, "prompt": "Go back to the cove", "lines": []},
}}, indent=2) + "\n")
blend.parent.mkdir(exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=str(blend))
print(f"created {blend}")
