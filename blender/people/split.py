#!/usr/bin/env python3
"""Cuts the heads for the character page into what is worn: NAME.glb (head, eyes, lashes) and NAME-<hair or beard>.glb.
The game reads a file whole, however little of it is drawn, and all hair together is four times the head.

Long hair is still the first, fine one (commit 7c046e2): thinned to 30,000 triangles the crown looked chopped.

  blender/people/split.py <folder with mara.glb, fisher.glb, sailor.glb> assets/things/people/page"""
import json, struct, sys, pathlib

def read(path):
    b = path.read_bytes(); n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]

def part(j, data, names):
    """Only the nodes of these names, in this order, with what they need."""
    out = {"asset": j["asset"], "scene": 0, "nodes": [], "meshes": [], "materials": [], "accessors": [], "bufferViews": []}
    blob, seen = bytearray(), {}
    def take(kind, i):
        if (kind, i) not in seen:
            it = json.loads(json.dumps(j[kind][i])); seen[kind, i] = None
            if kind == "bufferViews":
                at = it.get("byteOffset", 0); it["byteOffset"] = len(blob); it["buffer"] = 0
                blob.extend(data[at:at + it["byteLength"]]); blob.extend(bytes(-len(blob) % 4))
            elif kind in ("accessors", "images"): it["bufferView"] = take("bufferViews", it["bufferView"])
            elif kind == "textures":
                it["source"] = take("images", it["source"])
                if "sampler" in it: it["sampler"] = take("samplers", it["sampler"])
            elif kind == "materials":
                for t in (it.get("normalTexture"), it.get("pbrMetallicRoughness", {}).get("baseColorTexture"), it.get("pbrMetallicRoughness", {}).get("metallicRoughnessTexture")):
                    if t: t["index"] = take("textures", t["index"])
            elif kind == "meshes":
                for p in it["primitives"]:
                    p["attributes"] = {k: take("accessors", a) for k, a in p["attributes"].items()}
                    p["indices"] = take("accessors", p["indices"]); p["material"] = take("materials", p["material"])
            out.setdefault(kind, []).append(it); seen[kind, i] = len(out[kind]) - 1
        return seen[kind, i]
    for name in names:
        node = dict(next(n for n in j["nodes"] if n["name"] == name)); node["mesh"] = take("meshes", node["mesh"]); out["nodes"].append(node)
    out["scenes"] = [{"nodes": list(range(len(names)))}]; out["buffers"] = [{"byteLength": len(blob)}]
    text = json.dumps(out, separators=(",", ":")).encode(); text += b" " * (-len(text) % 4)
    return struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob)

here, there = map(pathlib.Path, sys.argv[1:3])
for who in ("mara", "fisher", "sailor"):
    j, data = read(here / f"{who}.glb")
    grown = [n["name"] for n in j["nodes"] if n["name"].startswith(("Hair_", "Beard_"))]
    for file, names in [(who, ["Head", "Eye_0", "Eye_1", "Lashes"])] + [(f"{who}-{n.split('_')[1].lower()}", [n]) for n in grown]:
        (there / f"{file}.glb").write_bytes(part(j, data, names)); print(file, (there / f"{file}.glb").stat().st_size)
