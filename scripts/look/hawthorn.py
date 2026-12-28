#!/usr/bin/env python3
"""Hawthorn from its recipe, drawn plainly beside the photograph, without the game:
python3 scripts/look/hawthorn.py out.jpg [--game]
With --game it draws what src/world/hawthorn.rs grew: `cargo test --features autotest hawthorn -- --ignored` leaves it in target/hawthorn.json.

The crown is a cloud of places that want a leaf, pressed over by the wind (towards +x).
Wood grows towards the nearest of them, step by step, each taken when it is reached; so
branches fork, crowd and turn back on themselves as real ones do. Limbs are as stout as
what they carry. y is up."""
import json, sys
import numpy as np
from PIL import Image, ImageDraw

R = json.load(open("assets/recipes/hawthorn.json"))
STEP = 0.17


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def crown(rng, tall, wide, n):
    """Places for leaves: a low dome, steep to the wind, drawn out behind it, its underside
    rising from the bole and hanging again at the far end."""
    p = []
    lump = rng.normal(size=(9, 3)) * [wide * 0.36, tall * 0.10, wide * 0.24]
    many, depth = R["shelves"]
    tilt, start = rng.normal(0, 0.10, 2) + [-0.10, 0], rng.random()
    while len(p) < n:
        x, z = rng.uniform(-1, 1, 2)
        r = np.hypot(x, z * 1.05)
        if r > 1:
            continue
        # Highest a little to windward of the middle, longest to leeward.
        top = tall * (0.44 + 0.56 * (1 - abs(x + 0.10) ** 2.2) * (1 - 0.55 * z * z)) - tall * 0.13 * max(x, 0)
        low = tall * (0.22 + 0.12 * (1 - r) - 0.03 * max(x, 0) ** 2)
        k = rng.random() ** 0.72  # most of them near the top, where the light is
        q = np.array([(x + R["swept"]) * wide, low + (top - low) * k, z * wide * 0.80])
        # In shelves and lumps with gaps between.
        near = np.exp(-(((q - [R["swept"] * wide, tall * 0.7, 0] - lump) / [wide * 0.34, tall * 0.13, wide * 0.30]) ** 2).sum(1)).max()
        # Branches lie in shelves one above another, dark and hollow between.
        level = (q[1] / tall + tilt @ [q[0] / wide, q[2] / wide]) * many + start + 0.35 * np.sin(q[0] * 1.9 + start * 9) + 0.3 * np.sin(q[2] * 2.3 + start * 5)
        if rng.random() < depth * (1 - level % 1) ** 1.2 * 1.5 and k < 0.93:
            continue
        if rng.random() < R["ragged"] + (1 - R["ragged"]) * near:
            p.append(q)
    return np.array(p)


def grow(seed):
    rng = np.random.default_rng(seed)
    tall = R["tall"][0] + R["tall"][1] * rng.random()
    wide = tall * (R["wide"][0] + R["wide"][1] * rng.random()) / 1.55
    want = crown(rng, tall, wide, 1250)
    # The bole: short, leaning with the wind, never straight.
    bole = tall * (R["bole"][0] + R["bole"][1] * rng.random())
    at, up, way = [np.array([0, -0.15, 0.0])], [-1], unit(np.array([rng.uniform(-0.1, 0.45), 1, rng.uniform(-0.25, 0.25)]))
    while at[-1][1] < bole:
        way = unit(way + rng.normal(0, 0.20, 3) + [0.02, 0.10, 0])
        up.append(len(at) - 1)
        at.append(at[-1] + way * STEP)
    # It forks low, two to four ways, the stoutest with the wind. Limbs leave it slanting up, as it goes itself.
    trunk = way
    head, turn = len(at) - 1, rng.uniform(0, 6.28)
    for k in range(rng.integers(2, 5)):
        go, k0 = unit(unit(np.array([np.cos(turn + k * 2.2) + 0.35, rng.uniform(0.65, 1.15), np.sin(turn + k * 2.2)])) + trunk * 0.25), head
        for _ in range(rng.integers(2, 5)):
            go = unit(go + rng.normal(0, 0.22, 3) + [0.03, 0.05, 0])
            at.append(at[k0] + go * STEP)
            up.append(k0)
            k0 = len(at) - 1
    at, up = np.array(at), list(up)
    left = want.copy()
    bend = {}
    for turn in range(70):
        if len(left) < 25:
            break
        d = np.linalg.norm(left[:, None] - at[None], axis=2)
        d[:, :head] = 9e9  # nothing sprouts from the foot
        who = d.argmin(1)
        far = d[np.arange(len(left)), who]
        new = []
        for k in np.unique(who[far < 1.7]):
            pull = unit(left[(who == k) & (far < 1.7)] - at[k]).sum(0)
            along = at[k] - at[up[k]] if up[k] >= 0 else np.array([0, STEP, 0])
            go = unit(unit(pull) + unit(along) * 0.45 + rng.normal(0, R["gnarled"], 3) + [0.10, 0, 0])
            q = at[k] + go * STEP
            if np.linalg.norm(at - q, axis=1).min() > STEP * 0.45:
                new.append((q, k))
        if not new:
            break
        at = np.vstack([at, [q for q, _ in new]])
        up += [int(k) for _, k in new]
        left = left[np.linalg.norm(left[:, None] - at[None], axis=2).min(1) > STEP * 1.25]
    up = np.array(up)
    # As stout as what it carries.
    carry = np.zeros(len(at))
    kids = np.zeros(len(at), int)
    for i in range(len(at) - 1, 0, -1):
        carry[i] = max(carry[i], 1.0)
        carry[up[i]] += carry[i]
        kids[up[i]] += 1
    thick = 0.0052 * carry ** 0.46 * (tall / 3.4) * (R["stout"] / 0.040)
    thick[:4] *= [1.5, 1.22, 1.08, 1.0]
    # Old limbs have no corners: each stout step goes between the one it grew from and its stoutest child.
    child = np.zeros(len(at), int)
    for i in range(1, len(at)):
        if child[up[i]] == 0 or thick[i] > thick[child[up[i]]]:
            child[up[i]] = i
    stout = (np.clip((thick - 0.015) / 0.04, 0, 1) * 0.6 * (child > 0))[:, None]
    stout[0] = 0
    for _ in range(3):
        at = at + ((at[up] + at[child]) / 2 - at) * stout
    return dict(fork=at[head][1], at=at, up=up, thick=thick, kids=kids, tall=tall, wide=wide, rng=rng)


def drawn(t, simple):
    """Triangles with a colour each and a normal: wood, then leaves."""
    rng, at, up, thick, kids = np.random.default_rng(7), t["at"], t["up"], t["thick"], t["kids"]
    tris, nor, col = [], [], []
    fine = R["finest"][simple]
    way = np.zeros_like(at)
    way[1:] = unit(at[1:] - at[up[1:]])
    way[0] = way[1]
    dark, light = np.array(R["bark_dark"]), np.array(R["bark_light"])
    for i in range(1, len(at)):
        r = thick[i]
        if r < fine:
            continue
        j = up[i]
        sides = max(3, min([8, 5, 3][simple], int(3 + r * 45)))
        if r < R["strips"][simple]:
            # Too thin to be round.
            s = unit(np.cross(way[i], [0.31, 0.2, 0.93] + rng.normal(0, 0.6, 3))) * r * 1.3
            c = dark + (light - dark) * np.clip(rng.normal(0.35, 0.2), 0, 1)
            tris.append([at[j] - s, at[i] + (at[i] - at[j]) * 0.12, at[j] + s]); nor.append(np.array([0, 1.0, 0])); col.append(c)
            continue
        ang = np.arange(sides) * 2 * np.pi / sides
        def ring(c, w, rr, s):
            a = unit(np.cross(w, [0.31, 0.2, 0.93])); b = np.cross(w, a)
            # A thorn's bole is fluted, not round.
            f = 1 + (0.16 * np.sin(ang * 3 + 1.7 + c[1] * 2) if rr > 0.05 and simple == 0 else 0)
            return c + (np.outer(np.cos(ang), a) + np.outer(np.sin(ang), b)) * np.reshape(rr * f, (-1, 1)), np.outer(np.cos(ang), a) + np.outer(np.sin(ang), b)
        p, n0 = ring(at[j], way[j] if j else way[1], min(thick[j], r * 1.25), 0)
        q, n1 = ring(at[i], way[i], r, 1)
        for k in range(sides):
            m = (k + 1) % sides
            tris += [[p[k], q[k], p[m]], [p[m], q[k], q[m]]]
            nor += [unit(n0[k] + n0[m]), unit(n1[k] + n1[m])]
            shade = np.clip(rng.normal(0.45, 0.22), 0, 1)
            c = dark + (light - dark) * shade
            # Moss on the side away from the sun, on what is stout.
            green = np.clip((unit(n0[k] + n0[m]) @ [0.45, 0.1, -0.85]) * 1.2, 0, 1) * np.clip((r - 0.03) / 0.05, 0, 1) * 0.75
            c = c * (1 - green) + np.array(R["moss"]) * green
            col += [c, c]
    woods = len(tris)
    # Leaves are a skin over the crown: where wood ends and few neighbours stand further out.
    ends = np.flatnonzero(carry_of(t) <= 6)
    pts = at[ends]
    lo, hi = np.percentile(pts, 3, axis=0), np.percentile(pts, 97, axis=0)
    mid, half = (lo + hi) / 2 - [0, (hi - lo)[1] * 0.25, 0], (hi - lo) / 2 + 0.15
    gap = np.linalg.norm(pts[:, None] - pts[None], axis=2)
    w = np.exp(-(gap / 0.42) ** 2)
    lean = pts - (w @ pts) / w.sum(1)[:, None]
    open_ = np.linalg.norm(lean, axis=1)
    face_out = unit(lean + unit((pts - mid) / half) * 0.05)
    D, M, S = (np.array(R[k]) for k in ("leaf_dark", "leaf_mid", "leaf_sunny"))

    def skin(many, power):
        c = (open_ + 0.02) ** power
        return rng.choice(len(ends), many, p=c / c.sum())

    def lightness(root, out):
        off = (root - mid) / half
        return 0.34 + 0.30 * out[:, 1] + 0.20 * off[:, 1]

    # Beneath it, large and dull, lying along the skin: they close the crown, and are its hollows.
    many, wide = R["under"][simple], R["under_wide"][simple]
    who = skin(many, 0.6)
    out = unit(face_out[who] + rng.normal(0, 0.25, (many, 3)))
    x = unit(np.cross(out, rng.normal(size=(many, 3)))); y = np.cross(out, x)
    root = pts[who] - out * (0.05 + 0.28 * wide) + (x * rng.normal(0, 0.10, (many, 1)) + y * rng.normal(0, 0.10, (many, 1)))
    lit = np.clip(lightness(root, out) * (0.88 if simple == 0 else 0.42) + rng.normal(0, 0.06, many), 0, 1)
    for k in range(many):
        turn = rng.uniform(0, 6.28)
        tris.append([root[k] + (x[k] * np.cos(g + turn) + y[k] * np.sin(g + turn)) * wide * rng.uniform(0.35, 0.72) for g in (0, 2.1, 4.2)])
        nor.append(out[k]); col.append(D + (M - D) * lit[k])
    # A spray is three small leaves from one twig, each a single triangle.
    many, size = R["sprays"][simple], R["spray"][simple]
    who = skin(many, 1.1)
    out = unit(face_out[who] + rng.normal(0, 0.30, (many, 3)))
    root = pts[who] + rng.normal(0, 0.10, (many, 3)) + out * rng.uniform(0.0, 0.10, (many, 1))
    lit = np.clip(lightness(root, out) + rng.normal(0, 0.13, many), 0, 1)
    tone = D + (M - D) * np.clip(lit * 2, 0, 1)[:, None] + (S - M) * np.clip(lit * 2 - 1, 0, 1)[:, None]
    way = unit(np.cross(out, rng.normal(size=(many, 3))) + [0.5, 0.05, 0] + out * 0.35)
    for k in range(many):
        side = unit(np.cross(way[k], out[k]))
        for g in (-0.9, 0.0, 0.9):
            go = unit(way[k] * np.cos(g) + side * np.sin(g) + rng.normal(0, 0.22, 3))
            across = unit(np.cross(go, out[k] + rng.normal(0, 0.35, 3)))
            long = size * rng.uniform(0.7, 1.25)
            foot = root[k] + go * long * 0.12
            tris.append([foot, foot + go * long * 0.62 + across * long * 0.36, foot + go * long - across * long * 0.16])
            nor.append(unit(out[k] + 0.4 * unit(np.cross(across, go)) * np.sign(np.cross(across, go) @ out[k] + 1e-9)))
            col.append(tone[k] * rng.uniform(0.82, 1.16))
    return np.array(tris), np.array(nor), np.array(col), woods


def carry_of(t):
    c = np.ones(len(t["at"]))
    for i in range(len(c) - 1, 0, -1):
        c[t["up"][i]] += c[i]
    return c


def from_game(tree):
    """The four ways of drawing one tree, the one for who stands under it first, as `drawn` gives them."""
    out = []
    for simple, (leaves, wood) in enumerate(tree):
        tris, nor, col = [], [], []
        for (at, up, color, index), bark in ((wood, simple < 2), (leaves, False)):
            if not index:
                continue
            f = np.array(index).reshape(-1, 3)
            tris.append(np.array(at)[f]); nor.append(np.array(up)[f].mean(1))
            c = np.array(color)[f].mean(1)[:, :3]
            # Close by the game's own bark goes on; here a plain brown.
            col.append(np.tile([0.065, 0.058, 0.046], (len(f), 1)) if bark else c)
        out.append((np.concatenate(tris), np.concatenate(nor), np.concatenate(col), len(wood[3]) // 3))
    return out


def look(im, box, tree, turn, tall=4.6, wind=1):
    """Flat triangles, far ones first; into this box of the picture, seen from `turn` round it."""
    tris, nor, col, _ = tree
    c, s = np.cos(turn), np.sin(turn)
    m = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    p, n = tris @ m.T, nor @ m.T
    sun = unit(np.array([-0.45, 0.80, 0.40]))
    light = 0.50 + 1.15 * np.clip(np.abs(n @ sun) * 0.3 + (n @ sun) * 0.7, 0, 1)
    rgb = np.clip(col * light[:, None] * 1.5, 0, 1) ** (1 / 2.2) * 255
    x0, y0, x1, y1 = box
    px = (y1 - y0) / tall
    d = ImageDraw.Draw(im)
    for i in np.argsort(p[:, :, 2].mean(1)):
        d.polygon([(x0 + (x1 - x0) * 0.42 + q[0] * px, y1 - (y1 - y0) * 0.05 - q[1] * px) for q in p[i]], fill=tuple(int(v) for v in rgb[i]))


if __name__ == "__main__":
    K = 2
    W, H = 1640, 1330
    im = Image.new("RGB", (W * K, H * K), (205, 214, 224))
    game = "--game" in sys.argv
    trees = json.load(open("target/hawthorn.json"))[:4] if game else [grow(s) for s in (3, 11, 27, 42)]
    for k, t in enumerate(trees):
        g = from_game(t)[1:] if game else [drawn(t, simple) for simple in range(3)]
        print("tree", k, "tall %.1f wide %.1f" % tuple(np.ptp(g[0][0][:, :, i]) for i in (1, 0)), "wood+leaves:", [(w, len(a) - w) for a, _, _, w in g])
        if k == 0:
            look(im, (0, 0, 820 * K, 560 * K), g[0], 0.0)
            look(im, (0, 890 * K, 547 * K, 1330 * K), g[0], 1.4)
            look(im, (547 * K, 890 * K, 1094 * K, 1330 * K), g[1], 0.0)
            look(im, (1094 * K, 890 * K, 1640 * K, 1330 * K), g[2], 0.0)
        else:
            look(im, ((k - 1) * 547 * K, 560 * K, k * 547 * K, 890 * K), g[0], 0.0)
    im = im.resize((W, H), Image.LANCZOS)
    ph = Image.open("reference/hawthorn/02.jpg").convert("RGB"); ph.thumbnail((820, 560)); im.paste(ph, (820, 0))
    im.save(sys.argv[1], quality=90)
