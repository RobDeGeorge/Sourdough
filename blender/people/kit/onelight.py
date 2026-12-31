"""One light for points that are one: python3 onelight.py <in.glb> [<out.glb>]   (without out.glb it only counts)
Along the seams of the skin picture a point exists twice, and in the packed bodies each of the two had the light of its own side: at the corners of the mouth that looks like a crack. Only the NORMALs of the
skin change (and its TANGENTs, square to them), in place: same size, same order, nothing else. Where two sides merely touch (lip on lip, lid on lid) they stay apart."""
import json, struct, sys, pathlib, numpy as np
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; import corners
T = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1", 5120: "i1", 5122: "<i2"}; WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
def mend(data, only=("Skin",)):
    d = bytearray(data); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; said = []
    def view(i): a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; w = WIDE[a["type"]]; t = np.dtype(T[a["componentType"]]); return np.ndarray((a["count"], w), t, d, o + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)), a
    for m in g["meshes"]:
        for p in m["primitives"]:
            name = g["materials"][p["material"]]["name"]
            if name not in only: continue
            P = view(p["attributes"]["POSITION"])[0].astype(float); F = view(p["indices"])[0].astype(int).reshape(-1, 3)
            N, acc = view(p["attributes"]["NORMAL"]); full = {5126: 1., 5120: 127., 5122: 32767.}[acc["componentType"]]; one, S = corners.same(P, F); two = np.bincount(one, minlength=len(P))[one] > 1; old = N[:, :3] / full; turn = np.degrees(np.arccos(np.clip((old * S).sum(1) / (np.linalg.norm(old, axis=1) + 1e-9), -1, 1)))
            first = old[one]; apart = np.degrees(np.arccos(np.clip((old * first).sum(1), -1, 1))); go = two & (np.bincount(one, apart > 1., len(P))[one] > 0); N[go, :3] = np.round(S[go] * full) if full > 1 else S[go]
            if "TANGENT" in p["attributes"]:      # square to the new light, or the fine relief lies skewed
                t, c = view(p["attributes"]["TANGENT"]); big = {5126: 1., 5120: 127., 5122: 32767.}[c["componentType"]]; n = N[go, :3] / full; v = t[go, :3] / big; v = v - n * (v * n).sum(1)[:, None]; long = np.linalg.norm(v, axis=1); fine = long > .05; at = np.where(go)[0][fine]; v = v[fine] / long[fine][:, None] * big; t[at, :3] = np.round(v) if big > 1 else v
            said.append(f"{name}: {len(P)} points, {int(two.sum())} of them doubled, {int(go.sum())} with a light of their own till now, up to {apart[two].max() if two.any() else 0:.0f} degrees apart; turned by {turn[go].max() if go.any() else 0:.0f} at most, places y {P[go][:,1].min() if go.any() else 0:.2f} to {P[go][:,1].max() if go.any() else 0:.2f}")
    return bytes(d), said
if __name__ == "__main__":
    data = open(sys.argv[1], "rb").read(); out, said = mend(data); print(pathlib.Path(sys.argv[1]).name, "|", " | ".join(said) or "no skin"); assert len(out) == len(data)
    if len(sys.argv) > 2: open(sys.argv[2], "wb").write(out)
