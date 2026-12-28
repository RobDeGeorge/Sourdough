"""Mushrooms and pine cones for gather_growth.py: from a model with pictures on it to one with colours at its points, which is
what grows on the island. Run once, when the model changes; needs Pillow, no Blender.

    python3 blender/forage.py mushrooms-and-pine-cones.glb blender/shapes/forage.glb
"""
import io, json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gather_growth as g

# What the rules in area.json call them. A gnawed cone is one in six.
KINDS = {"cone": ["Cone_Open_1", "Cone_Open_2", "Cone_Closed", "Cone_Open_2", "Cone_Open_1", "Cone_Gnawed"],
         "bun": ["Boletus_Group", "Boletus_Middle", "Boletus_Young", "Boletus_Old"], "agaric": ["Amanita_Open", "Amanita_Half"]}


def finer(at, up, uv, faces):
    """Each face in four."""
    edges = np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    pairs, of = np.unique(edges, axis=0, return_inverse=True)
    a, b, c = of.reshape(3, -1) + len(at)
    middle = lambda x: np.vstack([x, (x[pairs[:, 0]] + x[pairs[:, 1]]) / 2])
    f, s, t = faces.T
    return middle(at), middle(up), middle(uv), np.vstack([np.stack(q, 1) for q in ((f, a, c), (a, s, b), (c, b, t), (a, b, c))])


def main():
    raw = Path(sys.argv[1]).read_bytes()
    n = struct.unpack("<I", raw[12:16])[0]
    d, b = json.loads(raw[20:20 + n]), raw[28 + n:]

    def numbers(i):
        a = d["accessors"][i]
        v, w, t = d["bufferViews"][a["bufferView"]], g.WIDE[a["type"]], np.dtype(g.TYPES[a["componentType"]])
        return np.ndarray((a["count"], w), t, b, v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)).copy()

    def picture(material):
        i = d["textures"][d["materials"][material]["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]
        v = d["bufferViews"][d["images"][i]["bufferView"]]
        x = np.asarray(Image.open(io.BytesIO(b[v["byteOffset"]:v["byteOffset"] + v["byteLength"]])).convert("RGB")) / 255.0
        return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)

    pictures, shapes = {}, {}
    for node in d["nodes"]:
        if "mesh" not in node:
            continue
        p = d["meshes"][node["mesh"]]["primitives"][0]
        at, up, uv = (numbers(p["attributes"][k]).astype(float) for k in ("POSITION", "NORMAL", "TEXCOORD_0"))
        faces = numbers(p["indices"])[:, 0].astype(int).reshape(-1, 3)
        if not node["name"].endswith("_Far") and not node["name"].startswith("Cone"):
            at, up, uv, faces = finer(at, up, uv, faces)
        up /= np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-9)
        look = pictures.setdefault(p["material"], picture(p["material"]))
        h, w = look.shape[:2]
        # As many dots of the picture as lie about a point, or a fleck would be one bright corner.
        x, y = (uv[:, 0] % 1 * w).astype(int), (uv[:, 1] % 1 * h).astype(int)
        color = np.mean([look[(y + j).clip(0, h - 1), (x + i).clip(0, w - 1)] for i in (-1, 0, 1) for j in (-1, 0, 1)], 0)
        shapes[node["name"]] = g.Shape(at, up, np.c_[color, np.ones(len(at))], None, faces)
    out = {}
    for kind, names in KINDS.items():
        for k, name in enumerate(names):
            far = shapes[name + "_Far"]
            last = g.coarser(far, np.ptp(far.at, axis=0).max() / 6)
            for level, s in enumerate((shapes[name], far, last, last)):
                out[f"{kind}_{k + 1}.Paint.{level}"] = s
            print(f"{kind}_{k + 1} {name:15} " + " ".join(str(len(s.faces)) for s in (shapes[name], far, last)))
    g.write(Path(sys.argv[2]), out)


if __name__ == "__main__":
    main()
