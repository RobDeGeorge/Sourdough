"""Pictures of the bottles on their shelf, by the fire on the right: glass as src/world/glass.rs draws it, more or less."""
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
scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.transparent_max_bounces = (96 if quick else 256), True, 24
scene.render.resolution_x, scene.render.resolution_y = (1100, 620) if quick else (1600, 900)
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"
sky = bpy.data.worlds.new("room")
sky.use_nodes = True
back = next(x for x in sky.node_tree.nodes if x.type == "BACKGROUND")
back.inputs[0].default_value, back.inputs[1].default_value = (0.20, 0.17, 0.20, 1), 0.35
scene.world = sky
TINT = {"Glass_Whisky": (0.90, 0.58, 0.20), "Glass_Brown": (0.52, 0.23, 0.08), "Glass_Green": (0.34, 0.62, 0.30)}
for m in bpy.data.materials:
    if m.name not in TINT:
        continue
    n, l = m.node_tree.nodes, m.node_tree.links
    n.clear()
    col, sep, geo = n.new("ShaderNodeVertexColor"), n.new("ShaderNodeSeparateColor"), n.new("ShaderNodeLayerWeight")
    col.layer_name = "Color"
    l.new(col.outputs[0], sep.inputs[0])
    power = [n.new("ShaderNodeMath") for _ in range(3)]
    com = n.new("ShaderNodeCombineColor")
    for k in range(3):
        power[k].operation = "POWER"
        power[k].inputs[0].default_value = TINT[m.name][k]
        l.new(sep.outputs[0], power[k].inputs[1])  # two walls are passed, each takes half
        l.new(power[k].outputs[0], com.inputs[k])
    clear, shine, mix, end, fres = n.new("ShaderNodeBsdfTransparent"), n.new("ShaderNodeBsdfGlossy"), n.new("ShaderNodeMixShader"), n.new("ShaderNodeOutputMaterial"), n.new("ShaderNodeFresnel")
    shine.inputs["Roughness"].default_value, fres.inputs[0].default_value = 0.04, 1.5
    l.new(com.outputs[0], clear.inputs[0]); l.new(fres.outputs[0], mix.inputs[0]); l.new(clear.outputs[0], mix.inputs[1]); l.new(shine.outputs[0], mix.inputs[2]); l.new(mix.outputs[0], end.inputs[0])


def flat(name, rgb, size, at, rough=0.9):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at)
    o = bpy.context.object
    o.scale = size
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (*rgb, 1)
    o.data.materials.append(m)
    return m


flat("board", (0.075, 0.042, 0.026), (0.96, 0.277, 0.03), (0, 0, -0.015))
flat("wall", (0.42, 0.31, 0.24), (4, 0.02, 3), (0, 0.153, 0))
teal = None
for x, r, h in ((-0.35, 0.040, 0.14), (-0.24, 0.033, 0.10)):
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=h, location=(x, 0, h / 2), vertices=32)
    if teal is None:
        teal = flat("teal", (0.05, 0.13, 0.13), (0.01, 0.01, 0.01), (0, 0.2, 0))
    [o for o in scene.objects if o.name.startswith("Cylinder")][-1].data.materials.append(teal)
fire = bpy.data.objects.new("fire", bpy.data.lights.new("fire", "POINT"))
fire.data.energy, fire.data.color, fire.data.shadow_soft_size, fire.location = 55, (1, 0.50, 0.18), 0.18, (1.7, -1.2, -0.65)
lamp = bpy.data.objects.new("lamp", bpy.data.lights.new("lamp", "POINT"))
lamp.data.energy, lamp.data.color, lamp.data.shadow_soft_size, lamp.location = 28, (1, 0.72, 0.42), 0.06, (-0.9, -2.2, 0.9)
scene.collection.objects.link(fire); scene.collection.objects.link(lamp)
eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
eye.data.clip_start = 0.02
scene.collection.objects.link(eye)
scene.camera = eye


def shot(name, at, to, lens):
    eye.location, eye.data.lens = Vector(at), lens
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)


shot("1-shelf", (0.06, -1.30, 0.36), (0.06, 0, 0.115), 46)
shot("2-left", (-0.10, -0.55, 0.17), (-0.05, 0.02, 0.115), 38)
shot("3-right", (0.42, -0.52, 0.24), (0.20, 0.02, 0.115), 38)
shot("4-note73", (0.3, -2.5, 0.38), (0.0, 0, 0.1), 40)
