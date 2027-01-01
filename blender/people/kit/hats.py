"""Hats for the heads of the page, each fitted over its own skull with room for flat hair: python3 hats.py <who> [folder]
writes <who>-hat-<kind>.glb. No Blender: a hat is rows of points round the head from the rim to the crown, and its brim."""
import json, struct, sys, pathlib; import numpy as np
W = pathlib.Path.home() / "mindtide-work/jr-review/assets/things/people/page"; WHO = sys.argv[1]; OUT = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else W; EYES = 1.600
def head():
    d = (W / f"{WHO}.glb").read_bytes(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); a = g["accessors"][g["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]; v = g["bufferViews"][a["bufferView"]]
    return np.ndarray((a["count"], 3), "<f4", d, 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", 12), 4)).astype(float)
P = head(); P = P[(P[:, 1] > EYES - .02) & ~((np.abs(P[:, 0]) > .074) & (P[:, 1] < EYES + .025))]   # without ears
TOP = P[:, 1].max(); mid = np.array((0, EYES + .010, (P[P[:, 1] > EYES + .045][:, 2].min() + P[P[:, 1] > EYES + .045][:, 2].max()) / 2)); Q = P - mid; far = np.linalg.norm(Q, axis=1); U = Q / far[:, None]
sm = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1)); mix = lambda a, b, t: a + (b - a) * t
N = 160; th = np.linspace(0, 2 * np.pi, N, endpoint=False); ahead = np.cos(th); side = np.sin(th)   # 0: straight ahead, along -z
def skull(e):   # how far the skin is from the middle at elevation e (one for every way round), as a cloth over it would lie
    d = np.stack([np.cos(e) * side, np.sin(e), -np.cos(e) * ahead], 1); c = d @ U.T; near = np.where(c > .985, (c - .985) * far[None], 0); r = (near * far[None]).sum(1) / np.maximum(near.sum(1), 1e-9); r = np.where(near.sum(1) > 1e-6, r, .095)
    k = np.exp(-np.linspace(-2, 2, 13) ** 2); k /= k.sum(); return d, np.convolve(np.r_[r[-6:], r, r[:6]], k, "valid")
def rim(front, sides, back): return np.where(ahead > 0, mix(sides, front, ahead ** 2), mix(sides, back, ahead ** 2)) + EYES - .010
def dome(low, rows, lift):   # lift(u, xyz) -> how far off the skull; u 0 at the rim, 1 on the crown
    e0 = np.arctan2(low - mid[1], .088); out = []
    for u in rows: e = mix(e0, np.pi / 2, u); d, r = skull(e); up = lift(u, d) * np.ones(N); out.append(mid + d * (r + mix(up, up.mean(), sm(.80, .99, u)))[:, None])   # one height where all rows meet, or a flap stands up there
    return np.array(out)
def sheet(rows): m = len(rows); i = np.arange(N); j = (i + 1) % N; return np.concatenate([np.concatenate([np.c_[a * N + i, a * N + j, a * N + N + j], np.c_[a * N + i, a * N + N + j, a * N + N + i]]) for a in range(m - 1)])
parts = []
def put(rows, tint):   # rows (m, N, 3) of points, tint (m, N) or (m, N, 3)
    rows = np.asarray(rows); t = np.asarray(tint, float); t = t[..., None] * np.ones(3) if t.ndim == 2 else t; parts.append((rows.reshape(-1, 3), sheet(rows), t.reshape(-1, 3)))
def wob(x, y, s): r = np.random.default_rng(s); return sum(np.sin(x * r.integers(1, 7) + y * r.uniform(8, 60) + r.uniform(0, 6)) for _ in range(5)) / 5
def write(kind, made, rough):
    global parts; V, F, C, k = [], [], [], 0
    for v, f, c in parts: V.append(v); F.append(f + k); C.append(c); k += len(v)
    V, F, C = np.concatenate(V), np.concatenate(F), np.concatenate(C); parts = []; n = np.zeros_like(V); f = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); [np.add.at(n, F[:, i], f) for i in range(3)]; n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    if ((V - mid) * n).sum() < 0: n, F = -n, F[:, ::-1]
    C = np.c_[np.clip(C * made, 0, 1), np.ones(len(C))]; bufs = [V.astype("<f4"), n.astype("<f4"), C.astype("<f4"), F.astype("<u4").ravel()]; at, views = 0, []
    for b in bufs: views.append(dict(buffer=0, byteOffset=at, byteLength=b.nbytes)); at += b.nbytes
    acc = [dict(bufferView=i, componentType=5126, count=len(V), type=t) for i, t in enumerate(("VEC3", "VEC3", "VEC4"))] + [dict(bufferView=3, componentType=5125, count=F.size, type="SCALAR")]; acc[0]["min"], acc[0]["max"] = V.min(0).tolist(), V.max(0).tolist()
    g = dict(asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name="Hat_" + kind.title())], meshes=[dict(name="Hat_" + kind.title(), primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, COLOR_0=2), indices=3, material=0)])], materials=[dict(name="PaintWool", doubleSided=True, pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=rough))], buffers=[dict(byteLength=at)], bufferViews=views, accessors=acc)
    js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4); raw = b"".join(b.tobytes() for b in bufs); (OUT / f"{WHO}-hat-{kind}.glb").write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(raw)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(raw), b"BIN\0") + raw); print("HAT", WHO, kind, len(F), "triangles")
ROOM = .0125
def beanie():   # knitted, a turned-up edge, soft at the crown
    low = rim(.052, .030, .004); rib = lambda k: .0009 * np.abs(np.sin(th * k)); us = np.r_[np.linspace(0, .9, 26), .95, .985, 1.]
    body = dome(low, us, lambda u, d: ROOM + rib(40) + .005 * sm(.55, .9, u) * (1 - .6 * ahead) + .0012 * wob(th, u, 3)); put(body, [(1 - .30 * np.abs(np.cos(th * 40)) ** 6) * (1 + .06 * wob(th, u, 5)) * mix(.8, 1, sm(.2, .34, u)) for u in us])
    cu = np.linspace(-.005, .285, 12); put(dome(low, cu, lambda u, d: ROOM + .0052 * np.sin(np.clip((u + .005) / .29, 0, 1) * np.pi) ** .35 + rib(40) * 1.5), [(1.08 - .38 * np.abs(np.cos(th * 40)) ** 6) * mix(.72, 1, np.sin(np.clip((u + .005) / .29, .04, .96) * np.pi) ** .5) for u in cu]); write("beanie", (.10, .11, .14), .95)
def brim(edge, out, drop, n=12, thick=.0022):   # from the rim outwards: out(th) wide, drop(k) down along the way
    flat = edge - mid; flat[:, 1] = 0; way = flat / np.linalg.norm(flat, axis=1, keepdims=True); ks = np.linspace(0, 1, n); up = [edge + way * (out * k)[:, None] + np.stack([0 * th, drop(k) * np.ones(N), 0 * th], 1) for k in ks]; under = [p - (0, thick, 0) for p in up[::-1]]; return np.array(up + under)
def crowned(kind, tall, wide, front, back, made, straw=False):   # felt or straw: a stiff crown with a band, a brim all round
    low = rim(.058, .036, .018); e0 = dome(low, [0], lambda u, d: ROOM + .001)[0]; c = mid * (1, 0, 1); rows, tint = [], []; hs = np.r_[np.linspace(0, 1, 14)]
    for h in hs: q = e0.copy(); q[:, [0, 2]] = c[[0, 2]] + (q[:, [0, 2]] - c[[0, 2]]) * (1 - .13 * h ** 1.5 - .05 * sm(.8, 1, h)); q[:, 1] = mix(e0[:, 1], TOP + tall - .004 * sm(.85, 1, h), h); rows.append(q); tint.append(np.where(h < .24, .34, 1.) * np.ones(N))
    last = rows[-1]
    for k in (.92, .8, .6, .4, .2, .02):
        q = last.copy(); q[:, [0, 2]] = c[[0, 2]] + (last[:, [0, 2]] - c[[0, 2]]) * k; dent = 0 if straw else .020 * np.exp(-(q[:, 0] / .022) ** 2) * sm(1, .75, k); q[:, 1] = last[:, 1] + .006 * (1 - k ** 3) - dent; rows.append(q); tint.append((1 - 12 * dent) * np.ones(N))
    grain = (lambda a: a * (1 + .16 * np.sin(np.arange(len(a))[:, None] * 2.6) * np.sign(np.sin(th * 60)) + .05 * wob(th, 1., 4))) if straw else (lambda a: a * (1 + .05 * wob(th, 2., 6))); put(rows, grain(np.array(tint)))
    out = wide * (1 + front * np.clip(ahead, 0, 1) + back * np.clip(-ahead, 0, 1)); b = brim(e0, out, lambda k: .010 * np.abs(side) ** 3 * k ** 2 - .012 * k * (1 - np.abs(side) ** 3)); put(b, grain(np.r_[np.linspace(.62, 1, 12), np.linspace(.6, .45, 12)][:, None] * np.ones(N))); write(kind, made, .9)
def flatcap():   # tweed, close at the sides and the back, its cloth drawn forward over a short stiff peak
    low = rim(.054, .036, .012); us = np.r_[np.linspace(0, .9, 24), .96, 1.]; full = lambda u: np.sin(np.clip(u, 0, 1) * np.pi) ** .6
    twill = lambda u: 1 + .16 * np.sign(np.sin(th * 46 + u * 60)) + .10 * wob(th, u, 8); put(dome(low, us, lambda u, d: ROOM + full(u) * (.0025 + .024 * np.clip(ahead, 0, 1) ** 1.5 * sm(.62, .12, u)) + .0012 * wob(th, u, 2)), [twill(u) * mix(.6, 1, sm(0, .12, u)) for u in us])
    e = dome(low, [.02], lambda u, d: ROOM + .002)[0]; out = .056 * sm(.45, .80, ahead); put(brim(e, out, lambda k: -.022 * k ** 1.3 * sm(.45, .9, ahead), 10, .0035), np.array([twill(k) * .85 for k in np.linspace(0, 1, 20)])); write("flatcap", (.115, .095, .070), .95)
def souwester():   # oiled cloth, seams over the crown, long at the neck
    low = rim(.060, .034, .006); us = np.r_[np.linspace(0, .92, 22), .97, 1.]; seam = np.abs(np.sin(th * 3)) ; put(dome(low, us, lambda u, d: ROOM + .004 * np.sin(u * np.pi) - .0016 * np.exp(-(seam / .07) ** 2)), [(1 - .35 * np.exp(-(seam / .06) ** 2)) * (1 + .05 * wob(th, u, 9)) * np.ones(N) for u in us])
    e = dome(low, [.0], lambda u, d: ROOM + .0005)[0]; out = .040 + .012 * np.clip(ahead, 0, 1) + .062 * sm(.1, 1, -ahead); line = np.array([1 - .3 * (abs((k * 5) % 1 - .5) < .12) for k in np.linspace(0, 1, 14)]); put(brim(e, out, lambda k: -k * out * mix(.42, .85, sm(0, 1, -ahead)), 14), np.r_[line, line[::-1] * .6][:, None] * np.ones(N)); write("souwester", (.42, .24, .035), .42)
beanie(); flatcap(); souwester(); crowned("felt", .030, .062, .12, .0, (.070, .050, .036)); crowned("straw", .022, .085, .05, .05, (.52, .38, .18), True)
