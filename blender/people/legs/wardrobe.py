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
FACES = {"Top_Gansey": 17000, "Top_Oilskin": 13000, "Top_Shirt": 19000, "Top_Waistcoat": 8000}; ROUGH = {"Top_Oilskin": .42}; plain = sculpt.Clay.mesh; DYES = ("WOOL", "LINEN", "TWEED", "OILC")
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
from mathutils.bvhtree import BVHTree
UNDER, HANDS = [], []
def tree(me): return BVHTree.FromPolygons([tuple(v.co) for v in me.vertices], [tuple(f.vertices) for f in me.polygons])
def normals_of(me): N = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", N); return N.reshape(-1, 3)
def over(me, trees, where, gap, name):
    """What is worn over something lies outside of it: pushed out where it does not, and softly so."""
    P = numbers(me); N = np.array([tuple(c.vector) for c in me.corner_normals]); ix = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", ix); own = np.zeros_like(P); own[ix] = N; flat = normals_of(me)
    E = np.empty(len(me.edges) * 2, int); me.edges.foreach_get("vertices", E); E = E.reshape(-1, 2); many = np.maximum(np.bincount(E.ravel(), minlength=len(P)), 1)[:, None]; go = np.zeros_like(P); on = np.nonzero(where(P))[0]
    def push():
        worst = 0
        for t in trees:
            for i in on:
                p = P[i] + go[i]; q, n, _, far = t.find_nearest(p, .07)
                if q is None: continue
                d = float((p - np.array(q)) @ np.array(n))
                if d < gap: go[i] += (gap - d) * np.array(n) * (1, 1, 0);   # outwards, never down: a hem stays a hem
                if d < gap: worst = max(worst, gap - d)
        return worst
    for turn in range(5):
        first = push()
        for _ in range(4): s = np.zeros_like(go); np.add.at(s, E[:, 0], go[E[:, 1]]); np.add.at(s, E[:, 1], go[E[:, 0]]); go = go * .5 + s / many * .5
    push(); me.vertices.foreach_set("co", (P + go).ravel()); me.update(); n = own + normals_of(me) - flat; n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]; me.normals_split_custom_set_from_vertices(n.tolist()); print("OVER", name, "pushed at most %.1f mm" % (np.linalg.norm(go, axis=1).max() * 1000), flush=True)
GAP = dict(Top_Gansey=.008, Top_Oilskin=.012, Top_Shirt=.004, Top_Waistcoat=.011)
def cuff(P): return np.any([np.linalg.norm(P - upper.WRI[k], axis=1) < .085 for k in (-1, 1)], axis=0)
def split(me, z, below):
    import bmesh; N = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", N); N = N.reshape(-1, 3); P = numbers(me)
    mid = np.array([P[list(f.vertices)].mean(0)[2] for f in me.polygons]); gone = np.nonzero((mid < z) != below)[0]; new = me.copy(); b = bmesh.new(); b.from_mesh(new); L = b.verts.layers.int.new("was")
    for i, v in enumerate(b.verts): v[L] = i
    b.faces.ensure_lookup_table(); bmesh.ops.delete(b, geom=[b.faces[int(i)] for i in gone], context="FACES"); b.to_mesh(new); b.free(); was = np.empty(len(new.vertices), int); new.attributes["was"].data.foreach_get("value", was); new.normals_split_custom_set_from_vertices(N[was].tolist()); new.attributes.remove(new.attributes["was"]); return new
for k, f in bottoms.ALL.items():
    me = f(); ms = [me]; UNDER.append(tree(me)) if k in ("work", "oilskin") else None
    if k == "work": hi, lo = split(me, bottoms.CUT, False), split(me, bottoms.CUT, True); me.name = "old"; hi.name, lo.name = "Bottom_Work", "Bottom_Work_Cuffs"; ms = [hi, lo]
    for m in ms: hang(m, rig.weights(numbers(m), k in ("seaboots", "laced")), rig.NAMES)
def glove(k):
    def W(P): w = np.zeros((len(P), len(upper.NAMES))); far = smooth(-.012, .012, (P - upper.WRI[k]) @ upper.FORE[k]); w[:, upper.AT["hand_" + upper.S[k]]] = far; w[:, upper.AT["fore_" + upper.S[k]]] = 1 - far; return w
    return W
for kind in ("grip", "rest"):
    for k, me in zip((-1, 1), upper.gloves(kind)): HANDS.append(tree(me)); hang(me, glove(k)(numbers(me)), upper.NAMES)
for k in ("gansey", "oilskin", "shirt"):
    t = time.time(); got = upper.make(k)
    for me in got: me.validate(); over(me, UNDER, lambda P: (P[:, 2] < 1.12) & (np.abs(P[:, 0]) < .235), GAP[me.name], me.name); over(me, HANDS, cuff, .003, me.name + " cuffs") if me.name != "Top_Waistcoat" else None; hang(me, upper.weights(numbers(me)), upper.NAMES)
    print("TIME", k, round(time.time() - t), flush=True)
import barehands
MADE = .4   # the skin that bare hands were painted in: the game dyes it to anybody's
skin_ = bpy.data.materials.new("PaintSkin"); skin_.use_nodes = True; bs = skin_.node_tree.nodes["Principled BSDF"]; bs.inputs["Roughness"].default_value = .55; vc = skin_.node_tree.nodes.new("ShaderNodeVertexColor"); vc.layer_name = "Color"; skin_.node_tree.links.new(vc.outputs[0], bs.inputs["Base Color"])
for k, Q, F, light in barehands.hands(H / "data", H.parent / "kit/out/posed.npy"):
    me = bpy.data.meshes.new(f"Hand_Bare_{upper.S[k].upper()}"); me.from_pydata(Q.tolist(), [], [list(dict.fromkeys(map(int, q))) for q in F]); q = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT"); q.data.foreach_set("color", np.c_[np.clip(light * MADE, 0, 1), np.ones(len(Q))].astype(np.float32).ravel())
    o = bpy.data.objects.new("fine", me); sc.collection.objects.link(o); m = o.modifiers.new("s", "SUBSURF"); m.levels = 1; m = o.modifiers.new("d", "DECIMATE"); m.ratio = .36; fine = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o); fine.name = f"Hand_Bare_{upper.S[k].upper()}"; bpy.data.meshes.remove(me); fine.name = f"Hand_Bare_{upper.S[k].upper()}"
    fine.shade_smooth(); fine.color_attributes.active_color_index = 0; uv = fine.uv_layers.new(name="Dye"); uv.data.foreach_set("uv", np.tile((1., .25), len(fine.loops)).astype(np.float32)); fine.materials.append(skin_); hang(fine, glove(k)(numbers(fine)), upper.NAMES)
bpy.ops.export_scene.gltf(filepath=str(OUT / "wardrobe.glb"), export_yup=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_skins=True, export_animations=False); bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "wardrobe.blend"), compress=True); print("FILE", (OUT / "wardrobe.glb").stat().st_size >> 10, "KB")
