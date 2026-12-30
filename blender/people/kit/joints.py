"""Where the makers' joints lie in anybody, read from the game's own file alone: python3 joints.py <kit.folk> <out.json>
Each joint is the middle of a few marker points (sliders.py, `markers`), moved by the same sliders as the skin; mixed as kit.rs does it in
`goes`, in the makers' own rest pose: arms out, before our clothes' stance and before the skin is calmed. The game's axes, metres, soles at y = 0."""
import json, struct, sys, numpy as np
def read(f): d = open(f, "rb").read(); n = struct.unpack("<I", d[:4])[0]; return json.loads(d[4:4 + n]), d[4 + n:]
def between(x, stops):
    for (a, p), (b, q) in zip(stops, stops[1:]):
        if x <= q: t = np.clip((x - p) / (q - p), 0, 1); return {a: 1 - t, b: t}
    return {stops[-1][0]: 1.}
GAME = lambda P: np.stack([P[:, 0], P[:, 2], -P[:, 1]], 1)   # the file keeps Blender's axes, z up, as kit.rs knows (`ours`)
class Kit:
    TALL, TALLER = 1.72, .11
    def __init__(s, f):
        s.info, s.blob = read(f); s.n = s.info["points"]; s.base = GAME(np.frombuffer(s.blob, "<f4", s.n * 3, s.info["base"]).reshape(-1, 3).astype(float)); s.corner = {c["name"]: c for c in s.info["corners"]}; s.slider = {c["name"]: c for c in s.info["sliders"]}
        g = s.info["groups"]["body"]; s.skin = np.frombuffer(s.blob, "<u2", g["many"], g["at"]).astype(int)
    def move(s, e): d = np.zeros((s.n, 3)); at = np.frombuffer(s.blob, "<u2", e["many"], e["at"]); d[at] = np.frombuffer(s.blob, "<i2", e["many"] * 3, e["at"] + e["many"] * 2).reshape(-1, 3) * s.info["unit"] * e["times"]; return GAME(d)
    def weighed(s, woman=.5, age=30., muscle=.5, weight=.5):
        P = s.base.copy(); o = np.clip((age - 25) / 65, 0, 1); steps = (("min", 0.), ("average", .5), ("max", 1.))
        for sex, a in (("male", 1 - woman), ("female", woman)):
            for g, c in (("young", 1 - o), ("old", o)):
                for r in ("african", "asian", "caucasian"): P += a * c / 3 * s.move(s.corner[f"{r}-{sex}-{g}"])
                for m, x in between(muscle, steps).items():
                    for w, y in between(weight, steps).items(): P += a * c * x * y * s.move(s.corner[f"{sex}-{g}-{m}-{w}"])
        low, high = P[s.skin, 1].min(), P[s.skin, 1].max(); return (P - (0, low, 0)) * (s.TALL / (high - low))   # all as tall as one another: "height" comes last
    def body(s, **on):
        """`on`: the sliders of the body by the names of the page, -1 to 1."""
        build, muscle, figure, tall = (on.pop(k, 0.) for k in ("build", "muscle", "figure", "height")); woman = .5 + figure * .5; P = s.weighed(woman, 30., .5 + muscle * .45, .5 + build * (.42 if build > 0 else .36))
        for n, k in (("male", 1 - woman), ("female", woman), ("heavy-male", max(build, 0) * (1 - woman)), ("heavy-female", max(build, 0) * woman), ("thin-male", max(-build, 0) * (1 - woman)), ("thin-female", max(-build, 0) * woman), ("strong", muscle)):
            if k and "more-" + n in s.corner: P += k * s.move(s.corner["more-" + n])
        for n, v in on.items():
            e = s.slider[n].get("more" if v > 0 else "less")
            if e and v: P += abs(v) * s.move(e)
        P = P * (1 + tall * s.TALLER * .55, 1 + tall * s.TALLER, 1 + tall * s.TALLER * .55); P[:, 1] -= P[s.skin, 1].min(); return P
    def joints(s, P): return {n: P[i].mean(0) for n, i in s.info["markers"].items()}
FIVE = dict(middle={}, shortest=dict(height=-1., build=-.3), tallest=dict(height=1.), broadest=dict(build=1., muscle=.6, belly=1., hips=1.), thinnest=dict(build=-1., muscle=-1., belly=-1., hips=-1.), man=dict(figure=-1.), woman=dict(figure=1.))
if __name__ == "__main__":
    k = Kit(sys.argv[1]); out = dict(says="metres; x right, y up, ahead is -z; soles at y = 0; each joint is the middle of the makers' cube; makers' rest pose")
    for name, on in FIVE.items(): P = k.body(**on); out[name] = dict(sliders=on, height=round(float(P[k.skin, 1].max()), 4), joints={n: [round(float(x), 5) for x in p] for n, p in k.joints(P).items()})
    json.dump(out, open(sys.argv[2], "w"), indent=0); print({n: (o["height"], len(o["joints"])) for n, o in out.items() if n != 'says'})
