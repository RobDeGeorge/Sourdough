"""Every slider at both ends, drawn grey by the processor alone. see.py <folder with kit.*> <out.png> [names]"""
import sys, json, pathlib; H = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(H / "lib")); sys.dont_write_bytecode = True
import numpy as np, body
from PIL import Image, ImageDraw
IN = pathlib.Path(sys.argv[1]); info = json.loads((IN / "kit.json").read_text()); blob = (IN / "kit.bin").read_bytes(); b = body.Base(H / "data"); BASE = body.ours(b.points)
def got(e):
    n = e["many"]; at = np.frombuffer(blob, "<u2", n, e["at"]); d = np.frombuffer(blob, "<i2", n * 3, e["at"] + n * 2).reshape(-1, 3) * 1e-5 * e["times"]; out = np.zeros_like(BASE); out[at] = d; return out
CORNER = {c["name"]: c for c in info["corners"]}; SL = {s["name"]: s for s in info["sliders"]}
def person(sl={}, woman=.5, age=30, roots=None, muscle=.5, weight=.5):   # as the game will do it, from the file alone
    P = BASE.copy(); roots = roots or dict(caucasian=1, african=1, asian=1); whole = sum(roots.values()); o = np.clip((age - 25) / 65, 0, 1)
    for s, a in (("male", 1 - woman), ("female", woman)):
        for g, c in (("young", 1 - o), ("old", o)):
            if a * c == 0: continue
            for r, k in roots.items(): P += a * c * k / whole * got(CORNER[f"{r}-{s}-{g}"])
            for m, x in body.between(muscle, dict(min=0, average=.5, max=1)).items():
                for w, y in body.between(weight, dict(min=0, average=.5, max=1)).items(): P += a * c * x * y * got(CORNER[f"{s}-{g}-{m}-{w}"])
    for n, v in sl.items():
        e = SL[n].get("more" if v > 0 else "less")
        if e: P += abs(v) * got(e)
    return P
bd = set(b.group("body")); F = [f for f in b.faces["body"]]; Q = np.array([list(f) if len(f) == 4 else [f[0], f[1], f[2], f[2]] for f in F])
EYES = [np.array(b.group(f"helper-{s}-eye")) for s in "lr"]
def draw(P, turn=0., wide=150, high=190, whole=False):
    mid = P[np.concatenate(EYES)].mean(0) - (0, 0, .015); span = .30
    if whole: lo, hi = P[list(bd)][:, 2].min(), P[list(bd)][:, 2].max(); mid = np.array((0, 0, (lo + hi) / 2)); span = 2.0
    c, s = np.cos(turn), np.sin(turn); q = P - mid; X = q[:, 0] * c - q[:, 1] * s; Y = q[:, 0] * s + q[:, 1] * c; u = wide / 2 - X * high / span; v = high / 2 - q[:, 2] * high / span
    a, d = P[Q[:, 2]] - P[Q[:, 0]], P[Q[:, 3]] - P[Q[:, 1]]; fn = np.cross(a, d); N = np.zeros_like(P); [np.add.at(N, Q[:, k], fn) for k in range(4)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12
    nx, ny, nz = N[:, 0] * c - N[:, 1] * s, N[:, 0] * s + N[:, 1] * c, N[:, 2]; L = np.array((.45, .65, .61)); sh = .16 + .74 * np.clip(nx * L[0] + ny * L[1] + nz * L[2], 0, 1) + .12 * np.clip(-nx, 0, 1)
    img = np.full((high, wide), .10); zb = np.full((high, wide), -9.); fy = (nx * 0 + ny)
    vis = (v[Q].max(1) > 0) & (v[Q].min(1) < high) & (fy[Q].max(1) > -.05)
    for f in Q[vis]:
        for t in ((0, 1, 2), (0, 2, 3)):
            i = f[list(t)]; x, y = u[i], v[i]; ar = (x[1] - x[0]) * (y[2] - y[0]) - (y[1] - y[0]) * (x[2] - x[0])
            if abs(ar) < 1e-9: continue
            x0, x1, y0, y1 = max(0, int(np.ceil(x.min()))), min(wide - 1, int(x.max())), max(0, int(np.ceil(y.min()))), min(high - 1, int(y.max()))
            if x1 < x0 or y1 < y0: continue
            gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1)); w1 = ((gx - x[0]) * (y[2] - y[0]) - (gy - y[0]) * (x[2] - x[0])) / ar; w2 = ((x[1] - x[0]) * (gy - y[0]) - (y[1] - y[0]) * (gx - x[0])) / ar; w0 = 1 - w1 - w2; ok = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
            if not ok.any(): continue
            z = w0 * Y[i[0]] + w1 * Y[i[1]] + w2 * Y[i[2]]; sub = zb[y0:y1 + 1, x0:x1 + 1]; ok &= z > sub; sub[ok] = z[ok]; img[y0:y1 + 1, x0:x1 + 1][ok] = (w0 * sh[i[0]] + w1 * sh[i[1]] + w2 * sh[i[2]])[ok]
    for e in EYES:   # a ball for each eye, dark in the middle
        m = P[e].mean(0) - mid; r = np.ptp(P[e], 0).mean() / 2; ex, ey, ez = m[0] * c - m[1] * s, m[0] * s + m[1] * c, m[2]; gx, gy = np.meshgrid(np.arange(wide), np.arange(high)); dx, dz = (wide / 2 - gx) * span / high - ex, (high / 2 - gy) * span / high - ez; h = r * r - dx * dx - dz * dz; on = h > 0; z = ey + np.sqrt(np.maximum(h, 0)); on &= z > zb; img[on] = np.where(np.hypot(dx - s * r * .9 * 0, dz) < r * .45, .10, .85)[on]
    return Image.fromarray((np.clip(img, 0, 1) ** (1 / 1.8) * 255).astype(np.uint8))
def sheet(items, path, cols):
    w, h = 150, 206; rows = -(-len(items) // cols); big = Image.new("L", (cols * w, rows * h), 20); d = ImageDraw.Draw(big)
    for i, (name, im) in enumerate(items): at = (i % cols * w, i // cols * h); big.paste(im, (at[0], at[1] + 16)); d.text((at[0] + 4, at[1] + 2), name, fill=230)
    big.save(path)
if __name__ == "__main__":
    out = pathlib.Path(sys.argv[2]); side = {"nose_long", "nose_big", "nose_hump", "nose_tip", "nose_bridge", "head_deep", "forehead_slope", "brow_ridge", "chin_forward", "double_chin", "ears_size", "ear_lobes"}; items = []
    for g in ("A", "B"):
        items = []; names = list(k for k in SL if SL[k]["group"] != "Body"); half = names[:26] if g == "A" else names[26:]
        for n in half:
            t = .95 if n in side else .30; items += [("- " + n, draw(person({n: -1}), t)), ("+ " + n, draw(person({n: 1}), t))]
        sheet(items, str(out) + g + ".png", 12)
    rng = np.random.default_rng(4); items = []
    for i in range(24):
        who = {n: float(np.clip(rng.normal(0, .42), -1, 1)) for n in SL if SL[n]["group"] not in ("Body", "Uneven")}; items.append((str(i), draw(person(who, woman=float(rng.integers(0, 2)), age=float(rng.uniform(20, 80)), roots={r: float(x) for r, x in zip(("caucasian", "african", "asian"), rng.dirichlet((.4, .4, .4)))}, weight=float(rng.uniform(.3, .8))), .35)))
    sheet(items, str(out) + "C.png", 12)
