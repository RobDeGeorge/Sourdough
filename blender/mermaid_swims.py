"""python3 blender/mermaid_swims.py <mermaid.glb>: lays the upright model down as `spine` in painted.wesl wants its animals
(head at -z, back at +y, hips at 0) and writes assets/things/sea_beasts/mermaid.glb. The lids stay out: nobody shuts them yet."""
import json, struct, sys
from pathlib import Path
import numpy as np
HIPS = 0.95
b = open(sys.argv[1], "rb").read(); n = struct.unpack("<I", b[12:16])[0]; j = json.loads(b[20:20 + n]); B = bytearray(b[28 + n:28 + n + struct.unpack("<I", b[20 + n:24 + n])[0]])
def floats(i):
    a = j["accessors"][i]; v = j["bufferViews"][a["bufferView"]]; assert a["componentType"] == 5126 and v.get("byteStride", 12) == 12
    return a, np.frombuffer(B, "<f4", a["count"] * 3, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, 3), v.get("byteOffset", 0) + a.get("byteOffset", 0)
keep = [o for o in j["nodes"] if "mesh" in o and not o["name"].startswith("lids")]
assert not any(k in o for o in keep for k in ("rotation", "scale", "translation", "matrix"))
bare, seen, most = [], set(), 0
for o in keep:
    for p in j["meshes"][o["mesh"]]["primitives"]:
        for what, off in (("POSITION", HIPS), ("NORMAL", 0)):
            i = p["attributes"][what]
            if i in seen: continue
            seen.add(i); a, v, at = floats(i); v = np.stack([v[:, 0], v[:, 2], off - v[:, 1]], 1).astype("<f4"); B[at:at + v.nbytes] = v.tobytes()
            if what == "POSITION": a["min"], a["max"] = [float(x) for x in v.min(0)], [float(x) for x in v.max(0)]
        if "TEXCOORD_0" not in p["attributes"]: bare.append((p, a_count := j["accessors"][p["attributes"]["POSITION"]]["count"])); most = max(most, a_count)
# The shader bends only what has places on a picture: nought for those without one.
B += b"\0" * (-len(B) % 4); j["bufferViews"].append(dict(buffer=0, byteOffset=len(B), byteLength=most * 8)); B += b"\0" * most * 8
for p, count in bare: j["accessors"].append(dict(bufferView=len(j["bufferViews"]) - 1, componentType=5126, count=count, type="VEC2")); p["attributes"]["TEXCOORD_0"] = len(j["accessors"]) - 1
j["nodes"] = keep; j["scenes"] = [dict(nodes=list(range(len(keep))))]; j["scene"] = 0; j["buffers"][0]["byteLength"] = len(B)
s = json.dumps(j, separators=(",", ":")).encode(); s += b" " * (-len(s) % 4); out = Path(__file__).resolve().parent.parent / "assets/things/sea_beasts/mermaid.glb"
out.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(s) + len(B)) + struct.pack("<I4s", len(s), b"JSON") + s + struct.pack("<I4s", len(B), b"BIN\0") + B); print(out, len(keep), "parts,", len(bare), "without a picture")
