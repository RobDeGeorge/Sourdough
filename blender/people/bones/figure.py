"""One bare figure on the new bones: the makers' weights folded down, posed by the rules of anatomy.rs, drawn without any card.
figure.py OUT.png -> rows: plain (shoulder stands still, no helper bones), new."""
import json, sys, math, os, numpy as np
from pathlib import Path
from PIL import Image, ImageDraw
HERE = Path(__file__).resolve(); sys.path.insert(0, str(HERE.parents[2] / 'lib')); import body; sys.path.insert(0, str(HERE.parents[1] / 'kit')); import real
R0 = os.environ.get('BASEBODY', os.path.expanduser('~/mindtide-work/basebody')) + '/mpfb/src/mpfb/data'   # outside git: docs/people.md
base = body.Base(R0); who = json.load(open(HERE.parents[1] / (os.environ.get('WHO', 'mara') + '.json')))   # WHO=fisher: another of the three
pts, _ = real.person(base, who); pts = np.c_[pts[:, 0], pts[:, 2], -pts[:, 1]]           # the game's axes: x right, y up, ahead -z
cube = lambda n: pts[base.group('joint-' + n)].mean(0)
raw = json.load(open(R0 + '/rigs/standard/weights.default.json'))['weights']
B = ['hips', 'spine_1', 'spine_2', 'chest', 'neck_1', 'neck_2', 'head']
for s in 'lr': B += [f'{b}_{s}' for b in ('collar', 'blade', 'muscle', 'shoulder_half', 'upper', 'elbow_half', 'fore', 'fore_twist', 'hand', 'hip_half', 'thigh', 'knee_half', 'shin', 'foot', 'toe')]
I = {b: i for i, b in enumerate(B)}
def fold(n):
    s = n[-1].lower() if n[-2:] in ('.L', '.R') else ''; m = n[:-2] if s else n
    for a, b in (('spine05', 'hips'), ('spine04', 'spine_1'), ('spine03', 'spine_1'), ('spine02', 'spine_2'), ('spine01', 'chest'), ('breast', 'chest'), ('root', 'hips'), ('pelvis', 'hips'), ('neck01', 'neck_1'), ('neck02', 'neck_2'), ('neck03', 'neck_2')):
        if m == a: return b
    for a, b in (('clavicle', 'collar'), ('shoulder01', 'blade'), ('upperarm', 'upper'), ('lowerarm02', 'fore_twist'), ('lowerarm', 'fore'), ('wrist', 'hand'), ('metacarpal', 'hand'), ('finger', 'hand'), ('upperleg', 'thigh'), ('lowerleg', 'shin'), ('foot', 'foot'), ('toe', 'toe')):
        if m.startswith(a): return f'{b}_{s}'
    return 'head'
W0 = np.zeros((len(pts), len(B)))
for n, rows in raw.items():
    i = I[fold(n)]
    for v, w in rows: W0[int(v), i] += w
W0 /= np.maximum(W0.sum(1, keepdims=True), 1e-9)
tri = lambda q: [t for f in q for t in ([f[0], f[1], f[2]], [f[0], f[2], f[3]])] if len(q[0]) == 4 else q
def helped(W, muscle=True):
    """Where two bones meet, what both hold goes to a bone between them that turns half as far."""
    W = W.copy()
    for s in 'lr':
        for near, far, half in ((('chest', 'spine_2', f'collar_{s}', f'blade_{s}'), f'upper_{s}', 'shoulder_half'), ((f'upper_{s}',), f'fore_{s}', 'elbow_half'), (('hips', 'spine_1'), f'thigh_{s}', 'hip_half'), ((f'thigh_{s}',), f'shin_{s}', 'knee_half')):
            n = [I[b] for b in near]; f = I[far]; a = W[:, n].sum(1); m = np.minimum(a, W[:, f])
            W[:, I[f'{half}_{s}']] += 2 * m; W[:, n] *= (1 - m / np.maximum(a, 1e-9))[:, None]; W[:, f] -= m
    if muscle:
        for side, s in ((-1, 'l'), (1, 'r')): t = swells(side); W *= (1 - t)[:, None]; W[:, I[f'muscle_{s}']] += t
    # Four bones to a point, as the engine has it.
    np.put_along_axis(W, np.argsort(-W, 1)[:, 4:], 0, 1); return W / W.sum(1, keepdims=True)
J = {'hips': cube('pelvis'), 'spine_1': cube('spine-4'), 'spine_2': cube('spine-2'), 'chest': cube('spine-1'), 'neck_1': cube('neck'), 'head': cube('head')}; J['neck_2'] = (J['neck_1'] + J['head']) / 2
for s in 'lr':
    for b, c in (('collar', 'clavicle'), ('blade', 'scapula'), ('muscle', 'scapula'), ('shoulder_half', 'shoulder'), ('upper', 'shoulder'), ('elbow_half', 'elbow'), ('fore', 'elbow'), ('hand', 'hand'), ('hip_half', 'upper-leg'), ('thigh', 'upper-leg'), ('knee_half', 'knee'), ('shin', 'knee'), ('foot', 'ankle'), ('toe', 'toe-2-1')): J[f'{b}_{s}'] = cube(f'{s}-{c}')
for s in 'lr': J[f'fore_twist_{s}'] = (J[f'fore_{s}'] + J[f'hand_{s}']) / 2
UP = {b: p for b, p in (('spine_1', 'hips'), ('spine_2', 'spine_1'), ('chest', 'spine_2'), ('neck_1', 'chest'), ('neck_2', 'neck_1'), ('head', 'neck_2'))}
for s in 'lr': UP |= {f'{b}_{s}': (p if p in ('chest', 'hips') else f'{p}_{s}') for b, p in (('collar', 'chest'), ('blade', 'collar'), ('muscle', 'blade'), ('shoulder_half', 'blade'), ('upper', 'blade'), ('elbow_half', 'upper'), ('fore', 'upper'), ('fore_twist', 'fore'), ('hand', 'fore'), ('hip_half', 'hips'), ('thigh', 'hips'), ('knee_half', 'thigh'), ('shin', 'thigh'), ('foot', 'shin'), ('toe', 'foot'))}
unit = lambda v: np.asarray(v, float) / np.linalg.norm(v)
def about(axis, deg):
    x, y, z = unit(axis); a = math.radians(deg); K = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]]); return np.eye(3) + math.sin(a) * K + (1 - math.cos(a)) * K @ K
def arc(a, b):
    a, b = unit(a), unit(b); c = np.cross(a, b); return np.eye(3) if np.linalg.norm(c) < 1e-8 else about(c, math.degrees(math.atan2(np.linalg.norm(c), a @ b)))
def half(A, C):
    D = A.T @ C; a = math.degrees(math.acos(np.clip((np.trace(D) - 1) / 2, -1, 1)))
    return A if a < 1e-4 else A @ about([D[2, 1] - D[1, 2], D[0, 2] - D[2, 0], D[1, 0] - D[0, 1]], a / 2)
def girdle(d, side, blade_share=1 / 3, collar_share=.55, ahead=18):
    up = math.acos(np.clip(-d[1], -1, 1)); over = up - math.radians(30); blade = math.degrees(blade_share * .5 * (over + math.hypot(over, .25))); fw = -d[2] * ahead
    return about([0, 0, 1], side * blade * collar_share) @ about([0, 1, 0], side * fw), about([0, 0, 1], side * blade) @ about([0, 1, 0], side * fw)
def smooth(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
FINGERS = [f'f{f}_{i}_{s}' for s in 'lr' for f in range(1, 6) for i in (1, 2, 3)]   # after all the others; the first is the thumb
def fingers(W):
    """What the hand holds, shared out as the makers have it: three bones to a finger, the rest stays with the hand."""
    out = np.c_[W, np.zeros((len(W), len(FINGERS)))]
    for s in 'lr':
        F = np.zeros((len(W), 16))
        for n, rows in raw.items():
            if n[-1].lower() != s or fold(n) != f'hand_{s}': continue
            k = 3 * (int(n[6]) - 1) + int(n[8]) if n.startswith('finger') else 0
            for v, w in rows: F[int(v), k] += w
        F /= np.maximum(F.sum(1, keepdims=True), 1e-9); h = W[:, I[f'hand_{s}']]; out[:, len(B) + 15 * 'lr'.index(s):][:, :15] = h[:, None] * F[:, 1:]; out[:, I[f'hand_{s}']] = h * (1 - F[:, 1:].sum(1))
    return out
def shaped(pose):
    """Jr's shapes of a hand (hands-*.json) as turns of each finger bone against the hand, in the makers' pose; right hand, the left is its mirror."""
    j = lambda n: cube('r-' + n); w, a, b = j('hand'), j('finger-2-1'), j('finger-5-1'); n = unit(np.cross(a - w, b - w)); along = unit(j('finger-3-4') - j('finger-3-1')); bulge = j('finger-3-2') - j('finger-3-1'); bulge = bulge - along * (bulge @ along); n = n if bulge @ n > 0 else -n; out = []
    for f in range(1, 6):
        p = [j(f'finger-{f}-{i}') for i in range(1, 5)]; v = pose[str(f)]; R = np.eye(3)
        for i in (1, 2, 3):
            t = unit(p[i] - p[i - 1])
            if f == 1: c = unit(p[3] - p[1]); u = p[2] - p[1]; u = unit(u - c * (u @ c)); u = unit(u - t * (u @ t))
            else: u = unit(n - t * (n @ t))
            q = (v[0], v[1], v[2] if f == 1 else 0) if i == 1 else (v[i + 1] if f == 1 else v[i], 0, 0); R = R @ about(u, q[1]) @ about(t, q[2]) @ about(-unit(np.cross(t, u)), q[0]); out.append(R)
    return out
FACES = np.r_[tri(base.faces['helper-tights']), tri(base.faces['body'])]; EDGE = np.unique(np.sort(np.r_[FACES[:, [0, 1]], FACES[:, [1, 2]], FACES[:, [2, 0]]], 1), axis=0); COUNT = np.bincount(EDGE.ravel(), minlength=len(pts))
def even(W, where, rounds):
    """The weights run evenly over the mesh, there."""
    W = W.copy(); own = where & (COUNT > 0)
    for _ in range(rounds): a = np.zeros_like(W); np.add.at(a, EDGE[:, 0], W[EDGE[:, 1]]); np.add.at(a, EDGE[:, 1], W[EDGE[:, 0]]); W[own] = .5 * W[own] + .5 * a[own] / COUNT[own, None]
    return W
def slope(W, reach=.09, rounds=14):
    """The makers let the upper arm hold a fifth of the slope beside the neck, 7 cm from its joint: a raised arm then pulls a notch into it.
    Here the arm lets go of it, and blade and collar take over."""
    W = W.copy()
    for side, s in ((-1, 'l'), (1, 'r')):
        j = J[f'upper_{s}']; x = pts[:, 0] * side; moved = W[:, I[f'upper_{s}']] * smooth(abs(j[0]) - .01, abs(j[0]) - reach, x) * smooth(j[1], j[1] + .05, pts[:, 1]) * (x > 0)
        W[:, I[f'upper_{s}']] -= moved; W[:, I[f'blade_{s}']] += .6 * moved; W[:, I[f'collar_{s}']] += .4 * moved
    m = W[:, I['neck_2']] * smooth(J['neck_2'][1], J['neck_1'][1], pts[:, 1]); W[:, I['neck_2']] -= m; W[:, I['neck_1']] += m
    return even(W, (np.abs(pts[:, 0]) < .2) & (pts[:, 1] > J['chest'][1]) & (pts[:, 1] < J['head'][1] - .03), rounds)
def folds(W):
    """Under the seat and behind the knee, where a squat folds most. Rounder still, and the groin caves in."""
    y = pts[:, 1]; arm = W[:, [I[f'{b}_{s}'] for b in ('upper', 'fore', 'fore_twist', 'hand') for s in 'lr']].sum(1) > .05
    W = even(W, (np.abs(y - J['thigh_r'][1]) < .17) & ~arm, 12); return even(W, np.abs(y - J['shin_r'][1]) < .09, 6)
HELD, LIFT = .4, .025
def swells(side):
    """How much of a point is the shoulder muscle's: on the slope between neck and shoulder, most half way along. Raised arms lift it by LIFT."""
    j = J['upper_r']; x = pts[:, 0] * side; z = pts[:, 2] - .005 + J['upper_r'][2] + .037; ups = np.zeros_like(pts); q = pts[FACES]; n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    for c in range(3): np.add.at(ups, FACES[:, c], n)
    ups = ups[:, 1] / np.maximum(np.linalg.norm(ups, axis=1), 1e-12)
    t = np.exp(-((x - .085) / np.where(x < .085, .04, .05)) ** 2) * (x > 0) * smooth(j[1] - .05, j[1] + .05, pts[:, 1]) * np.exp(-(z / np.where(z < 0, .05, .06)) ** 2) * smooth(0, .7, ups) * smooth(J['neck_2'][1] + .02, J['neck_1'][1], pts[:, 1])
    t = even(t[:, None], np.ones(len(pts), bool), 3)[:, 0]; return HELD * t / t.max()
def weights(): return helped(folds(slope(W0)))
def pose(hips=0, back=0, neck=0, arms=None, legs=None, shoulders=True):
    """Degrees ahead. arms: for left and right (where the upper arm points, seen from the chest; elbow). legs: (thigh ahead, out, shin back) as seen in the world."""
    fw = lambda a: about([1, 0, 0], -a); T = {'hips': fw(hips), 'spine_1': fw(hips + back * .30), 'spine_2': fw(hips + back * .65), 'chest': fw(hips + back)}
    T['neck_1'], T['neck_2'], T['head'] = (fw(hips + back + neck * k) for k in (.33, .66, 1))
    for i, s in enumerate('lr'):
        side = -1 if s == 'l' else 1; C = T['chest']; made = unit(J[f'fore_{s}'] - J[f'upper_{s}']); d, elbow = arms[i] if arms else ((side * .16, -1, 0), 6); d = unit(d)
        if shoulders: (c0, b0), (c1, b1) = girdle(made, side), girdle(d, side); T[f'collar_{s}'], T[f'blade_{s}'] = C @ c1 @ c0.T, C @ b1 @ b0.T
        else: T[f'collar_{s}'] = T[f'blade_{s}'] = C
        # A limb goes up by the side or ahead, never through the body: by way of straight out.
        q = arc(made, d); T[f'upper_{s}'] = C @ q; fore = unit(J[f'hand_{s}'] - J[f'fore_{s}']); hinge = np.cross(made, fore)
        T[f'fore_{s}'] = T[f'upper_{s}'] @ about(hinge, elbow - math.degrees(math.acos(made @ fore))); T[f'hand_{s}'] = T[f'fore_twist_{s}'] = T[f'fore_{s}']
        a, out, shin = legs[i] if legs else (0, 4, 0); leg = lambda a, o: unit([side * math.sin(math.radians(o)), -math.cos(math.radians(a)) * math.cos(math.radians(o)), -math.sin(math.radians(a)) * math.cos(math.radians(o))])
        # The knee looks where the thigh goes.
        made = unit(J[f'shin_{s}'] - J[f'thigh_{s}']); low = unit(J[f'foot_{s}'] - J[f'shin_{s}']); look = about([0, 1, 0], -side * (out + 4) * min(1, abs(a) / 45)); turn = look @ about([1, 0, 0], a) @ arc([made[0], made[1], 0], [0, -1, 0])
        T[f'thigh_{s}'] = arc(turn @ made, leg(a, out)) @ turn; S = look @ about([1, 0, 0], -shin); T[f'shin_{s}'] = arc(S @ low, leg(-shin, out * (.35 if a > 45 else 1))) @ S; T[f'foot_{s}'] = T[f'toe_{s}'] = look
        T[f'shoulder_half_{s}'] = half(T[f'blade_{s}'], T[f'upper_{s}']); T[f'elbow_half_{s}'] = half(T[f'upper_{s}'], T[f'fore_{s}']); T[f'hip_half_{s}'] = half(T['hips'], T[f'thigh_{s}']); T[f'knee_half_{s}'] = half(T[f'thigh_{s}'], T[f'shin_{s}'])
        T[f'muscle_{s}'] = half(T['chest'], T[f'blade_{s}'])
    P = {'hips': J['hips'].copy()}
    for b in B[1:]: P[b] = P[UP[b]] + T[UP[b]] @ (J[b] - J[UP[b]])
    for i, s in enumerate('lr'):
        d = unit(arms[i][0]) if arms else np.array([0, -1, 0]); up = smooth(60, 165, math.degrees(math.acos(np.clip(-d[1], -1, 1)))) if shoulders else 0; at = J[f'blade_{s}']
        P[f'muscle_{s}'] = .5 * (P['chest'] + T['chest'] @ (at - J['chest'])) + .5 * P[f'blade_{s}'] + T['chest'] @ np.array([(-1, 1)[i] * .2, 1, .15]) * LIFT / HELD * up
    return T, P
def skin(T, P, W): return sum(W[:, [i]] * ((pts - J[b]) @ T[b].T + P[b]) for b, i in I.items())
SUIT, BARE = np.array(tri(base.faces['helper-tights'])), np.array(tri(base.faces['body'])); own = W0[:, [I[b] for b in ('head', 'neck_2', 'hand_l', 'hand_r')]].sum(1) > .5; foot = W0[:, [I[b] for b in ('foot_l', 'foot_r', 'toe_l', 'toe_r')]].sum(1) > .5
F = np.r_[SUIT, BARE]; COL = np.where(own[F[:, 0]][:, None], [205, 160, 135], np.where(foot[F[:, 0]][:, None], [60, 52, 48], [70, 100, 150])).astype(float); COL[:len(SUIT)] = [70, 100, 150]
def draw(V, view, size=(520, 640), mid=(0, .95), high=2.15):
    r = {'back': [1, 0, 0], 'front': [-1, 0, 0], 'left': [0, 0, -1], 'right': [0, 0, 1], 'behind_side': [.7, 0, -.7]}[view]; r = unit(r); u = np.array([0, 1., 0]); to = np.cross(r, u); w, h = size[0] * 2, size[1] * 2; k = h / high
    X = np.c_[(V @ r - mid[0]) * k + w / 2, h / 2 - (V[:, 1] - mid[1]) * k, V @ to]; q = V[F]; n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]); N = np.zeros_like(V)
    for c in range(3): np.add.at(N, F[:, c], n)
    N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12); light = unit(to * .75 + u * .7 - r * .55); img = np.full((h, w, 3), (196, 203, 210), float); Z = np.full((h, w), -1e9)
    for t, (a, b, c) in enumerate(F):
        A, C, D = X[a], X[b], X[c]; x0, x1 = int(max(0, min(A[0], C[0], D[0]))), int(min(w - 1, max(A[0], C[0], D[0]) + 1)); y0, y1 = int(max(0, min(A[1], C[1], D[1]))), int(min(h - 1, max(A[1], C[1], D[1]) + 1)); e = (C[0] - A[0]) * (D[1] - A[1]) - (D[0] - A[0]) * (C[1] - A[1])
        if x1 < x0 or y1 < y0 or abs(e) < 1e-9: continue
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1) + .5, np.arange(y0, y1 + 1) + .5); wb = ((gx - A[0]) * (D[1] - A[1]) - (D[0] - A[0]) * (gy - A[1])) / e; wc = ((C[0] - A[0]) * (gy - A[1]) - (gx - A[0]) * (C[1] - A[1])) / e; wa = 1 - wb - wc
        z = wa * A[2] + wb * C[2] + wc * D[2]; S = Z[y0:y1 + 1, x0:x1 + 1]; m = (wa >= -1e-6) & (wb >= -1e-6) & (wc >= -1e-6) & (z > S)
        if not m.any(): continue
        S[m] = z[m]; nn = wa[m][:, None] * N[a] + wb[m][:, None] * N[b] + wc[m][:, None] * N[c]; nn /= np.maximum(np.linalg.norm(nn, axis=1, keepdims=True), 1e-9); nn *= np.sign(nn @ to)[:, None]
        img[y0:y1 + 1, x0:x1 + 1][m] = COL[t] * (.28 + .85 * np.clip(nn @ light, 0, 1))[:, None]
    return Image.fromarray(np.clip(img, 0, 255).astype('u1')).resize(size, Image.LANCZOS)
def on_ground(V): V = V.copy(); V[:, 1] -= V[np.unique(BARE)][:, 1].min(); return V
S = [
 ('arms up', 'back', dict(arms=[((-.10, 1, .02), 8), ((.10, 1, .02), 8)])),
 ('one out, one up', 'front', dict(arms=[((-1, 0, 0), 4), ((.34, .94, 0), 6)])),
 ('bending', 'right', dict(hips=42, back=45, neck=8, arms=[((-.1, -.25, -1), 6), ((.1, -.25, -1), 6)], legs=[(-9, 4, -9), (-9, 4, -9)])),
 ('squatting', 'left', dict(hips=30, back=26, neck=-40, arms=[((-.12, -.25, -1), 15), ((.12, -.25, -1), 15)], legs=[(90, 14, 34), (90, 14, 34)]))]
if __name__ == '__main__':
    print('points', len(pts), 'four heaviest keep', np.sort(weights(), 1)[:, -4:].sum(1)[np.unique(F)].min().round(3)); rows = []
    for name, W, sh in (('plain: shoulder still, no helpers', W0, False), ('new', weights(), True)):
        row = Image.new('RGB', (1040 * len(S), 1280))
        for i, (what, view, kw) in enumerate(S):
            T, P = pose(**kw, shoulders=sh); V = on_ground(skin(T, P, W)); c = V[np.unique(BARE)]; r = {'back': c[:, 0], 'front': -c[:, 0], 'left': -c[:, 2], 'right': c[:, 2]}[view]
            im = draw(V, view, size=(1040, 1280), mid=((r.min() + r.max()) / 2, 1.02)); ImageDraw.Draw(im).text((8, 6), f'{name}: {what}', fill=(20, 20, 20)); row.paste(im, (1040 * i, 0))
        rows.append(row)
    out = Image.new('RGB', (rows[0].width, 2560)); [out.paste(r, (0, 1280 * i)) for i, r in enumerate(rows)]; out.save(sys.argv[1])
