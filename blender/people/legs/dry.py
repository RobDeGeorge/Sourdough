"""The garments without Blender: shaped, bent and drawn grey by the processor, to find tears early. dry.py <out.png> [names]"""
import sys, types, pathlib; H = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(H), str(H / "lib")]; sys.dont_write_bytecode = True
for n in ("bpy", "bmesh"): sys.modules[n] = types.ModuleType(n)
import numpy as np, sculpt
from PIL import Image, ImageDraw
GOT = {}
def kit(s, name, b, dye, base, material, faces):
    P, Q = sculpt._skin(b); P = s.lo + P * s.step; e = P[Q]; N = np.cross(e[:, 2] - e[:, 0], e[:, 3] - e[:, 1]); vn = np.zeros_like(P); [np.add.at(vn, Q[:, k], N) for k in range(4)]; vn /= np.linalg.norm(vn, axis=1)[:, None] + 1e-12
    import bottoms as B
    share = None; c1 = dye(P, vn, base, 1.); c2 = dye(P, vn, base * 2, 1.); lo, hi = dye(P, vn, base, 0.), dye(P, vn, base, 2.); share = (c2.sum(1) - c1.sum(1)) / np.maximum(c1.sum(1), 1e-6)
    parts = np.arange(len(P))   # how many separate pieces: a tear or a crumb shows as one more
    while True:
        m = parts[Q].min(1); new = parts.copy(); [np.minimum.at(new, Q[:, k], m) for k in range(4)]; new = new[new]
        if (new == parts).all(): break
        parts = new
    ids, many = np.unique(parts, return_counts=True); print(name, len(Q) * 2, "triangles before thinning,", len(ids), "pieces", sorted(many)[::-1][:8], "dye %.2f..%.2f mean %.2f" % (share.min(), share.max(), share.mean()), "wear %.2f..%.2f" % ((hi.sum(1) / lo.sum(1)).min(), (hi.sum(1) / lo.sum(1)).max()), flush=True); GOT[name] = P, Q, c1; return name
import bottoms, rig
def matrices(thigh=(0, 0), out=(0, 0), knee=(0, 0), foot=(0, 0), toe=(0, 0), hips=(0, 0, 0), lean=0.):   # as rig.pose, without mathutils
    def rot(ax, d): c, s = np.cos(np.radians(d)), np.sin(np.radians(d)); M = np.eye(4); i, j = {"X": (1, 2), "Y": (2, 0), "Z": (0, 1)}[ax]; M[i, i] = M[j, j] = c; M[i, j], M[j, i] = -s, s; return M
    def half(R):   # half a turn about the same axis
        t = np.arccos(np.clip((np.trace(R[:3, :3]) - 1) / 2, -1, 1))
        if t < 1e-6: return np.eye(4)
        a = np.array((R[2, 1] - R[1, 2], R[0, 2] - R[2, 0], R[1, 0] - R[0, 1])) / (2 * np.sin(t)); K = np.array(((0, -a[2], a[1]), (a[2], 0, -a[0]), (-a[1], a[0], 0))); M = np.eye(4); M[:3, :3] += np.sin(t / 2) * K + (1 - np.cos(t / 2)) * K @ K; return M
    def about(p, up, R): T = np.eye(4); T[:3, 3] = p; I = np.eye(4); I[:3, 3] = -np.array(p); return up @ T @ R @ I
    S0 = np.eye(4); S0[:3, 3] = hips; M = dict(hips=about((0, -.005, .93), S0, rot("X", -lean)))
    for i, k in enumerate((-1, 1)):
        n = rig.S[k]; R = rot("Z", k * out[i]) @ rot("X", thigh[i]) if thigh[i] > 30 else rot("X", thigh[i]) @ rot("Y", -k * out[i]); M[f"thigh_half_{n}"] = about(rig.HIP[k], M["hips"], half(R)); T = M[f"thigh_{n}"] = about(rig.HIP[k], M["hips"], R); M[f"shin_half_{n}"] = about(rig.KNEE[k], T, rot("X", -knee[i] / 2)); s = M[f"shin_{n}"] = about(rig.KNEE[k], T, rot("X", -knee[i])); f = M[f"foot_{n}"] = about(rig.ANK[k], s, rot("X", foot[i])); M[f"toe_{n}"] = about(rig.TOE[k], f, rot("X", toe[i]))
    return np.array([M[n] for n in rig.NAMES])
def draw(things, turn, mid, span, w=330, h=430, tilt=.18):
    img = np.full((h, w, 3), .13); zb = np.full((h, w), -9.); c, s = np.cos(turn), np.sin(turn); ct, st = np.cos(tilt), np.sin(tilt)
    for P, Q, col in things:
        q = P - mid; X = q[:, 0] * c - q[:, 1] * s; Y = q[:, 0] * s + q[:, 1] * c; Z = q[:, 2]; Y, Z = Y * ct + Z * st, Z * ct - Y * st; V3 = np.c_[X, Y, Z]; e = V3[Q]; fn = np.cross(e[:, 2] - e[:, 0], e[:, 3] - e[:, 1]); N = np.zeros_like(P); [np.add.at(N, Q[:, k], fn) for k in range(4)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12
        L = np.array((.5, .6, .62)); sh = .22 + .85 * np.clip(N @ L, 0, 1); C = col * sh[:, None] * 3; k = h / span
        # quads are as small as the dots: each is laid down as a grid of points
        g = np.linspace(0, 1, 5); keep = np.nonzero(fn[:, 1] != 0)[0]
        for a in g:
            for b in g:
                W = np.array(((1 - a) * (1 - b), a * (1 - b), a * b, (1 - a) * b)); p = np.einsum("k,nkj->nj", W, e); cc = np.einsum("k,nkj->nj", W, C[Q]); back = fn[:, 1] < 0; cc[back] = (.55, .04, .5)   # the inside shows violet: a hole
                u, v = np.rint(w / 2 - p[:, 0] * k).astype(int), np.rint(h / 2 - p[:, 2] * k).astype(int); ok = (u >= 0) & (u < w) & (v >= 0) & (v < h); u, v, d, cc = u[ok], v[ok], p[ok, 1], cc[ok]; o = np.argsort(d); u, v, d, cc = u[o], v[o], d[o], cc[o]; win = d > zb[v, u]; img[v[win], u[win]] = cc[win]; np.maximum.at(zb, (v, u), d)
    return Image.fromarray((np.clip(img, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8))
if __name__ == "__main__":
    bottoms.kit = kit; want = sys.argv[2].split(",") if len(sys.argv) > 2 else list(bottoms.ALL)
    for k in want: bottoms.ALL[k]()
    name = dict(work="Bottom_Work", oilskin="Bottom_Oilskin", seaboots="Feet_SeaBoot", laced="Feet_Laced"); W = {n: rig.weights(P, n.startswith("Feet")) for n, (P, Q, c) in GOT.items()}; ims = []
    for sets in (("work", "laced"), ("work", "seaboots"), ("oilskin", "seaboots")):
        if any(k not in want for k in sets): continue
        for pn, turn in (("stand", .4), ("stand", 2.9), ("sit", .8), ("walk", 1.2), ("run", 1.1), ("walk", 3.6)):
            M = matrices(**rig.POSES[pn]); T = []
            for k in sets:
                P, Q, c = GOT[name[k]]; 
                if sets == ("work", "seaboots") and k == "work": Q = Q[P[Q][:, :, 2].mean(1) > bottoms.CUT]
                T.append((rig.bent(P, W[name[k]], M), Q, c))
            lo = min(t[0][:, 2].min() for t in T); hi = max(t[0][:, 2].max() for t in T); ims.append(draw(T, turn, np.array((0, .15 if pn == "sit" else 0, (lo + hi) / 2)), 1.12))
    feet = [k for k in ("seaboots", "laced") if k in want]
    for k in feet:
        P, Q, c = GOT[name[k]]
        for turn, tilt in ((.5, .35), (1.57, .1), (.0, -.9)): ims.append(draw([(P, Q, c)], turn, np.array((.0, .03, .20 if k == "seaboots" else .11)), .56, tilt=tilt))
    cols = 6; big = Image.new("RGB", (cols * 334, -(-len(ims) // cols) * 434)); [big.paste(im, (i % cols * 334, i // cols * 434)) for i, im in enumerate(ims)]; big.save(sys.argv[1], quality=88)
