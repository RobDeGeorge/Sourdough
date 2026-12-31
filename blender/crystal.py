"""Note 130: the crystal in the hall of the laboratory, `assets/things/crystal.glb`.

    scripts/mt spare --cap 2 blender --background --python blender/crystal.py -- <folder> [look]

Metres, z up; the origin lies on the floor under its middle. Parts: `Crystal_Holder` (solid, stands still), `Crystal_Ring_1` and
`_2` (turn), `Crystal_Heart` (floats, its middle at HIGH) and `Crystal_Splinter_1`.. (hover, each about its own middle).
Its shape is that of quartz: a prism of six unequal sides that ends in six unequal slopes, others grown out of it, corners broken."""
import math
import pathlib
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "lib"))
from slim import slim

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = pathlib.Path(ARGS[0]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
HIGH = 1.42
rng = np.random.default_rng(130)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def paint(name, colour, rough, metal=0.0, glow=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
    if glow:
        b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = (*glow, 1), 1.0
    return m


BRASS = paint("Crystal_Brass", (0.52, 0.33, 0.11), 0.36, 1.0)
IRON = paint("Crystal_Iron", (0.035, 0.037, 0.042), 0.55, 0.8)
RUBBER = paint("Crystal_Cable", (0.012, 0.012, 0.014), 0.62)
LIGHT = paint("Crystal_Light", (0.02, 0.06, 0.08), 0.4, 0.0, (0.20, 0.72, 1.0))
STONE = paint("Crystal", (0.10, 0.34, 0.52), 0.05)


def thing(name, bm, paint, smooth=None):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    me.materials.append(paint)
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    if smooth is not None:
        me.shade_smooth()
        me.set_sharp_from_angle(angle=math.radians(smooth))
    return ob


# ---- the stone ----
def prism(tall, wide, up, down, chips=3, edge=0.004):
    """Cut out of a block, plane by plane, as it grows: `up` and `down` say how steep its two ends are."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=4)

    def cut(at, away):
        got = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-6, plane_co=at, plane_no=away, clear_outer=True)
        rim = [e for e in got["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        if rim:
            bmesh.ops.contextual_create(bm, geom=rim)

    turn = rng.uniform(0, 1)
    for i in range(6):
        a = math.radians(60 * i + rng.uniform(-3, 3)) + turn
        away = Vector((math.cos(a), math.sin(a), rng.uniform(0.0, 0.05)))
        cut(away * wide * rng.uniform(0.80, 1.12), away)
    for sign, steep in ((1, up), (-1, down)):
        for i in range(6):
            a = math.radians(60 * i + rng.uniform(-4, 4)) + turn
            # Every other slope is the greater one, as in real quartz.
            s = steep * rng.uniform(0.94, 1.06)
            away = Vector((math.cos(a) * math.sin(s), math.sin(a) * math.sin(s), sign * math.cos(s)))
            cut(Vector((0, 0, sign * tall / 2)) + away * wide * (0.0 if i % 2 else rng.uniform(0.02, 0.16)), away)
    for _ in range(chips):
        # Corners break, the points stay.
        corners = [v.co.copy() for v in bm.verts if abs(v.co.z) < tall * 0.40]
        if not corners:
            break
        at = corners[int(rng.integers(len(corners)))]
        away = (at.normalized() * 0.4 + at.to_2d().to_3d().normalized() * 0.6 + Vector(rng.normal(size=3)) * 0.12).normalized()
        cut(at - away * wide * rng.uniform(0.04, 0.11), away)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.002)
    bmesh.ops.dissolve_limit(bm, angle_limit=0.01, verts=bm.verts, edges=bm.edges)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=edge, segments=1, affect="EDGES", clamp_overlap=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


heart = thing("Crystal_Heart", prism(1.50, 0.205, 0.92, 0.80, 4, 0.004), STONE)
# (how tall, how wide, where on it, leaning by, which way)
for tall, wide, z, lean, way in ((0.86, 0.115, -0.20, 24, 20), (0.66, 0.095, -0.30, 33, 140), (0.74, 0.085, -0.12, 17, 255), (0.42, 0.070, -0.34, 48, 310), (0.36, 0.055, -0.05, 40, 80), (0.30, 0.050, 0.10, 145, 200)):
    bm = prism(tall, wide, 0.92, 0.85, 2, 0.003)
    a = math.radians(way)
    bmesh.ops.transform(bm, matrix=Matrix.Translation((math.cos(a) * 0.10, math.sin(a) * 0.10, z)) @ Matrix.Rotation(a, 4, "Z") @ Matrix.Rotation(math.radians(lean), 4, "Y") @ Matrix.Translation((0, 0, tall * 0.30)), verts=bm.verts)
    limb = thing("limb", bm, STONE)
    grows = heart.modifiers.new("grows", "BOOLEAN")
    grows.object, grows.operation, grows.solver = limb, "UNION", "EXACT"
    bpy.context.view_layer.objects.active = heart
    bpy.ops.object.modifier_apply(modifier="grows")
    bpy.data.objects.remove(limb)
heart.location.z = HIGH
for i in range(11):
    tall = rng.uniform(0.05, 0.15)
    s = thing(f"Crystal_Splinter_{i + 1}", prism(tall, tall * rng.uniform(0.13, 0.24), 0.9, rng.uniform(0.5, 1.0), 2, 0.0012), STONE)
    a, out = i * 2.399963, rng.uniform(0.44, 0.60)
    s.location = (math.cos(a) * out, math.sin(a) * out, HIGH + rng.uniform(-0.45, 0.65))
    s.rotation_euler = rng.uniform(-0.8, 0.8, 3)


# ---- what holds it ----
def lathe(line, n, paint, name, smooth=35):
    """Turned about the upright axis: (radius, height) from below and outside to above and inside."""
    bm = bmesh.new()
    rings = [[bm.verts.new((r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n), z)) for k in range(n)] for r, z in line]
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    if line[-1][0] > 0.001:
        bm.faces.new(rings[-1])
    return thing(name, bm, paint, smooth)


def tube(points, radii, paint, name, sides=12, flat=1.0, closed=False):
    """Along a line; `flat` makes it narrower across."""
    p = np.asarray(points, float)
    n = len(p)
    radii = np.broadcast_to(radii, n)
    t = np.roll(p, -1, 0) - np.roll(p, 1, 0) if closed else np.gradient(p, axis=0)
    t /= np.linalg.norm(t, axis=1, keepdims=True)
    bm, rings = bmesh.new(), []
    side = np.cross(t[0], (0, 0, 1) if abs(t[0][2]) < 0.9 else (1, 0, 0))
    for i in range(n):
        side = side - t[i] * side.dot(t[i])
        side /= np.linalg.norm(side)
        up = np.cross(side, t[i])
        rings.append([bm.verts.new(p[i] + radii[i] * (side * math.cos(a) * flat + up * math.sin(a))) for a in np.arange(sides) * 2 * math.pi / sides])
    for a, b in zip(rings, rings[1:] + ([rings[0]] if closed else [])):
        for k in range(sides):
            bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
    if not closed:
        bm.faces.new(rings[0][::-1])
        bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return thing(name, bm, paint, 40)


def smooth_line(points, n):
    """Through the points, softly (Catmull and Rom, 1974)."""
    p = np.asarray(points, float)
    p = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]])
    out = []
    for u in np.linspace(0, len(p) - 3 - 1e-6, n):
        i, f = int(u), u % 1
        a, b, c, d = p[i:i + 4]
        out.append(0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f * f + (3 * b - a - 3 * c + d) * f ** 3))
    return np.array(out)


stand = [
    lathe([(0.66, 0.0), (0.66, 0.035), (0.645, 0.05), (0.60, 0.055), (0.585, 0.10), (0.57, 0.115), (0.42, 0.125)], 64, IRON, "foot"),
    lathe([(0.42, 0.120), (0.42, 0.150), (0.405, 0.165), (0.365, 0.165), (0.350, 0.150), (0.350, 0.110)], 64, BRASS, "collar"),
    lathe([(0.352, 0.128), (0.0005, 0.128)], 48, IRON, "well"),
    lathe([(0.27, 0.126), (0.27, 0.139), (0.245, 0.139), (0.245, 0.126)], 48, LIGHT, "lit ring"),
    lathe([(0.16, 0.126), (0.16, 0.19), (0.13, 0.215), (0.075, 0.225), (0.055, 0.26), (0.0005, 0.285)], 32, BRASS, "pin"),
]
for i in range(4):
    a = math.radians(45 + 90 * i)
    turned = Matrix.Rotation(a, 4, "Z")
    # From the foot out and up round the stone, its point turned in towards it and never touching.
    line = smooth_line([(0.47, 0, 0.09), (0.60, 0, 0.30), (0.655, 0, 0.62), (0.60, 0, 0.93), (0.46, 0, 1.13), (0.345, 0, 1.17)], 30)
    u = np.linspace(0, 1, 30)
    claw = tube(line, 0.036 * (1 - 0.86 * u ** 1.7), BRASS, "claw", 12, 0.62)
    knuckle = lathe([(0.0005, -0.030), (0.040, -0.030), (0.047, -0.018), (0.047, 0.018), (0.040, 0.030), (0.0005, 0.030)], 24, IRON, "knuckle")
    knuckle.matrix_world = Matrix.Translation((0.652, 0, 0.60)) @ Matrix.Rotation(math.pi / 2, 4, "X")
    shoe = tube([(0.40, 0, 0.135), (0.47, 0, 0.145), (0.555, 0, 0.115)], [0.050, 0.058, 0.040], IRON, "shoe", 12)
    for ob in (claw, knuckle, shoe):
        ob.matrix_world = turned @ ob.matrix_world
        stand.append(ob)
    for k in range(3):
        b = a + math.radians(22.5 + 22.5 * k)
        bolt = lathe([(0.016, 0.0), (0.016, 0.008), (0.011, 0.013), (0.0005, 0.013)], 6, BRASS, "bolt")
        bolt.matrix_world = Matrix.Rotation(b, 4, "Z") @ Matrix.Translation((0.622, 0, 0.052))
        stand.append(bolt)
# Cables lie on the floor as they fell and end in a flat box each.
for a, far, sway, r in ((200, 1.32, 0.16, 0.021), (212, 1.36, -0.12, 0.015), (318, 1.24, 0.20, 0.021), (82, 1.28, -0.18, 0.018)):
    turned = Matrix.Rotation(math.radians(a), 4, "Z")
    line = smooth_line([(0.55, 0, 0.085), (0.68, 0.01, 0.075), (0.80, sway * 0.5, r), (0.98, sway, r), (1.14, sway * 0.6, r), (far, 0, 0.040)], 36)
    line[:, 2] = np.maximum(line[:, 2], r)
    parts = [tube(line, r, RUBBER, "cable", 10)]
    for at, ahead in ((0.575, 0.05), (far - 0.03, 0.05)):
        parts.append(tube([(at, 0, 0.082 if at < 0.7 else 0.040), (at + ahead, 0, 0.080 if at < 0.7 else 0.040)], r + 0.009, BRASS, "sleeve", 14))
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    bmesh.ops.transform(bm, matrix=Matrix.Translation((far + 0.085, 0, 0.036)) @ Matrix.Diagonal((0.15, 0.20, 0.072, 1)), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.010, segments=2, affect="EDGES")
    parts.append(thing("box", bm, IRON, 40))
    for ob in parts:
        ob.matrix_world = turned @ ob.matrix_world
        stand.append(ob)


def join(name, obs):
    bpy.ops.object.select_all(action="DESELECT")
    for ob in obs:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.object.join()
    obs[0].name = name
    return obs[0]


join("Crystal_Holder", stand)
circle = np.linspace(0, 2 * math.pi, 72, endpoint=False)
for i, (r, thick, tilt) in enumerate(((0.545, 0.0135, (0.30, 0.12, 0)), (0.495, 0.0095, (-0.42, 0.36, 0)))):
    ring = [tube(np.stack([np.cos(circle) * r, np.sin(circle) * r, 0 * circle], 1), thick, BRASS, "ring", 10, 1.0, True)]
    for k in range(6):
        b = math.radians(60 * k)
        ring.append(tube([(math.cos(b) * r - math.sin(b) * d, math.sin(b) * r + math.cos(b) * d, 0) for d in (-0.022, 0.022)], thick + 0.005, IRON if k % 2 else LIGHT, "bead", 12))
    ob = join(f"Crystal_Ring_{i + 1}", ring)
    ob.location, ob.rotation_euler = (0, 0, HIGH - 0.10), tilt

for ob in scene.objects:
    if not ob.data.uv_layers:
        ob.data.uv_layers.new(name="UVMap")
    ob.data.calc_loop_triangles()
    print("PART", ob.name, len(ob.data.loop_triangles), [round(x, 3) for x in ob.dimensions])
print("TRIANGLES", sum(len(o.data.loop_triangles) for o in scene.objects))
bpy.ops.export_scene.gltf(filepath=str(OUT / "crystal.glb"), export_format="GLB", export_yup=True, export_apply=True, export_normals=True)
slim(str(OUT / "crystal.glb"))
if "look" not in ARGS:
    sys.exit()

# ---- pictures: only to judge the shape by; the game draws the stone by a shader of its own ----
m = STONE.node_tree
m.nodes.clear()
new = lambda kind, **k: [n := m.nodes.new(kind), [setattr(n, a, b) for a, b in k.items()]][0]
out, glass, inside, noise, ramp = new("ShaderNodeOutputMaterial"), new("ShaderNodeBsdfGlass"), new("ShaderNodeVolumePrincipled"), new("ShaderNodeTexNoise"), new("ShaderNodeValToRGB")
glass.inputs["Color"].default_value, glass.inputs["Roughness"].default_value, glass.inputs["IOR"].default_value = (0.86, 0.95, 1, 1), 0.02, 1.54
noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value, noise.inputs["Distortion"].default_value = 5.0, 5.0, 1.6
ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.46, (0, 0, 0, 1)
ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.72, (1, 1, 1, 1)
inside.inputs["Color"].default_value, inside.inputs["Density"].default_value = (0.25, 0.62, 0.9, 1), 1.6
inside.inputs["Emission Color"].default_value = (0.10, 0.50, 0.95, 1)
where = new("ShaderNodeTexCoord")
m.links.new(where.outputs["Object"], noise.inputs["Vector"])
m.links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
strong = new("ShaderNodeMath", operation="MULTIPLY")
strong.inputs[1].default_value = 9.0
m.links.new(ramp.outputs["Color"], strong.inputs[0])
m.links.new(strong.outputs[0], inside.inputs["Emission Strength"])
m.links.new(glass.outputs[0], out.inputs["Surface"])
m.links.new(inside.outputs[0], out.inputs["Volume"])
LIGHT.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 5.0
floor = bmesh.new()
bmesh.ops.create_grid(floor, x_segments=1, y_segments=1, size=9)
thing("floor", floor, paint("Floor", (0.10, 0.105, 0.11), 0.45))
for at, turn in (((-5, 0, 2), (0, 90, 0)), ((0, 6, 2), (90, 0, 0))):
    wall = bmesh.new()
    bmesh.ops.create_grid(wall, x_segments=1, y_segments=1, size=9)
    thing("wall", wall, paint("Wall", (0.22, 0.22, 0.21), 0.85)).matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn[0]), 4, "X") @ Matrix.Rotation(math.radians(turn[1]), 4, "Y")
for at, strong, wide in (((1.5, -2, 2.68), 60, 2.2), ((-2, 2.5, 2.68), 40, 1.6)):
    lamp = bpy.data.lights.new("lamp", "AREA")
    lamp.energy, lamp.size, lamp.color = strong, wide, (0.9, 0.96, 1)
    ob = bpy.data.objects.new("lamp", lamp)
    ob.location = at
    scene.collection.objects.link(ob)
scene.world = bpy.data.worlds.new("w")
scene.render.engine = "CYCLES"
scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", 72, True
scene.cycles.max_bounces, scene.cycles.transmission_bounces = 12, 10
scene.render.threads_mode, scene.render.threads = "FIXED", 4
scene.render.resolution_x, scene.render.resolution_y = 620, 760
scene.view_settings.view_transform = "AgX"
eye = bpy.data.cameras.new("eye")
eye.lens = 34
eye = bpy.data.objects.new("eye", eye)
scene.collection.objects.link(eye)
scene.camera = eye
for name, at, to in (("front", (2.55, -0.9, 1.65), (0, 0, 1.12)), ("side", (-1.2, -2.5, 1.65), (0, 0, 1.12)), ("above", (0.9, 1.5, 2.35), (0, 0, 1.05))):
    eye.location = at
    eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(OUT / f"{name}.png")
    bpy.ops.render.render(write_still=True)
