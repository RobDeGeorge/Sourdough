"""Trousers: an even hem, and no lump at the seam between the legs: python3 trouserfix.py <in.glb> <out.glb>
Only points of the cloth below the knee and round that seam move; same points, same order. The hem's edge becomes a smooth, nearly level ring."""
import sys, pathlib, numpy as np
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True
import corners; from sideburns import load, read, save, pieces
ramp = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1))
def fix(P, F, say=print, calf=(.36, .27), seam=(.0, .77), rounds=22, most=.009):
    P = P.astype(float); k = corners.places(P, 2e-5); T = k[F]; T = T[(T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2])]; e = np.sort(np.r_[T[:, :2], T[:, 1:], T[:, [2, 0]]], 1); e, n = np.unique(e, axis=0, return_counts=True); rim = e[n == 1]; c = pieces(len(P), T); legs = np.zeros(len(P), bool)
    for i in np.unique(c[T[:, 0]]):
        q = np.where((c == i) & (k == np.arange(len(P))))[0]
        if len(q) > 300 and P[q, 1].min() < .30 and P[q, 1].max() > .7: legs[q] = True
    much = np.maximum(ramp(*calf, P[:, 1]), ramp(.070, .035, np.hypot(np.abs(P[:, 0]), (P[:, 1] - seam[1]) * .9))) * legs; edge = np.zeros(len(P), bool); edge[rim] = True; own = lambda E: (E, np.maximum(np.bincount(E.ravel(), minlength=len(P)), 1))
    def mean(V, E): (E, m) = E; return np.stack([np.bincount(E[:, 0], V[E[:, 1], a], len(P)) + np.bincount(E[:, 1], V[E[:, 0], a], len(P)) for a in range(3)], 1) / m[:, None]
    A, B = own(e), own(rim); V = P.copy()
    for _ in range(rounds):
        for s in (.50, -.52): d = np.where(edge[:, None], mean(V, B) - V, mean(V, A) - V); V += s * d * much[:, None]
        go = V - P; far = np.linalg.norm(go, axis=1)[:, None] + 1e-12; V = P + go / far * most * np.tanh(far / most)      # no fold inside is pulled through
    hem = edge & legs & (P[:, 1] < .2); ring = pieces(len(P), np.c_[rim, rim[:, :1]]); 
    for i in np.unique(ring[hem]):
        q = np.where(hem & (ring == i))[0]
        if len(q) < 12: continue
        M = np.c_[V[q][:, [0, 2]], np.ones(len(q))]; to = M @ np.linalg.lstsq(M, V[q, 1], rcond=None)[0]; before = V[q, 1] - to; near = np.where(legs & (np.abs(V[:, 1] - to.mean()) < .035) & (np.sign(V[:, 0]) == np.sign(V[q, 0].mean())))[0]
        for p in near: w = 1 / (np.hypot(V[q, 0] - V[p, 0], V[q, 2] - V[p, 2]) + .002) ** 3; V[p, 1] -= .9 * (before * w).sum() / w.sum() * (1 - ramp(.004, .032, abs(V[p, 1] - to.mean()) if not edge[p] else 0))
        say("hem: %d points, off level by %.1f mm before, %.1f now" % (len(q), (P[q, 1] - np.c_[P[q][:, [0, 2]], np.ones(len(q))] @ np.linalg.lstsq(np.c_[P[q][:, [0, 2]], np.ones(len(q))], P[q, 1], rcond=None)[0]).std() * 1e3, (V[q, 1] - to).std() * 1e3))
    go = (np.linalg.norm(V - P, axis=1) > 1e-5)[k]; V = V[k]; say("moved %d points, most %.1f mm" % (go.sum(), np.linalg.norm(V - P, axis=1).max() * 1e3)); return np.where(go[:, None], V, P), go
if __name__ == "__main__":
    g, b = load(sys.argv[1]); p = next(p for m in g["meshes"] for p in m["primitives"] if g["materials"][p["material"]]["name"] == "Suit"); a = p["attributes"]; P, N, F = read(g, b, a["POSITION"]), read(g, b, a["NORMAL"]), read(g, b, p["indices"]).astype(int).reshape(-1, 3); V, go = fix(P, F); _, M = corners.same(V, F); k = F[go[F].any(1)]; near = np.zeros(len(P), bool); near[k] = True; save(sys.argv[2], g, b, {a["POSITION"]: V, a["NORMAL"]: np.where(near[:, None], M, N)})
