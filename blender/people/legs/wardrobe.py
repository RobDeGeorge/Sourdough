"""wardrobe.glb: everything one can wear from the neck down, standing, on the bones of "Person", each point knowing how much
dye it takes (UV x), how it wears (UV y, a quarter of all-worn over new) and how rough it is (alpha of its colour).
blender ... --python wardrobe.py -- <out>"""
import bpy, sys, pathlib, time; import numpy as np
H = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(H), str(H / "lib")]; sys.dont_write_bytecode = True
OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1]).resolve(); OUT.mkdir(exist_ok=True, parents=True); bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
import bottoms, rig, upper, tops, sculpt; from dress import g; from land import smooth
names = rig.NAMES + [n for n in upper.NAMES if n != "hips"]; at_ = {n: i for i, n in enumerate(names)}
arm = bpy.data.armatures.new("Person"); ao = bpy.data.objects.new("Person", arm); sc.collection.objects.link(ao); bpy.context.view_layer.objects.active = ao; bpy.ops.object.mode_set(mode="EDIT")
for n, up, a, b in rig.BONES + upper.BONES: e = arm.edit_bones.new(n); e.head, e.tail, e.roll = a, b, 0; e.parent = arm.edit_bones[up] if up else None
bpy.ops.object.mode_set(mode="OBJECT")
def numbers(me): P = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", P); return P.reshape(-1, 3)
def hang(me, W, own):
    o = bpy.data.objects.new(me.name, me); sc.collection.objects.link(o); o.parent = ao; gs = {n: o.vertex_groups.new(name=n) for n in names}
    for b, n in enumerate(own):
        for i in np.nonzero(W[:, b])[0]: gs[n].add([int(i)], float(W[i, b]), "REPLACE")
    m = o.modifiers.new("bones", "ARMATURE"); m.object = ao; print("PART", me.name, len(me.vertices), "points", sum(len(p.vertices) - 2 for p in me.polygons), "triangles", flush=True)
# the tops were painted in one colour each: painted once more in twice that colour, they tell where it is
FACES = {"Top_Gansey": 17000, "Top_Oilskin": 13000, "Top_Shirt": 13000, "Top_Waistcoat": 8000}; ROUGH = {"Top_Oilskin": .42}; plain = sculpt.Clay.mesh; DYES = ("WOOL", "LINEN", "TWEED", "OILC")
def mesh(s, name, field, color, material="Paint", faces=None):
    if not name.startswith("Top_"): return plain(s, name, field, color, material, faces)
    keep = {}
    def first(p, n): keep["at"] = p, n; return color(p, n)
    me = plain(s, name, field, first, material, FACES[name]); p, n = keep["at"]; c1 = np.array(color(p, n)); was = {k: getattr(tops, k) for k in DYES}
    [setattr(tops, k, v * 2) for k, v in was.items()]; c2 = np.array(color(p, n)); [setattr(tops, k, v) for k, v in was.items()]
    share = np.clip((c2.sum(1) - c1.sum(1)) / np.maximum(c1.sum(1), 1e-6), 0, 1); worn = 1 + share * (.75 * smooth(-.1, .8, g(p, .055, 31))[:, 0] + .35 * smooth(-.3, .8, g(p, .012, 32))[:, 0]) * (1 if name != "Top_Oilskin" else -.45)
    q = me.color_attributes[0]; c = np.empty(len(p) * 4, np.float32); q.data.foreach_get("color", c); c = c.reshape(-1, 4); own = ROUGH.get(name, .90); c[:, 3] = own + (.85 - own) * smooth(.75, .35, share); q.data.foreach_set("color", c.ravel())
    ix = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", ix); uv = me.uv_layers.new(name="Dye"); uv.data.foreach_set("uv", np.c_[share, worn / 4][ix].astype(np.float32).ravel()); print("DYE", name, "takes %.2f" % share.mean(), flush=True); return me
sculpt.Clay.mesh = mesh
for k in ("gansey", "oilskin", "shirt"):
    t = time.time(); got = upper.make(k)
    for me in got: me.validate(); hang(me, upper.weights(numbers(me)), upper.NAMES)
    print("TIME", k, round(time.time() - t), flush=True)
def glove(k):
    def W(P): w = np.zeros((len(P), len(upper.NAMES))); far = smooth(-.012, .012, (P - upper.WRI[k]) @ upper.FORE[k]); w[:, upper.AT["hand_" + upper.S[k]]] = far; w[:, upper.AT["fore_" + upper.S[k]]] = 1 - far; return w
    return W
for kind in ("grip", "rest"):
    for k, me in zip((-1, 1), upper.gloves(kind)): hang(me, glove(k)(numbers(me)), upper.NAMES)
def split(me, z, below):
    import bmesh; N = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", N); N = N.reshape(-1, 3); P = numbers(me)
    mid = np.array([P[list(f.vertices)].mean(0)[2] for f in me.polygons]); gone = np.nonzero((mid < z) != below)[0]; new = me.copy(); b = bmesh.new(); b.from_mesh(new); L = b.verts.layers.int.new("was")
    for i, v in enumerate(b.verts): v[L] = i
    b.faces.ensure_lookup_table(); bmesh.ops.delete(b, geom=[b.faces[int(i)] for i in gone], context="FACES"); b.to_mesh(new); b.free(); was = np.empty(len(new.vertices), int); new.attributes["was"].data.foreach_get("value", was); new.normals_split_custom_set_from_vertices(N[was].tolist()); new.attributes.remove(new.attributes["was"]); return new
for k, f in bottoms.ALL.items():
    me = f(); ms = [me]
    if k == "work": hi, lo = split(me, bottoms.CUT, False), split(me, bottoms.CUT, True); me.name = "old"; hi.name, lo.name = "Bottom_Work", "Bottom_Work_Cuffs"; ms = [hi, lo]
    for m in ms: hang(m, rig.weights(numbers(m), k in ("seaboots", "laced")), rig.NAMES)
bpy.ops.export_scene.gltf(filepath=str(OUT / "wardrobe.glb"), export_yup=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_skins=True, export_animations=False); bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "wardrobe.blend"), compress=True); print("FILE", (OUT / "wardrobe.glb").stat().st_size >> 10, "KB")
