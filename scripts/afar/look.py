"""Three pictures of whatever is in the file, by day on sand: blender -b x.blend --python look.py -- out [quick]
Prints the triangle count and the size too."""
import math, pathlib, sys
import bpy
from mathutils import Vector

words = sys.argv[sys.argv.index("--") + 1:]
out, quick = pathlib.Path(words[0]), "quick" in words
scene = bpy.context.scene
things = [o for o in scene.objects if o.type == "MESH" and not o.hide_render]
if not things:
    sys.exit("nothing to take a picture of")
for o in [o for o in scene.objects if o.type in ("LIGHT", "CAMERA")]:
    o.hide_render = True
graph = bpy.context.evaluated_depsgraph_get()
corners, triangles = [], 0
for o in things:
    solid = o.evaluated_get(graph)
    corners += [solid.matrix_world @ Vector(c) for c in solid.bound_box]
    mesh = solid.to_mesh()
    triangles += sum(len(p.vertices) - 2 for p in mesh.polygons)
    solid.to_mesh_clear()
low = Vector([min(c[i] for c in corners) for i in range(3)])
high = Vector([max(c[i] for c in corners) for i in range(3)])
middle, reach = (low + high) / 2, max((high - low).length / 2, 0.01)
print(f"triangles {triangles}, size {' x '.join(f'{v:.2f}' for v in high - low)} m")

preferences = bpy.context.preferences.addons["cycles"].preferences
preferences.compute_device_type = "OPTIX"
preferences.get_devices()
for d in preferences.devices:
    d.use = d.type == "OPTIX"
scene.render.engine = "CYCLES"
scene.cycles.device = "GPU"
scene.cycles.samples = 48 if quick else 160
scene.cycles.use_denoising = True
scene.render.resolution_x, scene.render.resolution_y = (960, 600) if quick else (1600, 1000)
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"

bpy.ops.mesh.primitive_plane_add(size=reach * 60, location=(middle.x, middle.y, low.z))
sand = bpy.data.materials.new("look sand")
sand.use_nodes = True
soft = next(n for n in sand.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
soft.inputs["Base Color"].default_value, soft.inputs["Roughness"].default_value = (0.42, 0.34, 0.25, 1), 0.95
bpy.context.object.data.materials.append(sand)
sun = bpy.data.objects.new("look sun", bpy.data.lights.new("look sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 3.6, 0.02, (1, 0.9, 0.78)
sun.rotation_euler = (math.radians(52), 0, math.radians(38))
scene.collection.objects.link(sun)
sky = bpy.data.worlds.new("look sky")
sky.use_nodes = True
ground = next(n for n in sky.node_tree.nodes if n.type == "BACKGROUND")
ground.inputs[0].default_value, ground.inputs[1].default_value = (0.42, 0.55, 0.75, 1), 0.75
scene.world = sky
eye = bpy.data.objects.new("look eye", bpy.data.cameras.new("look eye"))
eye.data.lens, eye.data.clip_start = 50, reach / 100
scene.collection.objects.link(eye)
scene.camera = eye
for name, turn, lift in (("1-front", -78, 14), ("2-side", 160, 22), ("3-behind", 48, 30)):
    a, b = math.radians(turn), math.radians(lift)
    eye.location = middle + Vector((math.cos(a) * math.cos(b), math.sin(a) * math.cos(b), math.sin(b))) * reach * 4.4
    eye.rotation_euler = (middle - eye.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(out.resolve() / f"{name}.png")
    bpy.ops.render.render(write_still=True)
