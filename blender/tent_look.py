"""Pictures inside the tent by its lantern, with what camp.glb holds already: like notes 48 and 49, and by day."""
import math, pathlib, sys
import bpy
from mathutils import Vector

words = sys.argv[sys.argv.index("--") + 1:]
out, quick = pathlib.Path(words[0]).resolve(), "quick" in words
scene = bpy.context.scene
p = bpy.context.preferences.addons["cycles"].preferences
p.compute_device_type = "OPTIX"
p.get_devices()
for d in p.devices:
    d.use = d.type == "OPTIX"
scene.render.engine, scene.cycles.device = "CYCLES", "GPU"
scene.cycles.samples, scene.cycles.use_denoising = (64 if quick else 200), True
scene.render.resolution_x, scene.render.resolution_y = (960, 600) if quick else (1600, 1000)
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"
sky = bpy.data.worlds.new("day")
sky.use_nodes = True
back = next(x for x in sky.node_tree.nodes if x.type == "BACKGROUND")
scene.world = sky

file = next(p for p in (pathlib.Path(bpy.data.filepath).parent, pathlib.Path.cwd(), *pathlib.Path.cwd().rglob("camp.glb")) if p.name == "camp.glb" or (p / "camp.glb").exists())
mine = {o.name for o in scene.objects}
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=str(file if file.name == "camp.glb" else file / "camp.glb"))
bpy.context.view_layer.update()
for o in set(bpy.data.objects) - before:
    name = o.name.split(".")[0]
    if name.startswith(("Kettle", "Tent_Shell")) or name in mine:
        o.hide_render = True
for m in bpy.data.materials:
    if m.name.startswith("Lantern_Glass"):
        next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Alpha"].default_value = 0.1
    if m.name.startswith("Tent_Canvas"):
        next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Emission Strength"].default_value = 0.35
back.inputs[0].default_value, back.inputs[1].default_value = (0.05, 0.08, 0.16, 1), 0.3
wick = bpy.data.objects.new("wick", bpy.data.lights.new("wick", "POINT"))
wick.data.energy, wick.data.color, wick.data.shadow_soft_size, wick.location = 9, (1, 0.60, 0.22), 0.02, (-0.10, 0.60, 0.16)
scene.collection.objects.link(wick)
eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
eye.data.clip_start = 0.02
scene.collection.objects.link(eye)
scene.camera = eye


def shot(name, at, to, lens):
    eye.location, eye.data.lens = Vector(at), lens
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)


shot("1-from-the-opening", (-0.05, -1.30, 1.05), (0.03, 0.55, 0.22), 21)
shot("2-bed", (-0.30, -0.95, 0.95), (0.45, 0.0, 0.08), 24)
shot("3-map-and-rug", (0.15, -0.35, 0.95), (-0.55, 0.25, 0.03), 28)
shot("4-the-line", (-0.25, -0.55, 1.05), (0.05, 0.75, 1.15), 28)
shot("5-boots", (-0.10, -0.45, 0.95), (-0.80, -1.10, 0.08), 28)
shot("6-jumper", (0.10, 0.05, 0.95), (-0.26, 1.00, 0.52), 30)
