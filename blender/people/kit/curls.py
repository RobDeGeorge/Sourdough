"""Loose curls for a head of the character page: locks as curled ribbons of many painted hairs (strands.png), thin to the tips,
and at the edge single hairs, so that nothing ends in a line. Mostly as reference/face 01 and 02.
blender ... --python curls.py -- <out> <who> [look]"""
import bpy, sys, json, pathlib, math; import numpy as np
H = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(H / "lib")); sys.dont_write_bytecode = True
import body, head, hairs; from head import mix, smooth, EYES_AT; from hairs import unit, HAIR, tangent
a = sys.argv[sys.argv.index("--") + 1:]; OUT = pathlib.Path(a[0]); OUT.mkdir(exist_ok=True, parents=True); WHO = a[1]; LOOK = len(a) > 2
COLS = 8; LOCKS, FEW, SOLID = (0, 1, 2, 3, 4), (5, 6), 7; W, HIGH = 128, 1024; MEAN = .62
def strands():
    """Eight locks side by side, root at the bottom: how bright each hair is, and where there is any."""
    r = np.random.default_rng(5); im = np.zeros((HIGH, W * COLS, 4), np.float32); im[..., :3] = MEAN; t = (np.arange(HIGH) + .5) / HIGH; X = np.arange(W) + .5
    for c in LOCKS + FEW:
        few = c in FEW; n = 7 if few else 46; col = np.full((HIGH, W), MEAN); al = np.zeros((HIGH, W))
        for i in range(n):
            off = r.uniform(-1, 1); off = off if few else np.sign(off) * abs(off) ** .8; end = r.uniform(.55, .97) if few else r.uniform(.70, .985) * (1 - .10 * abs(off)); start = 0 if few or r.random() < .85 else r.uniform(0, .3)
            wide = mix(.55, 1.0, np.minimum(t / .22, 1)) * mix(1., .50, smooth(.45, 1., t)); x = W / 2 + off * W * .40 * wide + W * .035 * np.sin(t * r.uniform(5, 11) + r.uniform(0, 6.3)) + W * .02 * np.sin(t * r.uniform(17, 30) + r.uniform(0, 6.3))
            thick = (1.5 if few else r.uniform(1.6, 3.4)) * smooth(end, end - .30, t) ** .7 * smooth(start - .001, start + .05, t); b = np.clip(r.normal(MEAN, .15), .28, .98) * (1 - .25 * off * off)
            on = np.clip(thick[:, None] / 2 + .5 - np.abs(X[None] - x[:, None]), 0, 1) * np.minimum(thick, 1)[:, None]; shine = 1 - .22 * np.clip(np.abs(X[None] - x[:, None]) / np.maximum(thick[:, None] / 2, .5), 0, 1) ** 2
            col = col * (1 - on) + b * shine * on; al = al + on * (1 - al)
        im[:, c * W:(c + 1) * W, :3] = col[..., None]; im[:, c * W:(c + 1) * W, 3] = al
    im[:, SOLID * W:, 3] = 1; return im
im = strands(); pic = bpy.data.images.new("strands", W * COLS, HIGH, alpha=True, is_data=True); pic.alpha_mode = "CHANNEL_PACKED"; pic.pixels.foreach_set(im.ravel()); pic.filepath_raw = str(OUT / "strands.png"); pic.file_format = "PNG"; pic.save()
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
b = body.Base(H / "data"); who = json.load(open(H / "people" / f"{WHO}.json")); who["wears"] = []; P, S = body.person(b, who); h = head.Head(b, who, P, S); skin = h.skin(); s = hairs.Scalp(h, skin); r = s.r
whorl = np.array((.012, s.back + .040, s.high))
def ribbon(P, O, wide, tint, cols, soft):
    n, m = P.shape[:2]; along = np.gradient(P, axis=1); side = unit(np.cross(along, O)); w = np.broadcast_to(wide, (n, m))[..., None] / 2; V = np.stack([P - side * w, P + side * w], 2).reshape(-1, 3); N = np.repeat(unit(soft)[:, :, None], 2, 2).reshape(-1, 3)
    k = np.linspace(.004, .996, m); u0 = (r.choice(cols, n) + .02) / COLS; u1 = u0 + .96 / COLS; flip = r.random(n) < .5; u0, u1 = np.where(flip, u1, u0), np.where(flip, u0, u1); uv = np.stack([np.stack([np.broadcast_to(u[:, None], (n, m)), np.broadcast_to(k, (n, m))], -1) for u in (u0, u1)], 2).reshape(-1, 2)
    i = (np.arange(n)[:, None] * m + np.arange(m - 1)).ravel() * 2; return V, np.stack([i, i + 1, i + 3, i + 2], 1), np.repeat(tint[:, :, None], 2, 2).reshape(-1, 3), N, uv
def locks(n, L, layer, rad, wave, wide, cols, m=17, edge=0., where=s.grows, bright=1., stand=.75):
    p, nn = s.roots(n, where, edge); L = L(p) * r.uniform(.72, 1.12, n); lay = r.uniform(*layer, n) * mix(.55, 1., smooth(EYES_AT - .02, EYES_AT + .07, p[:, 2])); jit = r.normal(0, .22, (n, 3))
    def way(x, o, k): return unit(tangent(p - whorl, nn)) * mix(.55, .9, k) + o * stand * (1 - k) ** 1.5 + np.array((0, 0, -1.)) * (.25 + .9 * k) + jit
    C, O = s.grow(p, nn, way, L, lambda k: lay * min(1, k * 2.6), m, .62, over=.0022)
    along = unit(np.gradient(C, axis=1)); u = unit(np.cross(along, O)); v = unit(np.cross(u, along)); k = np.linspace(0, 1, m)[None]; ph = r.uniform(0, 6.3, (n, 1)) + r.choice((-1., 1.), (n, 1)) * 2 * np.pi * (L[:, None] * k) / (wave * r.uniform(.8, 1.3, (n, 1))); R = rad * r.uniform(.6, 1.25, (n, 1)) * smooth(0, .30, k) * mix(1.1, .8, k)
    ring = u * np.cos(ph)[..., None] + v * np.sin(ph)[..., None]; Q = C + ring * R[..., None]; q, qn = s.near(Q.reshape(-1, 3)); d = ((Q.reshape(-1, 3) - q) * qn).sum(1); Q = (Q.reshape(-1, 3) + qn * np.maximum(.0016 - d, 0)[:, None]).reshape(Q.shape)
    outer = unit(Q - s.mid); deep = np.clip(lay / layer[1], 0, 1)[:, None]; t = mix(.34, 1.18, smooth(0, .55, k)) * mix(.72, 1.06, deep) * (1 + .16 * (ring * O).sum(-1)) * r.uniform(.80, 1.22, (n, 1)) * bright
    return ribbon(Q, unit(ring + O * .35), wide * np.interp(k, (0, .15, .7, 1), (.55, 1, .95, .7)) * r.uniform(.75, 1.25, (n, 1)), HAIR[None, None] * (t / MEAN)[..., None], cols, ring * .55 + O * .5 + outer * .5)
top = lambda p: smooth(EYES_AT + .01, EYES_AT + .08, p[:, 2])
line = lambda p: np.where(s.grows(p) < .92, 1., 0.) * (s.grows(p) > .03)   # the edge of all that grows
bits = [locks(420, lambda p: mix(.030, .055, top(p)), (.003, .010), .0040, .026, .0105, LOCKS, 13),
        locks(720, lambda p: mix(.036, .078, top(p)), (.010, .027), .0062, .030, .0100, LOCKS, 17),
        locks(420, lambda p: mix(.014, .034, top(p)), (.002, .006), .0022, .028, .0085, FEW, 9, where=line, stand=.35),
        locks(130, lambda p: mix(.040, .080, top(p)), (.018, .034), .0070, .028, .0080, FEW, 15)]
# what is under them: dark, and only where there is so much hair that its edge is never seen
inner = lambda p: smooth(.55, 1., s.grows(p, -.006)); v, f, c, n = hairs.under(s, inner, lambda q: .0012 + .0065 * top(q), .30); bits.insert(0, (v, f, c / MEAN, n, np.tile(((SOLID + .5) / COLS, .5), (len(v), 1))))
V, F, C, N, U, k = [], [], [], [], [], 0
for v, f, c, n, u in bits: V.append(v); F += (np.asarray(f) + k).tolist(); C.append(c); N.append(n); U.append(u); k += len(v)
V, C, N, U = map(np.concatenate, (V, C, N, U)); me = bpy.data.meshes.new("Hair_Loose"); me.from_pydata(V.tolist(), [], F); me.shade_smooth(); q = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT"); q.data.foreach_set("color", np.c_[np.clip(C, 0, 1), np.ones(len(C))].astype(np.float32).ravel()); me.color_attributes.active_color_index = 0
ix = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", ix); uv = me.uv_layers.new(name="UV"); uv.data.foreach_set("uv", U[ix].astype(np.float32).ravel()); me.normals_split_custom_set_from_vertices(N.tolist())
mat = bpy.data.materials.new("PaintHair"); mat.use_nodes = True; mat.use_backface_culling = False; nt = mat.node_tree; bs = nt.nodes["Principled BSDF"]; bs.inputs["Roughness"].default_value = .55; vc = nt.nodes.new("ShaderNodeVertexColor"); vc.layer_name = "Color"; nt.links.new(vc.outputs[0], bs.inputs["Base Color"]); me.materials.append(mat)
o = bpy.data.objects.new("Hair_Loose", me); bpy.context.scene.collection.objects.link(o); print("CURLS", WHO, len(V), "points", len(F) * 2, "triangles", flush=True)
bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.ops.export_scene.gltf(filepath=str(OUT / f"{WHO}-loose.glb"), export_yup=True, use_selection=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_animations=False); print("FILE", (OUT / f"{WHO}-loose.glb").stat().st_size >> 10, "KB")
if LOOK:
    ti = nt.nodes.new("ShaderNodeTexImage"); ti.image = pic; mu = nt.nodes.new("ShaderNodeMix"); mu.data_type = "RGBA"; mu.blend_type = "MULTIPLY"; mu.inputs[0].default_value = 1; nt.links.new(vc.outputs[0], mu.inputs[6]); nt.links.new(ti.outputs[0], mu.inputs[7]); nt.links.new(mu.outputs[2], bs.inputs["Base Color"]); nt.links.new(ti.outputs[1], bs.inputs["Alpha"])
    so = bpy.data.objects.new("skin", skin); sc = bpy.context.scene; sc.collection.objects.link(so) if skin.name not in [x.data.name for x in sc.objects if x.data] else None
    sm = bpy.data.materials.new("s"); sm.use_nodes = True; sm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.36, .21, .14, 1); skin.materials.clear(); skin.materials.append(sm)
    sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"; sc.cycles.samples = 40; sc.cycles.use_denoising = False; sc.render.resolution_x, sc.render.resolution_y = 560, 640; sc.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (.30, .34, .38, 1)
    for at, e, z in (((1.2, 1.7, 2.8), 45, .5), ((-1.6, 1.5, 2.2), 14, .6)): l = bpy.data.lights.new("l", "AREA"); l.energy = e; l.size = z; lo = bpy.data.objects.new("l", l); lo.location = at; sc.collection.objects.link(lo); lo.rotation_euler = (__import__("mathutils").Vector((0, 0, EYES_AT)) - lo.location).to_track_quat("-Z", "Y").to_euler()
    cam = bpy.data.cameras.new("c"); cam.lens = 85; co = bpy.data.objects.new("c", cam); sc.collection.objects.link(co); sc.camera = co
    for name, turn in (("front", 0), ("three", .5), ("side", 1.5)):
        co.location = (math.sin(turn) * 1.05, math.cos(turn) * 1.05, EYES_AT + .03); co.rotation_euler = (__import__("mathutils").Vector((0, 0, EYES_AT + .015)) - co.location).to_track_quat("-Z", "Y").to_euler(); sc.render.filepath = str(OUT / f"{WHO}-{name}.png"); bpy.ops.render.render(write_still=True)
