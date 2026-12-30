"""Short hair of a beard painted into the skin itself (the third number of <head>-c.png): tiny hairs lying downwards, dense at chin and
mustache, fewer and fewer over one to two centimetres at every border. blender ... --python beardskin.py -- <out> <who> <skin folder>"""
import pathlib, sys, bpy
H = pathlib.Path(__file__).resolve().parent; A = sys.argv[sys.argv.index("--") + 1:]; FOLDER = pathlib.Path(A[2]); WHO_ = A[1]
sys.argv = sys.argv[:sys.argv.index("--") + 1] + [A[0], A[1], "stubble"]
src = (H / "sheets.py").read_text().split("def lift(")[0]; exec(compile(src, "sheets.py", "exec"))
glb = FOLDER.parent / "page" / f"{WHO_}.glb"; import json, struct
d = glb.read_bytes(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); at = 28 + n
def acc(i, w):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]; return np.ndarray((a["count"], w), t, d, at + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * np.dtype(t).itemsize), np.dtype(t).itemsize)).astype(float)
pr = g["meshes"][next(x for x in g["nodes"] if x["name"] == "Head")["mesh"]]["primitives"][0]; X = acc(pr["attributes"]["POSITION"], 3); X = np.c_[X[:, 0], -X[:, 2], X[:, 1]]; UV = acc(pr["attributes"]["TEXCOORD_0"], 2); T = acc(pr["indices"], 1).astype(int).reshape(-1, 3)
im_ = bpy.data.images.load(str(FOLDER / f"{WHO_}-c.png")); im_.colorspace_settings.name = "Non-Color"; im_.alpha_mode = "CHANNEL_PACKED"; w, h = im_.size; px = np.array(im_.pixels[:], np.float32).reshape(h, w, 4)[::-1].copy()   # first row on top, as v = 0
pos = np.full((h, w, 3), np.nan)
for t in T:
    q = UV[t] * (w, h) - .5; a, b_ = np.floor(q.min(0)).astype(int), np.ceil(q.max(0)).astype(int); xs, ys = np.arange(a[0], b_[0] + 1), np.arange(max(a[1], 0), min(b_[1], h - 1) + 1)   # sideways the picture goes round the head
    if len(xs) == 0 or len(ys) == 0 or len(xs) > 200: continue
    gx, gy = np.meshgrid(xs, ys); e, f = q[1] - q[0], q[2] - q[0]; m = e[0] * f[1] - e[1] * f[0]
    if abs(m) < 1e-9: continue
    u = ((gx - q[0, 0]) * f[1] - (gy - q[0, 1]) * f[0]) / m; v = (e[0] * (gy - q[0, 1]) - e[1] * (gx - q[0, 0])) / m; on = (u > -.05) & (v > -.05) & (u + v < 1.05); pos[gy[on], gx[on] % w] = X[t[0]] + (X[t[1]] - X[t[0]]) * u[on][:, None] + (X[t[2]] - X[t[0]]) * v[on][:, None]
ok = ~np.isnan(pos[..., 0]); p = pos[ok]; lz, wide_ = s.h.lip_z, s.h.wide
def grown(p):   # as beards() has it, but fading over a good centimetre
    e = .012; r1 = np.mean([s.beards(p + np.array(q) * e) for q in [(0, 0, 0)] + [(np.sin(a) * k * (abs(np.cos(b)) + .2), np.sin(a) * k * .4, np.cos(a) * k) for a in np.arange(0, 6.2, .52) for k in (.55, 1.) for b in (0,)]], 0); return r1
low = np.interp(p[:, 1], (s.ear[1] + .008, s.ear[1] + .034, .030, .060), (s.ear[2] - .030, s.ear[2] - .054, lz - .046, lz - .050)); under = smooth(-.012, .010, p[:, 2] - low); rear = smooth(s.ear[1] + .008, s.ear[1] + .030, p[:, 1])
side_ = np.clip(np.abs(p[:, 0]) / wide_, 0, 1.4); tash = smooth(lz + .0016, lz + .0050, p[:, 2]) * smooth(s.h.nose[2] - .001, s.h.nose[2] - .011, p[:, 2] + .0075 * side_ ** 1.6) * mix(1., .50, smooth(.35, 1.1, side_)) * smooth(wide_ + .016, wide_ - .004, np.abs(p[:, 0]))   # lower and thinner towards the corners
tash = tash * (p[:, 1] > .045) * mix(.75, 1, smooth(.0, .005, np.abs(p[:, 0])))
lips = smooth(lz + .0035, lz + .0010, p[:, 2]) * smooth(lz - .0150, lz - .0105, p[:, 2]) * smooth(wide_ + .003, wide_ - .004, np.abs(p[:, 0])) * (p[:, 1] > .045)
thick = mix(.62, 1., np.maximum(smooth(lz + .012, lz - .018, p[:, 2]), smooth(.030, .008, p[:, 2] - low)))   # thin on the cheek, dense towards chin and jaw
much = np.clip(np.maximum(smooth(.05, 1.0, grown(p)) * under * rear * thick, tash) * (1 - lips), 0, 1); print("BEARD painted on", (much > .02).sum(), "dots")
r = np.random.default_rng(3)
def strokes(much, many, longest):   # a picture dot is about half a millimetre: hairs two to five dots long, thinner than a dot
    M = np.zeros((h, w)); M[ok] = much; hair = np.zeros((h, w)); ys, xs = np.nonzero(M > .01)
    for i in r.choice(len(ys), int(len(ys) * many)):
        if r.random() > M[ys[i], xs[i]] ** 1.3: continue
        L = r.uniform(1.5, longest); lean = r.normal(0, .45); y0, x0 = ys[i] + r.random() - .5, xs[i] + r.random() - .5; st = r.uniform(.25, .95)
        for k in np.linspace(0, 1, int(L * 1.5) + 2):
            y, x = y0 + k * L * np.cos(lean), x0 + k * L * np.sin(lean); iy, ix = int(np.floor(y)), int(np.floor(x)); fy, fx = y - iy, x - ix
            for dy, dx, c_ in ((0, 0, (1 - fy) * (1 - fx)), (0, 1, (1 - fy) * fx), (1, 0, fy * (1 - fx)), (1, 1, fy * fx)):
                yy, xx = iy + dy, (ix + dx) % w
                if 0 <= yy < h and 0 <= xx < w: hair[yy, xx] = max(hair[yy, xx], st * c_)
    return M, hair
M, hair = strokes(much, .7, 5.)
from mathutils.geometry import convex_hull_2d
stick = X[(np.abs(X[:, 0]) > .080) & (X[:, 2] > EYES_AT - .045) & (X[:, 2] < EYES_AT + .030)][:, 1:]; rim_ = stick[convex_hull_2d([tuple(q) for q in stick])]; rim_ = rim_ if ((np.roll(rim_, -1, 0) - rim_)[:, 0] * rim_[:, 1] - (np.roll(rim_, -1, 0) - rim_)[:, 1] * rim_[:, 0]).sum() > 0 else rim_[::-1]
def past_ear(p):   # metres outside the ear's own outline, seen from the side; less than nothing inside it
    a, d_ = rim_, np.roll(rim_, -1, 0) - rim_; out = np.stack([d_[:, 1], -d_[:, 0]], 1); out /= np.linalg.norm(out, axis=1)[:, None] + 1e-12; return np.max([(p[:, 1:] - a[k]) @ (out[k] if ((rim_.mean(0) - a[k]) @ out[k]) < 0 else -out[k]) for k in range(len(a))], 0)
def close_cut(p):   # as grows() has it, but down to the ear itself, before it a short sideburn, behind it a narrow bare strip
    top_ = rim_[:, 1].max() - EYES_AT; t = s.turn(p); line = np.interp(t, (0, .35, .62, .90, 1.12, 1.32, 1.50, 1.62, 1.95, 2.25, 2.7, 3.15), (.066, .067, .060, .038, .010, -.014, -.016, top_ - .006, -.020, -.038, -.050, -.053))
    bare = np.where(p[:, 1] < rim_[:, 0].mean(), .0045, .0010); return smooth(-.004, .007, p[:, 2] - EYES_AT - line + .005 * n3(p, .007, 3)) * np.where(np.abs(p[:, 0]) > .045, smooth(bare, bare + .003, past_ear(p)), 1)
scalp = np.clip(np.mean([close_cut(p + np.array(q) * .0045) for q in ((0, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (0, .7, .7), (0, -.7, -.7), (0, .7, -.7), (0, -.7, .7))], 0) * (1 + .25 * n3(p, .006, 9)), 0, 1); S_, sh = strokes(smooth(.12, 1., scalp), .8, 6.); px[..., 1] = np.clip(S_ ** 1.5 * .50 + sh * (.35 + .65 * np.sqrt(S_)), 0, 1) * (S_ > .004)
M2 = np.clip(M ** 1.2 * .36 + hair * (.35 + .65 * np.sqrt(M)), 0, 1) * (M > .004); px[..., 2] = M2; out = bpy.data.images.new("c", w, h, alpha=True, is_data=True); out.alpha_mode = "CHANNEL_PACKED"; out.pixels.foreach_set(px[::-1].astype(np.float32).ravel()); out.filepath_raw = str(OUT / f"{WHO_}-c.png"); out.file_format = "PNG"; out.save()
