"""What every garment that is worn shares: the tailor's dummy, weights taken from it, poses to try it in, the test that nothing
of the body comes through, and a .glb with the dummy's own bones. Before this: assets_src/models/tailor/README.md."""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "oilskins"))
import os
import kit
TAILOR = HERE.parents[1] / "assets_src/models/tailor"
if "OUT" not in os.environ: kit.OUT = HERE.parents[1] / "assets_src/models" / pathlib.Path(sys.argv[0]).stem
# turned about the world's axes, in degrees (x: the person's right, y: where they look, z: up), parents first
POSES = {
    "stand": {"upper_r": [("y", 36), ("x", -12)], "upper_l": [("y", -36), ("x", -12)]},
    "up": {"upper_r": [("y", -112), ("x", 10)], "upper_l": [("y", 112), ("x", 10)]},
    "reach": {"upper_r": [("x", 55)], "upper_l": [("y", 30), ("x", -35)], "fore_r": [("x", 40)], "spine_2": [("z", 18)]},
    "seated": {"thigh_r": [("x", 84)], "thigh_l": [("x", 84)], "shin_r": [("x", -84)], "shin_l": [("x", -84)], "upper_r": [("y", 30), ("x", 10)], "upper_l": [("y", -30), ("x", 10)], "fore_r": [("x", 38)], "fore_l": [("x", 38)], "spine_1": [("x", -6)]},
    "bent": {"spine_1": [("x", -25)], "spine_2": [("x", -20)], "chest": [("x", -12)], "upper_r": [("x", 30)], "upper_l": [("x", 30)]},
}


def dummy(who, far=False):
    """The armature and the dummy alone."""
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=str(TAILOR / f"dummy-{who}{'-3m' if far else ''}.glb")); new = [o for o in bpy.data.objects if o not in old]
    arm = next(o for o in new if o.type == "ARMATURE"); d = next(o for o in new if o.name.startswith("Dummy"))
    for o in new:
        if o not in (arm, d): bpy.data.objects.remove(o)
    return arm, d


def pose(arm, name):
    for b in arm.pose.bones: b.matrix_basis = Matrix()
    bpy.context.view_layer.update()
    for bone, turns in POSES.get(name, {}).items():
        b = arm.pose.bones[bone]
        for axis, deg in turns:
            h = b.matrix.translation.copy(); b.matrix = Matrix.Translation(h) @ Matrix.Rotation(math.radians(deg), 4, axis.upper()) @ Matrix.Translation(-h) @ b.matrix; bpy.context.view_layer.update()

    # the bones called _half go half the way, as the game does it, so that a joint does not cave in
    for b in arm.pose.bones:
        if "_half_" not in b.name: continue
        lead = arm.pose.bones[{"shoulder": "upper", "elbow": "fore", "hip": "thigh", "knee": "shin"}[b.name.split("_")[0]] + b.name[-2:]]; up = b.parent
        D = lambda q: q.matrix @ q.bone.matrix_local.inverted()
        turn = (D(up).inverted() @ D(lead)).to_quaternion(); half = Matrix.Identity(3).to_quaternion().slerp(turn, .5).to_matrix().to_4x4(); h = b.bone.head_local
        b.matrix = D(up) @ Matrix.Translation(h) @ half @ Matrix.Translation(-h) @ b.bone.matrix_local
    bpy.context.view_layer.update()


def bent(o):
    """Points, triangles and normals of an object as its bones hold it now."""
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); me = e.to_mesh(); me.calc_loop_triangles(); m = np.array(o.matrix_world)
    P, N = kit.points(me); P = P @ m[:3, :3].T + m[:3, 3]; T = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get("vertices", T); e.to_mesh_clear(); return P, N, T.reshape(-1, 3)


def weigh(o, arm, d, loose=None, rounds=30, lap=None, upon=None):
    """Weights from the nearest place on the dummy, four bones at most; `loose` (0 to 1 a point) says where they are smoothed, for cloth that hangs free.
    `lap`: how much a point goes with the thighs, and how much of that with the right one, so that cloth lies on them when one sits.
    `upon`: points of collars, rolls and buttons, which go wherever the cloth beneath them goes."""
    names = [g.name for g in d.vertex_groups]; W = np.zeros((len(d.data.vertices), len(names)))
    for v in d.data.vertices:
        for g in v.groups: W[v.index, g.group] = g.weight
    P, _, T = still(d); tree = BVHTree.FromPolygons(P.tolist(), T.tolist()); Q, _ = kit.points(o.data); out = np.zeros((len(Q), len(names)))
    for i, q in enumerate(Q):
        at, _, f, _ = tree.find_nearest(q); t = T[f]; a, b, c = P[t]; m = np.linalg.lstsq(np.c_[b - a, c - a], np.array(at) - a, rcond=None)[0]; w = np.clip([1 - m.sum(), *m], 0, 1); out[i] = (w / w.sum()) @ W[t]
    if loose is not None:
        E = np.array([e.vertices[:] for e in o.data.edges]); n = np.bincount(E.ravel(), minlength=len(Q))[:, None]; k = loose[:, None]
        for _ in range(rounds):
            s = np.zeros_like(out); np.add.at(s, E[:, 0], out[E[:, 1]]); np.add.at(s, E[:, 1], out[E[:, 0]]); out = out * (1 - k * .5) + s / np.maximum(n, 1) * k * .5
    if lap is not None:
        m, r = lap(Q); goes = np.zeros_like(out); goes[:, names.index("thigh_r")], goes[:, names.index("thigh_l")] = r, 1 - r; out = out * (1 - m[:, None]) + goes * m[:, None]
    if upon is not None and upon.any():
        base = np.nonzero(~upon)[0]
        for i in np.nonzero(upon)[0]: r = np.linalg.norm(Q[base] - Q[i], axis=1); k = np.argpartition(r, 8)[:8]; w = 1 / (r[k] + .004) ** 2; out[i] = (w / w.sum()) @ out[base[k]]
    cut = np.sort(out, 1)[:, -4][:, None]; out[out < np.maximum(cut, .004)] = 0; out /= out.sum(1, keepdims=True)
    o.vertex_groups.clear()
    for j, name in enumerate(names):
        g = o.vertex_groups.new(name=name)
        for i in np.nonzero(out[:, j])[0]: g.add([int(i)], float(out[i, j]), "REPLACE")
    o.parent = arm; m = o.modifiers.new("bones", "ARMATURE"); m.object = arm; return out


def still(o):
    me = o.data; me.calc_loop_triangles(); T = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get("vertices", T); P, N = kit.points(me); return P, N, T.reshape(-1, 3)


def through(o, arm, d, poses=POSES, deep=.025):
    """How many points of the body stand outside the garment, and how far, in every pose. Only what it covers at rest counts. Outside means:
    no cloth over the point, but cloth just beneath it that faces the same way."""
    def look(P, N, T):
        tree = BVHTree.FromPolygons(P.tolist(), T.tolist())
        def hit(b, n, way, far): at, m, _, dist = tree.ray_cast(Vector(b) + Vector(n) * way * 1e-5, Vector(n) * way, far); return None if at is None or m.dot(Vector(n)) < .2 else dist
        return hit
    pose(arm, "rest"); hit = look(*bent(o)); B, M, _ = bent(d); under = np.nonzero([hit(b, n, 1, .10) is not None for b, n in zip(B, M)])[0]; res = {}
    for name in ["rest", *poses]:
        pose(arm, name); hit = look(*bent(o)); B, M, _ = bent(d); far = np.zeros(len(B))
        for i in under:
            if hit(B[i], M[i], 1, deep * 2) is None: far[i] = hit(B[i], M[i], -1, deep) or 0
        res[name] = far; kit.say("in pose", name, int((far > .0003).sum()), "of", len(under), "points come through, at most %.1f mm" % (far.max() * 1000))
    pose(arm, "rest"); return res, under

def ease(o, arm, d, rounds=4, most=.009):
    """Where the body would come through in some pose the garment is let out a little."""
    P0, N0 = [a.copy() for a in kit.points(o.data)]; B, _, _ = still(d); lift = np.zeros(len(P0))
    for k in range(rounds):
        res, _ = through(o, arm, d); far = np.max(list(res.values()), axis=0); bad = np.nonzero(far > .0003)[0]
        if not len(bad): break
        for i in bad: g = np.exp(-(np.linalg.norm(P0 - B[i], axis=1) / .022) ** 2); lift = np.maximum(lift, np.minimum(lift + (far[i] + .001) * g, most))
        o.data.vertices.foreach_set("co", (P0 + N0 * lift[:, None]).astype(np.float32).ravel()); o.data.update()
    kit.say("let out by up to %.1f mm" % (lift.max() * 1000))


def export(name, arm, o):
    kit.OUT.mkdir(parents=True, exist_ok=True); pose(arm, "rest"); kit.only(arm, o); f = kit.OUT / f"{name}.glb"
    bpy.ops.export_scene.gltf(filepath=str(f), use_selection=True, export_yup=True, export_image_format="JPEG", export_image_quality=88, export_animations=False, export_tangents=False, export_vertex_color="NONE", export_skins=True, export_def_bones=False, export_influence_nb=4, export_armature_object_remove=True)
    kit.say("wrote", f.name, "%.2f MB," % (f.stat().st_size / 1e6), kit.triangles(o.data), "triangles")
