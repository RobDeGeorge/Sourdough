#!/usr/bin/env python3
"""Single things to place in build mode (M in the game, scripts/build on kora), lifted out of the files where many lie together:
`assets/things/kit/<name>.glb`, one thing each, standing in the middle on its foot. No Blender: the game paints
them by the names of their materials.

  scripts/pieces.py            makes all of PIECES anew
  scripts/pieces.py FILE.glb   what single things are in there

A node called `..._Far` is drawn from some way off instead of the one without, `..._Farther` from further still: things.rs.
"""
import json, math, os, struct, sys

ROOT = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
ASSETS = os.path.join(ROOT, "assets")
TREES, COVE = "areas/island_cove/tiles/growing.glb", "areas/twinmoon_cove/scene.glb"


def grown(kind):
    """As the grove has it: `kind.Paint.level`, 0 the finest."""
    return (TREES, kind)


# name: file and the nodes that belong together. The foot is where the file has the ground, or else the lowest point.
PIECES = {
    "boulder": grown("boulder_1"), "boulder_round": grown("boulder_5"), "slab": grown("slab_2"),
    "pine": grown("pine_5"), "pine_tall": grown("pine_8"), "pine_small": grown("pine_7"), "redwood": grown("redwood_1"),
    "redwood_young": grown("redwood_5"), "birch": grown("birch_2"), "oak": grown("oak_2"), "rowan": grown("rowan_1"),
    "bush": grown("bush_2"), "holly": grown("holly_3"),
    "boulder_great": (COVE, ["boulder_great_107"]), "barrel": (COVE, ["Dock_Barrel_1"]), "crate": (COVE, ["Prop_crate1_0"]),
    "bucket": (COVE, ["Prop_bucket_8"]), "lantern": (COVE, ["Prop_lantern_0"]), "log_seat": (COVE, ["Hearth_LogSeat_1"]),
    "rock_giant": ("things/giants.glb", ["Giant_Lump", "Giant_Lump_Far"]),
    "stump": ("things/stumps.glb", ["Stump_Sawn"]), "stump_snapped": ("things/stumps.glb", ["Stump_Snapped"]),
    "log": ("things/fallen-log.glb", ["Fallen_Log", "Fallen_Log_Moss", "Fallen_Log_Far", "Fallen_Log_Moss_Far"]),
    "fallen_pine": ("things/fallen-pine.glb", ["Fallen_Pine", "Fallen_Pine_Earth"]),
    "driftwood": ("things/driftwood.glb", ["Drift_Bough", "Drift_Bough_Far"]),
    "driftwood_stump": ("things/driftwood.glb", ["Drift_Stump", "Drift_Stump_Far"]),
    "cairn": ("things/places.glb", ["Cairn"]),
    "bench": ("things/yard.glb", ["Bench_Frame", "Bench_Boards", "Bench_Vice"]),
    "sawhorses": ("things/yard.glb", ["Sawhorses"]), "handcart": ("things/yard.glb", ["Handcart_Boards", "Handcart_Frame"]),
}


class Glb:
    def __init__(self, path):
        with open(os.path.join(ASSETS, path), "rb") as fh:
            raw = fh.read()
        n = struct.unpack("<I", raw[12:16])[0]
        self.j, self.bin = json.loads(raw[20:20 + n]), raw[28 + n:]
        self.nodes = {x["name"]: x for x in self.j.get("nodes", []) if "mesh" in x}


def turned(q, v):
    x, y, z, w = q
    t = [2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])]
    return [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]


class Out:
    def __init__(self):
        self.j = {"asset": {"version": "2.0", "generator": "Mindtide scripts/pieces.py"}, "scene": 0, "scenes": [{"nodes": []}], "nodes": [], "meshes": [], "materials": [], "accessors": [], "bufferViews": []}
        self.bin, self.paints = bytearray(), {}

    def accessor(self, src, i):
        a = dict(src.j["accessors"][i])
        if "sparse" in a or "bufferView" not in a:
            sys.exit("sparse accessors are not taken")
        view = src.j["bufferViews"][a["bufferView"]]
        start, stride = view.get("byteOffset", 0) + a.pop("byteOffset", 0), view.get("byteStride")
        size = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}[a["componentType"]] * {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        step = stride or size
        self.bin += b"\0" * (-len(self.bin) % 4)
        new = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": step * (a["count"] - 1) + size}
        if stride:
            new["byteStride"] = stride
        if "target" in view:
            new["target"] = view["target"]
        self.bin += src.bin[start:start + new["byteLength"]]
        self.j["bufferViews"].append(new)
        self.j["accessors"].append({**a, "bufferView": len(self.j["bufferViews"]) - 1})
        return len(self.j["accessors"]) - 1

    def picture(self, src, i):
        texture, image = src.j["textures"][i], src.j["images"][src.j["textures"][i]["source"]]
        view = src.j["bufferViews"][image["bufferView"]]
        self.bin += b"\0" * (-len(self.bin) % 4)
        self.j["bufferViews"].append({"buffer": 0, "byteOffset": len(self.bin), "byteLength": view["byteLength"]})
        self.bin += src.bin[view.get("byteOffset", 0):view.get("byteOffset", 0) + view["byteLength"]]
        self.j.setdefault("images", []).append({"mimeType": image["mimeType"], "bufferView": len(self.j["bufferViews"]) - 1})
        self.j.setdefault("samplers", []).append(src.j["samplers"][texture["sampler"]] if "sampler" in texture else {})
        self.j.setdefault("textures", []).append({"source": len(self.j["images"]) - 1, "sampler": len(self.j["samplers"]) - 1})
        return len(self.j["textures"]) - 1

    def paint(self, src, look):
        if look["name"] not in self.paints:
            look = json.loads(json.dumps(look))
            for part in (look, look.get("pbrMetallicRoughness", {}), *look.get("extensions", {}).values()):
                for k in [k for k in part if k.endswith("Texture")]:
                    part[k]["index"] = self.picture(src, part[k]["index"])
            self.paints[look["name"]] = len(self.j["materials"])
            self.j["materials"].append(look)
        return self.paints[look["name"]]

    def node(self, src, name, parts, place=None):
        """`parts`: primitives and what each is painted with."""
        prims = [{**{k: v for k, v in p.items() if k in ("mode",)}, "attributes": {k: self.accessor(src, i) for k, i in p["attributes"].items()}, "indices": self.accessor(src, p["indices"]), "material": self.paint(src, look)} for p, look in parts]
        self.j["meshes"].append({"name": name, "primitives": prims})
        self.j["nodes"].append({"name": name, "mesh": len(self.j["meshes"]) - 1, **(place or {})})
        self.j["scenes"][0]["nodes"].append(len(self.j["nodes"]) - 1)

    def write(self, name):
        used = sorted({e for m in self.j["materials"] for e in m.get("extensions", {})})
        if used:
            self.j["extensionsUsed"] = used
        self.bin += b"\0" * (-len(self.bin) % 4)
        self.j["buffers"] = [{"byteLength": len(self.bin)}]
        text = json.dumps(self.j, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        path = os.path.join(ASSETS, "things/kit", name + ".glb")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as fh:
            fh.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(self.bin)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(self.bin), b"BIN\0") + self.bin)
        return path


def corners(src, node):
    """Where its box reaches in its own file, turned and moved as it lies there."""
    lo, hi = [math.inf] * 3, [-math.inf] * 3
    s, r, t = node.get("scale", [1, 1, 1]), node.get("rotation", [0, 0, 0, 1]), node.get("translation", [0, 0, 0])
    for p in src.j["meshes"][node["mesh"]]["primitives"]:
        a = src.j["accessors"][p["attributes"]["POSITION"]]
        for c in range(8):
            v = turned(r, [(a["max"] if c >> i & 1 else a["min"])[i] * s[i] for i in range(3)])
            lo, hi = [min(lo[i], v[i] + t[i]) for i in range(3)], [max(hi[i], v[i] + t[i]) for i in range(3)]
    return lo, hi


def make(name, src, what):
    out = Out()
    if isinstance(what, str):
        levels = {}
        for m in src.j["meshes"]:
            if m["name"].startswith(what + "."):
                _, paint, level = m["name"].split(".")
                levels.setdefault(int(level), {})[paint] = m["primitives"][0]
        # The trunk has no third level: the second does.
        if "Bark" in levels[1]:
            levels[2].setdefault("Bark", levels[1]["Bark"])
        for level, end in ((0, ""), (1, "_Far"), (2, "_Farther")):
            out.node(src, name + end, [(p, {"name": k, "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.92}}) for k, p in levels[level].items()])
        return out.write(name)
    nodes = [src.nodes[n] for n in what]
    boxes = [corners(src, x) for x in nodes]
    lo, hi = [min(b[0][i] for b in boxes) for i in range(3)], [max(b[1][i] for b in boxes) for i in range(3)]
    # Many are made to stand a little in the ground, which is at 0 in their file. What came out of a scene stands on its lowest point.
    foot = 0.0 if "translation" not in nodes[0] and lo[1] <= 0.05 < hi[1] else lo[1]
    if name == "cairn":
        foot = 0.0
    # Roots and stones want to be in the ground a little, or one sees under them where it slopes.
    foot += {"stump": 0.1, "stump_snapped": 0.1, "driftwood_stump": 0.08, "cairn": 0.06}.get(name, 0.0)
    middle = [(lo[0] + hi[0]) / 2, foot, (lo[2] + hi[2]) / 2]
    for x in nodes:
        t = x.get("translation", [0, 0, 0])
        place = {k: x[k] for k in ("rotation", "scale") if k in x}
        place["translation"] = [round(t[i] - middle[i], 5) for i in range(3)]
        out.node(src, x["name"], [(p, src.j["materials"][p["material"]]) for p in src.j["meshes"][x["mesh"]]["primitives"]], place)
    return out.write(name)


def main():
    if len(sys.argv) > 1:
        src = Glb(os.path.relpath(os.path.realpath(sys.argv[1]), ASSETS))
        for n, x in sorted(src.nodes.items()):
            lo, hi = corners(src, x)
            print(f"{n}: {' x '.join(f'{b - a:.2f}' for a, b in zip(lo, hi))} m")
        return
    files, whole = {}, 0
    for name, (file, what) in PIECES.items():
        src = files.get(file) or Glb(file)
        files[file] = src
        path = make(name, src, what)
        whole += os.path.getsize(path)
        print(f"{name}: {os.path.getsize(path) >> 10} KB")
    print(f"{len(PIECES)} things, {whole >> 20} MB")


main()
