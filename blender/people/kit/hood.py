"""Hair for further away: a closed hood in the shape of today's hair, not see-through, and at 3 m some of its strands on top.
blender -b --python hood.py -- <hair.npz: P N U C F> <out-prefix> <hood,strands at 3 m> <hood at 9 m> <hood at 25 m> [closed]
Out: <prefix>-3.npz, -9, -25 with hood_P N U C F (U: for the picture `streaks`, which goes on for ever) and, at 3 m, P N U C F: strands, painted as today's are. `closed`: hair of closed locks, all hood."""
import sys, pathlib, bpy, numpy as np
sys.dont_write_bytecode = True; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
a = sys.argv[sys.argv.index("--") + 1:]; h = dict(np.load(a[0])); (near, strands), far, farthest = map(int, a[2].split(",")), int(a[3]), int(a[4]); closed = "closed" in a; lift = .003; sink = next((float(x[5:]) for x in a if x[:5] == "sink="), .0012); rng = np.random.default_rng(4)
P, ix = np.unique(h["P"].round(6), axis=0, return_inverse=True); ix = ix.reshape(-1); F = ix[h["F"]]; F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])]
m = bpy.data.meshes.new("h"); m.from_pydata(P.tolist(), [], F.tolist()); o = bpy.data.objects.new("h", m); bpy.context.collection.objects.link(o); bpy.context.view_layer.objects.active = o
if not closed: s = o.modifiers.new("s", "SOLIDIFY"); s.thickness = .007; s.offset = -.8
r = o.modifiers.new("r", "REMESH"); r.mode = "VOXEL"; r.voxel_size = .0042; r.adaptivity = 0; c = o.modifiers.new("c", "SMOOTH"); c.iterations = 5; c.factor = .5; d = o.modifiers.new("d", "DECIMATE")
def mesh(want):
    d.ratio = 1; e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); d.ratio = min(1, want / len(e.loop_triangles)); e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles()
    X = np.empty(len(e.vertices) * 3); e.vertices.foreach_get("co", X); T = np.empty(len(e.loop_triangles) * 3, int); e.loop_triangles.foreach_get("vertices", T); return X.reshape(-1, 3), T.reshape(-1, 3)
def outer(X, T):
    """Without the inside of the hood, which nobody sees: what looks at the skull from close by."""
    mid = np.array((0, h["P"][:, 1].max() - .095, .012)); q = X[T]; n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]); c = q.mean(1); inn = (n * (c - mid)).sum(1) < 0; far = np.linalg.norm((c - mid) / (.080, .100, .098), axis=1); T = T[~(inn & (far < 1.12))]; u, new = np.unique(T, return_inverse=True); return X[u], new.reshape(-1, 3)
def hood(want, under=0.):
    """under: so far below the hair's own surface, for strands to lie on."""
    X, T = outer(*mesh(want)); share = want / max(len(T), 1)
    for _ in range(3):
        if len(T) < want * .93: X, T = outer(*mesh(int(want * share))); share *= want / max(len(T), 1)
    n = np.cross(X[T[:, 1]] - X[T[:, 0]], X[T[:, 2]] - X[T[:, 0]]); N = np.zeros_like(X); [np.add.at(N, T[:, k], n) for k in range(3)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12; C = np.ones((len(X), 4)); shows = h["C"][:, 3] > .3
    HP, HN, HC = h["P"][shows], h["N"][shows], h["C"][shows]
    for i, x in enumerate(X): dist = ((HP - x) ** 2).sum(1); k = np.argpartition(dist, 40)[:40]; w = np.exp(-dist[k] / .006 ** 2) * (np.clip(HN[k] @ N[i], 0, 1) + .05) + 1e-12; C[i, :3] = (HC[k, :3] * w[:, None]).sum(0) / w.sum()
    # The picture runs from the crown down; where it closes behind, points are doubled.
    crown = np.array((0, h["P"][:, 1].max(), .035)); r_ = X - crown; ang = np.arctan2(r_[:, 0], -r_[:, 2]) / (2 * np.pi) + .5; down = np.linalg.norm(r_, axis=1); U = np.stack([ang * 5, down / .11], 1); Uc = U[T]; wide = np.ptp(Uc[:, :, 0], axis=1) > 2.5; Uc[wide, :, 0] += np.where(Uc[wide, :, 0] < 2.5, 5, 0)
    key = np.concatenate([T.reshape(-1, 1), (Uc.reshape(-1, 2) * 1e4).round()], 1); _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True); v = T.ravel()[first]; return dict(hood_P=X[v] - N[v] * under, hood_N=N[v], hood_C=C[v], hood_U=Uc.reshape(-1, 2)[first], hood_F=back.reshape(-1, 3))
def some(want):
    f = h["F"]; lab = np.arange(len(h["P"]))
    while True:
        low = lab[f].min(1); new = lab.copy(); [np.minimum.at(new, f[:, k], low) for k in range(3)]
        if (new == lab).all(): break
        lab = new
    roots, count = np.unique(lab, return_counts=True); tris = np.bincount(lab[f[:, 0]], minlength=len(lab))[roots]; ok = (tris == count - 2) & (count >= 6); roots, count = roots[ok], count[ok]; O = {k: [] for k in "PNUCF"}; at = left = 0
    ends = np.array([h["P"][q + n - 2:q + n].mean(0) for q, n in zip(roots, count)]); rim = np.exp(-((ends[:, 1] - np.percentile(ends[:, 1], 12)) / .035) ** 2) + .5 * (ends[:, 2] < -.045) + .25; order = np.argsort(rng.random(len(roots)) ** (1 / rim))[::-1]
    for q, n in zip(roots[order], count[order]):   # mostly those that end at the rim, or hang over the brow
        if left >= want: break
        pairs = n // 2; k = np.unique(np.linspace(0, pairs - 1, 5).round().astype(int)); i = np.stack([q + 2 * k, q + 2 * k + 1], 1); p, u = h["P"][i], h["U"][i]; pm, um = p.mean(1, keepdims=True), u.mean(1, keepdims=True)
        O["P"].append((pm + (p - pm) * 1.7 + h["N"][i] * lift).reshape(-1, 3)); O["U"].append((um + (u - um) * 1.7).reshape(-1, 2)); O["N"].append(h["N"][i].reshape(-1, 3)); O["C"].append(h["C"][i].reshape(-1, 4)); b = at + 2 * np.arange(len(k) - 1); O["F"].append(np.concatenate([np.stack([b, b + 1, b + 2], 1), np.stack([b + 1, b + 3, b + 2], 1)])); at += 2 * len(k); left += 2 * (len(k) - 1)
    return {k: np.concatenate(v) for k, v in O.items()} if O["P"] else {}
for name, want in ((3, near), (9, far), (25, farthest)):
    out = hood(want, sink if name == 3 and not closed else 0.); out |= some(strands) if name == 3 and strands and not closed else {}; np.savez(f"{a[1]}-{name}.npz", **out); print(a[1].split("/")[-1], name, "m hood", len(out["hood_F"]), "strands", len(out.get("F", [])), flush=True)
