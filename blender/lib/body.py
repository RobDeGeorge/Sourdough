"""A bare person from the MakeHuman base body: the one thing in this world not made by our own hands (the owner's yes,
27 December 2026). Only its data is used, which is CC0: a mesh and lists of how far each point moves for "older", "longer
nose" and so on. No line of the program. Where it came from, version and checksum: docs/people.md.

Out comes everything measured in metres, facing +y, standing on z = 0, as our people do. Nothing here needs Blender."""

import gzip
from pathlib import Path

import numpy as np


class Base:
    def __init__(self, data):
        self.data = Path(data)
        points, uv, group, self.faces, self.maps = [], [], None, {}, {}
        for line in open(self.data / "3dobjs/base.obj"):
            p = line.split()
            if not p:
                continue
            if p[0] == "v":
                points.append([float(x) for x in p[1:4]])
            elif p[0] == "vt":
                uv.append([float(x) for x in p[1:3]])
            elif p[0] == "g":
                group = p[1]
            elif p[0] == "f":
                pairs = [q.split("/") for q in p[1:]]
                self.faces.setdefault(group, []).append([int(q[0]) - 1 for q in pairs])
                self.maps.setdefault(group, []).append([int(q[1]) - 1 for q in pairs])
        self.points, self.uv = np.array(points), np.array(uv)

    def slider(self, name):
        """How far every point goes: `name` as "nose/nose-hump-incr"."""
        move = np.zeros_like(self.points)
        with gzip.open(self.data / "targets" / f"{name}.target.gz", "rt") as f:
            rows = [r.split() for r in f if r.strip() and not r.startswith("#")]
        if rows:  # "average" moves nothing
            move[[int(r[0]) for r in rows]] = [[float(x) for x in r[1:4]] for r in rows]
        return move

    def group(self, name):
        return sorted({i for f in self.faces[name] for i in f})


def between(x, stops):
    """Shares of the two stops that x lies between: {name: share}."""
    names = list(stops)
    for a, b in zip(names, names[1:]):
        if x <= stops[b]:
            t = min(1.0, max(0.0, (x - stops[a]) / (stops[b] - stops[a])))
            return {k: v for k, v in ((a, 1 - t), (b, t)) if v > 1e-6}
    return {names[-1]: 1.0}


def grown(base, who):
    """The big sliders: sex, age, where from, muscle and weight. All of `who` between 0 and 1, but `age` in years."""
    sex = between(who.get("woman", 0.5), {"male": 0, "female": 1})
    age = between(who.get("age", 35), {"child": 11, "young": 25, "old": 90})
    muscle = between(who.get("muscle", 0.5), {"minmuscle": 0, "averagemuscle": 0.5, "maxmuscle": 1})
    weight = between(who.get("weight", 0.5), {"minweight": 0, "averageweight": 0.5, "maxweight": 1})
    roots = who.get("roots", {"caucasian": 1})
    whole = sum(roots.values())
    move = np.zeros_like(base.points)
    for s, a in sex.items():
        for g, b in age.items():
            for r, c in roots.items():
                move += a * b * c / whole * base.slider(f"macrodetails/{r}-{s}-{g}")
            for m, c in muscle.items():
                for w, d in weight.items():
                    move += a * b * c * d * base.slider(f"macrodetails/universal-{s}-{g}-{m}-{w}")
    return move


PAIRS = [("incr", "decr"), ("up", "down"), ("out", "in"), ("forward", "backward"), ("uncompress", "compress"), ("convex", "concave")]


def shaped(base, sliders):
    """The small sliders, -1 to 1: {"nose/nose-hump": 0.4, "eyes/eye-scale": -0.2}. What starts with "eye-" or "cheek-"
    is there for the left and the right, and moves both."""
    move = np.zeros_like(base.points)
    for name, much in sliders.items():
        folder, what = name.rsplit("/", 1)
        both = [f"{side}-{what}" for side in "lr"] if folder in ("eyes", "cheek", "ears") and what[:2] not in ("l-", "r-") else [what]
        for one in both:
            stem, ends = base.data / "targets" / folder, [""]
            if not (stem / f"{one}.target.gz").exists():
                ends = next(["-" + p if much > 0 else "-" + q] for p, q in PAIRS if (stem / f"{one}-{p}.target.gz").exists() and (stem / f"{one}-{q}.target.gz").exists())
            move += abs(much) * base.slider(f"{folder}/{one}{ends[0]}")
    return move


def ours(points):
    """Tenths of a metre, y up, looking along z: ours are metres, z up, looking along y."""
    return np.stack([-points[:, 0], points[:, 2], points[:, 1]], 1) * 0.1


def person(base, who):
    """All points of somebody, and of the same person with the eyes shut."""
    sliders = dict(who.get("face", {}))
    points = base.points + grown(base, who) + shaped(base, sliders) + shaped(base, who.get("body", {}))
    shut = points + base.slider("expression/units/caucasian/eye-left-closure") + base.slider("expression/units/caucasian/eye-right-closure")
    points, shut = ours(points), ours(shut)
    feet = points[base.group("body")][:, 2].min()
    tall = points[base.group("body")][:, 2].max() - feet
    size = who["tall"] / 100 / tall if "tall" in who else 1.0
    for p in (points, shut):
        p[:, 2] -= feet
        p *= size
    return points, shut
