"""Hangs the lashes on the edge of the lid they grow from. After export.py, for each of the three:

    python3 blender/people/bones/lashes.py assets/things/people/islander-mara assets/things/people/islander-sailor assets/things/people/islander-fisher

export.py takes for each the skin that lies nearest, and in the middle of the eye that is the fold behind the lid, which stays where it is:
the ends of the row rose with the lid and the middle did not. So each lash goes with the skin it stands on, and where the row dips between
two higher places, the dip is filled. At the corners the skin hardly moves, and nor do they.
"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
from drape import File

NEAR = 0.0006  # what skin so near a lash does counts most
ROW = 3        # from root to tip
EYE = 40       # lashes to an eye

for path in sys.argv[1:]:
    text = open(path + ".json").read()
    told = json.loads(text)
    names, all_ = told["bones"], told["face"]["lashes"]
    f = File(path + ".glb")
    at, much = [], []
    for p in f.told["meshes"][0]["primitives"]:
        if f.told["materials"][p["material"]]["name"] == "Skin":
            a = p["attributes"]
            at, bone, w = f.read(a["POSITION"]), f.read(a["JOINTS_0"]), f.read(a["WEIGHTS_0"])
    w = w / w.sum(1, keepdims=True)
    lashes = np.array([l[:3] for l in all_])
    assert len(lashes) == 2 * EYE * ROW
    for eye, lid in enumerate(("lid_l", "lid_r")):
        hangs = (w * (bone == names.index(lid))).sum(1)
        rows = lashes[eye * EYE * ROW:][:EYE * ROW].reshape(EYE, ROW, 3)
        assert (np.sign(rows[..., 0]) == (1 if eye else -1)).all()
        edge = []
        for root in rows[:, 0]:
            close = np.exp(-((at - root) ** 2).sum(1) / (2 * NEAR ** 2))
            edge.append((close * hangs).sum() / close.sum())
        edge = np.minimum(np.maximum.accumulate(edge), np.maximum.accumulate(edge[::-1])[::-1])
        # A mean of the edge and what lies round it is too little: where the edge goes all the way, so do they.
        edge = edge / edge.max()
        # One beside the other goes nearly alike, or the row has a kink.
        for _ in range(3):
            edge = np.convolve(np.r_[edge[0], edge, edge[-1]], (.25, .5, .25), "valid")
        for r, share in enumerate(edge):
            for k in range(ROW):
                l = all_[(eye * EYE + r) * ROW + k]
                l[3:] = [round(1 - float(share), 3), round(float(share), 3), 0.0, lid, "head"]
        print(path, lid, np.round(edge[::4], 2))
    json.dump(told, open(path + ".json", "w"), separators=(",", ":"))
