"""Pictures of the course's pieces in their places, on level ground cut to the real heights. Bark and rock are only near the game's paint."""
import pathlib, sys
import bpy
import numpy as np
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
scene.cycles.samples, scene.cycles.use_denoising = (48 if quick else 160), True
scene.render.resolution_x, scene.render.resolution_y = (1100, 620) if quick else (1600, 900)
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"


def tinted(name, dark, light, size, stretch=1.0, uv=False, deep=0.4):
    m = bpy.data.materials[name]
    n, l = m.node_tree.nodes, m.node_tree.links
    b = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    at, mp, no, ramp, bump = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeMapping"), n.new("ShaderNodeTexNoise"), n.new("ShaderNodeValToRGB"), n.new("ShaderNodeBump")
    mp.inputs["Scale"].default_value = (1, stretch, 1)
    no.inputs["Scale"].default_value, no.inputs["Detail"].default_value = size, 8
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.35, 0.65
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (*dark, 1), (*light, 1)
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = deep, 0.02
    l.new(at.outputs["UV" if uv else "Object"], mp.inputs[0]); l.new(mp.outputs[0], no.inputs[0]); l.new(no.outputs[0], ramp.inputs[0])
    l.new(ramp.outputs[0], b.inputs["Base Color"]); l.new(no.outputs[0], bump.inputs["Height"]); l.new(bump.outputs[0], b.inputs["Normal"])


tinted("Bark", (0.045, 0.030, 0.024), (0.19, 0.135, 0.10), 16, 0.35, True, 0.8)
tinted("Rock", (0.13, 0.12, 0.105), (0.27, 0.255, 0.23), 2.6)
tinted("PBR_DockPlanks", (0.14, 0.10, 0.07), (0.25, 0.19, 0.135), 5, 14, False, 0.15)
for name in ("Paint", "Course_Brass"):
    m = bpy.data.materials[name]
    c = m.node_tree.nodes.new("ShaderNodeVertexColor")
    c.layer_name = "Color"
    m.node_tree.links.new(c.outputs[0], next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED").inputs["Base Color"])

xs = np.arange(-15, 75, 0.5)
high = np.interp(xs, [-15, 0, 2, 31, 33, 35.5, 38, 41, 44, 57, 75], [0.8, 0.35, 0, 0, -0.32, -0.94, -2.0, -3.6, -4.2, -4.61, -4.9])
ys = np.linspace(-40, 40, 40)
v = [(x, y, z) for x, z in zip(xs, high) for y in ys]
f = [(i * 40 + j, (i + 1) * 40 + j, (i + 1) * 40 + j + 1, i * 40 + j + 1) for i in range(len(xs) - 1) for j in range(39)]
me = bpy.data.meshes.new("ground"); me.from_pydata(v, [], f)
g = bpy.data.objects.new("ground", me); scene.collection.objects.link(g)
m = bpy.data.materials.new("Meadow"); m.use_nodes = True; me.materials.append(m)
tinted("Meadow", (0.045, 0.060, 0.018), (0.095, 0.105, 0.035), 3, 1, False, 0.6)
sky = bpy.data.worlds.new("day"); sky.use_nodes = True
back = next(x for x in sky.node_tree.nodes if x.type == "BACKGROUND")
back.inputs[0].default_value, back.inputs[1].default_value = (0.42, 0.52, 0.72, 1), 0.7
scene.world = sky
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 3.4, 0.01, (1, 0.86, 0.68)
sun.rotation_euler = (0.95, 0.10, 0.8)
scene.collection.objects.link(sun)
eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
scene.collection.objects.link(eye); scene.camera = eye


def shot(name, at, to, lens=28):
    eye.location, eye.data.lens = Vector(at), lens
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)


shot("1-start", (-4.5, 0.6, 2.0), (9, 0, 1.2), 24)
shot("2-vault", (2.9, 0.9, 1.5), (5, -0.4, 0.7), 28)
shot("3-walls", (10.2, 0.2, 1.65), (22, 0.1, 1.7), 22)
shot("4-climb", (21.2, -4.2, 1.8), (26.2, -0.6, 1.4), 26)
shot("5-on-the-deck", (26.0, 0.2, 4.2), (34.5, 0, 1.8), 24)
shot("6-slide", (37.0, -1.2, 0.0), (41, 0.2, -2.4), 28)
shot("7-bell", (55.3, 0.9, -2.9), (57, -0.3, -2.8), 32)
shot("8-from-the-side", (14, -17, 5), (19, 0, 1.2), 24)
