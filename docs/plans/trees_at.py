"""Every tree the game's own rule (src/world/strewn.rs) sets on the island: name, x, z, height of the ground, size, turn.
    python3 docs/plans/trees_at.py x0 z0 x1 z1        needs assets/areas/island_cove/tiles"""
import json, math, sys
from pathlib import Path
import numpy as np

A = Path("assets/areas/island_cove")
M32 = 0xFFFFFFFF
R = {}


def raw(tx, ty):
    if (tx, ty) not in R:
        b = (A / "tiles" / f"at_{tx}_{ty}.land").read_bytes()
        n = 257 * 257
        R[tx, ty] = (np.frombuffer(b[:2 * n], "<u2").reshape(257, 257), np.frombuffer(b[2 * n:6 * n], "<i2").reshape(257, 257, 2) / 32767, np.frombuffer(b[6 * n:10 * n], np.uint8).reshape(257, 257, 4) / 255)
    return R[tx, ty]


def spot(x, z):
    """Height, slope and paint; tiles are 128 m wide with a point every half metre, y is -z."""
    X, Y = (x + 512) * 2, (-z + 512) * 2
    tx, ty = int(X // 256), int(Y // 256)
    h, up, c = raw(tx - 4, ty - 4)
    i, j = X - tx * 256, Y - ty * 256
    a, b = int(i), int(j)
    u, v = i - a, j - b
    mix = lambda F: (F[b, a] * (1 - u) + F[b, a + 1] * u) * (1 - v) + (F[b + 1, a] * (1 - u) + F[b + 1, a + 1] * u) * v
    return float(mix(h.astype(float))), mix(up), mix(c)


def number(x, z, salt):
    rot = lambda v, k: ((v << k) | (v >> (32 - k))) & M32
    h = ((x & M32) * 0x9E3779B1 & M32) ^ rot((z & M32) * 0x85EBCA77 & M32, 13) ^ (salt * 0xC2B2AE3D & M32)
    for _ in range(2):
        h = (h ^ (h >> 15)) * 0x2C1B3C6D & M32
        h = (h ^ (h >> 12)) * 0x297A2D39 & M32
    return h ^ (h >> 15)


share = lambda n: (n >> 8) / (1 << 24)


def holds(w, x, z):
    d = math.hypot(x - w["at"][0], z - w["at"][1]) - w["wide"]
    if d > 5:
        return False
    ragged = 1.8 * math.sin(x * 0.31 + 1.3 * math.sin(z * 0.23)) + 1.1 * math.sin(z * 0.47 + x * 0.19 + 2) + 0.5 * math.sin(x * 1.3 + z * 0.9)
    t = min(max((d + ragged + 1.2) / 2.4, 0), 1)
    return 1 - t * t * (3 - 2 * t) > 0.5


def grove(x, z, wide, salt):
    cx, cz = math.floor(x / wide), math.floor(z / wide)
    t, u = (min(max((q - c * wide) / wide, 0), 1) for q, c in ((x, cx), (z, cz)))
    t, u = t * t * (3 - 2 * t), u * u * (3 - 2 * u)
    k = lambda i, j: share(number(cx + i, cz + j, salt))
    return (k(0, 0) * (1 - t) + k(1, 0) * t) * (1 - u) + (k(0, 1) * (1 - t) + k(1, 1) * t) * u


def kept_free(x, z):
    plan = json.loads((A / "tiles" / "tiles.json").read_text())
    if not R.get("free"):
        ways = [w.get("line", w.get("points", w)) if isinstance(w, dict) else w for w in plan["ways"]]
        R["free"] = plan["places"], np.array([p[:2] for w in ways for p in (w if isinstance(w[0], (list, tuple)) else [w])], float)
    places, ways = R["free"]
    return any(math.hypot(x - p["at"][0], z - p["at"][1]) < p["wide"] for p in places) or bool((np.hypot(ways[:, 0] - x, ways[:, 1] - z) < 1.9).any())


def trees(x0, z0, x1, z1, low, high, kinds=None):
    rules = json.loads((A / "area.json").read_text())["strewn"]
    for which, rule in enumerate(rules):
        if kinds and rule["kind"] not in kinds:
            continue
        cell = max(round(rule["apart"] * 2), 1)
        salt = which + 1
        for b in rule["kind"].encode():
            salt = (salt * 16777619 & M32) ^ b
        for x in range(math.floor(x0 * 2 / cell) - 1, math.floor(x1 * 2 / cell) + 2):
            for z in range(math.floor(z0 * 2 / cell) - 1, math.floor(z1 * 2 / cell) + 2):
                own = number(x, z, salt)
                luck = lambda k: share(number(own, k, salt))
                px, pz = (q * cell / 2 + math.floor((luck(k) * 0.8 + 0.1) * cell * 0.5 * 256) / 256 for q, k in ((x, 1), (z, 2)))
                if not (x0 <= px <= x1 and z0 <= pz <= z1):
                    continue
                if rule.get("within") and not holds(rule["within"], px, pz) or any(holds(w, px, pz) for w in rule.get("without", [])):
                    continue
                if kept_free(px, pz):
                    continue
                h, up, c = spot(px, pz)
                h = h / 65535 * (high - low) + low
                flat = math.hypot(*up)
                steep = flat / max(math.sqrt(max(1 - flat * flat, 0)), 0.01)
                likes = float(sum(a * b for a, b in zip((c[0], c[1], max(1 - c[0] - c[1], 0)), rule["on"])))
                if not rule["high"][0] <= h <= rule["high"][1] or steep > rule["steep"] or steep < rule.get("least_steep", 0):
                    continue
                chance = rule["share"] * likes
                if rule.get("groves", 0) > 0:
                    chance *= min(max((grove(px, pz, int(rule["groves"]), salt ^ 77) - 0.42) / 0.20, 0), 1)
                if luck(3) >= chance:
                    continue
                q = luck(4)
                yield rule["kind"], round(px, 2), round(pz, 2), round(h, 2), round(rule["size"][0] + (rule["size"][1] - rule["size"][0]) * q * math.sqrt(q), 2), round(luck(5) * 2 * math.pi, 2)


if __name__ == "__main__":
    sys.path.insert(0, "blender")
    import bake_tiles
    for t in trees(*map(float, sys.argv[1:5]), bake_tiles.LOW, bake_tiles.HIGH, sys.argv[5].split(",") if len(sys.argv) > 5 else None):
        print(*t)
