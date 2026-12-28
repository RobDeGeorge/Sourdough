"""Pictures of the pan: by day from above and as somebody standing there sees it, and by the fire's light."""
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
eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
eye.data.clip_start = 0.02
scene.collection.objects.link(eye)
scene.camera = eye


def shot(name, at, to, lens):
    eye.location, eye.data.lens = Vector(at), lens
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)


way = lambda r, s, z: Vector((r * math.cos(math.radians(22)) + s * math.sin(math.radians(22)), -r * math.sin(math.radians(22)) + s * math.cos(math.radians(22)), z))
fire = bpy.data.objects.new("fire", bpy.data.lights.new("fire", "POINT"))
fire.data.energy, fire.data.color, fire.data.shadow_soft_size, fire.location = 0, (1, 0.42, 0.12), 0.15, (0, 0, 0.50)
scene.collection.objects.link(fire)
back.inputs[0].default_value, back.inputs[1].default_value, sun.data.energy = (0.40, 0.52, 0.72, 1), 0.8, 3.2
shot("1-above", way(0.80, -0.12, 0.75), way(0.52, 0, 0.26), 50)
shot("2-standing", way(1.9, 0.3, 1.70), way(0.50, 0, 0.25), 60)
shot("3-low", way(0.95, 0.30, 0.40), way(0.50, 0, 0.265), 45)
back.inputs[0].default_value, back.inputs[1].default_value, sun.data.energy, fire.data.energy = (0.05, 0.08, 0.16, 1), 0.2, 0, 45
shot("4-night", way(1.05, 0.25, 0.80), way(0.50, 0, 0.26), 50)
