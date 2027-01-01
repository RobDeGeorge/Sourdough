"""Whole takes of a real person (ACCAD, BVH) laid on our bones, for the game to choose from while one plays.
python3 -I takes.py FOLDER FIGURE.json OUT.bin [Male1]     FOLDER holds accad/ (docs/skeleton.md 4b: whose they are, CC BY 3.0)

What a bone does is read against the same person standing still, so their T-pose and the makers' axes do not matter. Limbs are
laid along ours: along the bone, and about the axis their own elbow or knee bends on. Hips and ankles go the same way, as much
shorter as our legs are; a foot that is down stays where it is, and the knee is found between. See `write` for the file."""
import json, struct, sys, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import recorded as rec

FPS = 30
NAMES = ['hips', 'spine', 'chest', 'neck', 'head', 'upper_l', 'fore_l', 'hand_l', 'upper_r', 'fore_r', 'hand_r', 'thigh_l', 'shin_l', 'foot_l', 'toe_l', 'thigh_r', 'shin_r', 'foot_r', 'toe_r']
N = {n: i for i, n in enumerate(NAMES)}
THEIRS = dict(hips='Hips', spine='Spine', chest='Spine1', neck='Neck', head='Head')
for s, S in (('l', 'Left'), ('r', 'Right')):
    THEIRS |= {f'upper_{s}': S + 'Arm', f'fore_{s}': S + 'ForeArm', f'hand_{s}': S + 'Hand', f'thigh_{s}': S + 'UpLeg', f'shin_{s}': S + 'Leg', f'foot_{s}': S + 'Foot', f'toe_{s}': S + 'ToeBase'}
FLIP = np.diag([-1., 1., -1.])   # theirs: x left, z ahead; ours: x right, -z ahead
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)
ry = lambda a: rec.turn('Y', np.asarray(a, float))

def frame(along, across):
    """Columns: along, across (upright to it), and the third."""
    a = unit(along); c = unit(across - a * (across * a).sum(-1, keepdims=True)); return np.stack([a, c, np.cross(a, c)], -1)

def ours(path):
    """The joints of a figure of ours as it stands in the game: arms and legs hang as `like` has them (bones.rs, `Frame::new`)."""
    d = json.load(open(path)); at = dict(zip(d['bones'], map(np.array, d['made']))); p = {n: at[{'spine': 'spine_1', 'neck': 'neck_1'}.get(n, n)].astype(float) for n in NAMES}
    for s, side in (('l', -1), ('r', 1)):
        up, fore = (np.linalg.norm(p[b + s] - p[a + s]) for a, b in (('upper_', 'fore_'), ('fore_', 'hand_')))
        p[f'fore_{s}'] = p[f'upper_{s}'] + unit(np.array([side * .03, -.27, .01])) * up; p[f'hand_{s}'] = p[f'fore_{s}'] + unit(np.array([side * .02, -.23, -.03])) * fore
    return p

def load(path):
    """Joints and turns at 30 a second, in metres and our axes."""
    I, R, P = rec.world(path); return I, (FLIP @ R @ FLIP)[::2], (P @ FLIP / 100)[::2]

def looks(I, P):
    """Yaw of the body: ahead is -z at nought."""
    a = P[:, I['RightUpLeg']] - P[:, I['LeftUpLeg']] + P[:, I['RightArm']] - P[:, I['LeftArm']]; return np.unwrap(np.arctan2(-a[:, 2], a[:, 0]))

class Person:
    """How one of theirs is made and stands, and how each of their bones lies to ours."""
    def __init__(self, stand, bent, rest):
        self.rest = rest; I, R, P = load(stand); k = len(P) // 2; back = ry(-looks(I, P)); R0 = np.einsum('tij,tnjk->tnik', back, R); u, _, v = np.linalg.svd(R0.mean(0)); R0 = u @ v; P0 = np.einsum('tij,tkj->tki', back, P - P[:, :1]).mean(0)
        self.to = {}; to_theirs = lambda n: R0[I[THEIRS[n]]]
        for n in ('hips', 'spine', 'chest', 'neck', 'head', 'hand_l', 'hand_r'): self.to[n] = to_theirs(n).T
        for s in 'lr':
            # A foot that stands turned out does so with us too.
            d = P0[I[THEIRS[f'toe_{s}']]] - P0[I[THEIRS[f'foot_{s}']]]; r = rest[f'toe_{s}'] - rest[f'foot_{s}']; out = np.arctan2(-d[0], -d[2]) - np.arctan2(-r[0], -r[2])
            for n in ('foot_', 'toe_'): self.to[n + s] = to_theirs(n + s).T @ ry(out)
            for a, b, c in (('upper_', 'fore_', 'hand_'), ('thigh_', 'shin_', 'foot_')):
                hinge = self.hinge(bent, a + s, b + s, c + s, 1 if a == 'upper_' else -1)
                ours_ = np.array([1., 0, 0]) if a == 'upper_' else np.array([1., 0, 0])
                for n, m, h in ((a, b, hinge[0]), (b, c, hinge[1])):
                    along = R0[I[THEIRS[n + s]]].T @ (P0[I[THEIRS[m + s]]] - P0[I[THEIRS[n + s]]])
                    self.to[n + s] = frame(along, h) @ frame(rest[m + s] - rest[n + s], ours_).T
        d = lambda a, b: np.linalg.norm(P0[I[THEIRS[a]]] - P0[I[THEIRS[b]]]); o = lambda a, b: np.linalg.norm(rest[a] - rest[b])
        self.leg, self.our_leg = (sum(f(a, b) for a, b in (('thigh_l', 'shin_l'), ('shin_l', 'foot_l'))) for f in (d, o)); self.much = self.our_leg / self.leg
        self.ankle = {s: np.median(P[:, I[THEIRS[f'foot_{s}']], 1]) for s in 'lr'}; self.toe = {s: np.median(P[:, I[THEIRS[f'toe_{s}']], 1]) for s in 'lr'}
        self.wide = (P0[I['RightUpLeg']] - P0[I['LeftUpLeg']])[0]
    @staticmethod
    def hinge(files, a, b, c, sign):
        """The axis a joint bends on, as both its bones have it, out of all moments in which it is well bent. To the right, as x."""
        near, far = [], []
        for I, R, P in files:
            A, B, C = (P[:, I[THEIRS[n]]] for n in (a, b, c)); u, l = unit(B - A), unit(C - B); x = np.cross(u, l) * sign; w = np.linalg.norm(x, axis=1); ok = w > .5
            near.append(np.einsum('tji,tj->ti', R[ok][:, I[THEIRS[a]]], x[ok])); far.append(np.einsum('tji,tj->ti', R[ok][:, I[THEIRS[b]]], x[ok]))
        out = [unit(np.concatenate(q).mean(0)) for q in (near, far)]; Person.spread = [float(np.degrees(np.arccos(np.clip(unit(np.concatenate(q)) @ o, -1, 1))).mean()) for q, o in zip((near, far), out)]
        print(f'  {a:8} bends on the same axis within {Person.spread[0]:.0f} and {Person.spread[1]:.0f} degrees'); return out

def soft(x, seconds):
    wide = max(3, int(seconds * FPS) | 1); wide = min(wide, (len(x) - 1) | 1); return rec.soft(x, wide)

def knees(hip, ankle, a, b, pole):
    to = ankle - hip; far = np.linalg.norm(to, axis=1, keepdims=True); far_ = np.clip(far, abs(a - b) + .02, (a + b) * .9995); way = to / np.maximum(far, 1e-9)
    along = (a * a - b * b + far_ ** 2) / (2 * far_); out = np.sqrt(np.maximum(a * a - along ** 2, 0)); side = unit(pole - way * (pole * way).sum(1, keepdims=True))
    return hip + way * along + side * out, hip + way * far_, far[:, 0] - (a + b)

def runs(x):
    """From where to where a row of yes goes."""
    e = np.flatnonzero(np.diff(np.r_[0, x.astype(int), 0])); return list(zip(e[::2], e[1::2]))

# The marker at a wrist jumps there; and every take loses its first and last picture, where the makers' smoothing had no neighbour.
# Standing he walks off at the end.
STARTS = {'C26_RunToCrouch': 6}

STANDING = ('A1_Stand', 'A2_Sway', 'A4_LookAround', 'A5_PickUpBox', 'A6_LiftBox', 'A7_Crouch')
STILL = lambda path: any(w in str(path) for w in STANDING)

def floor(who, I, P, G):
    """How much lower the floor of this take lies than where they stood: 3 to 4 cm in most. Told from the balls of the feet that carry."""
    low = 0.0
    for _ in range(4):
        found = []
        for s in 'lr':
            rest = who.rest; ball = (P[:, I[THEIRS[f'foot_{s}']]] - [0, who.ankle[s] + low, 0]) * who.much + [0, rest[f'foot_{s}'][1], 0] + np.einsum('tij,j->ti', G[f'foot_{s}'], rest[f'toe_{s}'] - rest[f'foot_{s}'])
            v = np.linalg.norm(np.gradient(ball, 1 / FPS, axis=0), axis=1); near = ball[:, 1] < rest[f'toe_{s}'][1] + .05
            still = next((v < q for q in (.35, .7, 1.2) if (near & (v < q)).sum() > 3), v < 0); found.append(ball[near & still, 1] - rest[f'toe_{s}'][1])   # at a run no foot is ever quite still
        found = np.concatenate(found)
        if len(found) < 3: break
        low += float(np.median(found)) / who.much
    return low

def lay(who, path):
    I, R, P = load(path); a = next((n for k, n in STARTS.items() if k in str(path)), 1); b = -24 if 'A1_Stand' in str(path) else -1; R, P = R[a:b], P[a:b]; T = len(P); rest, k = who.rest, who.much; yaw = looks(I, P); at = lambda n: P[:, I[THEIRS[n]]]
    G = {n: R[:, I[THEIRS[n]]] @ who.to[n] for n in NAMES}
    P = P - [0, floor(who, I, P, G), 0]; at = lambda n: P[:, I[THEIRS[n]]]
    h = G['hips'] @ np.array([0, 0, -1.]); yaw = np.unwrap(np.arctan2(-h[:, 0], -h[:, 2]))   # where the hips face; a head turns before its body does
    # Heights are told from how high an ankle stands, so that soles are soles.
    low = (who.ankle['l'] + who.ankle['r']) / 2; high = (rest['foot_l'][1] + rest['foot_r'][1]) / 2
    shift = lambda p, base, to: np.stack([p[:, 0] * k, (p[:, 1] - base) * k + to, p[:, 2] * k], -1)
    mid = shift((at('thigh_l') + at('thigh_r')) / 2, low, high); hips = mid - np.einsum('tij,j->ti', G['hips'], (rest['thigh_l'] + rest['thigh_r']) / 2 - rest['hips'])
    feet = np.zeros((T, 4), bool); short = np.zeros(T); clear = np.full(T, 9.)
    for f, s in enumerate('lr'):
        ankle = shift(at(f'foot_{s}'), who.ankle[s], rest[f'foot_{s}'][1]); ball = ankle + np.einsum('tij,j->ti', G[f'foot_{s}'], rest[f'toe_{s}'] - rest[f'foot_{s}'])
        heel = ankle + np.einsum('tij,j->ti', G[f'foot_{s}'], np.array([0, -rest[f'foot_{s}'][1] + .03, .05])); down = []
        for p, over in ((heel, .03), (ball, rest[f'toe_{s}'][1])):
            v = np.linalg.norm(np.gradient(p, 1 / FPS, axis=0), axis=1); d = (p[:, 1] < over + .035) & (v < .9)
            for a, b in runs(~d): d[a:b] |= b - a < 2 and a > 0 and b < T
            for a, b in runs(d):
                if b - a < 2: d[a:b] = False
            down.append(d)
        feet[:, f * 2], feet[:, f * 2 + 1] = down
        # What is down stays put, and as high as a sole is: first the ball; a heel that is down alone stays where it is when the
        # ball takes over, or was when it let go; before and after it all eases off within three pictures.
        off = np.zeros((T, 3)); much = np.zeros(T, bool); flat = lambda p, a, b, to: np.stack([to[0] - p[a:b, 0], over_[0] - p[a:b, 1], to[2] - p[a:b, 2]], -1); over_ = [rest[f'toe_{s}'][1]]
        for a, b in runs(down[1]): off[a:b] = flat(ball, a, b, np.median(ball[a:b], 0)); much[a:b] = True
        own = much.copy(); over_ = [.03]
        for a, b in runs(down[0] & ~down[1]):
            ways = ([(heel[a - 1] + off[a - 1])] if a and own[a - 1] else []) + ([(heel[b] + off[b])] if b < T and own[b] else []) or [np.median(heel[a:b], 0)]
            if np.linalg.norm(ways[0] - ways[-1]) > .05:   # a shuffle: that is two places, not one
                b = a + (b - a + 1) // 2; ways = ways[:1]
            w = np.linspace(0, 1, b - a)[:, None]; to = ways[0] * (1 - w) + ways[-1] * w; off[a:b] = np.stack([to[:, 0] - heel[a:b, 0], .03 - heel[a:b, 1], to[:, 2] - heel[a:b, 2]], -1); much[a:b] = True
        w = lambda t: np.clip(1 - t / 4, 0, 1)[:, None] ** 2 * (1 + 2 * np.clip(t / 4, 0, 1)[:, None])
        for a, b in runs(~much):
            n = b - a; t = np.arange(1, n + 1); off[a:b] = (off[a - 1] if a else 0 * off[0]) * w(t) + (off[b] if b < T else 0 * off[0]) * w(n + 1 - t)
        ankle = ankle + off
        # Nothing of a foot goes under the ground: ours is longer for its leg, and would when it pushes off.
        ball = ball + off; heel = heel + off; ankle[:, 1] += np.maximum(0, np.maximum(rest[f'toe_{s}'][1] - ball[:, 1], .03 - heel[:, 1]))
        clear = np.minimum(clear, np.minimum(ball[:, 1] - rest[f'toe_{s}'][1], heel[:, 1] - .03)); v = np.linalg.norm(np.gradient(heel, 1 / FPS, axis=0), axis=1); feet[:, f * 2] = down[0] & (v < .45) & (heel[:, 1] < .05)
        # The markers at their toes jump about. Ours lie flat while the ball carries, and are straight in the air.
        ahead = np.einsum('tij,j->ti', G[f'foot_{s}'], [0, 0, -1.]); tips = np.clip(np.arctan2(-ahead[:, 1], np.hypot(ahead[:, 0], ahead[:, 2])), 0, 1.0) * np.clip(soft(down[1].astype(float), .17), 0, 1)
        G[f'toe_{s}'] = G[f'foot_{s}'] @ np.moveaxis(rec.turn('X', tips), 0, 0)
        hip = hips + np.einsum('tij,j->ti', G['hips'], rest[f'thigh_{s}'] - rest['hips']); a, b = (np.linalg.norm(rest[q + s] - rest[p + s]) for p, q in (('thigh_', 'shin_'), ('shin_', 'foot_')))
        # A knee is a hinge: it goes out upright to its axis and to the way from hip to ankle, as theirs does.
        ahead = np.cross(np.einsum('tij,j->ti', G[f'thigh_{s}'], [1., 0, 0]), ankle - hip)
        knee, ankle, over = knees(hip, ankle, a, b, ahead); short = np.maximum(short, over); fr = lambda n, m, d: np.einsum('tij,jk->tik', frame(d, G[n] @ np.array([1., 0, 0])), frame(rest[m] - rest[n], np.array([1., 0, 0])).T)
        G[f'thigh_{s}'], G[f'shin_{s}'] = fr(f'thigh_{s}', f'shin_{s}', knee - hip), fr(f'shin_{s}', f'foot_{s}', ankle - knee)
    root = soft(hips[:, [0, 2]], .4); face = soft(yaw, .4); B = ry(-face); start = root[0].copy(); S = ry(-face[0]); turned = np.stack([root[:, 0] - start[0], 0 * face, root[:, 1] - start[1]], -1) @ S.T
    inside = np.einsum('tij,tj->ti', B, hips - np.stack([root[:, 0], 0 * face, root[:, 1]], -1))
    t = dict(root=turned[:, [0, 2]], yaw=face - face[0], hips=inside, turns=np.stack([B @ G[n] for n in NAMES], 1), feet=feet, short=short, clear=clear, theirs=(I, np.einsum('ij,tkj->tki', S, (P * k) - np.array([start[0], low * k - high, start[1]]))))
    return t if STILL(path) else whole(t)   # who stands about shall

def quat(R):
    """xyzw, and each the nearer of its two to the one before."""
    w, V = np.linalg.eigh(np.stack([np.stack([R[..., 0, 0] - R[..., 1, 1] - R[..., 2, 2], R[..., 0, 1] + R[..., 1, 0], R[..., 0, 2] + R[..., 2, 0], R[..., 2, 1] - R[..., 1, 2]], -1),
        np.stack([R[..., 0, 1] + R[..., 1, 0], R[..., 1, 1] - R[..., 0, 0] - R[..., 2, 2], R[..., 1, 2] + R[..., 2, 1], R[..., 0, 2] - R[..., 2, 0]], -1),
        np.stack([R[..., 0, 2] + R[..., 2, 0], R[..., 1, 2] + R[..., 2, 1], R[..., 2, 2] - R[..., 0, 0] - R[..., 1, 1], R[..., 1, 0] - R[..., 0, 1]], -1),
        np.stack([R[..., 2, 1] - R[..., 1, 2], R[..., 0, 2] - R[..., 2, 0], R[..., 1, 0] - R[..., 0, 1], R[..., 0, 0] + R[..., 1, 1] + R[..., 2, 2]], -1)], -2)); q = V[..., -1]; q *= np.where(q[:1, ..., 3:] < 0, -1, 1)
    for t in range(1, len(q)): q[t] *= np.where((q[t] * q[t - 1]).sum(-1, keepdims=True) < 0, -1, 1)
    return q

def whole(t, before=12):
    """Cut what nobody wants to play: arms spread for the markers, and standing about before and after but for the last `before` rows."""
    T = len(t['yaw']); arm = [np.einsum('tij,j->ti', t['turns'][:, N[f'upper_{s}']], [0, -1., 0])[:, 1] for s in 'lr']; v = np.hypot(*np.gradient(t['root'], 1 / FPS, axis=0).T)
    moves = (v > .15) | (np.abs(np.gradient(t['yaw'], 1 / FPS)) > .4) | (np.abs(np.gradient(soft(t['hips'][:, 1], .3), 1 / FPS)) > .12); spread = (arm[0] > -.35) & (arm[1] > -.35) & ~moves
    go = np.flatnonzero(moves); a, b = max(0, go[0] - before), min(T, go[-1] + 1 + before); inside = np.flatnonzero(spread[:go[0]]); a = max(a, inside[-1] + 1 if len(inside) else 0); after = np.flatnonzero(spread[go[-1]:]); b = min(b, go[-1] + after[0] if len(after) else T)
    S = ry(-t['yaw'][a]); r = t['root'][a:b] - t['root'][a]; r = (np.stack([r[:, 0], 0 * r[:, 0], r[:, 1]], -1) @ S.T)[:, [0, 2]]; I, P = t['theirs']; P = np.einsum('ij,tkj->tki', S, P[a:b] - [t['root'][a, 0], 0, t['root'][a, 1]])
    return dict(t, root=r, yaw=t['yaw'][a:b] - t['yaw'][a], theirs=(I, P), cut=(a, T - b), **{k: t[k][a:b] for k in ('hips', 'turns', 'feet', 'short', 'clear')})

def marks(name, t):
    """What is done when: [what, first row, row after the last]; of a jump the first row in the air and that of the touchdown. They overlap."""
    T = len(t['yaw']); way = np.gradient(t['root'], 1 / FPS, axis=0); v = soft(np.hypot(*way.T), .3); rate = np.gradient(soft(t['yaw'], .3), 1 / FPS); ahead = np.stack([-np.sin(t['yaw']), -np.cos(t['yaw'])], -1); on = (way * ahead).sum(1) / np.maximum(np.hypot(*way.T), .05); out = []
    low = t['hips'][:, 1] < .68; add = lambda what, yes, least: out.extend([what, int(a), int(b)] for a, b in runs(yes) if b - a >= least); still = v < .2
    add('stand', still & ~low, 6); add('crouch', low, 6); add('walk', (v >= .5) & (v < 1.9) & (on > .5), 10); add('run', (v >= 1.9) & (on > .5), 8); add('back', (v >= .4) & (on < -.5), 8); add('side', (v >= .25) & (np.abs(on) <= .5), 8)
    for a, b in runs(still):
        if b < T - 8:   # until it no longer gets faster
            e = b
            while e < T - 1 and v[e + 1] > v[e] + .01: e += 1
            out.append(['start', int(max(a, b - 6)), int(e + 1)])
        if a > 8:
            e = a
            while e > 0 and v[e - 1] > v[e] + .01: e -= 1
            out.append(['stop', int(e), int(min(b, a + 6))])
    for sign, what in ((1, 'turn_left'), (-1, 'turn_right')):
        out.extend([what, int(a), int(b), int(round(np.degrees(t['yaw'][b - 1] - t['yaw'][a])))] for a, b in runs(rate * sign > .7) if abs(t['yaw'][b - 1] - t['yaw'][a]) > .5)
    if any(w in name for w in ('Jump', 'Leap', 'Hop', 'Skip')): add('jump' if 'Skip' not in name else 'skip', (t['clear'] > .02) & ~t['feet'].any(1), 7)
    if 'Box' in name:   # in the hands from where they are lowest to where they are lowest; with how far apart they hold it, in cm
        I, P = t['theirs']; L, Q = P[:, I['LeftHand']], P[:, I['RightHand']]; low = int(((L + Q)[:, 1]).argmin()); a, b = (low, T) if 'ick' in name else (0, low + 1) if 'Down' in name else (0, T); out.append(['box', a, b, int(round(np.median(np.linalg.norm(L - Q, axis=1)[a:b]) * 100))])
    return sorted(out, key=lambda m: m[1])

TAGS = dict(stand=('Stand',), sway=('Sway',), look=('Look',), lift=('Lift',), walk=('Walk',), run=('Run',), back=('Back',), turn=('Turn', 'Trun'), hop=('Hop',), leap=('Leap',), jump=('Jump',), crouch=('Crouch',), skip=('Skip',), side=('SideStep', 'Sidestep'), box=('Box',), quick=('Quick',))
def tags(name):
    out = [t for t, w in TAGS.items() if any(x in name for x in w)]; a, _, b = name.split('_', 1)[1].replace('2', 'To').partition('To')
    if b and ('Stand' in a or 'Crouch' in a or 'PutDown' in a): out.append('start')
    if b and ('Stand' in b or 'Crouch' in b or 'Pick' in b): out.append('stop')
    for s in ('Left', 'Right'): out += [s.lower()] if s in name else []
    return out

def write(path, takes, who):
    """'TAKES1', two noughts, u32 length of the header, the header (JSON), then rows of i16: root x z in mm, yaw in 1/10000;
    hips from the root in 0.1 mm; 19 turns xyzw / 32767, seen from the root; feet as bits: heel l, ball l, heel r, ball r. The header says of each
    take what is done when: see `marks`."""
    rows, list_ = [], []; at = 0
    for name, t in takes:
        y = (t['yaw'] + np.pi) % (2 * np.pi) - np.pi; q = quat(t['turns']).reshape(len(y), -1)
        rows.append(np.c_[t['root'] * 1e3, y * 1e4, t['hips'] * 1e4, q * 32767, t['feet'] @ [1, 2, 4, 8]].round().astype('<i2')); list_.append(dict(name=name, tags=tags(name), from_=at, rows=len(y), marks=marks(name, t))); at += len(y)
    for x in list_: x['from'] = x.pop('from_')
    head = json.dumps(dict(source='ACCAD Open Motion Project, The Ohio State University, CC BY 3.0, https://accad.osu.edu/research/motion-lab/mocap-system-and-data; laid on our bones by blender/people/bones/takes.py', who=who, fps=FPS, bones=NAMES, wide=rows[0].shape[1], takes=list_), separators=(',', ':')).encode(); head += b' ' * (-len(head) % 4)
    Path(path).write_bytes(b'TAKES1\0\0' + struct.pack('<I', len(head)) + head + np.concatenate(rows).tobytes()); return at

def person(folder, figure, who='Male1'):
    here = next(Path(folder).rglob(f'{who}_A1_Stand.bvh')).parent; files = [f for w in STANDING for f in here.glob(f'{who}_{w}.bvh')] + sorted(here.glob(f'{who}_[BC]*.bvh')); bent = [load(f) for f in files if any(w in f.name for w in ('_Run.', 'Crouch', 'RunTurn', 'B3_Walk'))]
    return Person(here / f'{who}_A1_Stand.bvh', bent, ours(figure)), files

if __name__ == '__main__':
    who = sys.argv[4] if len(sys.argv) > 4 else 'Male1'; p, files = person(sys.argv[1], sys.argv[2], who); print(f'their leg {p.leg:.3f}, ours {p.our_leg:.3f}: all ways x {p.much:.3f}'); takes = []
    for f in files:
        t = lay(p, f); name = f.stem.split('_', 1)[1].replace('_Working', ''); takes.append((name, t)); d = t['feet']
        v = np.linalg.norm(np.gradient(t['root'], 1 / FPS, axis=0), axis=1)
        print(f"{name:28} {len(t['yaw']) / FPS:5.1f} s  up to {v.max():.1f} m/s  a foot down {d.any(1).mean():.2f}  too long by {max(0, t['short'].max()) * 100:4.1f} cm  cut {tuple(map(int, t.get('cut', (0, 0))))}  {' '.join(tags(name))}  {marks(name, t)}")
    n = write(sys.argv[3], takes, who); print(n, 'rows,', Path(sys.argv[3]).stat().st_size // 1024, 'kB')
