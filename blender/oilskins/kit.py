"""What the boots, the coat and the sou'wester share: a fine sculpted shape is thinned, unwrapped, and what was lost is baked
into textures; then the .glb files and pictures by day. Runs on the processor alone.

    python blender/oilskins/boots.py [quick]        # Blender as a Python module, or: blender -b -P blender/oilskins/boots.py -- quick
"""
import math, os, pathlib, sys, time
import bpy
import bmesh
import numpy as np
from mathutils import Vector

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lib"))
OUT = pathlib.Path(os.environ.get("OUT", HERE.parents[1] / "assets_src/models/oilskins"))
QUICK = "quick" in sys.argv
LOOK = pathlib.Path(os.environ.get("LOOK", OUT / "pictures"))
T0 = time.time()


def say(*a): print("[%5.1f s]" % (time.time() - T0), *a, flush=True)


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine, s.cycles.device = "CYCLES", "CPU"
    s.render.threads_mode = "AUTO"
    return s


def put(name, mesh):
    o = bpy.data.objects.new(name, mesh); bpy.context.scene.collection.objects.link(o); return o


def nodes(mat): mat.use_nodes = True; return mat.node_tree.nodes, mat.node_tree.links


def fine(name, grain=.0009, high=.00012, cloth=None):
    """The skin of the fine shape: colour and roughness (alpha) from its points, and a grain too small to sculpt.
    `cloth`: threads per metre along the UVs called Weave."""
    m = bpy.data.materials.new(name); n, l = nodes(m); b = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    c = n.new("ShaderNodeVertexColor"); c.layer_name = "Color"; at = n.new("ShaderNodeNewGeometry")
    t = n.new("ShaderNodeTexNoise"); t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = 1 / grain / 4, 5
    l.new(at.outputs["Position"], t.inputs["Vector"])
    bump = n.new("ShaderNodeBump"); bump.inputs["Distance"].default_value = high * 4; bump.inputs["Strength"].default_value = 1
    l.new(t.outputs[0], bump.inputs["Height"]); l.new(bump.outputs[0], b.inputs["Normal"])
    l.new(c.outputs["Color"], b.inputs["Base Color"]); l.new(c.outputs["Alpha"], b.inputs["Roughness"])
    m["nodes"] = [b.name, c.name]
    return m


def knitted(name, high=.0011, fuzz=.00025):
    """Wool: every stitch a V. The attribute Knit says which column and row a point is in; `Knit.z` how much it shows."""
    m = fine(name, .0012, fuzz); n, l = m.node_tree.nodes, m.node_tree.links; a = n.new("ShaderNodeAttribute"); a.attribute_name = "Knit"; sep = n.new("ShaderNodeSeparateXYZ"); l.new(a.outputs["Vector"], sep.inputs[0])
    def f(op, x, y=0.):
        q = n.new("ShaderNodeMath"); q.operation = op
        for i, v in enumerate((x, y)):
            if isinstance(v, (int, float)): q.inputs[i].default_value = v
            else: l.new(v, q.inputs[i])
        return q.outputs[0]
    side = f("ABSOLUTE", f("SUBTRACT", f("FRACT", sep.outputs[0]), .5)); row = f("FRACT", f("SUBTRACT", sep.outputs[1], f("MULTIPLY", side, 1.5)))
    leg = f("SINE", f("MULTIPLY", side, 2 * math.pi)); yarn = f("SINE", f("MULTIPLY", row, math.pi)); up = f("MULTIPLY", f("MULTIPLY", f("POWER", f("MAXIMUM", leg, 0.), .6), f("POWER", yarn, .6)), sep.outputs[2])
    old = next(x for x in n if x.type == "BUMP"); b = n.new("ShaderNodeBump"); b.inputs["Distance"].default_value = high; l.new(up, b.inputs["Height"]); l.new(b.outputs[0], old.inputs["Normal"])
    c = n.new("ShaderNodeMix"); c.data_type = "RGBA"; c.blend_type = "MULTIPLY"; c.inputs[0].default_value = 1; vc = n[m["nodes"][1]]; shade = f("ADD", .62, f("MULTIPLY", up, .50)); col = n.new("ShaderNodeCombineColor"); [l.new(shade, col.inputs[i]) for i in range(3)]
    ins = [i for i in c.inputs if i.type == "RGBA"]; out = next(o for o in c.outputs if o.type == "RGBA"); l.new(vc.outputs["Color"], ins[0]); l.new(col.outputs[0], ins[1]); l.new(out, n[m["nodes"][0]].inputs["Base Color"]); m["mixed"] = c.name; return m


def stitches(me, uvw):
    q = me.attributes.new("Knit", "FLOAT_VECTOR", "POINT"); q.data.foreach_set("vector", uvw.astype(np.float32).ravel())


def paint(me, rgb, rough):
    """Colour (n, 3) and roughness (n,) on the points."""
    c = np.c_[np.clip(rgb, 0, 1), np.clip(rough, .05, 1)].astype(np.float32)
    for old in list(me.color_attributes): me.color_attributes.remove(old)
    q = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT"); q.data.foreach_set("color", c.ravel())
    me.color_attributes.active_color_index = 0


def points(me):
    n = len(me.vertices); a, b = np.empty(n * 3), np.empty(n * 3)
    me.vertices.foreach_get("co", a); me.vertices.foreach_get("normal", b); return a.reshape(-1, 3), b.reshape(-1, 3)


def triangles(me): return sum(len(p.vertices) - 2 for p in me.polygons)


def thin(o, name, faces):
    """A copy with about that many triangles."""
    c = put(name, o.data.copy()); bpy.context.view_layer.objects.active = c
    m = c.modifiers.new("d", "DECIMATE"); m.ratio = min(1, faces / triangles(c.data)); m.use_collapse_triangulate = True
    me = bpy.data.meshes.new_from_object(c.evaluated_get(bpy.context.evaluated_depsgraph_get())); c.modifiers.clear(); c.data = me; me.name = name
    me.validate(); me.shade_smooth()
    for q in list(me.color_attributes): me.color_attributes.remove(q)
    return c


def only(*objs):
    for o in bpy.context.scene.objects: o.select_set(False)
    for o in objs: o.select_set(True)
    bpy.context.view_layer.objects.active = objs[-1]


def unwrap(o, angle=62, gap=.004):
    only(o); bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(angle), island_margin=gap, rotate_method="AXIS_ALIGNED", scale_to_bounds=False)
    bpy.ops.object.mode_set(mode="OBJECT")


def unwrap_twice(o, outer, inner, share=.4, angle=62, gap=.004):
    """As unwrap, but the inside (`inner` faces after the first `outer`) gets less of the picture: hardly anybody sees it."""
    me = o.data; kind = np.zeros(len(me.polygons), bool); kind[outer:outer + inner] = True; only(o)
    for who in (~kind, kind):
        bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_mode(type="FACE"); bpy.ops.mesh.select_all(action="DESELECT"); bpy.ops.object.mode_set(mode="OBJECT"); me.polygons.foreach_set("select", who); me.update()
        bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.uv.smart_project(angle_limit=math.radians(angle), island_margin=gap, rotate_method="AXIS_ALIGNED", scale_to_bounds=False); bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(me.loops) * 2, np.float32); me.uv_layers.active.data.foreach_get("uv", uv); uv = uv.reshape(-1, 2); tot = np.empty(len(me.polygons), int); me.polygons.foreach_get("loop_total", tot); inside = np.repeat(kind, tot); uv[inside] = uv[inside] * share + (2, 0); me.uv_layers.active.data.foreach_set("uv", uv.ravel())
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.uv.select_all(action="SELECT"); bpy.ops.uv.pack_islands(rotate=False, scale=True, margin=gap); bpy.ops.object.mode_set(mode="OBJECT")


def unwrap_known(o, faces, flat, chart, share=1., gap=.004):
    """Cloth that lay flat once needs no guessing. The first `faces` are the outside, as many the inside again. `flat`: metres, for every corner
    of the outside; `chart`: which piece each face belongs to. Edges and threads are projected and brought to the same scale."""
    me = o.data; m = len(me.polygons); tot = np.empty(m, int); me.polygons.foreach_get("loop_total", tot); rest = np.arange(m) >= 2 * faces; only(o)
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_mode(type="FACE"); bpy.ops.mesh.select_all(action="DESELECT"); bpy.ops.object.mode_set(mode="OBJECT"); me.polygons.foreach_set("select", rest); me.update(); bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=gap, rotate_method="AXIS_ALIGNED", scale_to_bounds=False); bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(me.loops) * 2, np.float32); lay = me.uv_layers.active.data; lay.foreach_get("uv", uv); uv = uv.reshape(-1, 2); tail = 6 * faces; area = np.empty(m); me.polygons.foreach_get("area", area); start = np.r_[0, np.cumsum(tot)[:-1]]
    on = sum(abs(np.cross(np.append(uv[start[i] + 1] - uv[start[i]], 0), np.append(uv[start[i] + 2] - uv[start[i]], 0))[2]) / 2 * (tot[i] - 2) for i in np.nonzero(rest)[0]); uv[tail:] = uv[tail:] * math.sqrt(area[rest].sum() / max(on, 1e-9)) * .8 + (0, 9)
    big = np.ptp(flat.reshape(-1, 2), axis=0).max() * 1.5; put_ = flat + np.c_[chart * big, chart * 0.][:, None, :]; uv[:3 * faces] = put_.reshape(-1, 2); uv[3 * faces:tail] = (put_[:, ::-1] * (-1, 1)).reshape(-1, 2) * share - (0, 9); lay.foreach_set("uv", uv.ravel().astype(np.float32))
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.uv.select_all(action="SELECT"); bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin=gap); bpy.ops.object.mode_set(mode="OBJECT")


def image(name, size, data): 
    i = bpy.data.images.new(name, size, size, float_buffer=False); i.colorspace_settings.name = "Non-Color" if data else "sRGB"; return i


def dress(o, fines, size, tag, normal=True, out=.0025, reach=.008, two=False, tint=1., tilt=.60):
    """Bakes the fine shapes onto `o` and gives it a plain glTF material: colour, normal, and shade/roughness."""
    s = bpy.context.scene; mat = bpy.data.materials.new(tag); n, l = nodes(mat); b = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    o.data.materials.clear(); o.data.materials.append(mat); hold = n.new("ShaderNodeTexImage"); n.active = hold
    mats = {m.name: m for f in fines for m in f.data.materials if m}
    k = s.render.bake; k.use_selected_to_active, k.cage_extrusion, k.max_ray_distance, k.margin, k.use_clear = True, out, reach, 6, True
    got = {}

    def go(what, name, data, samples, **more):
        i = image(f"{tag}_{name}", size, data); hold.image = i; n.active = hold; s.cycles.samples = samples; only(*fines, o)
        bpy.ops.object.bake(type=what, **more); a = np.empty(size * size * 4, np.float32); i.pixels.foreach_get(a); got[name] = i; return a.reshape(-1, 4)
    # Colour and roughness as light given off: exactly what is painted, with no light of ours in it.
    for m in mats.values():
        mn, ml = m.node_tree.nodes, m.node_tree.links; e = mn.new("ShaderNodeEmission"); e.name = "bake"; outp = next(x for x in mn if x.type == "OUTPUT_MATERIAL")
        ml.new(next(o for o in mn[m["mixed"]].outputs if o.type == "RGBA") if "mixed" in m else mn[m["nodes"][1]].outputs["Color"], e.inputs[0]); ml.new(e.outputs[0], outp.inputs[0])
    go("EMIT", "color", False, 4)
    for m in mats.values(): m.node_tree.links.new(m.node_tree.nodes[m["nodes"][1]].outputs["Alpha"], m.node_tree.nodes["bake"].inputs[0])
    rough = go("EMIT", "rough", True, 4)[:, 0]
    for m in mats.values():
        mn, ml = m.node_tree.nodes, m.node_tree.links; ml.new(mn[m["nodes"][0]].outputs[0], next(x for x in mn if x.type == "OUTPUT_MATERIAL").inputs[0]); mn.remove(mn["bake"])
    if normal: go("NORMAL", "normal", True, 4)
    if s.world is None: s.world = bpy.data.worlds.new("w")
    s.world.light_settings.distance = .12
    shade = go("AO", "shade", True, 8 if QUICK else 48)[:, 0]
    # where a ray met the back of the cloth, or nothing, the picture is wrong: take it from round about
    read = lambda i: (lambda a: (i.pixels.foreach_get(a), a.reshape(size, size, 4))[1])(np.empty(size * size * 4, np.float32)); col = read(got["color"]); layers = [col, rough.reshape(size, size, 1).copy(), shade.reshape(size, size, 1).copy()]; bad = col[..., :3].max(-1) < .004
    if normal: nor = read(got["normal"]); layers.append(nor); bad |= nor[..., 2] < tilt
    for _ in range(2): bad = bad | np.roll(bad, 1, 0) | np.roll(bad, 1, 1)
    bad = np.roll(bad, (-1, -1), (0, 1)); ok = ~bad; first = bad.mean()
    for _ in range(24):
        near = sum(np.roll(ok, (i, j), (0, 1)).astype(np.float32) for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))); new = ~ok & (near > 0)
        if not new.any(): break
        for a in layers: t = sum(np.roll(a * ok[..., None], (i, j), (0, 1)) for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))); a[new] = (t / np.maximum(near, 1)[..., None])[new]
        ok = ok | new
    col[..., 3] = 1; got["color"].pixels.foreach_set(col.ravel()); got["color"].update(); rough, shade = layers[1].ravel(), layers[2].ravel()
    if normal: nor[..., 3] = 1; got["normal"].pixels.foreach_set(nor.ravel()); got["normal"].update()
    say("mended", round(float(first), 3), "of the picture, the empty part with it")
    orm = image(f"{tag}_orm", size, True); a = np.zeros((size * size, 4), np.float32); a[:, 0], a[:, 1], a[:, 3] = shade, rough, 1; orm.pixels.foreach_set(a.ravel()); orm.update(); got["orm"] = orm
    hold.image = got["color"]; l.new(hold.outputs[0], b.inputs["Base Color"])
    t = n.new("ShaderNodeTexImage"); t.image = orm; sep = n.new("ShaderNodeSeparateColor"); l.new(t.outputs[0], sep.inputs[0]); l.new(sep.outputs[1], b.inputs["Roughness"]); b.inputs["Metallic"].default_value = 0
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree"); group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat"); group.nodes.new("NodeGroupInput")
    g = n.new("ShaderNodeGroup"); g.node_tree = group; l.new(sep.outputs[0], g.inputs["Occlusion"])
    if normal:
        t2 = n.new("ShaderNodeTexImage"); t2.image = got["normal"]; nm = n.new("ShaderNodeNormalMap"); l.new(t2.outputs[0], nm.inputs["Color"]); l.new(nm.outputs[0], b.inputs["Normal"])
    mat.use_backface_culling = not two
    say("baked", tag, size); return o


def export(name, *objs):
    OUT.mkdir(parents=True, exist_ok=True); only(*objs); f = OUT / f"{name}.glb"
    bpy.ops.export_scene.gltf(filepath=str(f), use_selection=True, export_yup=True, export_image_format="JPEG", export_image_quality=88, export_animations=False, export_tangents=False, export_vertex_color="NONE", export_apply=False)
    say("wrote", f.name, "%.2f MB," % (f.stat().st_size / 1e6), "%d triangles" % sum(triangles(o.data) for o in objs))


def day(wall=False, floor=True):
    s = bpy.context.scene; w = bpy.data.worlds.new("day"); w.use_nodes = True; back = next(x for x in w.node_tree.nodes if x.type == "BACKGROUND")
    back.inputs[0].default_value, back.inputs[1].default_value = (.42, .52, .70, 1), .75; s.world = w
    sun = put("sun", bpy.data.lights.new("sun", "SUN")); sun.data.energy, sun.data.angle, sun.data.color = 3.4, .02, (1, .91, .77); sun.rotation_euler = (math.radians(-46), 0, math.radians(38))
    s.view_settings.view_transform = "AgX"
    def board(name, tone):
        m = bpy.data.materials.new(name); n, l = nodes(m); b = next(x for x in n if x.type == "BSDF_PRINCIPLED"); b.inputs["Roughness"].default_value = .9; t, r = n.new("ShaderNodeTexNoise"), n.new("ShaderNodeValToRGB"); t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = 9, 8
        r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (*[x * .75 for x in tone], 1), (*[x * 1.2 for x in tone], 1); l.new(t.outputs[0], r.inputs[0]); l.new(r.outputs[0], b.inputs["Base Color"]); return m
    if floor: bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, floor if floor is not True else 0)); bpy.context.object.data.materials.append(board("floor", (.23, .20, .165)))
    if wall is not False: bpy.ops.mesh.primitive_plane_add(size=8, location=(0, wall, 0), rotation=(math.radians(-90), 0, 0)); bpy.context.object.data.materials.append(board("wall", (.36, .36, .34)))
    eye = put("eye", bpy.data.cameras.new("eye")); eye.data.clip_start = .02; s.camera = eye


def shot(name, at, to, lens=60, size=(900, 1000)):
    s = bpy.context.scene; eye = s.camera; eye.location, eye.data.lens = Vector(at), lens; eye.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    f = .6 if QUICK else 1; s.render.resolution_x, s.render.resolution_y = int(size[0] * f), int(size[1] * f); s.cycles.samples, s.cycles.use_denoising = (24 if QUICK else 96), True
    LOOK.mkdir(parents=True, exist_ok=True); s.render.image_settings.file_format = "JPEG"; s.render.image_settings.quality = 90; s.render.filepath = str(LOOK / f"{name}.jpg"); bpy.ops.render.render(write_still=True); say("picture", name)


def solid(rings, closed=False):
    bm = bmesh.new(); L = [[bm.verts.new(p) for p in r] for r in rings]; k = len(L[0])
    for a, b in zip(L, L[1:] + ([L[0]] if closed else [])):
        for i in range(k): bm.faces.new((a[i], a[(i + 1) % k], b[(i + 1) % k], b[i]))
    if not closed: bm.faces.new(L[0][::-1]); bm.faces.new(L[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces); me = bpy.data.meshes.new("bit"); bm.to_mesh(me); bm.free(); me.shade_smooth(); return me


def tube(path, radius, k=8, closed=False, flat=1., up=None):
    P = [Vector(p) for p in path]; n = len(P); rings = []
    for i, p in enumerate(P):
        d = (P[(i + 1) % n] - P[i - 1]) if closed else P[min(i + 1, n - 1)] - P[max(i - 1, 0)]; d.normalize(); u = (Vector(up) if up is not None else Vector((.31, .2, .93))).cross(d).normalized(); v = d.cross(u); r = radius[i] if hasattr(radius, "__len__") else radius; rings.append([p + u * math.cos(a * 2 * math.pi / k) * r + v * math.sin(a * 2 * math.pi / k) * r * flat for a in range(k)])
    return solid(rings, closed)


def rim_edges(me):
    n = len(me.loops); v = np.empty(n, int); me.loops.foreach_get("vertex_index", v); st, tot = np.empty(len(me.polygons), int), np.empty(len(me.polygons), int); me.polygons.foreach_get("loop_start", st); me.polygons.foreach_get("loop_total", tot); nxt = np.arange(n) + 1; nxt[st + tot - 1] = st; e = np.c_[v, v[nxt]]; key = e.min(1) * (v.max() + 1) + e.max(1); _, i, c = np.unique(key, return_index=True, return_counts=True); return e[i[c == 1]]


def two_sided(name, me, P, N, thick):
    """Outer and inner skin from one sheet, closed all round its edges."""
    n = len(P); F = [tuple(p.vertices) for p in me.polygons]; E = rim_edges(me); out = bpy.data.meshes.new(name); out.from_pydata(np.r_[P, P - N * thick].tolist(), [], F + [tuple(n + i for i in reversed(f)) for f in F] + [(b, a, a + n, b + n) for a, b in E.tolist()]); out.shade_smooth(); return out


def join_all(name, parts):
    os_ = [put("p", m) for m in parts]; only(*os_)
    if len(os_) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active; o.name = o.data.name = name; return o
