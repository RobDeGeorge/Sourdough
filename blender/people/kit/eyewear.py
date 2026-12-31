"""What lies between lid and eyeball: python3 eyewear.py <who> <suit-<who>.npz> <face-<who>.npz> <out.npz> [<shade.png>]
shade: a skin of shadow over the eyeball, darkest under the upper lid (see-through, its picture says how much; u from the inner corner outward, v from the upper rim down).
wet:   the line of tears along the lower lid, and the pink lump in the inner corner (colour in `wet_C`; as smooth as the eye itself).
W: the share of lid_l, lid_r, low_l, low_r (the bones of face.py); nothing turns with the eyeball. All as they are at rest after lidrest.py."""
import pathlib, sys, numpy as np
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True
from PIL import Image; from oneskin import glb; from lidrest import HEADS
ACROSS, DOWN = 28, 9
def rims(X, F, c, side):
    """The opening's upper and lower edge as seen from in front, from corner to corner: on fine upright cuts, the widest gap in the skin."""
    q = X[F]; near = (np.abs(q[:, :, 0] - c[0]).min(1) < .019) & (np.abs(q[:, :, 1] - c[1]).max(1) < .020) & (q[:, :, 2].max(1) < c[2]); q = q[near]; out = []
    for x in np.linspace(-.018, .018, 145) + c[0]:
        t = q[(q[:, :, 0].min(1) < x) & (q[:, :, 0].max(1) > x)]; hit = []
        for i, j in ((0, 1), (1, 2), (2, 0)):
            a, b = t[:, i], t[:, j]; k = (a[:, 0] - x) * (b[:, 0] - x) < 0; s = (x - a[:, 0]) / np.where(k, b[:, 0] - a[:, 0], 1); p = a + (b - a) * s[:, None]; p[~k] = np.nan; hit.append(p)
        e = np.stack(hit, 1); y = e[:, :, 1]; top, low = np.nanargmax(y, 1), np.nanargmin(y, 1); n = np.arange(len(t)); hi, lo = e[n, top], e[n, low]; o = np.argsort(lo[:, 1]); best = None; reach = hi[o[0]]
        for k in o[1:]:
            if lo[k, 1] - reach[1] > (best[0] if best else .0004): best = (lo[k, 1] - reach[1], lo[k], reach)
            if hi[k, 1] > reach[1]: reach = hi[k]
        if best and abs((best[1][1] + best[2][1]) / 2 - c[1]) < .009: out.append((best[1], best[2]))
    u, l = np.array([a for a, _ in out]), np.array([b for _, b in out])
    if side < 0: u, l = u[::-1], l[::-1]   # from the nose outward
    return u, l
def along(P, n):
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; t = np.linspace(0, s[-1], n); Q = np.stack([np.interp(t, s, P[:, k]) for k in range(3)], 1)
    for _ in range(2): Q[1:-1] = (Q[:-2] + 2 * Q[1:-1] + Q[2:]) / 4
    return Q
def out_to(d, c, E):
    """How far the eyeball reaches in the directions d."""
    v = E - c; r = np.linalg.norm(v, axis=1); u = v / r[:, None]; dot = d @ u.T; w = np.exp((dot - 1) * 6000) + 1e-30; return (w * r).sum(1) / w.sum(1)
def grid(a, b, flip):
    i = (np.arange(a - 1)[:, None] * b + np.arange(b - 1)).ravel(); F = np.concatenate([np.c_[i, i + 1, i + b], np.c_[i + 1, i + b + 1, i + b]]); return F[:, ::-1] if flip else F
def normals(P, F):
    n = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); N = np.zeros_like(P); [np.add.at(N, F[:, k], n) for k in range(3)]; return N / (np.linalg.norm(N, axis=1)[:, None] + 1e-12)
def make(who, suit, face):
    d, f = np.load(suit), np.load(face, allow_pickle=True); X = d["P"].astype(float); names = [str(n) for n in f["names"]]; T = d["F"][((X[:, 1] > 1.55) & (X[:, 2] < 0))[d["F"]].all(1)]; got = {k: [] for k in ("shade_P", "shade_N", "shade_U", "shade_F", "shade_W", "wet_P", "wet_N", "wet_C", "wet_F", "wet_W")}
    def add(kind, P, F, W, **more):
        n = sum(map(len, got[kind + "_P"])); got[kind + "_P"].append(P); got[kind + "_N"].append(normals(P, F)); got[kind + "_F"].append(F + n); got[kind + "_W"].append(W); [got[f"{kind}_{k}"].append(v) for k, v in more.items()]
    for e, (s, side) in enumerate((("l", -1), ("r", 1))):
        c = f["middle"][names.index("lid_" + s)]; E = glb(HEADS / f"{who}.glb", f"Eye_{e}")[0]; u, l = rims(X, T, c, side); print(who, s, "opening %.1f mm wide, %.1f high" % (np.linalg.norm(u[-1] - u[0]) * 1e3, (u - l)[:, 1].max() * 1e3)); u, l = along(u, ACROSS), along(l, ACROSS)
        # Rims meet at both corners. The skin of shadow goes a little behind either lid.
        t = np.linspace(-.16, 1.06, DOWN)[None, :, None]; A = u[:, None] * (1 - t) + l[:, None] * t; D = (A - c).reshape(-1, 3); D /= np.linalg.norm(D, axis=1)[:, None]; P = c + D * (out_to(D, c, E) + .00022)[:, None]
        W = np.zeros((len(P), 4)); v = np.clip(t, 0, 1).ravel(); W[:, e] = np.tile(1 - v, ACROSS); W[:, 2 + e] = np.tile(v, ACROSS); F = grid(ACROSS, DOWN, side > 0)
        if (normals(P, F) * D).sum(1).mean() < 0: F = F[:, ::-1]
        add("shade", P, F, W, U=np.stack([np.repeat(np.linspace(0, 1, ACROSS), DOWN), np.tile(np.clip(t, 0, 1).ravel(), ACROSS)], 1))
        # Tears: a hollow fillet, from the lid's edge to the ball.
        D = l - c; D /= np.linalg.norm(D, axis=1)[:, None]; up = np.array((0, 1., 0)) - D * D[:, 1:2]; up /= np.linalg.norm(up, axis=1)[:, None]; ball = out_to(D, c, E); lid = np.maximum(np.linalg.norm(l - c, axis=1), ball + .0003); thin = np.sin(np.linspace(0, np.pi, ACROSS)) ** .5; ring = []
        for k in range(5): a = k / 4 * np.pi / 2; r = ball + .00005 + (lid - ball) * (1 - np.sin(a)); ring.append(c + D * r[:, None] + up * ((-.00015 + .00085 * (1 - np.cos(a))) * thin)[:, None])
        P = np.stack(ring, 1).reshape(-1, 3); F = grid(ACROSS, 5, False)
        if (normals(P, F) @ np.array((0, 1., -1))).mean() < 0: F = F[:, ::-1]
        W = np.zeros((len(P), 4)); W[:, 2 + e] = 1; add("wet", P, F, W, C=np.tile((.52, .27, .23), (len(P), 1)))
        # The lump in the inner corner.
        nose = (u[0] + l[0]) / 2; inner = nose + (u[4] + l[4] - u[0] - l[0]) / 2 * .12; a, b = np.meshgrid(np.linspace(0, np.pi, 9), np.linspace(0, 2 * np.pi, 13), indexing="ij"); S = np.stack([np.cos(a), np.sin(a) * np.cos(b), np.sin(a) * np.sin(b)], -1).reshape(-1, 3)
        x = nose - inner; x /= np.linalg.norm(x); z = inner - c; z -= x * (z @ x); z /= np.linalg.norm(z); y = np.cross(z, x); high = np.clip(np.linalg.norm(u[3] - l[3]) * .42, .0009, .0016); P = inner - z * .0007 + S[:, :1] * x * .0019 + S[:, 1:2] * y * high * (1 - .35 * S[:, :1]) + S[:, 2:] * z * .0011; F = grid(9, 13, False)
        if (normals(P, F) * (P - P.mean(0))).sum(1).mean() < 0: F = F[:, ::-1]
        add("wet", P, F, np.zeros((len(P), 4)), C=np.tile((.50, .235, .195), (len(P), 1)))
    return {k: np.concatenate(v) for k, v in got.items()}
def shade(size=(64, 64)):
    """How much light the lids take: most right under the upper one, some in the corners, a breath above the lower."""
    u, v = np.meshgrid(np.linspace(0, 1, size[0]), np.linspace(0, 1, size[1])); a = .58 * np.exp(-(v / .27) ** 1.4) + .13 * np.exp(-((1 - v) / .10) ** 1.2); a = 1 - (1 - a) * (1 - .42 * np.exp(-(u / .10) ** 1.4)) * (1 - .36 * np.exp(-((1 - u) / .10) ** 1.4))
    return Image.fromarray((np.dstack([np.tile(np.array((58, 30, 24)) / 255., (*a.shape, 1)), np.clip(a, 0, .85)]) * 255 + .5).astype("u1"), "RGBA")
if __name__ == "__main__":
    m = make(*sys.argv[1:4]); np.savez(sys.argv[4], **m); print(sys.argv[1], "triangles", len(m["shade_F"]) + len(m["wet_F"]), "finite", all(np.isfinite(v).all() for v in m.values()))
    if len(sys.argv) > 5: shade().save(sys.argv[5])
