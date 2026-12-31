"""Our people under the tape: python3 measure.py <folder with suit-<who>.npz> <folder with FEMALE.csv, MALE.csv of ANSUR II> [who ...]   (run in ~/mindtide-work/models/kit)
Measures the bare skin as the survey does (Natick TR-15/007): girths by a tape, that is, the hull of a cut; lengths between marks on the skin or, marked ~, joints. In the table: ours, the survey's middle for that sex, and how many of 100 are smaller, among everybody and among those within 3 cm of the same height."""
import csv, json, pathlib, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import body, real
from joints import GAME
unit = lambda v: v / np.linalg.norm(v)
def loops(P, F, at, n):
    """The rings in which the plane through `at` across n cuts the skin, each as points."""
    d = (P - at) @ n; T = F[(d[F].min(1) < 0) & (d[F].max(1) >= 0)]; ends = []
    for t in T:
        e = []
        for i, j in ((0, 1), (1, 2), (2, 0)):
            a, b = d[t[i]], d[t[j]]
            if (a < 0) != (b < 0): e.append(P[t[i]] + (P[t[j]] - P[t[i]]) * (a / (a - b)))
        if len(e) == 2: ends.append(e)
    if not ends: return []
    E = np.array(ends); key, ix = np.unique((E.reshape(-1, 3) * 2e4).round().astype(int), axis=0, return_inverse=True); ix = ix.reshape(-1, 2); up = np.arange(len(key))
    def root(i):
        while up[i] != i: up[i] = up[up[i]]; i = up[i]
        return i
    for a, b in ix: up[root(a)] = root(b)
    r = np.array([root(i) for i in ix[:, 0]]); return [E[r == k].reshape(-1, 3) for k in np.unique(r)]
def tape(ring, n):
    a = unit(np.cross(n, (0, 0, 1) if abs(n[2]) < .9 else (1, 0, 0))); b = np.cross(n, a); q = np.unique(np.stack([ring @ a, ring @ b], 1).round(6), axis=0); half = []
    for s in (q, q[::-1]):
        h = []
        for p in s:
            while len(h) > 1 and np.cross(h[-1] - h[-2], p - h[-2]) <= 0: h.pop()
            h.append(p)
        half += h[:-1]
    h = np.array(half); return float(np.linalg.norm(h - np.roll(h, 1, 0), axis=1).sum())
np.cross = (lambda old: lambda a, b: a[..., 0] * b[..., 1] - a[..., 1] * b[..., 0] if np.shape(a)[-1] == 2 else old(a, b))(np.cross)
def girth(P, F, at, n, axis=None):
    """Round the ring nearest to `at`."""
    L = loops(P, F, at, n); return tape(min(L, key=lambda r: np.linalg.norm((r.min(0) + r.max(0)) / 2 - at)), n) if L else np.nan
def one(folder, who):
    d = np.load(f"{folder}/suit-{who}.npz"); P, F, on = d["P"].astype(float), d["F"], lambda v: np.einsum("ij,ij...->i...", d["by"], v[d["of"]]); b = body.Base(pathlib.Path("data")); w = json.load(open(f"people/{who}.json"))
    B = GAME(real.person(b, w)[0]); B = B + np.median((P - on(B))[P[:, 1] < 1.3], axis=0); J = lambda j: B[b.group("joint-" + j)].mean(0); floor = P[:, 1].min(); up = np.array((0., 1, 0)); m = {}
    def along(a, c, lo, hi, how, steps=25): n = unit(c - a); g = [girth(P, F, a + (c - a) * t, n) for t in np.linspace(lo, hi, steps)]; return float(how(g))
    sh, el, wr, hip, kn, an = (J("r-" + j) for j in ("shoulder", "elbow", "hand", "upper-leg", "knee", "ankle")); head = P[(P[:, 1] > J("head")[1] - .02) & (np.hypot(P[:, 0], P[:, 2]) < .2)]; top = P[:, 1].max(); eye = J("r-eye"); y = P[:, 1]
    m["stature"] = top - floor
    def T(h):   # round the trunk; lower down round both legs, never the arms
        R = [r for r in loops(P, F, np.array((0, h, 0.)), up) if len(r) > 20]; mid = [r for r in R if abs(r[:, 0].min() + r[:, 0].max()) < .03]; return max(mid, key=lambda r: np.ptp(r[:, 0])) if mid else np.concatenate([r for r in R if abs(r[:, 0].mean()) < .17])
    hs = np.linspace(hip[1] - .10, hip[1] + .08, 19); m["buttockcircumference"] = max(tape(T(h), up) for h in hs if np.ptp(T(h)[:, 0]) > .2); m["hipbreadth"] = max(np.ptp(T(h)[:, 0]) for h in hs)
    belly = J("pelvis")[1] + .0; hs = np.linspace(hip[1] + .10, sh[1] - .28, 25); W = [tape(T(h), up) for h in hs]; m["waistcircumference"] = float(np.interp(floor + .605 * (top - floor), hs, W))   # at the navel, about .605 of the height in the survey
    bust = floor + .722 * (top - floor); r = T(bust)
    if np.ptp(r[:, 0]) > .42: r = r[np.abs(r[:, 0]) < abs(sh[0]) - .005]
    m["chestcircumference"] = tape(r, up); m["chestdepth"] = np.ptp(r[:, 2])
    ax = unit(el - sh); q = P[np.linalg.norm(P - sh, axis=1) < .16] - sh; t = q @ ax; q = (q - t[:, None] * ax)[(t > 0) & (t < .13)]; out = np.sign(sh[0]) * unit(np.array((1., 0, 0)) - ax[0] * ax); m["bideltoidbreadth"] = 2 * (abs(sh[0]) + (q @ out).max())   # as if the arms hung straight down
    m["neckcircumference"] = min(girth(P, F, J("neck") + (J("head") - J("neck")) * t, unit(J("head") - J("neck"))) for t in np.linspace(.1, .75, 14))
    ear = head[(np.abs(head[:, 0]) > np.percentile(np.abs(head[:, 0]), 99.3))]; above = head[y[(P[:, 1] > J("head")[1] - .02) & (np.hypot(P[:, 0], P[:, 2]) < .2)] > eye[1] + .045]; m["headbreadth"] = np.ptp(above[:, 0]); mid = head[(np.abs(head[:, 0]) < .012) & (head[:, 1] > eye[1] + .012)]; m["headlength"] = np.ptp(mid[:, 2])
    m["headcircumference"] = max(girth(P, F, np.array((0, eye[1] + h, head[:, 2].mean())), unit(np.array((0, 1, t)))) for h in (.035, .042, .05) for t in (0, -.12, .12))
    m["tragiontopofhead"] = top - ear[:, 1].mean(); m["interpupillarybreadth"] = abs(J("l-eye")[0] - eye[0]) * 10
    front = head[np.abs(head[:, 0]) < .004]; prof = front[(front[:, 2] < front[:, 2].min() + .06)]; nose = prof[prof[:, 2].argmin()]; root = prof[(prof[:, 1] > nose[1] + .02) & (prof[:, 1] < eye[1] + .02)]; root = root[root[:, 2].argmax()]; chin = P[(np.abs(P[:, 0]) < .006) & (y < nose[1] - .045) & (y > nose[1] - .10)]; under = chin[chin[:, 2] < chin[:, 2].min() + .012][:, 1].min(); m["mentonsellionlength"] = root[1] - under
    m["wristcircumference"] = along(el, wr, .97, .97, max, 1); m["forearmcircumferenceflexed"] = along(el, wr, .05, .45, max); m["bicepscircumferenceflexed"] = along(sh, el, .45, .75, max); m["thighcircumference"] = along(hip, kn, .20, .30, max); m["lowerthighcircumference"] = along(hip, kn, .88, .88, max, 1); m["calfcircumference"] = along(kn, an, .15, .5, max); m["anklecircumference"] = along(kn, an, .70, .97, min)
    over = P[(np.abs(np.abs(P[:, 0]) - abs(sh[0])) < .01) & (np.sign(P[:, 0]) == np.sign(sh[0])) & (np.abs(P[:, 2] - sh[2]) < .03) & (y > sh[1])]; acro = over[over[:, 1].argmax()]; m["ARM"] = np.linalg.norm(acro - el) + np.linalg.norm(el - wr); m["acromionradialelength"] = np.linalg.norm(acro - el) + .012; m["radialestylionlength"] = np.linalg.norm(el - wr) - .012; m["acromialheight"] = acro[1] - floor; m["biacromialbreadth"] = 2 * abs(sh[0]) + .02; m["lateralmalleolusheight"] = an[1] - floor; m["cervicaleheight"] = 0.; m["trochanterionheight"] = hip[1] - floor; m["kneeheightmidpatella"] = kn[1] - floor
    tip = J("r-finger-3-4"); g = P[np.linalg.norm(P - J("r-finger-3-1"), axis=1) < .2]; a = unit(tip - wr); g = g[(g - wr) @ a > -.02]; m["handlength"] = ((g - wr) @ a).max() - .004; k2, k5 = J("r-finger-2-1"), J("r-finger-5-1"); side = unit((k2 - k5) - a * ((k2 - k5) @ a)); near = g[np.abs((g - (k2 + k5) / 2) @ a) < .006]; near = near[(near - k2) @ side < .022]; m["handbreadth"] = np.ptp(near @ side)
    foot = P[(np.sign(P[:, 0]) == np.sign(an[0])) & (y < floor + .06)]; c = np.cov(foot[:, [0, 2]].T); v = np.linalg.eigh(c)[1][:, 1]; f = foot[:, [0, 2]]; m["footlength"] = np.ptp(f @ v); m["footbreadthhorizontal"] = np.ptp(f @ np.array((-v[1], v[0]))); inner = P[(np.abs(P[:, 0]) < .004) & (y < hip[1] + .05) & (y > .4)]; m["crotchheight"] = inner[:, 1].min() - floor if len(inner) else np.nan
    back = P[(np.abs(P[:, 0]) < .01) & (P[:, 2] > 0) & (np.abs(y - J("neck")[1]) < .06)]; m["cervicaleheight"] = back[(back[:, 1] - J("neck")[1]).__abs__().argmin()][1] - floor; one.marks = dict(shoulder=sh, elbow=el, wrist=wr, hip=hip, knee=kn, ankle=an, acromion=acro, tip=wr + a * (m["handlength"] + .004), nose=nose, sellion=root, chin=np.array((0, under, chin[:, 2].min())), neck=J("neck"), eye=eye, k2=k2, k5=k5); one.skin = P, F
    return w["woman"] > .5, {k: v * 1000 for k, v in m.items()}
ROUGH = {"ARM", "acromionradialelength", "acromialheight", "biacromialbreadth", "lateralmalleolusheight", "cervicaleheight", "radialestylionlength", "trochanterionheight", "kneeheightmidpatella", "waistcircumference", "chestcircumference", "bideltoidbreadth", "bicepscircumferenceflexed", "handlength"}
if __name__ == "__main__":
    S = {s: list(csv.DictReader(open(f"{sys.argv[2]}/{s}.csv", encoding="latin-1"))) for s in ("FEMALE", "MALE")}
    for who in sys.argv[3:] or ("mara", "fisher", "sailor"):
        woman, m = one(sys.argv[1], who); rows = S["FEMALE" if woman else "MALE"]; tall = np.array([float(r["stature"]) for r in rows]); like = np.abs(tall - m["stature"]) < 30; print(f"\n{who}: {m['stature']:.0f} mm, beside {len(rows)} {'women' if woman else 'men'}, {like.sum()} of the same height")
        for k, v in m.items():
            x = np.array([float(r[k]) if k != "ARM" else float(r["acromionradialelength"]) + float(r["radialestylionlength"]) for r in rows]); z = (v - x[like].mean()) / x[like].std(); print(f"  {'~' if k in ROUGH else ' '}{k:28s}{v:7.0f}  middle {np.median(x):6.0f}  smaller {100 * (x < v).mean():4.0f}  of her or his height: middle {np.median(x[like]):6.0f} smaller {100 * (x[like] < v).mean():4.0f}  {z:+.1f}{'  <<' if abs(z) > 2 else ''}")
