"""Pictures of the camp: blender -b camp.blend --python camp_look.py -- out [quick]
By day from the front, the side and behind, within, the kettle, the rucksack, and by night from the owner's spot."""
import math, pathlib, sys
import bpy
from mathutils import Vector

words = sys.argv[sys.argv.index("--") + 1:]
out, quick = pathlib.Path(words[0]).resolve(), "quick" in words
scene = bpy.context.scene
FIRE = Vector((0.2, -4.8, 0))
for o in list(scene.objects):
    if o.name.startswith("Kettle"):
        o.location = FIRE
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
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.angle, sun.data.color = 0.01, (1, 0.90, 0.74)
sun.rotation_euler = (math.radians(48), 0, math.radians(40))
scene.collection.objects.link(sun)
ground = bpy.data.materials.new("earth")
ground.use_nodes = True
n, l = ground.node_tree.nodes, ground.node_tree.links
skin, tone, ramp = next(x for x in n if x.type == "BSDF_PRINCIPLED"), n.new("ShaderNodeTexNoise"), n.new("ShaderNodeValToRGB")
tone.inputs["Scale"].default_value, tone.inputs["Detail"].default_value = 90, 8
ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (0.035, 0.040, 0.015, 1), (0.12, 0.11, 0.05, 1)
l.new(tone.outputs[0], ramp.inputs[0]); l.new(ramp.outputs[0], skin.inputs["Base Color"])
skin.inputs["Roughness"].default_value = 1
bpy.ops.mesh.primitive_plane_add(size=60)
bpy.context.object.data.materials.append(ground)
canvas = bpy.data.materials["Tent_Canvas"]
glow = next(x for x in canvas.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Emission Strength"]
glass = bpy.data.materials.get("Lantern_Glass")
if glass:
    next(x for x in glass.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Alpha"].default_value = 0.1
eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
eye.data.clip_start = 0.02
scene.collection.objects.link(eye)
scene.camera = eye


def lamp(name, at, watts, colour, size):
    o = bpy.data.objects.new(name, bpy.data.lights.new(name, "POINT"))
    o.data.energy, o.data.color, o.data.shadow_soft_size, o.location = watts, colour, size, at
    scene.collection.objects.link(o)
    return o


def shot(name, at, to, lens=32):
    eye.location, eye.data.lens = Vector(at), lens
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)


def light(day, inside=0.0, fire=0.0):
    sun.data.energy = 3.2 * day
    back.inputs[0].default_value = (0.40, 0.52, 0.72, 1) if day else (0.05, 0.08, 0.16, 1)
    back.inputs[1].default_value = 0.8 if day else 0.16
    wick.data.energy, blaze.data.energy = inside, fire
    glow.default_value = inside * 0.05


wick = lamp("wick", (-0.10, 0.60, 0.17), 0, (1, 0.60, 0.22), 0.012)
blaze = lamp("blaze", FIRE + Vector((0, 0, 0.45)), 0, (1, 0.42, 0.12), 0.18)
light(1)
shot("1-front", (-2.4, -4.6, 1.55), (0, -0.2, 0.75))
shot("2-side", (-4.0, 0.6, 1.5), (0, 0.1, 0.7))
shot("3-behind", (2.7, 3.6, 1.7), (0, 0.4, 0.75))
light(1, 4)
shot("4-within", (0.05, -1.75, 1.0), (0.05, 0.9, 0.30), 22)
shot("5-ruck", (0.10, -0.15, 0.62), (-0.55, 1.0, 0.28), 34)
light(1)
shot("6-kettle", FIRE + Vector((-1.5, -1.9, 1.25)), FIRE + Vector((0, 0, 0.75)), 40)
light(0, 6, 160)
shot("7-night", (-7.0, -4.6, 2.3), (0.1, -2.0, 0.6), 34)
