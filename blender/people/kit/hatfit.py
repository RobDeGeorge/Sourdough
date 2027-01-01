"""The five hats on a bare head made anew: python3 hatfit.py <page folder> [picture to look at]
Writes mara2-hat-<kind>.glb beside mara2.glb. The older ones (hats.py) were made with room for hair, for heads that are no longer
worn, and stood off the new ones all round. Here they lie on the skin, and the game carries them over to every other new head
(`Follows::Own`). Same rows of points as the painted ones (hatpaint.py): their pictures and how those lie come from there."""
import json, pathlib, struct, sys
import numpy as np

page = pathlib.Path(sys.argv[1]); N = 160; EYES = 1.604
def parts_of(f):
    d = f.read_bytes(); n = struct.unpack("<I", d[12:16])[0]; return json.loads(d[20:20 + n]), bytearray(d[28 + n:])
def array(g, raw, i):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; kind = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]; wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    return np.ndarray((a["count"], wide), kind, raw, v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", wide * np.dtype(kind).itemsize), np.dtype(kind).itemsize))
g0, raw0 = parts_of(page / "mara2.glb"); HEAD = array(g0, raw0, g0["meshes"][0]["primitives"][0]["attributes"]["POSITION"]).astype(float); FACES = array(g0, raw0, g0["meshes"][0]["primitives"][0]["indices"]).reshape(-1, 3).astype(int)
P = HEAD[(HEAD[:, 1] > EYES - .07) & ~((abs(HEAD[:, 0]) > .0745) & (HEAD[:, 1] < EYES + .010)) & ~((HEAD[:, 1] < EYES + .010) & (HEAD[:, 2] < .0))]   # without ears and face
TOP = P[:, 1].max(); high = P[P[:, 1] > EYES + .045]; mid = np.array((0, EYES + .006, (high[:, 2].min() + high[:, 2].max()) / 2)); Q = P - mid; far = np.linalg.norm(Q, axis=1); U = Q / far[:, None]
sm = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1)); mix = lambda a, b, t: a + (b - a) * t
th = np.linspace(0, 2 * np.pi, N, endpoint=False); ahead, side = np.cos(th), np.sin(th)   # 0: straight ahead, along -z
def skull(e):
    d = np.stack([np.cos(e) * side, np.sin(e) * np.ones(N), -np.cos(e) * ahead], 1); c = d @ U.T; near = np.where(c > .985, (c - .985) * far[None], 0); s = near.sum(1); r = np.where(s > 1e-6, (near * far[None]).sum(1) / np.maximum(s, 1e-9), np.nan)
    r = np.interp(np.arange(N), np.where(~np.isnan(r))[0], r[~np.isnan(r)], period=N); k = np.exp(-np.linspace(-2, 2, 13) ** 2); return d, np.convolve(np.r_[r[-6:], r, r[:6]], k / k.sum(), "valid")
rim = lambda front, sides, back: np.where(ahead > 0, mix(sides, front, ahead ** 2), mix(sides, back, ahead ** 2)) + EYES
def dome(low, rows, lift):   # lift(u) -> how far off the skin; u 0 at the rim, 1 on the crown
    e0 = np.arctan2(low - mid[1], .088); out = []
    for u in rows: d, r = skull(mix(e0, np.pi / 2, u)); up = lift(u) * np.ones(N); out.append(mid + d * (r + mix(up, up.mean(), sm(.80, .99, u)))[:, None])
    return np.array(out)
wob = lambda x, y, s: (lambda r: sum(np.sin(x * r.integers(1, 7) + y * r.uniform(8, 60) + r.uniform(0, 6)) for _ in range(5)) / 5)(np.random.default_rng(s))
def brim(edge, out, drop, n, thick):
    flat = edge - mid; flat[:, 1] = 0; way = flat / np.linalg.norm(flat, axis=1, keepdims=True); ks = np.linspace(0, 1, n); up = [edge + way * (out * k)[:, None] + np.stack([0 * th, drop(k) * np.ones(N), 0 * th], 1) for k in ks]
    return np.array(up + [p - (0, thick * min(1, 3 * (1 - k) + .3), 0) for p, k in zip(up[::-1], ks[::-1])])
ROOM = .0045
def outside(rows, room=.0032, soft=.0016):   # no point nearer to the skin than this, seen from the middle of the skull: where the crown is pinched, dented or grows narrower it lay up to 7 mm inside
    near = FACES[(HEAD[FACES][:, :, 1] > EYES - .02).any(1)]; a, b, c = (HEAD[near[:, i]] - mid for i in range(3)); e1, e2 = b - a, c - a; q = np.cross(-a, e1); out = rows.copy()
    for i in np.ndindex(rows.shape[:2]):
        v = rows[i] - mid; r = np.linalg.norm(v); d = v / r; h = np.cross(d, e2); det = (e1 * h).sum(1); ok = abs(det) > 1e-14; inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        u, w, t = (-a * h).sum(1) * inv, (q @ d) * inv, (e2 * q).sum(1) * inv; hit = ok & (u >= -1e-6) & (w >= -1e-6) & (u + w <= 1 + 1e-6) & (t > 0)
        if hit.any(): least = t[hit].max() + room; out[i] = mid + d * (least + soft * np.logaddexp(0, (r - least) / soft))
    return out
def beanie():
    low = rim(.040, .004, -.030); rib = .0008 * abs(np.sin(th * 23)); us = np.r_[np.linspace(0, .9, 26), .95, .985, 1.]; cu = np.linspace(-.005, .285, 12)
    return [dome(low, us, lambda u: ROOM + rib + .007 * sm(.5, .95, u) * (1 - .5 * ahead) + .0008 * wob(th, u, 3)), dome(low, cu, lambda u: (lambda t: ROOM - .003 * (1 - sm(0, .15, t)) + .0052 * np.sin(t * np.pi) ** .45 + rib * 1.3)(np.clip((u + .005) / .29, 0, 1)))]
def flatcap():   # low, drawn forward over a short narrow peak; beside the peak its edge closes on the head, and what would be peak there hides inside
    low = rim(.040, .010, -.018); us = np.r_[np.linspace(0, .9, 24), .96, 1.]; full = lambda u: np.sin(np.clip(u, 0, 1) * np.pi) ** .7; peak = sm(.60, .86, ahead)
    body = dome(low, us, lambda u: ROOM - .0030 * (1 - sm(0, .035, u)) * (1 - peak) + full(u) * (.0035 + .005 * abs(side) * sm(.1, .5, u)) + .034 * np.clip(ahead, 0, 1) ** 1.6 * sm(.0, .10, u) * sm(.62, .10, u) + .0009 * wob(th, u, 2))
    e = dome(low, [.01], lambda u: ROOM + .001)[0]; hidden = dome(low, [.09], lambda u: .0025)[0]; e = mix(hidden, e, sm(0, .25, peak)[:, None])
    return [body, brim(e, .050 * peak, lambda k: -.020 * k ** 1.4 * sm(.60, .9, ahead) - .010 * k * side ** 2 * sm(.6, .8, ahead), 10, .0035)]
def crowned(tall, wide, front, back, straw):
    low = rim(.036, .012, -.006); e0 = dome(low, [0], lambda u: ROOM)[0]; c = np.array((0, mid[2])); rows = []; pinch = 0 * th if straw else sum(np.exp(-((((th - a) + np.pi) % (2 * np.pi) - np.pi) / .27) ** 2) for a in (.62, -.62))
    for h in np.linspace(0, 1, 14):
        q = e0.copy(); q[:, [0, 2]] = c + (q[:, [0, 2]] - c) * (1 - (.07 if straw else .12) * h ** 1.5 - .05 * sm(.8, 1, h) - .15 * pinch * sm(.35, .95, h))[:, None]; q[:, 1] = mix(e0[:, 1], TOP + tall + (0 if straw else .007 * ahead) - .004 * sm(.85, 1, h), h); rows.append(q)
    for q in rows[1:]:   # nowhere inside the skull, which bulges behind where a crown grows narrower
        way = np.arctan2(q[:, 0], q[:, 2] - c[1]); near = HEAD[(abs(HEAD[:, 1] - q[:, 1].mean()) < .009)]
        if len(near) < 30: continue
        a = np.arctan2(near[:, 0], near[:, 2] - c[1]); o = np.argsort(a); wide_ = np.interp(way, a[o], np.hypot(near[:, 0], near[:, 2] - c[1])[o], period=2 * np.pi); ker = np.exp(-np.linspace(-2, 2, 13) ** 2); wide_ = np.convolve(np.r_[wide_[-6:], wide_, wide_[:6]], ker / ker.sum(), "valid") + .004
        here = np.hypot(q[:, 0], q[:, 2] - c[1]); more = np.maximum(here, wide_) / here; q[:, 0] *= more; q[:, 2] = c[1] + (q[:, 2] - c[1]) * more
    last = rows[-1]
    for k in (.92, .8, .6, .4, .2, .0005):
        q = last.copy(); q[:, [0, 2]] = c + (last[:, [0, 2]] - c) * k; dent = 0 if straw else .020 * np.exp(-(q[:, 0] / .022) ** 2) * sm(1, .7, k) * (1 + .25 * np.clip(-(q[:, 2] - c[1]) / .08, -1, 1)); q[:, 1] = mix(last[:, 1].mean(), last[:, 1], k) + (.003 if straw else .007) * (1 - k ** 3) - dent; rows.append(q)
    out = wide * (1 + front * np.clip(ahead, 0, 1) + back * np.clip(-ahead, 0, 1)); lift = .012 if not straw else .002
    crown = outside(np.array(rows)); return [crown, brim(crown[0], out, lambda k: lift * abs(side) ** 3 * k ** 2 - .010 * k ** 1.3 * np.clip(ahead, 0, 1) + .004 * k * np.clip(-ahead, 0, 1), 12, .0022)]
def souwester():
    low = rim(.040, .010, -.022); us = np.r_[np.linspace(0, .92, 22), .97, 1.]; seam = abs(np.sin(th * 3)); body = dome(low, us, lambda u: ROOM + .005 * np.sin(u * np.pi) - .0012 * np.exp(-(seam / .07) ** 2))
    e = dome(low, [0.], lambda u: ROOM + .0005)[0]; out = .036 + .012 * np.clip(ahead, 0, 1) + .050 * sm(.1, 1, -ahead); return [body, brim(e, out, lambda k: -k * out * mix(.42, .95, sm(0, 1, -ahead)), 14, .0022)]
made = dict(beanie=beanie(), flatcap=flatcap(), felt=crowned(.010, .058, .10, .0, False), straw=crowned(.006, .068, .05, .05, True), souwester=souwester()); seen = {}
for kind, rows in made.items():
    g, raw = parts_of(page / f"mara-hat-{kind}.glb"); at = g["meshes"][0]["primitives"][0]["attributes"]; pos, nor, tan, uv, ix = (array(g, raw, i) for i in (at["POSITION"], at["NORMAL"], at["TANGENT"], at["TEXCOORD_0"], g["meshes"][0]["primitives"][0]["indices"]))
    assert sum(len(r) for r in rows) * (N + 1) == len(pos), kind; k = 0; tri = ix.reshape(-1, 3)
    for n, r in enumerate(rows):
        m = len(r); round_ = np.roll(r, -1, 1) - np.roll(r, 1, 1); along = np.gradient(r, axis=0); brims = n == 1 and kind != "beanie"
        if brims: along[m // 2 - 1] = r[m // 2 - 1] - r[m // 2 - 2]; along[m // 2] = r[m // 2 + 1] - r[m // 2]
        nn = np.cross(round_, along); nn /= np.linalg.norm(nn, axis=2, keepdims=True) + 1e-12
        flip = np.ones((m, 1, 1))
        if brims: flip = np.concatenate([np.repeat(np.sign(nn[1:m // 2, :, 1].mean(0))[None], m // 2, 0), np.repeat(-np.sign(nn[m // 2:-1, :, 1].mean(0))[None], m - m // 2, 0)])[..., None]   # above up, below down, also where it is turned inwards
        else: flip[:] = np.sign(((r - mid) * nn).sum(2).mean())
        nn = nn * flip; flat = np.linalg.norm(nn, axis=2) < .5; nn[flat] = (0, 1, 0)
        t = round_ - nn * (round_ * nn).sum(2, keepdims=True); t /= np.linalg.norm(t, axis=2, keepdims=True) + 1e-12; t[np.linalg.norm(t, axis=2) < .5] = (1, 0, 0)
        # The picture's height grows along the rows, its relief was made with up as less height.
        hand = np.where((np.cross(nn, t) * along).sum(2) > 0, -1., 1.); more = lambda a: np.concatenate([a, a[:, :1]], 1).reshape(m * (N + 1), -1); s = slice(k, k + m * (N + 1))
        pos[s], nor[s], tan[s] = more(r), more(nn), np.c_[more(t), more(hand[..., None])]; k += m * (N + 1)
    f = np.cross(pos[tri[:, 1]] - pos[tri[:, 0]], pos[tri[:, 2]] - pos[tri[:, 0]]); half = (f * nor[tri].mean(1)).sum(1); whose = (tri.min(1) >= len(rows[0]) * (N + 1)).astype(int); strip = whose * 1000 + (tri % (N + 1)).min(1); total = np.bincount(strip, half, 2000); wrong = total[strip] < 0; tri[wrong] = tri[wrong][:, ::-1]   # a strip from seam to edge as a whole, or the edge is torn into dashes
    a = g["accessors"][at["POSITION"]]; a["min"], a["max"] = pos.min(0).tolist(), pos.max(0).tolist(); js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4)
    (page / f"mara2-hat-{kind}.glb").write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(raw)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(raw), b"BIN\0") + bytes(raw)); print("HAT", kind, pos.min(0).round(3), pos.max(0).round(3), "turned", int(wrong.sum())); seen[kind] = (pos.copy(), tri.astype(int))
if len(sys.argv) > 2:   # gray, from ahead and from the side
    from PIL import Image
    S = 420; line = []
    for kind, (p, t) in seen.items():
        V = np.concatenate([HEAD, p]); F = np.concatenate([FACES, t + len(HEAD)]); mine = np.arange(len(F)) >= len(FACES); both = []
        for ax, sign in ((0, -1), (2, 1)):
            deep = V[:, 2] * -1 if ax == 0 else V[:, 0]; x = (V[:, ax] * sign + (0 if ax == 0 else -.0)) / .40 * S + S / 2; y = (1.79 - V[:, 1]) / .40 * S; fn = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); fn /= np.linalg.norm(fn, axis=1, keepdims=True) + 1e-12
            look = np.array((0, 0, -1.) if ax == 0 else (1., 0, 0)); light = look * .8 + (.25, .55, -.2); fn *= np.sign(fn @ look)[:, None] + 1e-9; br = np.clip(fn @ light, 0, 1) * 170 + 50; img = np.full((S, S, 3), 128, "u1"); z = np.full((S, S), -9.)
            w = np.random.default_rng(1).dirichlet((1, 1, 1), 14)
            for b in np.r_[w, np.eye(3)]:
                X, Y, D = (F_ @ b for F_ in (x[F], y[F], deep[F])); X, Y = X.astype(int), Y.astype(int); ok = (X >= 0) & (Y >= 0) & (X < S) & (Y < S); o = np.where(ok)[0]; o = o[np.argsort(D[o])]; o = o[D[o] > z[Y[o], X[o]]]; z[Y[o], X[o]] = D[o]; img[Y[o], X[o]] = (br[o, None] * np.where(mine[o, None], (1, .85, .6), (1, 1, 1))).astype("u1")
            both.append(img)
        line.append(np.concatenate(both))
    Image.fromarray(np.concatenate(line, 1)).save(sys.argv[2])
