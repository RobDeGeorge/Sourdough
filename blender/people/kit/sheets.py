"""Beards and cropped hair as games build them: thin sheets of painted hairs, one over the other, close to the skin, each thinner and
more see-through than the one below; at the end some loose locks and single hairs that break the outline. The edge fades out by itself.
blender ... --python sheets.py -- <out> <who> <short|full|stubble> [look]"""
import pathlib, sys
H = pathlib.Path(__file__).resolve().parent; A = sys.argv[sys.argv.index("--") + 1:]; KIND = A[2]; FULL, STUB = KIND == "full", KIND == "stubble"
sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2] + A[3:]
src = (H / "curls.py").read_text(); begin, rest = src.split("top = lambda p:", 1); end = "V, F, C, N, U, k = " + rest.split("V, F, C, N, U, k = ", 1)[1]
exec(compile(begin, "curls.py", "exec")); from hairs import n3
SIZE, SPAN = 1024, .050   # the picture is so wide on the skin; it repeats
def streaks():
    """Hairs lying downwards (towards v = 0), root above, that meet themselves at the borders. Alpha: how much of it, and how soon it goes when they get fewer."""
    r = np.random.default_rng(8); col = np.full((SIZE, SIZE), MEAN, np.float32); al = np.zeros((SIZE, SIZE), np.float32); px = SPAN / SIZE; many = 2300 if not STUB else 2600
    for i in range(many):
        long = (r.uniform(.007, .019) if not STUB else r.uniform(.0011, .0024)) / px; m = int(long * 1.1) + 2; t = np.linspace(0, 1, m); a = r.normal(0, .17 if not STUB else .4); bend = r.normal(0, .35)
        x = r.uniform(0, SIZE) + np.sin(a + bend * t) * long * t; y = r.uniform(0, SIZE) - np.cos(a + bend * t) * long * t; w = r.uniform(1.5, 2.7) * (1 - .75 * t ** 2.2) * smooth(-.05, .12, t); b = np.clip(r.normal(MEAN, .13), .30, .98) * mix(.72, 1.18, t); keep = r.uniform(.45, 1.)
        for k in range(m):
            X, Y = np.arange(int(x[k]) - 2, int(x[k]) + 4), np.arange(int(y[k]) - 1, int(y[k]) + 2); d = np.abs(X[None] - x[k]) + 0 * Y[:, None]; on = np.clip(w[k] / 2 + .5 - d, 0, 1) * min(1, w[k]) * keep; ix = np.ix_(Y % SIZE, X % SIZE); o = al[ix]; new = on > o; col[ix] = np.where(new, b[k], col[ix]); al[ix] = np.maximum(o, on)
    im = np.ones((SIZE, SIZE, 4), np.float32); im[..., :3] = col[..., None]; im[..., 3] = al; return im
im = streaks(); name = "stubble" if STUB else "streaks"; pic = bpy.data.images.new(name, SIZE, SIZE, alpha=True, is_data=True); pic.alpha_mode = "CHANNEL_PACKED"; pic.pixels.foreach_set(im.ravel()); pic.filepath_raw = str(OUT / f"{name}.png"); pic.file_format = "PNG"; pic.save(); print("covered", round(float(im[..., 3].mean()), 3))
lz, wide_ = s.h.lip_z, s.h.wide; s.deep = .060 if FULL else .047; UP = np.array((0, 0, 1.))
def soft(p):   # how much beard: nothing at the rim, all of it 12 mm inside; the rim wanders
    e = .0095; d = np.mean([s.beards(p + np.array(q) * e) for q in ((0, 0, 0), (0, 0, 1), (0, 0, -1), (0, 0, 1.8), (0, 1, 0), (0, -1, 0), (0, -1.6, 0), (1, 0, 0), (-1, 0, 0))], 0); return np.clip(d + .16 * n3(p, .006, 5) * (d < .9), 0, 1)
# the head's own skin where a beard grows, with fewer points
def patch(where, share=.55):
    keep = [q for q in s.quads if where[list(q)].max() > .02]; ids, F = np.unique(np.array(keep), return_inverse=True); me = bpy.data.meshes.new("patch"); me.from_pydata(s.P[ids].tolist(), [], F.reshape(-1, 4).tolist())
    ob = bpy.data.objects.new("patch", me); bpy.context.scene.collection.objects.link(ob); q = s.P[ids]; d = np.maximum(soft(q), .8 * (np.abs(q[:, 0]) < wide_ + .012) * (q[:, 2] > lz)); rim = smooth(.38, .5, d) * smooth(1., .93, d); vg = ob.vertex_groups.new(name="rim"); [vg.add([i], float(x), "REPLACE") for i, x in enumerate(rim) if x > 0]
    m = ob.modifiers.new("d", "DECIMATE"); m.ratio = share; m.vertex_group = "rim"; m.invert_vertex_group = False; m.vertex_group_factor = 4.; thin = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(ob)
    F = np.array([[p.vertices[a] for a in t] for p in thin.polygons for t in (((0, 1, 2),) if len(p.vertices) == 3 else ((0, 1, 2), (0, 2, 3)))]); P = np.empty(len(thin.vertices) * 3); thin.vertices.foreach_get("co", P); P, n = s.near(P.reshape(-1, 3)); return P, smooth_normals(P, F, n), F
def smooth_normals(P, F, like):
    n = np.zeros_like(P); f = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); [np.add.at(n, F[:, k], f) for k in range(3)]; n = unit(n); return n * np.sign((n * like).sum(1, keepdims=True) + 1e-9)
way = lambda x, n: np.stack([0 * x[:, 0], np.where(np.abs(x[:, 0]) > .03, .35, 0) * smooth(lz - .035, lz + .02, x[:, 2]) - .55 * smooth(lz - .015, lz - .045, x[:, 2]), -np.ones(len(x))], 1)
P, O, F = patch(np.maximum(s.beards(s.P) + (soft(s.P) > .30), (s.P[:, 2] > lz + .001) * (s.P[:, 2] < s.h.nose[2] - .003) * (np.abs(s.P[:, 0]) < wide_ + .018) * (s.P[:, 1] > .045))); print("PATCH", len(P), len(F), flush=True)
islip = lambda p: (p[:, 2] > lz + .001) & (np.abs(p[:, 0]) < wide_ + .009) & (p[:, 1] > .05)
def lift(w, p):   # how high the beard stands
    low = smooth(lz + .012, lz - .038, p[..., 2]); front = smooth(.045, .0, np.abs(p[..., 0])); return w ** 1.3 * (mix(.0032, .0120, low) + .0060 * low * front if FULL else .0004 if STUB else mix(.0016, .0034, low))
def sheets(P, O, F, U, W, layers, hang, tint=1.):
    out = []; low = smooth(lz, lz - .045, P[:, 2]) * smooth(.07, .02, np.abs(P[:, 0])); outer = unit(P - np.array((0, .02, lz - .01)))
    for l in range(layers):
        k = l / max(1, layers - 1); q = P + O * (lift(W, P) * k + .0011)[:, None]
        if hang and FULL: q = q + np.array((0, .10, -1.)) * (low * W * .017 * k)[:, None]
        g = np.clip(W ** 1.6 * mix(1.8, 1.5, k) - .55 * k * (1.15 - W), 0, 1.7) * (1 if not STUB else .8); f = F[g[F].max(1) > .04]
        t = tint * mix(.55, 1.30, k) * (1 + .22 * n3(q, .009, 20 + l)) * (1 + .10 * low); c = HAIR * (t / MEAN)[:, None]
        out.append((q, f, np.c_[np.clip(c, 0, 1), np.clip(g / 1.7, 0, 1)], unit(O * .75 + outer * .5), U / SPAN + np.array((.37 * l, .61 * l))))
    return out
# how far down the hair lies: over the cheek by height, under the jaw on towards the throat
th = np.arctan2(P[:, 0], P[:, 1] - (s.ear[1] + .030)); rho = np.hypot(P[:, 0], P[:, 1] - (s.ear[1] + .030)); b_ = np.linspace(-2.2, 2.2, 45); most = np.array([rho[np.abs(th - x) < .12].max() if (np.abs(th - x) < .12).any() else .07 for x in b_]); jaw = smooth(lz - .022, lz - .040, P[:, 2])
v = P[:, 2] + jaw * (rho - np.interp(th, b_, most)); U = np.stack([th * .066, v], -1)
def hem(p):   # from the lobe of the ear along the jaw to the throat: there it thins out, no collar round the neck
    line = np.interp(p[:, 1], (s.ear[1] + .008, s.ear[1] + .034, .030, .060), (s.ear[2] - .030, s.ear[2] - .054, lz - .046, lz - .050)) - (.006 if FULL else 0); return smooth(-.003, .013, p[:, 2] - line + .004 * n3(p, .007, 11)) * smooth(s.ear[1] + .010, s.ear[1] + .026, p[:, 1] + .003 * n3(p, .006, 12))
full_ = lambda p: smooth(.62, 1., soft(p)) * hem(p)   # the short hair at every rim is painted into the skin (beardskin.py)
W = full_(P)
near_lip = islip(P); one = near_lip[F].sum(1) >= 2; bits = sheets(P, O, F[~one], U, W, 7 if FULL else 2 if STUB else 5, True)
tache = lambda p: np.clip(smooth(lz + .0022, lz + .0052, p[:, 2]) * smooth(s.h.nose[2] - .0035, s.h.nose[2] - .0110, p[:, 2]) * smooth(wide_ + .016, wide_ + .004, np.abs(p[:, 0])) * mix(.72, 1., smooth(.001, .006, np.abs(p[:, 0]))) * (1 + .3 * n3(p, .004, 6)), 0, 1)
UL = np.stack([P[:, 2] + np.sign(P[:, 0]) * .2, -np.abs(P[:, 0]) - .5 * (lz + .02 - P[:, 2])], -1); keep_lift = lift; lift = lambda w, p: w * (.0048 if FULL else .0004 if STUB else .0022); bits += sheets(P, O, F[one], UL, tache(P), 5 if FULL else 2 if STUB else 4, False, .80); lift = keep_lift
def plain(b, u): return (b[0], b[1], np.c_[b[2], np.ones(len(b[2]))], b[3], u)
if FULL:   # locks at the lower rim, and single hairs: what the sheets cannot, an outline that is none. Their picture lies in the same file, so each is a narrow piece of it
    def beard(n, long, wide, where, m, up, off=.5):
        p, nn = s.roots(n, where); d = full_(p); low = smooth(lz + .01, lz - .035, p[:, 2]); jit = r.normal(0, .20, (n, 3)); L = mix(.010, .030, low * smooth(.055, .015, np.abs(p[:, 0]))) * long * r.uniform(.6, 1.2, n); p = p + nn * (lift(d, p) * off)[:, None]
        def go(x, o, k): return unit(tangent(way(x, nn), nn)) * (1 - .6 * k) + np.array((0, .05, -1.)) * k * 1.1 + nn * up * (1 - k) + jit
        X, x = [p], p
        for j in range(1, m): x = x + unit(go(x, nn, j / (m - 1))) * (L / (m - 1))[:, None]; X.append(x)
        X = np.stack(X, 1); OO = np.repeat(nn[:, None], m, 1); k = np.linspace(0, 1, m)[None]; v, f, c, no, _ = ribbon(X, OO, wide * np.interp(k, (0, .3, 1), (.8, 1, .35)) * r.uniform(.7, 1.3, (n, 1)), HAIR[None, None] * ((mix(.6, 1.15, k) * r.uniform(.75, 1.25, (n, 1))) / MEAN)[..., None], (0,), OO)
        u0 = r.random((n, 1, 1)); v0 = r.random((n, 1, 1)); w_ = wide / SPAN; uv = np.concatenate([np.stack([np.broadcast_to(u0[..., 0], (n, m)), v0[..., 0] - k * (L / SPAN)[:, None]], -1)[:, :, None], np.stack([np.broadcast_to(u0[..., 0] + w_, (n, m)), v0[..., 0] - k * (L / SPAN)[:, None]], -1)[:, :, None]], 2).reshape(-1, 2)
        fade = np.repeat((np.broadcast_to(np.interp(k, (0, .15, .7, 1), (.4, 1, .9, .35)), (n, m)) * .85).reshape(-1), 2); return v, f, np.c_[np.clip(c, 0, 1), fade], no, uv
    bits += [beard(620, 1., .0080, lambda p: smooth(.4, 1., full_(p)) * smooth(lz + .004, lz - .02, p[:, 2]) * smooth(.062, .040, np.abs(p[:, 0])) * smooth(.018, .040, p[:, 1]), 5, .5, .75), beard(260, .7, .0055, lambda p: smooth(.35, .9, full_(p)) * (p[:, 2] < lz + .035) * smooth(.0, .02, p[:, 1]), 4, .35, .9)]
end = end.replace("samples = 40", "samples = 24").replace("use_denoising = False", "use_denoising = True").replace("np.c_[np.clip(C, 0, 1), np.ones(len(C))]", "C").replace("Hair_Loose", f"Beard_{KIND.title()}").replace("-loose.glb", f"-{KIND}.glb").replace('f"{WHO}-{name}.png"', 'f"{WHO}-' + KIND + '-{name}.png"').replace('"CURLS"', '"SHEETS"').replace('EYES_AT + .015', 'EYES_AT - .055').replace('EYES_AT + .03)', 'EYES_AT - .02)').replace("cam.lens = 85", "cam.lens = 120")
end = end.replace('nt.links.new(ti.outputs[1], bs.inputs["Alpha"])', 'al = nt.nodes.new("ShaderNodeMath"); al.operation = "MULTIPLY"; al.use_clamp = True; al2 = nt.nodes.new("ShaderNodeMath"); al2.operation = "MULTIPLY"; al2.inputs[1].default_value = 1.7; nt.links.new(vc.outputs[1], al2.inputs[0]); nt.links.new(al2.outputs[0], al.inputs[0]); nt.links.new(ti.outputs[1], al.inputs[1]); nt.links.new(al.outputs[0], bs.inputs["Alpha"])')
exec(compile(end, "curls.py", "exec"))
