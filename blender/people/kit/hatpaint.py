"""The painted hats onto the hats of the page: python3 hatpaint.py <page folder> <painted folder> <cameras folder> [out folder]
Painted are front.jpg, side.jpg and back.jpg, five hats in a row as gray.py of the painter's sheet laid them out. A hat is rows of
160 points round the head (hats.py), so it lies flat by itself: once round is the picture's width, from the rim to the crown its
height. Three paintings of one hat never meet where ribs or braids have to run on, so the straightest strip of each goes
round the head in step, there and back (STRIPS), or a square of plain stuff does (TILES). Writes hat-<kind>.png and hat-<kind>-relief.png, one of each for all heads, and the files of the hats with both on them.
The light in the painting is taken out by which way each place faces, so that a dark band stays dark."""
import json, pathlib, struct, sys
import numpy as np
from PIL import Image

# What each part is covered with: a square that was painted straight on, (part, from and to round the head, from and to in height; 0 is
# ahead, .5 behind), and how it goes on round the head: "rib" there and back from the middle of a rib to the furrow, "on" each end
# fading into the next beginning. Upwards it always goes there and back.
STUFF = dict(beanie={0: (0, .44, .56, .30, .58, "rib"), 1: (1, .44, .56, .25, .60, "rib")}, flatcap={0: (0, .508, .556, .25, .60, "on"), 1: (0, .508, .556, .25, .60, "on")},
             felt={0: (0, .43, .49, .32, .50, "on"), 1: (0, .43, .49, .32, .50, "on")}, straw={0: (0, .44, .56, .34, .53, "on"), 1: (0, .44, .56, .34, .53, "on")}, souwester={})
RIBBON = dict(felt=(.55, .235), straw=(.45, .235))   # how dark, and up to what height of the crown
SEAMS = dict(flatcap=8)

def gaussian_filter(a, s):
    r = int(4 * s) + 1; k = np.exp(-np.arange(-r, r + 1) ** 2 / (2 * s * s)); k /= k.sum()
    for ax in (0, 1):
        b = np.pad(a, [(r, r) if i == ax else (0, 0) for i in (0, 1)], "edge"); a = sum(w * (b[i:i + a.shape[0]] if ax == 0 else b[:, i:i + a.shape[1]]) for i, w in enumerate(k))
    return a

def between(a, y, x):
    y, x = np.clip(y, 0, a.shape[0] - 1.001), np.clip(x, 0, a.shape[1] - 1.001); i, j = y.astype(int), x.astype(int); v, u = y - i, x - j
    return (a[i, j] * (1 - u) + a[i, j + 1] * u) * (1 - v) + (a[i + 1, j] * (1 - u) + a[i + 1, j + 1] * u) * v

def nearest(s):
    """For every dot the nearest one that is true, by leaps that get shorter."""
    h, w = s.shape; Y, X = np.mgrid[:h, :w]; by, bx = np.where(s, Y, -9999), np.where(s, X, -9999); d = (by - Y) ** 2. + (bx - X) ** 2; leap = 1 << int(np.ceil(np.log2(max(h, w))))
    while leap >= 1:
        for oy in (-leap, 0, leap):
            for ox in (-leap, 0, leap):
                y2, x2 = np.clip(Y + oy, 0, h - 1), np.clip(X + ox, 0, w - 1); cy, cx = by[y2, x2], bx[y2, x2]; e = (cy - Y) ** 2. + (cx - X) ** 2; m = e < d; d, by, bx = np.where(m, e, d), np.where(m, cy, by), np.where(m, cx, bx)
        leap //= 2
    return by, bx

page, painted, cams = map(pathlib.Path, sys.argv[1:4]); out = pathlib.Path(sys.argv[4]) if len(sys.argv) > 4 else page
N, WIDE, GAP, MEAN = 160, 1024, 10, .55
# Rows of each part, what it was made in, how rough, how deep its relief in millimetres; and the place in the row on the sheet.
HATS = dict(beanie=((29, 12), (.10, .11, .14), .95, 1.3), flatcap=((26, 20), (.115, .095, .070), .95, .35), felt=((20, 24), (.070, .050, .036), .9, .25),
            straw=((20, 24), (.52, .38, .18), .9, .9), souwester=((24, 28), (.42, .24, .035), .42, .45))

def read(f):
    d = f.read_bytes(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); p = g["meshes"][0]["primitives"][0]
    def get(i):
        a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; kind = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]; wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(d, kind, a["count"] * wide, 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, wide)
    return g["meshes"][0]["name"], get(p["attributes"]["POSITION"]).astype(float), get(p["attributes"]["NORMAL"]).astype(float), get(p["indices"]).ravel().astype(int)

def depth(xy, far, tris, high, wide):
    """How far the nearest thing is at each dot."""
    near = np.full((high, wide), np.inf)
    for t in tris:
        a, b, c = xy[t]; x0, y0 = np.maximum(np.floor(xy[t].min(0)).astype(int), 0); x1, y1 = np.ceil(xy[t].max(0)).astype(int) + 1
        x1, y1 = min(x1, wide), min(y1, high); s = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if x0 >= x1 or y0 >= y1 or abs(s) < 1e-9: continue
        X, Y = np.meshgrid(np.arange(x0, x1) + .5, np.arange(y0, y1) + .5); u = ((X - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (Y - a[1])) / s; v = ((b[0] - a[0]) * (Y - a[1]) - (X - a[0]) * (b[1] - a[1])) / s
        inside = (u >= -.01) & (v >= -.01) & (u + v <= 1.01); z = far[t[0]] * (1 - u - v) + far[t[1]] * u + far[t[2]] * v; part = near[y0:y1, x0:x1]; part[inside] = np.minimum(part[inside], z[inside])
    return near

def flat(rows, P):
    """Where each part lies in the picture, and for each dot which place between which points."""
    length = []; at = 0
    for m in rows:
        g = P[at:at + m * N].reshape(m, N, 3); step = np.linalg.norm(np.diff(g, axis=0), axis=2).mean(1); length.append(np.r_[0, np.cumsum(np.maximum(step, 2e-4))]); at += m * N
    high = 1024 if sum(l[-1] for l in length) > .33 else 512; room = high - GAP * (len(rows) + 1); whole = sum(l[-1] for l in length); top = GAP; vs = []
    for l in length: tall = room * l[-1] / whole; vs.append(top + l / l[-1] * tall); top += tall + GAP
    return high, vs

def spread(grid, vs, high):
    """Values at the points, for every dot of the picture (beyond its edge a part goes on as it ends)."""
    img = np.zeros((high, WIDE, grid[0].shape[2])); part = np.full(high, -1); u = (np.arange(WIDE) + .5) / WIDE * N; i = np.floor(u).astype(int) % N; fu = (u - np.floor(u))[:, None]; ys = np.arange(high) + .5
    for k, (g, v) in enumerate(zip(grid, vs)):
        mine = (ys >= v[0] - GAP / 2) & (ys < v[-1] + GAP / 2) if 0 < k < len(vs) - 1 else (ys < v[-1] + GAP / 2) & (ys >= v[0] - GAP) if k == 0 else ys >= v[0] - GAP / 2
        y = np.clip(ys[mine], v[0], v[-1]); r = np.clip(np.searchsorted(v, y, "right") - 1, 0, len(v) - 2); fv = ((y - v[r]) / (v[r + 1] - v[r]))[:, None, None]
        row = lambda r: g[r][:, i] * (1 - fu) + g[r][:, (i + 1) % N] * fu
        img[mine] = row(r) * (1 - fv) + row(r + 1) * fv; part[mine] = k
    return img, part

B = lambda p: np.c_[p[:, 0], -p[:, 2], p[:, 1]]   # as Blender has it
for n_hat, (kind, (rows, made, rough, deep)) in enumerate(HATS.items()):
    name, P, NO, F = read(page / f"mara-hat-{kind}.glb"); assert len(P) == sum(rows) * N, kind
    cut = np.cumsum((0,) + rows) * N; grids = lambda a: [a[cut[k]:cut[k + 1]].reshape(rows[k], N, -1) for k in range(len(rows))]
    high, vs = flat(rows, P); at, part = spread(grids(P), vs, high); no, _ = spread(grids(NO), vs, high); 
    if rows[1] > 12:   # the rows of a brim run outwards: made so, its upper side looks down
        ys = np.arange(high) + .5; upper = (part == 1) & (ys < vs[1][rows[1] // 2 - 1]); no[part == 1] *= 1 if no[upper][..., 1].mean() > 0 else -1
    p, nn = at.reshape(-1, 3), no.reshape(-1, 3); nn = nn / (np.linalg.norm(nn, axis=1, keepdims=True) + 1e-9)
    base = B(P); c = (base.max(0) + base.min(0)) / 2; low = base[:, 2].min(); tris = F.reshape(-1, 3)
    place = np.array(((n_hat - 1) * -.42, 0, .42) if n_hat < 3 else ((n_hat - 3.5) * -.46, 0, 0)); total = np.zeros(len(p)); light = np.zeros(len(p))
    for view, deg in (("front", 0), ("side", 90), ("back", 180)):
        cam = json.load(open(cams / view / "cameras.json"))[view]; M = np.array(cam["world_to_camera"]); im = np.asarray(Image.open(painted / f"{view}.jpg").convert("RGB")) / 255.; H, W = im.shape[:2]; f = cam["lens"] / cam["sensor_height"] * H
        lin = np.where(im <= .04045, im / 12.92, ((im + .055) / 1.055) ** 2.4).mean(2); a = np.radians(deg); R = np.array(((np.cos(a), -np.sin(a), 0), (np.sin(a), np.cos(a), 0), (0, 0, 1)))
        put = lambda q: (B(q) - (c[0], c[1], low)) @ R.T + place
        def see(w): v = w @ M[:3, :3].T + M[:3, 3]; return np.c_[W / 2 + f * v[:, 0] / -v[:, 2], H / 2 - f * v[:, 1] / -v[:, 2]], -v[:, 2]
        xy, far = see(put(P)); near = depth(xy, far, tris, H, W); eye = -M[:3, :3].T @ M[:3, 3]
        solid = np.isfinite(near); rim = gaussian_filter((~solid).astype(float), 1.5) > .03; n0 = np.where(solid, near, 9); rim |= np.maximum.reduce([abs(np.roll(n0, s, ax) - n0) for s in (2, -2) for ax in (0, 1)]) > .02
        for flip in ((1, -1) if view == "side" else (1,)):   # the other side was not painted: it is this one in a mirror
            m = np.array((flip, 1, 1)); mid = np.array((2 * c[0] if flip < 0 else 0, 0, 0)); w = put(p * m + mid); wn = B(nn * m) @ R.T; s, d = see(w); way = eye - w; way /= np.linalg.norm(way, axis=1, keepdims=True); sq = (wn * way).sum(1)
            x, y = s[:, 0] - .5, s[:, 1] - .5; xi, yi = np.clip(np.rint(x).astype(int), 0, W - 1), np.clip(np.rint(y).astype(int), 0, H - 1)
            ok = (sq > .12) & (d < near[yi, xi] + .006) & ~rim[yi, xi]; col = np.log(np.maximum(between(lin, y, x), 1e-3))
            # The light: a smooth function of which way a place faces.
            q = wn; basis = np.c_[np.ones(len(q)), q, q[:, 0] * q[:, 1], q[:, 0] * q[:, 2], q[:, 1] * q[:, 2], q[:, 0] ** 2, q[:, 2] ** 2]; A, t = basis[ok], col[ok]; keep = np.ones(len(t), bool)
            for _ in range(4): k = np.linalg.lstsq(A[keep], t[keep], rcond=None)[0]; off = t - A @ k; keep = abs(off) < 1.8 * np.std(off[keep])
            even = col - basis @ k; weight = np.where(ok, np.maximum(sq, 0) ** 6 + 1e-4, 0) * (.85 if flip < 0 else 1); total += weight; light += weight * np.clip(even, -1.6, .55)
            print(f"{kind:10} {view:5} {'mirror' if flip < 0 else '':6} {ok.mean():.2f} seen, light left {np.std(off[keep]):.2f}")
    seen = (total > 0).reshape(high, WIDE); val = np.where(seen, (light / np.maximum(total, 1e-12)).reshape(high, WIDE), 0.)
    # What nobody painted is what lies nearest to it, in a mirror, within its own part.
    for k in range(len(rows)):
        r = np.where(part == k)[0]; s = np.tile(seen[r], (1, 3)); v = np.tile(val[r], (1, 3))
        if s.any():
            yx = nearest(s); Y, X = np.mgrid[:s.shape[0], :s.shape[1]]; y2, x2 = np.clip(2 * yx[0] - Y, 0, s.shape[0] - 1), np.clip(2 * yx[1] - X, 0, s.shape[1] - 1)
            new = np.where(s[y2, x2], v[y2, x2], v[yx[0], yx[1]]); val[r] = np.where(s, v, new)[:, WIDE:2 * WIDE]
    ys = np.arange(high) + .5; us = (np.arange(WIDE) + .5) / WIDE; there = lambda x: 1 - abs(x % 2 - 1); pick = lambda y, x: between(np.tile(val, (1, 2)), y - .5, x * WIDE - .5); new = val.copy(); frac = np.zeros(high)
    for k in range(len(rows)): r = part == k; frac[r] = np.clip((ys[r] - vs[k][0]) / (vs[k][-1] - vs[k][0]), 0, 1)
    mm = lambda k: np.linalg.norm(np.roll(at, -1, 1) - at, axis=2).sum(1)[part == k].max() * 1e3; tall = lambda k: np.linalg.norm(np.diff(at, axis=0), axis=2).mean(1)[np.where(part == k)[0][:-1]].sum() * 1e3
    rng = np.random.default_rng(7 + n_hat)
    def cloud(coarse, much):   # broad, soft unevenness, the same at both ends of the picture
        n = gaussian_filter(np.tile(rng.normal(size=(high, WIDE)), (1, 3)), coarse)[:, WIDE:2 * WIDE]; return n / n.std() * much
    for k, (src, a, b, c0, c1, how) in STUFF[kind].items():
        r = np.where(part == k)[0]; h = r if rows[k] and not (k and rows[1] > 12) else r; y = frac[h]
        if k and rows[1] > 12: y = .5 - abs(y - .5)   # a brim from below as from above
        Y0, Y1 = (vs[src][0] + c * (vs[src][-1] - vs[src][0]) for c in (c0, c1)); dots = int((b - a) * WIDE * 2); sheet_ = pick(*np.meshgrid(np.linspace(Y0, Y1, int(2 * (Y1 - Y0))), np.linspace(a, b, dots), indexing="ij")); sheet_ -= gaussian_filter(sheet_, 30)
        wide = (b - a) * mm(src)
        if how == "rib":   # the furrow nearest the middle, and the ridge beside it
            line = gaussian_filter(np.repeat(sheet_.mean(0)[None], 3, 0), 3)[1]; low_ = [i for i in range(8, dots - 8) if line[i] == line[i - 8:i + 9].min()]; lo = min(low_, key=lambda i: abs(i - dots / 2)); gaps = np.diff(low_); step = np.median(gaps); hi = int(lo + step / 2); print(kind, k, "furrows", low_, "a rib is %.1f mm wide" % (step / dots * wide))
            sheet_ = sheet_[:, lo:hi + 1]; wide = (hi - lo) / dots * wide; count = 2 * max(1, round(mm(k) / wide / 2)); X = there(us[None] * count + cloud(60, .03)[h]) * (sheet_.shape[1] - 1.01)
            part_of = lambda Y: between(sheet_, Y, X)
        else:
            over = dots // 3; w = np.linspace(0, 1, over); body = sheet_[:, :dots - over].copy(); body[:, :over] = np.sqrt(w) * body[:, :over] + np.sqrt(1 - w) * sheet_[:, dots - over:]; n = body.shape[1]; body = np.c_[body, body[:, :2]]
            count = max(1, round(mm(k) / (n / dots * wide))); X = (us[None] * count * n) % n * np.ones((len(h), 1)); part_of = lambda Y: between(body, Y, X)
        Y = there(y * tall(k) / ((c1 - c0) * tall(src))) * (sheet_.shape[0] - 1.01); new[r] = part_of(np.repeat(Y[:, None], WIDE, 1))
    if kind in SEAMS: near = abs((us * SEAMS[kind] + .5) % 1 - .5) / SEAMS[kind] * mm(0); new[part == 0] -= (.55 * np.exp(-(near / .7) ** 2) - .12 * np.exp(-((near - 2.2) / .9) ** 2))[None]
    if kind == "souwester":   # the rows of stitches round its brim, and creases
        r = np.where(part == 1)[0]; y = ys[r]; under = vs[1][rows[1] // 2 - 1]; y = np.where(y > under, np.maximum(2 * under - y, vs[1][0]), y); mean = pick(np.repeat(y[:, None], 60, 1), np.repeat(np.linspace(.47, .53, 60)[None], len(r), 0)).mean(1); mean -= gaussian_filter(np.repeat(mean[:, None], 2, 1), 25)[:, 0]; new[r] = mean[:, None] * 1.3
    new += cloud(40, .05) + cloud(9, .025)
    val = new; val -= np.median(val[seen]); seen[:] = True
    if kind in RIBBON:
        dark, to = RIBBON[kind]; r = (part == 0) & (frac < to); up = frac[r] * tall(0); edge_ = np.minimum(up, to * tall(0) - up); val[r] = np.log(dark) + (.05 * np.sin(up * 5.2) - .35 * np.exp(-(edge_ / .8) ** 2))[:, None] + cloud(30, .05)[r]
    val -= 0 * np.median(val[seen]); lum = MEAN * np.exp(val)
    # The side that lies on the head, and the brim from below, get less light than what lies open.
    half = rows[1] // 2 if kind != "beanie" else 99; shade = np.ones((high, WIDE))
    if half < 99: ys = np.arange(high) + .5; shade[(part == 1) & (ys > vs[1][half])] = .8
    lum = np.clip(lum * shade, 0, 1); sr = np.where(lum <= .0031308, lum * 12.92, 1.055 * lum ** (1 / 2.4) - .055); Image.fromarray((sr * 255 + .5).astype("u1")).convert("RGB").save(out / f"hat-{kind}.png", optimize=True)
    # Relief: what is brighter than round about stands out.
    wrap = np.tile(val, (1, 3)); fine = gaussian_filter(wrap, .8) - gaussian_filter(wrap, 7); tall = np.clip(fine, -.5, .5) * deep * 1e-3; gy, gx = np.gradient(tall)
    round_ = np.linalg.norm(np.roll(at, -1, 1) - at, axis=2); up = np.linalg.norm(np.diff(at, axis=0, append=at[-1:]), axis=2); up = np.maximum(up, np.median(up) * .3); round_ = np.maximum(round_, np.median(round_) * .3)
    sx, sy = gx[:, WIDE:2 * WIDE] / round_, gy[:, WIDE:2 * WIDE] / up; rel = np.stack([-sx, sy, np.ones_like(sx)], 2); rel /= np.linalg.norm(rel, axis=2, keepdims=True); Image.fromarray(((rel * .5 + .5) * 255 + .5).astype("u1")).save(out / f"hat-{kind}-relief.png", optimize=True)
    print(f"{kind:10} {high} high, {seen.mean():.2f} painted, leans up to {np.degrees(np.arccos(np.percentile(rel[..., 2], 1))):.0f} degrees")
    for who in ("mara", "fisher", "sailor"):
        f = page / f"{who}-hat-{kind}.glb"; name, V, NV, T = read(f); assert len(V) == len(P); vs2 = [v / high for v in vs]; pv, pn, uv, tg, ix, k0 = [], [], [], [], [], 0
        flipped = None
        for k, m in enumerate(rows):   # one column more, for the end of the picture is its beginning
            g, h = V[cut[k]:cut[k + 1]].reshape(m, N, 3), NV[cut[k]:cut[k + 1]].reshape(m, N, 3); round2 = np.roll(g, -1, 1) - np.roll(g, 1, 1); round2 -= h * (round2 * h).sum(2, keepdims=True); round2 /= np.linalg.norm(round2, axis=2, keepdims=True) + 1e-12; bad = np.linalg.norm(round2, axis=2) < .5; round2[bad] = (1, 0, 0)
            along = np.gradient(g, axis=0); hand = np.where((np.cross(h, round2) * along).sum(2) > 0, -1., 1.); hand[:] = 1. if np.median(hand) > 0 else -1.
            more = lambda a: np.concatenate([a, a[:, :1]], 1); pv.append(more(g).reshape(-1, 3)); pn.append(more(h).reshape(-1, 3)); tg.append(np.c_[more(round2).reshape(-1, 3), np.repeat(hand[:, :1], N + 1, 1).reshape(-1)]); uv.append(np.stack(np.broadcast_arrays(np.arange(N + 1)[None] / N, vs2[k][:, None]), 2).reshape(-1, 2))
        # The corners as they were, each in the column it meant.
        t = T.reshape(-1, 3); kp = np.searchsorted(cut, t, "right") - 1; r, col = (t - cut[kp]) // N, (t - cut[kp]) % N; wraps = (col.max(1) - col.min(1)) > N / 2; col = np.where(wraps[:, None] & (col < N / 2), N, col); start = np.array([0] + [m * (N + 1) for m in rows]).cumsum(); ix = (start[kp] + r * (N + 1) + col).astype("<u2" if start[-1] < 65536 else "<u4")
        white = np.full((start[-1], 4), 1., "<f4"); parts = [np.concatenate(a).astype("<f4") for a in (pv, pn, tg, uv)] + [white, ix.ravel()]; assert np.allclose(parts[0][ix.ravel()], V[T])
        byte, views, acc = 0, [], []
        for a, ty in zip(parts, ("VEC3", "VEC3", "VEC4", "VEC2", "VEC4", "SCALAR")):
            views.append(dict(buffer=0, byteOffset=byte, byteLength=a.nbytes)); byte += a.nbytes + (-a.nbytes % 4); acc.append(dict(bufferView=len(acc), componentType={"<f4": 5126, "<u2": 5123, "<u4": 5125}[a.dtype.str], count=a.size if ty == "SCALAR" else len(a), type=ty))
        acc[0]["min"], acc[0]["max"] = parts[0].min(0).tolist(), parts[0].max(0).tolist()
        g = dict(asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)], meshes=[dict(name=name, primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TANGENT=2, TEXCOORD_0=3, COLOR_0=4), indices=5, material=0)])],
                 images=[dict(uri=f"hat-{kind}.png"), dict(uri=f"hat-{kind}-relief.png")], samplers=[dict(magFilter=9729, minFilter=9987, wrapS=10497, wrapT=33071)], textures=[dict(source=0, sampler=0), dict(source=1, sampler=0)],
                 materials=[dict(name="PaintWool", doubleSided=True, normalTexture=dict(index=1), pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=rough, baseColorTexture=dict(index=0), baseColorFactor=[min(m / MEAN, 1.) for m in made] + [1]))], buffers=[dict(byteLength=byte)], bufferViews=views, accessors=acc)
        js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4); raw = b"".join(a.tobytes() + b"\0" * (-a.nbytes % 4) for a in parts); (out / f.name).write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(raw)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(raw), b"BIN\0") + raw)
