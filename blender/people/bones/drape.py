"""Lays the old man's net on his new legs. Today's net was made for the stiff figure, whose thighs are thinner and lie lower.

    cargo test the_seat_of_the_old_man -- --ignored --nocapture > seat.log       (how his bones lie while he sits)
    python3 blender/people/bones/drape.py seat.log assets/things/fisherman.glb assets/things/people/islander-fisher.glb new.glb

Each leg is measured round its bone, as far as its trousers go; what of the net lies in there is brought out to just above the cloth,
and what is near comes along a little, so that no mesh is torn. Threads keep their thickness.
Today's net stays in the file, for the figure it was made for; this one is `Fisher_NetReal`.
"""
import json, struct, sys
import numpy as np

LIES = 0.006  # above the cloth
PLAY = 0.030  # so far from it the net still feels that it was lifted
BIT = 0.008   # a bit of thread, that moves as one

TYPES = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1", 5120: "i1", 5122: "<i2"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class File:
    def __init__(self, path):
        b = open(path, "rb").read()
        n = struct.unpack("<I", b[12:16])[0]
        self.told, self.data = json.loads(b[20:20 + n]), bytearray(b[28 + n:])

    def read(self, i):
        a = self.told["accessors"][i]
        v = self.told["bufferViews"][a["bufferView"]]
        kind, wide = np.dtype(TYPES[a["componentType"]]), WIDE[a["type"]]
        step = v.get("byteStride", kind.itemsize * wide)
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        raw = np.frombuffer(bytes(self.data[start:start + step * (a["count"] - 1) + kind.itemsize * wide]) + bytes(step), np.uint8)
        rows = raw[np.arange(a["count"])[:, None] * step + np.arange(kind.itemsize * wide)]
        out = rows.copy().view(kind).reshape(a["count"], wide).astype(np.float64 if kind.kind == "f" else np.int64)
        if a.get("normalized"):
            out = out / np.iinfo(kind).max
        return out


def seated(path, bones):
    """The trousers where he sits, and which bone moves each point most."""
    f, at, most = File(path), [], []
    for p in f.told["meshes"][0]["primitives"]:
        if f.told["materials"][p["material"]]["name"] not in ("Suit", "Shoes"):
            continue
        a = p["attributes"]
        x, j, w = f.read(a["POSITION"]), f.read(a["JOINTS_0"]), f.read(a["WEIGHTS_0"])
        w = w / w.sum(1, keepdims=True)
        x = np.c_[x, np.ones(len(x))]
        at.append(sum(w[:, k:k + 1] * np.einsum("nij,nj->ni", bones[j[:, k]], x)[:, :3] for k in range(4)))
        most.append(j[np.arange(len(j)), w.argmax(1)])
    return np.concatenate(at), np.concatenate(most)


class Leg:
    """A piece of leg round its bone: how far the cloth goes, by the way along and the angle."""
    ALONG, ROUND = 26, 32

    def __init__(self, a, b, points, over=0.12):
        self.a, self.long = a, np.linalg.norm(b - a)
        self.way = (b - a) / self.long
        self.up = np.cross(self.way, [1.0, 0, 0]); self.up /= np.linalg.norm(self.up)
        self.side = np.cross(self.way, self.up)
        self.over = over
        t, angle, far = self.seen(points)
        ok = (t > 0) & (t < 1) & (far < 0.16)
        grid = np.zeros((self.ALONG, self.ROUND))
        np.maximum.at(grid, ((t[ok] * self.ALONG).astype(int), (angle[ok] * self.ROUND).astype(int) % self.ROUND), far[ok])
        # Where no point fell the neighbours say it; then the hem of every cell is a little rounded.
        for _ in range(40):
            near = np.stack([np.roll(grid, 1, 1), np.roll(grid, -1, 1), np.vstack([grid[:1], grid[:-1]]), np.vstack([grid[1:], grid[-1:]])])
            mean = np.where(near > 0, near, 0).sum(0) / np.maximum((near > 0).sum(0), 1)
            grid = np.where(grid == 0, mean, grid)
        around = np.stack([np.roll(grid, 1, 1), np.roll(grid, -1, 1), np.vstack([grid[:1], grid[:-1]]), np.vstack([grid[1:], grid[-1:]])])
        self.grid = np.maximum(grid, 0.5 * grid + 0.125 * around.sum(0))

    def seen(self, p):
        v = p - self.a
        t = (v @ self.way / self.long + self.over) / (1 + 2 * self.over)
        x, y = v @ self.up, v @ self.side
        return t, np.arctan2(y, x) / (2 * np.pi) % 1.0, np.hypot(x, y)

    def out(self, p):
        """How far each has to go outward to lie on the cloth (less than nothing: it is outside), and which way that is."""
        t, angle, far = self.seen(p)
        i, j = np.clip(t * self.ALONG - 0.5, 0, self.ALONG - 1.001), angle * self.ROUND - 0.5
        i0, j0 = np.floor(i).astype(int), np.floor(j).astype(int)
        u, v = i - i0, j - j0
        g = lambda a, b: self.grid[a, b % self.ROUND]
        cloth = (1 - u) * ((1 - v) * g(i0, j0) + v * g(i0, j0 + 1)) + u * ((1 - v) * g(i0 + 1, j0) + v * g(i0 + 1, j0 + 1))
        flat = p - self.a - np.outer((p - self.a) @ self.way, self.way)
        way = flat / np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-6)
        return np.where((t > 0) & (t < 1), cloth - far, -1.0), way


def lay(points, legs):
    """The net on the legs. Bits of thread as long as they are thick move as one, and what lies beside them comes along."""
    _, bit = np.unique(np.round(points / BIT).astype(int), axis=0, return_inverse=True)
    bit = bit.ravel()
    many = np.bincount(bit)
    middle = np.stack([np.bincount(bit, points[:, k]) / many for k in range(3)], 1)
    apart = np.linalg.norm(middle[:, None] - middle[None], axis=2)
    near = np.exp(-(apart / PLAY) ** 2)
    near /= near.sum(1, keepdims=True)
    moved = np.zeros_like(middle)
    for turn in range(60):
        for leg in legs:
            need, way = leg.out(middle + moved)
            moved += way * np.maximum(need + LIES, 0)[:, None]
        if turn < 45:
            # Evened out, so that a mesh is not torn; then lifted again where that let it sink.
            moved = 0.6 * moved + 0.4 * near @ moved
    close = np.exp(-(np.linalg.norm(points[:, None] - middle[None], axis=2) / BIT) ** 2)
    return points + (close / close.sum(1, keepdims=True)) @ moved


def add(f, rows):
    """Numbers at the end of the file; gives the number they are found by."""
    raw = rows.astype("<f4").tobytes()
    f.data += bytes(-len(f.data) % 4)
    f.told["bufferViews"].append({"buffer": 0, "byteOffset": len(f.data), "byteLength": len(raw), "target": 34962})
    f.data += raw
    f.told["accessors"].append({"bufferView": len(f.told["bufferViews"]) - 1, "componentType": 5126, "count": len(rows), "type": "VEC3",
                                "min": rows.astype("<f4").min(0).tolist(), "max": rows.astype("<f4").max(0).tolist()})
    return len(f.told["accessors"]) - 1


def write(f, path):
    f.data += bytes(-len(f.data) % 4)
    f.told["buffers"][0]["byteLength"] = len(f.data)
    told = json.dumps(f.told, separators=(",", ":")).encode()
    told += b" " * (-len(told) % 4)
    with open(path, "wb") as out:
        out.write(struct.pack("<4sII", b"glTF", 2, 28 + len(told) + len(f.data)) + struct.pack("<I4s", len(told), b"JSON") + told)
        out.write(struct.pack("<I4s", len(f.data), b"BIN\0") + bytes(f.data))


def main():
    seat, old, body, new = sys.argv[1:5]
    bones = np.array([json.loads(l.split("BONE ")[1]) for l in open(seat, errors="ignore") if l.startswith("BONE ")]).reshape(-1, 4, 4).transpose(0, 2, 1)
    names = json.load(open(body.replace(".glb", ".json")))
    made, names = np.array(names["made"]), names["bones"]
    at = lambda b: (bones[names.index(b)] @ np.r_[made[names.index(b)], 1])[:3]
    cloth, most = seated(body, bones)
    legs = []
    for s in "lr":
        for a, b, by in (("thigh", "shin", ("thigh", "hip_half", "knee_half")), ("shin", "foot", ("shin", "knee_half"))):
            mine = np.isin(most, [names.index(f"{n}_{s}") for n in by])
            legs.append(Leg(at(f"{a}_{s}"), at(f"{b}_{s}"), cloth[mine]))
            print(f"{a}_{s}: {np.round(at(f'{a}_{s}'), 3)} to {np.round(at(f'{b}_{s}'), 3)}, cloth {np.median(legs[-1].grid):.3f} m from the bone, at most {legs[-1].grid.max():.3f}")
    f = File(old)
    deep = lambda x: np.max([leg.out(x)[0] for leg in legs], axis=0)
    for old_name, name in (("Fisher_Net", "Fisher_NetReal"), ("Fisher_Net_Far", "Fisher_NetReal_Far")):
        node = next(n for n in f.told["nodes"] if n["name"] == old_name)
        pieces = []
        for p in f.told["meshes"][node["mesh"]]["primitives"]:
            x = f.read(p["attributes"]["POSITION"])
            y = lay(x, legs)
            went = np.linalg.norm(y - x, axis=1)
            faces = f.read(p["indices"]).reshape(-1, 3)
            longer = np.linalg.norm(y[faces[:, 0]] - y[faces[:, 1]], axis=1) - np.linalg.norm(x[faces[:, 0]] - x[faces[:, 1]], axis=1)
            print(f"{name}: {(deep(x) > 0).sum()} of {len(x)} points in the legs, the deepest {deep(x).max() * 1000:.0f} mm; now {(deep(y) > 0).sum()}, "
                  f"{max(deep(y).max(), 0) * 1000:.1f} mm; moved at most {went.max() * 1000:.0f} mm, an edge at most {longer.max() * 1000:.0f} mm longer")
            pieces.append({**p, "attributes": {**p["attributes"], "POSITION": add(f, y)}})
        there = next((n for n in f.told["nodes"] if n["name"] == name), None)
        f.told["meshes"].append({"name": name, "primitives": pieces})
        if there:
            sys.exit(f"{name} is in {old} already: take the file from before")
        f.told["nodes"].append({"name": name, "mesh": len(f.told["meshes"]) - 1})
        f.told["scenes"][f.told.get("scene", 0)]["nodes"].append(len(f.told["nodes"]) - 1)
    write(f, new)


if __name__ == "__main__":
    main()
