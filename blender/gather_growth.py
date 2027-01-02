#!/usr/bin/env python3
"""Gather trees, bushes and rocks from an area for land in tiles to grow.

    python3 blender/gather_growth.py twinmoon_cove far_shore

No Blender. Takes the shapes as they are in <from>/scene.glb and writes
<to>/tiles/growing.glb: each at four levels, for near by to far off. When the
shapes change, run it again; where things stand is not decided here but in
src/world/strewn.rs.

Birches are not in any scene: `birch.py` grows them, if the area's `strewn` asks,
and `sea_holly.py` sea holly. Mushrooms and pine cones lie ready in `shapes/forage.glb`: `forage.py`. So do redwoods and all else with a recipe in `tree_kinds/`: `trees.py`.

Meshes are named kind_number.Material.level.
"""
import json, struct, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import birch
import sea_holly
import trees
from lib.slim import slim

# Which shapes, and how many different ones of each: every one costs memory.
KINDS = {"pine": 12, "bush": 4, "boulder": 5, "slab": 4}  # the sixth boulder is wider above than below, and stands like an anvil
TYPES = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
BROWN = (0.050, 0.036, 0.027, 0.0)
# Black and cracked at the foot, dark twigs above: white all the way up it vanished before a bright sky.
BIRCH_RINGS = (0.20, 0.38, 0.36, 0.18)


class Shape:
    def __init__(self, at, up, color, uv, faces):
        self.at, self.up, self.color, self.uv, self.faces = at, up, color, uv, faces

    @staticmethod
    def join(all):
        first = np.cumsum([0] + [len(s.at) for s in all])
        uv = None if any(s.uv is None for s in all) else np.vstack([s.uv for s in all])
        return Shape(*[np.vstack([getattr(s, k) for s in all]) for k in ("at", "up", "color")], uv,
                     np.vstack([s.faces + f for s, f in zip(all, first)]))


def read(path, levels=False):
    """Shapes of KINDS by name and material; or, with `levels`, all that `write` wrote: by name, material and level."""
    raw = path.read_bytes()
    n = struct.unpack("<I", raw[12:16])[0]
    g, b = json.loads(raw[20:20 + n]), raw[28 + n:]

    def numbers(i):
        a = g["accessors"][i]
        v, w, d = g["bufferViews"][a["bufferView"]], WIDE[a["type"]], np.dtype(TYPES[a["componentType"]])
        at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        x = np.ndarray((a["count"], w), d, b, at, (v.get("byteStride", w * d.itemsize), d.itemsize)).copy()
        return x / np.iinfo(d).max if a.get("normalized") else x

    found = {}
    for m in g["meshes"]:
        if levels:
            name, material, level = m["name"].split(".")
            a = m["primitives"][0]["attributes"]
            s = Shape(numbers(a["POSITION"]), numbers(a["NORMAL"]), numbers(a["COLOR_0"]), None, numbers(m["primitives"][0]["indices"])[:, 0].astype(int).reshape(-1, 3))
            s.up = s.up / np.maximum(np.linalg.norm(s.up, axis=1, keepdims=True), 1e-9)
            found.setdefault(name, {}).setdefault(material, {})[int(level)] = s
            continue
        kind, _, number = m["name"].rpartition("_")
        if kind not in KINDS or not number.isdigit() or int(number) > KINDS[kind]:
            continue
        for p in m["primitives"]:
            a = p["attributes"]
            uv = numbers(a["TEXCOORD_0"]) if "TEXCOORD_0" in a else None
            s = Shape(numbers(a["POSITION"]), numbers(a["NORMAL"]), numbers(a["COLOR_0"]), uv, numbers(p["indices"])[:, 0].astype(int).reshape(-1, 3))
            found.setdefault(m["name"], {})[g["materials"][p["material"]]["name"]] = s
    return found


def pieces(s):
    """Which piece each face is part of: those that touch are one."""
    _, weld = np.unique(s.at.round(4), axis=0, return_inverse=True)
    faces = weld.ravel()[s.faces]
    label = np.arange(faces.max() + 1)
    while True:
        low, new = label[faces].min(1), label.copy()
        for c in range(3):
            np.minimum.at(new, faces[:, c], low)
        new = new[new]
        if (new == label).all():
            break
        label = new
    return np.unique(label[faces[:, 0]], return_inverse=True)[1].ravel()


def ball(fine):
    """A unit ball: 8 faces, or 20."""
    if not fine:
        at = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
        faces = np.array([[2, 4, 0], [2, 1, 4], [2, 5, 1], [2, 0, 5], [3, 0, 4], [3, 4, 1], [3, 1, 5], [3, 5, 0]])
    else:
        g = (1 + 5 ** 0.5) / 2
        at = np.array([[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g], [0, -1, -g], [0, 1, -g], [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]], float)
        at /= np.linalg.norm(at[0])
        faces = np.array([[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]])
    return at, faces


def round_it(points, colors, fine, sway, wide=None):
    """A ball as large as these points, dark below and light above as they are."""
    at, faces = ball(fine)
    low, high = np.percentile(points, 4, axis=0), np.percentile(points, 96, axis=0)
    # A ball of few faces lies inside the one it stands for.
    wide = wide or (1.25 if fine else 1.35)
    half = np.maximum((high - low) / 2, 0.02) * wide
    middle = (low + high) / 2
    up = at / half
    up /= np.linalg.norm(up, axis=1, keepdims=True)
    above = points[:, 1] > middle[1]
    # The middle one, not the mean: a few pale flowers would turn a bush to stone.
    top, under = (np.median(colors[m] if m.any() else colors, axis=0) for m in (above, ~above))
    k = (at[:, 1:2] + 1) / 2
    color = under * (1 - k) + top * k
    color[:, 3] *= sway
    return Shape(at * half + middle, up, color, np.zeros((len(at), 2)), faces)


def thin_leaves(s, keep):
    """Every so many of the leaves, larger; and balls of leaves with fewer faces."""
    which = pieces(s)
    many = np.bincount(which)
    out = []
    small = np.flatnonzero(many < 60)
    order = np.random.default_rng(5).permutation(small)[: max(1, len(small) // keep)]
    needles = np.median(s.color[np.unique(s.faces[many[which] < 60])][:, :3], axis=0)
    for p in range(len(many)):
        if many[p] >= 60:
            v = np.unique(s.faces[which == p])
            # The dark heart of a tuft. Fewer needles hide less of it, so it is
            # smaller here, and nearly as light as the needles before it.
            heart = round_it(s.at[v], s.color[v], True, 1.0, 0.85)
            heart.color[:, :3] = heart.color[:, :3] * 0.35 + needles * 0.65
            out.append(heart)
    faces = s.faces[np.isin(which, order)]
    # A leaf grows about its own middle.
    of = which[np.isin(which, order)]
    v, new = np.unique(faces, return_inverse=True)
    owner = np.zeros(len(v), int)
    owner[new.reshape(-1, 3)] = of[:, None]
    middles = np.stack([np.bincount(owner, s.at[v, c], len(many)) for c in range(3)], 1) / np.maximum(np.bincount(owner, minlength=len(many)), 1)[:, None]
    # A twig is long enough as it is.
    arm = s.at[v] - middles[owner]
    long = np.zeros(len(many))
    np.maximum.at(long, owner, np.linalg.norm(arm, axis=1))
    grown = np.where(long > 0.16, 1.0, keep ** 0.5 * 0.85)
    at = middles[owner] + arm * grown[owner][:, None]
    out.append(Shape(at, s.up[v], s.color[v], s.uv[v], new.reshape(-1, 3)))
    return Shape.join(out)


# As STROKES in src/world/needles.rs: across the card from -1 to 1, along it from 0 to 1.
STROKES = np.array([[-0.16, 0.10], [0.16, 0.06], [0.05, 1.00], [0.02, 0.08], [0.02, 0.42], [-0.92, 0.80], [-0.02, 0.02], [-0.02, 0.34], [0.88, 0.62]])


def strokes(s):
    """Pine needles from some way off: a few pointed strokes for each card, with no holes in them.
    The same as `solid` in src/world/needles.rs makes for the cove, from the same recipe."""
    recipe = json.loads((Path(__file__).resolve().parent.parent / "assets/recipes/needles.json").read_text())
    three = s.uv[s.faces]
    assert (three[..., 0] > 18).all(), "needles that are no cards"
    across = three[..., 0] - 20 - np.floor((three[..., 0] - 18) / 4) * 4
    along = three[..., 1]
    left, right, tip = (abs(across + 1) < 0.1) & (along < 0.1), (abs(across - 1) < 0.1) & (along < 0.1), along > 0.9
    # A card is two triangles; the one with both corners at the root says where all of it is.
    whole = np.flatnonzero(left.any(1) & right.any(1) & tip.any(1))[:: max(1, round(recipe["twigs"]))]
    a, b, d = (s.faces[whole, m[whole].argmax(1)] for m in (left, right, tip))
    pa, pb, pd = s.at[a], s.at[b], s.at[d]
    pd = np.where((across[whole, tip[whole].argmax(1)] < 0)[:, None], pd, pd - (pb - pa))
    x, y = STROKES[None, :, 0, None], STROKES[None, :, 1, None]
    at = pa[:, None] + (pb - pa)[:, None] * (x + 1) / 2 + (pd - pa)[:, None] * y
    color = np.empty(at.shape[:2] + (4,))
    color[..., :3] = (s.color[a, :3] * recipe["tone"])[:, None] * (recipe["root_light"] + recipe["tip_light"] * y)
    color[..., 3:] = s.color[a, 3:][:, None] * (1 - y) + s.color[d, 3:][:, None] * y
    n = len(at) * len(STROKES)
    return Shape(at.reshape(n, 3), np.repeat(s.up[a], len(STROKES), 0), color.reshape(n, 4), None, np.arange(n).reshape(-1, 3))


def coarser(s, cell):
    """One point for all that share a cell."""
    _, of = np.unique(np.floor(s.at / cell).astype(int), axis=0, return_inverse=True)
    of = of.ravel()
    n = np.bincount(of)
    mean = lambda x: np.stack([np.bincount(of, x[:, c]) for c in range(x.shape[1])], 1) / n[:, None]
    up = mean(s.up)
    up /= np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-3)
    faces = of[s.faces]
    faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
    return Shape(mean(s.at), up, mean(s.color), None if s.uv is None else mean(s.uv), np.unique(faces, axis=0))


def clumps(points, many):
    """Sort points into so many heaps."""
    heart = [points[0]]
    for _ in range(many - 1):
        heart.append(points[np.min([((points - h) ** 2).sum(1) for h in heart], 0).argmax()])
    heart = np.array(heart)
    for _ in range(12):
        near = ((points[:, None] - heart) ** 2).sum(2).argmin(1)
        heart = np.array([points[near == k].mean(0) if (near == k).any() else heart[k] for k in range(many)])
    return near


def trunk(bark, top, brown, stout=1.0, rings=(1, 1, 1, 1)):
    """Three-sided, along the real one: as thick as that is at chest height, not at its roots.
    `rings`: how bright it is at the foot, twice between, and up in the crown."""
    ground = 0.0
    at, hearts = bark.at, [np.array([0.0, bark.at[:, 1].min(), 0.0])]
    thick = None
    for high in (1.2, top[1] * 0.55):
        band = at[abs(at[:, 1] - ground - high) < 0.35]
        # Branches leave it; what is nearest to where it was below is the trunk.
        heart = hearts[-1]
        for reach in (1.2, 0.6, 0.45):
            near = band[np.linalg.norm((band - heart)[:, [0, 2]], axis=1) < reach]
            if len(near) > 3:
                heart = near.mean(0)
        near = band[np.linalg.norm((band - heart)[:, [0, 2]], axis=1) < 0.45]
        if thick is None and len(near) > 3:
            thick = np.median(np.linalg.norm((near - heart)[:, [0, 2]], axis=1)) * 1.15
        hearts.append(np.array([heart[0], ground + high, heart[2]]))
    hearts.append(top)
    thick = min(max(thick or 0.15, 0.08), 0.35) * stout
    turn = np.arange(3) * 2.0944
    side = np.stack([np.cos(turn), 0 * turn, np.sin(turn)], 1)
    ring = np.vstack([h + side * thick * k for h, k in zip(hearts, (1.35, 1.0, 0.8, 0.35))])
    faces = [f for r in range(0, 9, 3) for a, b in ((0, 1), (1, 2), (2, 0)) for f in ([r + a, r + a + 3, r + b], [r + b, r + a + 3, r + b + 3])]
    return Shape(ring, np.tile(side, (4, 1)), np.repeat([np.append(np.array(brown[:3]) * k, brown[3]) for k in rings], 3, 0), np.zeros((12, 2)), np.array(faces))


def limbs(stem, leaves, many):
    """Of a pine from afar: a branch from the trunk to each of its shelves, three faces round.
    Without them the shelves hang in the air."""
    pads = clumps(leaves, many)
    line = stem.at.reshape(-1, 3, 3).mean(1)
    out = []
    for k in range(many):
        if not (pads == k).any():
            continue
        end = leaves[pads == k].mean(0)
        # It leaves the trunk well below its shelf: the further out, the lower.
        out_ = np.linalg.norm((end - line[-1])[[0, 2]])
        high = np.clip(end[1] - 0.45 * out_ - 0.3, line[1][1], line[-1][1])
        start = np.array([np.interp(high, line[:, 1], line[:, c]) for c in range(3)])
        way = (end - start) / max(np.linalg.norm(end - start), 1e-3)
        side = np.cross(way, (0.0, 1.0, 0.0) if abs(way[1]) < 0.9 else (1.0, 0.0, 0.0))
        side /= np.linalg.norm(side)
        turn = np.arange(3) * 2.0944
        round_ = side * np.cos(turn)[:, None] + np.cross(way, side) * np.sin(turn)[:, None]
        at = np.vstack([start + round_ * 0.075, end + round_ * 0.03])
        faces = [f for a, b in ((0, 1), (1, 2), (2, 0)) for f in ([a, a + 3, b], [b, a + 3, b + 3])]
        out.append(Shape(at, np.vstack([round_, round_]), np.tile(BROWN, (6, 1)), np.zeros((6, 2)), np.array(faces)))
    return out


def crown(leaves, bark, many, full=1.0, arms=0):
    """A crown from afar: ragged tufts turned every way, each a low tent of five
    faces. Balls were cheaper and looked it: a wood of balloons."""
    rng = np.random.default_rng(3)
    # Leaves only: a clump that happened to be all flowers would be a pink stone.
    green = np.flatnonzero(leaves.color[:, 1] > leaves.color[:, 0])
    pick = rng.permutation(green)[:4000]
    at, color = leaves.at[pick], leaves.color[pick]
    near = clumps(at, many)
    middle, low, high = at.mean(0), at[:, 1].min(), at[:, 1].max()
    out = []
    for k in range(many):
        mine = near == k
        if mine.sum() < 6:
            continue
        heart = at[mine].mean(0)
        wide = np.sqrt(((at[mine] - heart) ** 2).sum(1).mean()) * 1.2 * full
        away = (heart - middle) / max(np.linalg.norm(heart - middle), 1e-3)
        face = away + rng.normal(0, 0.55, 3) + (0, 0.25, 0)
        face /= np.linalg.norm(face)
        side = np.cross(face, (0.0, 1.0, 0.0) if abs(face[1]) < 0.9 else (1.0, 0.0, 0.0))
        side /= np.linalg.norm(side)
        other = np.cross(face, side)
        turn = np.arange(5) * 1.2566 + rng.uniform(0, 6.28) + rng.normal(0, 0.18, 5)
        reach = wide * rng.uniform(0.75, 1.45, 5)[:, None]
        rim = heart + (side * np.cos(turn)[:, None] + other * np.sin(turn)[:, None]) * reach - face * wide * 0.3
        points = np.vstack([heart + face * wide * 0.35, rim])
        # Lit as the round of the whole crown, or it would glitter as she turns.
        up = (points - middle) / max(high - low, 0.1) * 2 + face * 0.35 + (0, 0.35, 0)
        up /= np.linalg.norm(up, axis=1, keepdims=True)
        paint = np.tile(np.median(color[mine], axis=0), (6, 1))
        paint[:, :3] *= rng.uniform(0.82, 1.12) * (0.78 + 0.34 * (points[:, 1:2] - low) / max(high - low, 0.1))
        paint[:, 3] *= 0.6
        out.append(Shape(points, up, paint, np.zeros((6, 2)), np.array([[0, a + 1, (a + 1) % 5 + 1] for a in range(5)])))
    if bark is not None:
        out.append(trunk(bark, middle, BROWN))
        if arms:
            out += limbs(out[-1], at, arms)
    return Shape.join(out)


def birch_leaves(s):
    """Each leaf of a birch: its foot, its tip and one broad side to the other, its middle, its colour."""
    six, color = s.at.reshape(-1, 6, 3), s.color.reshape(-1, 6, 4)
    return six[:, 0], six[:, 5], six[:, 2] - six[:, 1], six.mean(1), color.mean(1)


def slivers(s, many=2800, long=0.152):
    """A birch from twenty metres: fewer leaves, one narrow face each. Fewer and larger ones of
    the right shape looked like confetti; these read as twigs full of leaves."""
    foot, tip, flat, _, _ = birch_leaves(s)
    pick = np.sort(np.random.default_rng(7).permutation(len(foot))[:many])
    foot, way, flat = foot[pick], (tip - foot)[pick], flat[pick]
    was = np.linalg.norm(way, axis=1, keepdims=True)
    k = long * was / 0.078
    way, flat = way / was, flat / np.linalg.norm(flat, axis=1, keepdims=True)
    three = np.stack([foot + flat * k * 0.30, foot - flat * k * 0.25 + way * k * 0.15, foot + way * k], 1)
    of = (pick[:, None] * 6 + [1, 2, 5]).ravel()
    return Shape(three.reshape(-1, 3), s.up[of], s.color[of], s.uv[of], np.arange(len(of)).reshape(-1, 3))


def sprays(s, bark, many, long, wide, stout):
    """A birch from afar: hanging sprays, narrow and uneven, one face each."""
    rng = np.random.default_rng(11)
    _, _, _, middle, color = birch_leaves(s)
    pick = rng.permutation(len(middle))[:many]
    # As the leaves about it, and a little as the whole tree: far off the shades run together.
    paint = np.array([color[((middle - middle[p]) ** 2).sum(1) < 0.16].mean(0) for p in pick]) * 0.65 + color.mean(0) * 0.35
    hang = birch.unit(rng.normal(0, 0.55, (many, 3)) + [0, -0.8, 0])
    side = birch.unit(np.cross(hang, rng.normal(size=(many, 3))))
    long, wide = long * rng.uniform(0.6, 1.45, (many, 1)), wide * rng.uniform(0.6, 1.4, (many, 1))
    top = middle[pick] - hang * long * 0.4
    three = np.stack([top + side * wide * 0.5, top + hang * long * rng.uniform(0.1, 0.5, (many, 1)) - side * wide * 0.5, top + hang * long], 1)
    # Lit as the round of the whole crown, or it would glitter as she turns.
    heart = np.median(middle, axis=0)
    up = birch.unit((three - heart) / np.percentile(abs(middle - heart), 95, axis=0) + [0, 0.35, 0])
    paint = np.repeat(paint[:, None], 3, 1)
    paint[..., :3] *= rng.uniform(0.85, 1.15, (many, 1, 1))
    paint[..., 3] *= 0.6
    crown = Shape(three.reshape(-1, 3), up.reshape(-1, 3), paint.reshape(-1, 4), np.zeros((many * 3, 2)), np.arange(many * 3).reshape(-1, 3))
    return Shape.join([crown, trunk(bark, middle.mean(0) + [0, 1.5, 0], birch.FAR_BARK, stout, BIRCH_RINGS)])


# Boughs so thick hold somebody who stands on them (`HOLDS` in timber.rs), in the largest pines; and so low, in metres over the foot of a
# tree of its own size, a head meets them. From the trunk on so far out nobody walks.
THICK, HEAD, BESIDE = 0.030, 2.7, 0.55
# A bough is turned up by so many degrees at most; what hangs low even then is cut off.
LIFT = 44


def rotation(axis, by):
    x, y, z = axis
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(by) * k + (1 - np.cos(by)) * k @ k


def pruned(leaf, bark):
    """A pine as one walks under it (note 183): its thick boughs that hang down to a head are turned up, and those that begin too
    low for that are off, with all that grew on them. Trunks, roots and everything higher up stay as they were."""
    part = pieces(bark)
    many = part.max() + 1
    ends, thick, low, tall = [None] * many, np.zeros(many), np.zeros(many, bool), np.zeros(many)
    corners = [np.unique(bark.faces[part == k]) for k in range(many)]
    for k in range(many):
        faces = bark.at[bark.faces[part == k]]
        # A limb begins open: the edges that only one face has.
        weld = {}
        for face in faces.round(4):
            for a, b in ((0, 1), (1, 2), (2, 0)):
                key = tuple(sorted((tuple(face[a]), tuple(face[b]))))
                weld[key] = weld.get(key, 0) + 1
        rim = np.array([p for edge, n in weld.items() if n == 1 for p in edge])
        if len(rim):
            ends[k] = rim.mean(0)
            thick[k] = np.linalg.norm(rim - ends[k], axis=1).mean()
        tall[k] = np.ptp(faces[:, :, 1])
    # The trunk, or both of them: what goes up by itself and is thicker than any bough on it.
    stems = [k for k in range(many) if ends[k] is not None and thick[k] > 0.45 * thick.max() and tall[k] > 1.8]
    stem = np.vstack([bark.at[corners[k]] for k in stems])

    def grew_on(k):
        """What it began in: its first ring lies round a place on the middle of that."""
        best = (9.0, -1)
        for o in range(many):
            if o != k and ends[o] is not None and np.linalg.norm(ends[o] - ends[k]) > 1e-3 and thick[o] > thick[k]:
                best = min(best, (np.linalg.norm(bark.at[corners[o]] - ends[k], axis=1).min(), o))
        return best[1]

    on = [-1 if ends[k] is None or k in stems else grew_on(k) for k in range(many)]
    wood, hair = bark.at.copy(), leaf.at.copy()
    wood_up, hair_up = bark.up.copy(), leaf.up.copy()
    # Needles go with the wood nearest to them, and both faces of a leaf with one piece.
    kept = np.vstack([bark.at[corners[k]] for k in range(many)])
    whose = np.concatenate([np.full(len(corners[k]), k) for k in range(many)])
    card = pieces(leaf)
    middle = np.stack([np.bincount(card, leaf.at[leaf.faces].mean(1)[:, c]) for c in range(3)], 1) / np.bincount(card)[:, None]
    near = np.concatenate([whose[((kept[None] - m[:, None]) ** 2).sum(2).argmin(1)] for m in np.array_split(middle, max(1, len(middle) // 256))])
    hair_of = np.full(len(leaf.at), -1)
    hair_of[leaf.faces.ravel()] = np.repeat(near[card], 3)

    def family(k):
        all, new = {k}, {k}
        while new:
            new = {o for o in range(many) if on[o] in new} - all
            all |= new
        return sorted(all)

    def hangs(at, k, first):
        """Whether it is in the way of a head where it is thick: it ends at 0.45 of what it began with."""
        far = np.linalg.norm(at - first, axis=1)
        at = at[far <= far.max() * min(1.0, (1 - THICK / thick[k]) / 0.55 + 0.05)]
        level = np.abs(stem[None, :, 1] - at[:, None, 1]) < 0.5
        off = np.where(level, np.linalg.norm(stem[None, :, ::2] - at[:, None, ::2], axis=2), 9.0).min(1)
        return ((at[:, 1] < HEAD) & (off > BESIDE)).any()

    depth = lambda k: 0 if on[k] < 0 else 1 + depth(on[k])
    lifted = 0
    for k in sorted(range(many), key=depth):
        # Roots begin at the foot.
        if low[k] or k in stems or ends[k] is None or ends[k][1] < 0.8 or thick[k] < THICK:
            continue
        first, at = ends[k], wood[corners[k]]
        if not hangs(at, k, first):
            continue
        # Towards the light, as boughs grow where there is room: turned up where it begins, as little as will do.
        out = (at.mean(0) - first) * [1, 0, 1]
        axis = np.cross(out / max(np.linalg.norm(out), 1e-6), [0, 1, 0])
        turn = next((m for m in (rotation(axis, np.radians(d)) for d in range(4, LIFT + 1, 4)) if not hangs((at - first) @ m.T + first, k, first)), None)
        all = family(k)
        if turn is None:
            low[all] = True
            continue
        lifted += 1
        ours, hairs = np.unique(np.concatenate([corners[o] for o in all])), np.isin(hair_of, all)
        for at, up, which in ((wood, wood_up, ours), (hair, hair_up, hairs)):
            at[which], up[which] = (at[which] - first) @ turn.T + first, up[which] @ turn.T
        for o in all:
            if ends[o] is not None:
                ends[o] = turn @ (ends[o] - first) + first
    gone = low[near]
    print(f"pruned: {lifted} boughs turned up, {low.sum()} of {many} pieces of wood off, {100 * gone[card].mean():.0f} % of the needles")
    return Shape(hair, hair_up, leaf.color, leaf.uv, leaf.faces[~gone[card]]), Shape(wood, wood_up, bark.color, bark.uv, bark.faces[~low[part]])


def levels(parts):
    leaf = next((m for m in parts if m.startswith("Leaf")), None)
    if leaf is None:
        (name, s), = parts.items()
        size = (s.at.max(0) - s.at.min(0)).max()
        s.uv = None
        last = round_it(s.at, s.color, False, 1.0)
        last.uv = None
        return {name: [s, coarser(s, size / 11), coarser(s, size / 5), last]}
    s, bark = parts[leaf], parts.get("Bark")
    tree = bark is not None
    if leaf == "Leaf_Pine":
        s, bark = pruned(s, bark)
        # Where these stand the ground may slope any way: a little deeper, or roots reach out over it.
        for part in (s, bark):
            part.at = part.at - [0, 0.18, 0]
        # Of another material, for only the cards have holes, and holes are dear.
        far = strokes(s)
        bare = lambda c: Shape(c.at, c.up, c.color, None, c.faces)
        out = {leaf: {0: s}, "Leaf_Needles": {1: far, 2: bare(crown(far, bark, 104, 1.3, 7)), 3: bare(crown(far, bark, 14, 1.15))}}
    elif leaf == "Leaf_Birch":
        out = {leaf: [s, slivers(s), sprays(s, bark, 380, 0.66, 0.43, 0.95), sprays(s, bark, 84, 1.35, 0.95, 1.4)]}
    else:
        out = {leaf: [s, thin_leaves(s, 8 if tree else 5), crown(s, bark, 84 if tree else 14), crown(s, bark, 12 if tree else 4)]}
    if tree:
        out["Bark"] = [bark, coarser(bark, 0.16)]
    return out


def write(path, shapes):
    data, views, accessors, meshes = bytearray(), [], [], []

    def put(x, kind, target, edges=False):
        while len(data) % 4:
            data.append(0)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": x.nbytes, "target": target})
        data.extend(x.tobytes())
        a = {"bufferView": len(views) - 1, "componentType": {"f4": 5126, "u2": 5123, "i1": 5120}[x.dtype.str[1:]], "count": len(x), "type": kind}
        if x.dtype.kind == "u" and kind != "SCALAR":
            a["normalized"] = True
        if edges:
            a["min"], a["max"] = x.min(0).tolist(), x.max(0).tolist()
        accessors.append(a)
        return len(accessors) - 1

    for name, s in shapes.items():
        # No more points than the faces use.
        used, faces = np.unique(s.faces, return_inverse=True)
        assert len(used) < 65536, name
        a = {"POSITION": put(s.at[used].astype("<f4"), "VEC3", 34962, True), "NORMAL": put(s.up[used].astype("<f4"), "VEC3", 34962),
             "COLOR_0": put((s.color[used].clip(0, 1) * 65535).round().astype("<u2"), "VEC4", 34962)}
        if s.uv is not None:
            a["TEXCOORD_0"] = put(s.uv[used].astype("<f4"), "VEC2", 34962)
        meshes.append({"name": name, "primitives": [{"attributes": a, "indices": put(faces.ravel().astype("<u2"), "SCALAR", 34963)}]})
    while len(data) % 4:
        data.append(0)
    g = {"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(data)}], "bufferViews": views, "accessors": accessors, "meshes": meshes}
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = 12 + 8 + len(text) + 8 + len(data)
    # All at once: somebody may be reading it.
    new = path.with_suffix(".new")
    new.write_bytes(b"glTF" + struct.pack("<II", 2, whole) + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(data), 0x004E4942) + data)
    slim(new)
    new.replace(path)


def main():
    here = Path(__file__).resolve().parent.parent / "assets/areas"
    out = {}
    shapes = read(here / sys.argv[1] / "scene.glb")
    asked = {r["kind"] for r in json.loads((here / sys.argv[2] / "area.json").read_text())["strewn"]}
    if "birch" in asked:
        shapes |= {f"birch_{k + 1}": {m: Shape(*p) for m, p in birch.birch(k).items()} for k in range(birch.MANY)}
    made = {name: levels(parts) for name, parts in shapes.items()}
    if "holly" in asked:
        made |= {f"holly_{k + 1}": {m: [Shape(*s) for s in all] for m, all in sea_holly.grow(k).items()} for k in range(len(sea_holly.KINDS))}
    small = asked & {"cone", "bun", "agaric"}
    if small:
        made |= {k: m for k, m in read(Path(__file__).resolve().parent / "shapes/forage.glb", True).items() if k.rpartition("_")[0] in small}
    # Whatever has a recipe in tree_kinds/ comes with all its levels.
    for kind in sorted(asked):
        if (trees.KINDS / f"{kind}.json").exists():
            for k, r in enumerate(trees.recipes(kind)):
                made[f"{kind}_{k + 1}"] = {m: [Shape(*s) for s in all] for m, all in trees.grow(r, r["seed"]).items()}
    for name, parts in made.items():
        for material, all in parts.items():
            all = all if isinstance(all, dict) else dict(enumerate(all))
            print(f"{name:10} {material:12}", "  ".join(f"{k}:{len(s.faces):6}" for k, s in all.items()))
            for k, s in all.items():
                assert np.isfinite(s.at).all() and np.isfinite(s.up).all(), (name, material, k)
                out[f"{name}.{material}.{k}"] = s
    path = here / sys.argv[2] / "tiles/growing.glb"
    write(path, out)
    print(path, round(path.stat().st_size / 1e6, 1), "MB")


if __name__ == "__main__":
    main()
