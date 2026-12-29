"""bottoms.glb: the lower half on its bones, and pictures of it bent. blender ... --python build.py -- <out> [names,...] [nopics]"""
import bpy, sys, pathlib, math, time; import numpy as np; from mathutils import Vector, Matrix
H = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(H), str(H / "lib")]; sys.dont_write_bytecode = True
A = sys.argv[sys.argv.index("--") + 1:]; OUT = pathlib.Path(A[0]).resolve(); OUT.mkdir(exist_ok=True, parents=True); bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
import bottoms, rig; want = A[1].split(",") if len(A) > 1 and A[1] != "all" else list(bottoms.ALL)
arm = bpy.data.armatures.new("Person"); ao = bpy.data.objects.new("Person", arm); sc.collection.objects.link(ao); bpy.context.view_layer.objects.active = ao; bpy.ops.object.mode_set(mode="EDIT")
for n, up, a, b in rig.BONES: e = arm.edit_bones.new(n); e.head, e.tail, e.roll = a, b, 0; e.parent = arm.edit_bones[up] if up else None
bpy.ops.object.mode_set(mode="OBJECT")
def numbers(me): P = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", P); return P.reshape(-1, 3)
def hang(me, W):
    o = bpy.data.objects.new(me.name, me); sc.collection.objects.link(o); o.parent = ao; g = [o.vertex_groups.new(name=n) for n in rig.NAMES]
    for b in range(W.shape[1]):
        for i in np.nonzero(W[:, b])[0]: g[b].add([int(i)], float(W[i, b]), "REPLACE")
    m = o.modifiers.new("bones", "ARMATURE"); m.object = ao; return o
def split(me, z, below):   # what lies under z, a mesh of its own, keeping the shading of the whole
    import bmesh; N = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", N); N = N.reshape(-1, 3); P = numbers(me); keepf = []
    mid = np.array([P[list(f.vertices)].mean(0)[2] for f in me.polygons]); gone = np.nonzero((mid < z) != below)[0]; new = me.copy(); b = bmesh.new(); b.from_mesh(new); L = b.verts.layers.int.new("was"); 
    for i, v in enumerate(b.verts): v[L] = i
    b.faces.ensure_lookup_table(); bmesh.ops.delete(b, geom=[b.faces[int(i)] for i in gone], context="FACES"); b.to_mesh(new); b.free(); was = np.empty(len(new.vertices), int); new.attributes["was"].data.foreach_get("value", was); new.normals_split_custom_set_from_vertices(N[was].tolist()); new.attributes.remove(new.attributes["was"]); return new
parts = {}
for k in want:
    t0 = time.time(); me = bottoms.ALL[k](); print("PART", me.name, sum(len(p.vertices) - 2 for p in me.polygons), "triangles, %.0f s" % (time.time() - t0), flush=True)
    if k == "work": lo, hi = split(me, bottoms.CUT, True), split(me, bottoms.CUT, False); hi.name = "Bottom_Work"; lo.name = "Bottom_Work_Cuffs"; me.name = "old"; hi.name = "Bottom_Work"; parts["work"], parts["cuffs"] = hi, lo
    else: parts[k] = me
objs = {k: hang(me, rig.weights(numbers(me), k in ("seaboots", "laced"))) for k, me in parts.items()}
bpy.ops.export_scene.gltf(filepath=str(OUT / "bottoms.glb"), export_yup=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_skins=True, export_animations=False); print("FILE", (OUT / "bottoms.glb").stat().st_size >> 10, "KB", flush=True)
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "bottoms.blend"), compress=True)
if "nopics" in A: sys.exit()
for m in bpy.data.materials:
    b = m.node_tree and next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if b and not b.inputs["Base Color"].is_linked: v = m.node_tree.nodes.new("ShaderNodeVertexColor"); v.layer_name = "Color"; m.node_tree.links.new(v.outputs[0], b.inputs["Base Color"]); b.inputs["Roughness"].default_value = {"PaintWet": .38, "PaintBoot": .5}.get(m.name, .9)
sc.render.engine = "CYCLES"; sc.cycles.samples = 24; sc.cycles.use_denoising = True; sc.view_settings.view_transform = "AgX"; sc.view_settings.exposure = .4
w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; bg = w.node_tree.nodes["Background"]; bg.inputs[0].default_value = (.40, .46, .54, 1); bg.inputs[1].default_value = .7
def lamp(at, e, size): l = bpy.data.lights.new("l", "AREA"); l.energy = e; l.size = size; lo = bpy.data.objects.new("l", l); sc.collection.objects.link(lo); lo.location = at; lo.rotation_euler = (Vector((0, 0, .5)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
lamp((-1.8, 1.8, 2.4), 75, .7); lamp((1.9, -1.6, 1.6), 25, 1.2)
fl = bpy.data.meshes.new("floor"); fl.from_pydata([(-4, -4, 0), (4, -4, 0), (4, 4, 0), (-4, 4, 0)], [], [(0, 1, 2, 3)]); fo = bpy.data.objects.new("floor", fl); sc.collection.objects.link(fo)
bx = bpy.data.meshes.new("seat"); X, Y0, Y1, Z = .24, -.30, .23, .5; bx.from_pydata([(-X, Y0, 0), (X, Y0, 0), (X, Y1, 0), (-X, Y1, 0), (-X, Y0, Z), (X, Y0, Z), (X, Y1, Z), (-X, Y1, Z)], [], [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]); so = bpy.data.objects.new("seat", bx); sc.collection.objects.link(so)
cam = bpy.data.objects.new("c", bpy.data.cameras.new("c")); cam.data.lens = 62; sc.collection.objects.link(cam); sc.camera = cam; sc.render.resolution_x, sc.render.resolution_y = 520, 600
rest = {k: numbers(o.data) for k, o in objs.items()}; W = {k: rig.weights(rest[k], k in ("seaboots", "laced")) for k in objs}
for o in objs.values(): o.modifiers.clear(); o.parent = None
SETS = {"laced": ["work", "cuffs", "laced"], "sea": ["work", "seaboots"], "oil": ["oilskin", "seaboots"]}
SHOTS = [("stand", 20), ("stand", 165), ("sit", 40), ("sit", 90), ("walk", 70), ("run", 65), ("walk", 200)]
for si, (sn, who) in enumerate(SETS.items()):
    if any(k not in objs for k in who): continue
    for i, (pn, turn) in enumerate(SHOTS):
        M = rig.pose(**rig.POSES[pn]); low = min(rig.bent(rest[k], W[k], M)[:, 2].min() for k in who)
        for k, o in objs.items():
            o.hide_render = k not in who
            if k in who: q = rig.bent(rest[k], W[k], M); q[:, 2] -= low; o.data.vertices.foreach_set("co", q.ravel()); o.data.update()
        so.hide_render = pn != "sit"
        if pn == "sit": q = rig.bent(rest[who[0]], W[who[0]], M); q[:, 2] -= low; seat = q[(q[:, 1] < .10) & (np.abs(q[:, 0]) < .2), 2].min() + .012; so.scale.z = seat / Z
        r = math.radians(turn); tall = .62 if pn == "sit" else .98; at = Vector((math.sin(r) * 2.6, math.cos(r) * 2.6 + (.2 if pn == "sit" else 0), .5 * tall + .55)); cam.location = at; cam.rotation_euler = (Vector((0, .2 if pn == "sit" else 0, .5 * tall)) - at).to_track_quat("-Z", "Y").to_euler(); sc.render.filepath = str(OUT / f"{sn}-{i}-{pn}.png"); bpy.ops.render.render(write_still=True)
COL = {}
def recolour(k, to, worn, base):
    me = objs[k].data; n = len(me.vertices); q = me.color_attributes[0]; c = np.empty(n * 4, np.float32); q.data.foreach_get("color", c); c = c.reshape(-1, 4); c = COL.setdefault(k, c.copy()).copy(); at = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", at); u = np.empty(len(me.loops) * 2, np.float32); me.uv_layers[0].data.foreach_get("uv", u); uv = np.zeros((n, 2)); uv[at] = u.reshape(-1, 2); c[:, :3] = bottoms.dyed(c[:, :3], uv, base, np.array(to), worn); q.data.foreach_set("color", c.ravel()); me.update()
if all(k in objs for k in ("work", "laced", "oilskin", "seaboots")):
    M = rig.pose()
    for i, (legs, feet, a, b_, worn) in enumerate([("work", "laced", (.16, .115, .07), (.02, .017, .015), .1), ("work", "laced", (.045, .065, .035), (.16, .085, .035), .95), ("work", "seaboots", (.13, .028, .024), (.05, .085, .045), .5), ("oilskin", "seaboots", (.035, .06, .05), (.30, .20, .03), .15), ("oilskin", "laced", (.40, .06, .025), (.105, .046, .019), .8)]):
        for k, o in objs.items(): o.hide_render = k not in (legs, feet) and not (k == "cuffs" and legs == "work" and feet == "laced")
        base = {"work": bottoms.WORK, "cuffs": bottoms.WORK, "oilskin": bottoms.OIL, "laced": bottoms.LEATHER, "seaboots": bottoms.RUBBER}
        for k in objs: q = rest[k]; objs[k].data.vertices.foreach_set("co", q.ravel()); recolour(k, a if k in ("work", "cuffs", "oilskin") else b_, worn, base[k])
        so.hide_render = True; r = math.radians(28); at = Vector((math.sin(r) * 2.6, math.cos(r) * 2.6, 1.04)); cam.location = at; cam.rotation_euler = (Vector((0, 0, .49)) - at).to_track_quat("-Z", "Y").to_euler(); sc.render.filepath = str(OUT / f"dye-{i}.png"); bpy.ops.render.render(write_still=True)
print("DONE", flush=True)
