"""What real people do over one stride, out of recordings (BVH), as small tables for gait.rs.
python3 -I recorded.py FOLDER OUT.json     FOLDER holds accad/ (docs/skeleton.md 4b says whose they are and under what licence)

A stride goes from one landing of a foot to its next. Both halves are laid over one another as left and right, so what comes
out is even. Turns are in radians: `yaw` to the left, `lean` ahead, `drop` to the right side; standing still is nought.
Places are in parts of the leg, hip to ankle. Everything is for the LEFT foot landing at 0; the right half is its mirror."""
import json, sys, numpy as np
from pathlib import Path
STEPS = 16
WHO = {'Female1': ('Female1_A01_Stand', ['Female1_B03_Walk1', 'Female1_B01_StandToWalk', 'Female1_B02_WalkToStand', 'Female1_C03_Run', 'Female1_C05_WalkToRun', 'Female1_C04_RunToWalk1', 'Female1_C02_RunToStand']),
       'Male1': ('Male1_A1_Stand', ['Male1_B3_Walk', 'Male1_B1_StandToWalk', 'Male1_B2_WalkToStand', 'Male1_C03_Run', 'Male1_C05_WalkToRun', 'Male1_C04_RunToWalk', 'Male1_C01_StandToRun', 'Male1_C02_RunToStand']),
       'Male2': ('Male2_A1_Stand', ['Male2_B3_Walk', 'Male2_B1_StandToWalk', 'Male2_B2_WalkToStand', 'Male2_C3_Run', 'Male2_C5_WalkToRun', 'Male2_C4_RunToWalk', 'Male2_C1_StandToRun', 'Male2_C2_RunToStand'])}
TRUNK = dict(hips='Hips', spine='Spine', chest='Spine1', neck='Neck', head='Head')

def read(path):
    names, parent, offset, chans, stack = [], [], [], [], []
    lines = iter(open(path, errors='replace')); at = 0
    for l in lines:
        w = l.split()
        if not w: continue
        if w[0] in ('ROOT', 'JOINT', 'End'):
            names.append(w[1] if w[0] != 'End' else names[at] + 'End'); parent.append(stack[-1] if stack else -1); offset.append(None); chans.append([]); at = len(names) - 1
        elif w[0] == '{': stack.append(at)
        elif w[0] == '}': stack.pop()
        elif w[0] == 'OFFSET': offset[at] = [float(x) for x in w[1:4]]
        elif w[0] == 'CHANNELS': chans[at] = w[2:]
        elif w[0] == 'Frame': dt = float(w[2]); break
    return names, parent, np.array(offset), chans, np.array([[float(x) for x in l.split()] for l in lines if l.strip()]), dt

def turn(axis, a):
    c, s, o, i = np.cos(a), np.sin(a), np.zeros_like(a), np.ones_like(a)
    return np.stack(dict(X=[i, o, o, o, c, -s, o, s, c], Y=[c, o, s, o, i, o, -s, o, c], Z=[c, -s, o, s, c, o, o, o, i])[axis], -1).reshape(*a.shape, 3, 3)

def world(path):
    names, parent, offset, chans, data, dt = read(path); T = len(data); k = 0; R, P = np.zeros((T, len(names), 3, 3)), np.zeros((T, len(names), 3))
    for j in range(len(names)):
        own, at = np.tile(np.eye(3), (T, 1, 1)), np.tile(offset[j], (T, 1))
        for c in chans[j]:
            v = data[:, k]; k += 1
            if c.endswith('position'): at[:, 'XYZ'.index(c[0])] = v
            else: own = own @ turn(c[0], np.radians(v))
        p = parent[j]
        if p < 0: R[:, j], P[:, j] = own, at
        else: R[:, j] = R[:, p] @ own; P[:, j] = P[:, p] + np.einsum('tij,tj->ti', R[:, p], at)
    # All at 60 a second; joints first by name.
    t = np.arange(0, (T - 1) * dt, 1 / 60); lo = (t / dt).astype(int); f = (t / dt - lo)
    P = P[lo] * (1 - f[:, None, None]) + P[np.minimum(lo + 1, T - 1)] * f[:, None, None]; R = R[lo] * (1 - f[:, None, None, None]) + R[np.minimum(lo + 1, T - 1)] * f[:, None, None, None]
    u, _, v = np.linalg.svd(R); return {n: i for i, n in enumerate(names)}, u @ v, P

def heading(I, P):
    """Which way the body looks: across both hips and both shoulders."""
    across = P[:, I['LeftUpLeg']] - P[:, I['RightUpLeg']] + P[:, I['LeftArm']] - P[:, I['RightArm']]; return np.arctan2(-across[:, 2], across[:, 0])

def soft(x, wide):
    k = np.hanning(wide + 2)[1:-1]; k /= k.sum(); pad = [(wide // 2, wide - 1 - wide // 2)] + [(0, 0)] * (x.ndim - 1); y = np.pad(x, pad, 'edge')
    return np.stack([np.convolve(y[:, i], k, 'valid') for i in range(x.shape[1])], -1) if x.ndim > 1 else np.convolve(y, k, 'valid')

def angles(R):
    """Yaw to the left, lean ahead, drop to the right, of a turn against the way one goes (z ahead, y up, x to the left)."""
    z, y = R[..., :, 2], R[..., :, 1]; x = R[..., :, 0]
    return np.stack([np.arctan2(z[..., 0], z[..., 2]), np.arctan2(-z[..., 1], np.hypot(z[..., 0], z[..., 2])), np.arctan2(x[..., 1], np.hypot(x[..., 0], x[..., 2]))], -1)

def of(folder, who):
    stand, files = WHO[who]; at = lambda n: next(Path(folder).rglob(n + '.bvh')); I, R, P = world(at(stand)); F = turn('Y', -heading(I, P))
    n = {k: np.einsum('tij,tjk->tik', F, R[:, I[b]]).mean(0) for k, b in TRUNK.items()}; n = {k: (lambda u, s, v: u @ v)(*np.linalg.svd(m)) for k, m in n.items()}
    leg = np.linalg.norm(P[0, I['LeftUpLeg']] - P[0, I['LeftLeg']]) + np.linalg.norm(P[0, I['LeftLeg']] - P[0, I['LeftFoot']]); low = {s: P[:, I[s + 'Foot'], 1].mean() for s in ('Left', 'Right')}
    foot0 = {s: np.arctan2(*(P[:, I[s + 'ToeBase']] - P[:, I[s + 'Foot']]).mean(0)[[1]], np.linalg.norm((P[:, I[s + 'ToeBase']] - P[:, I[s + 'Foot']]).mean(0)[[0, 2]])) for s in ('Left', 'Right')}
    found = []
    for name in files:
        I, R, P = world(at(name)); hips = P[:, I['Hips']]
        if len(P) < 30: continue
        way = np.gradient(soft(hips, 31), 1 / 60, axis=0); speed = np.hypot(way[:, 0], way[:, 2]); face = turn('Y', -np.arctan2(way[:, 0], way[:, 2]))
        for left, right, m in (('Left', 'Right', 1), ('Right', 'Left', -1)):
            reach = np.einsum('tij,tj->ti', face, P[:, I[left + 'Foot']] - hips)[:, 2]
            lands = [t for t in range(4, len(reach) - 4) if reach[t] == reach[max(0, t - 12):t + 13].max() and reach[t] > .22 * leg]
            for a, b in zip(lands, lands[1:]):
                v = speed[a:b].mean() / 100; k = np.abs(speed[a:b] / 100 - v).max() / max(v, .1)
                if not .5 < (b - a) / 60 < 1.7 or k > .22 or v < .6: continue
                w = np.arange(a, b + 1); s = np.linspace(0, b - a, STEPS, endpoint=False); lo = s.astype(int); f = s - lo; pick = lambda x: x[lo] * (1 - f.reshape(-1, *[1] * (x.ndim - 1))) + x[lo + 1] * f.reshape(-1, *[1] * (x.ndim - 1))
                # Straight ahead over the whole stride; what is left of a bend is taken out as a line.
                go = np.arctan2(*(hips[b] - hips[a])[[0, 2]]); G = turn('Y', np.array(-go)); own = {}
                level = lambda x: x - np.linspace(0, 1, len(x)).reshape(-1, *[1] * (x.ndim - 1)) * (x[-1] - x[0])
                for q, bone in TRUNK.items(): own[q] = pick(level(angles(np.einsum('ij,tjk,lk->til', G, R[w, I[bone]], n[q])))) * [m, 1, m]
                h = np.einsum('ij,tj->ti', G, hips[w] - hips[a]); h = level(h); own['move'] = pick(h - [h[:, 0].mean(), 0, h[:, 2].mean()])[:, :] / leg * [m, 1, 1]; own['move'][:, 1] += (hips[a, 1]) / leg
                for side, q in ((left, 'near'), (right, 'far')):
                    d = lambda x, y: np.einsum('ij,tj->ti', G, P[w, I[side + y]] - P[w, I[side + x]]); up, fore = d('Arm', 'ForeArm'), d('ForeArm', 'Hand'); out = 1 if side == 'Left' else -1
                    bend = np.arccos(np.clip((up * fore).sum(1) / np.linalg.norm(up, axis=1) / np.linalg.norm(fore, axis=1), -1, 1))
                    own['arm_' + q] = pick(np.stack([np.arctan2(up[:, 2], -up[:, 1]), np.arctan2(up[:, 0] * out, np.hypot(up[:, 1], up[:, 2])), bend, np.arctan2(fore[:, 0] * out, np.hypot(fore[:, 1], fore[:, 2]))], -1))
                    ft = d('Foot', 'ToeBase'); own['foot_' + q] = pick(np.stack([foot0[side] - np.arctan2(ft[:, 1], np.hypot(ft[:, 0], ft[:, 2])), (P[w, I[side + 'Foot'], 1] - low[side]) / leg, np.einsum('ij,tj->ti', G, P[w, I[side + 'Foot']] - hips[w])[:, 2] / leg], -1))
                found.append(dict(who=who, file=name, speed=v, time=(b - a) / 60, leg=leg / 100, high=0, **own))
    return found

def mean(all_, near, wide):
    """The strides around one speed, the nearer the more."""
    w = np.array([np.exp(-((s['speed'] - near) / wide) ** 2) for s in all_]); w /= w.sum(); out = {k: sum(x * s[k] for x, s in zip(w, all_)) for k in all_[0] if isinstance(all_[0][k], np.ndarray)}
    return dict(speed=float(sum(x * s['speed'] for x, s in zip(w, all_))), time=float(sum(x * s['time'] for x, s in zip(w, all_))), leg=float(sum(x * s['leg'] for x, s in zip(w, all_))), **out)

PACES = ((1.25, .2), (1.6, .2), (3.6, .4), (4.7, .35))

def even(m):
    """Nobody limps: the left half of a stride is the right half's mirror. Arms and feet are laid together, trunk against itself."""
    half = STEPS // 2; o = {}
    for k in TRUNK: o[k] = (m[k] + np.roll(m[k], half, 0) * [-1, 1, -1]) / 2; o[k][:, [0, 2]] -= o[k][:, [0, 2]].mean(0)
    o['move'] = (m['move'] + np.roll(m['move'], half, 0) * [-1, 1, 1]) / 2; o['move'] -= [0, 0, o['move'][:, 2].mean()]
    for k in ('arm', 'foot'): o[k] = (m[k + '_near'] + np.roll(m[k + '_far'], half, 0)) / 2
    return o

def table(all_):
    out = []
    for near, wide in PACES:
        m = mean(all_, near, wide); e = even(m); ground = [i for i in range(STEPS) if e['foot'][i, 1] < .035]
        # Froude: legs of another length do the same at another speed.
        out.append(dict(speed=round(m['speed'], 3), leg=round(m['leg'], 3), time=round(m['time'], 3), share=len(ground) / STEPS, **{k: np.round(v, 4).tolist() for k, v in e.items()}))
    return out

if __name__ == '__main__':
    all_ = [s for who in WHO for s in of(sys.argv[1], who)]
    for who in WHO: print(who, len([1 for s in all_ if s['who'] == who]), 'strides,', ' '.join(f"{s['speed']:.1f}" for s in all_ if s['who'] == who))
    deg = lambda x: np.degrees(x).round(0).astype(int); t = table(all_)
    for m in t:
        a = {k: np.array(v) for k, v in m.items() if isinstance(v, list)}; cm = m['leg'] * 100
        print(f"\n== {m['speed']:.2f} m/s, a step {m['speed'] * m['time'] / 2:.2f} m, {120 / m['time']:.0f} steps a minute, leg {m['leg']:.2f}, foot near the ground for {m['share']:.2f}")
        for k in TRUNK: print(f'{k:6} yaw', *deg(a[k][:, 0]), ' lean', *deg(a[k][:, 1]), ' drop', *deg(a[k][:, 2]))
        print('hips aside', *(a['move'][:, 0] * cm).round(1), ' up', *((a['move'][:, 1] - a['move'][:, 1].mean()) * cm).round(1), ' on', *(a['move'][:, 2] * cm).round(1))
        print('arm ahead', *deg(a['arm'][:, 0]), ' out', *deg(a['arm'][:, 1]), ' elbow', *deg(a['arm'][:, 2]))
        print('foot heel', *deg(a['foot'][:, 0]), ' high', *(a['foot'][:, 1] * cm).round(0).astype(int), ' ahead', *(a['foot'][:, 2] * cm).round(0).astype(int))
    if len(sys.argv) > 2:
        json.dump(dict(source='ACCAD Open Motion Project, The Ohio State University, CC BY 3.0; averaged by blender/people/bones/recorded.py', steps=STEPS, paces=t), open(sys.argv[2], 'w'), separators=(',', ':'))
