"""The ground for the laboratory (note 68, look 1, Under the hill): what the land must do there. Python, to be taken over as it is.

    from lab_ground import shaped, within      shaped(x, z, ground) gives the new height; within(x, z) where nothing may grow

Game coordinates. The land has one height to a place, so it makes the pit, the way down and the flanks of the mound;
floor, walls, front, turf roof and glass are the model's (things/lab.glb, origin MIDDLE on the floor, turned TURN).
u runs out of the door towards the head of the cliff steps, v to the left of who comes out."""
import math
import numpy as np

MIDDLE, FLOOR, MEADOW = (-128.5, -2.5), 8.40, 9.80
U, V = np.array([-math.cos(math.pi / 6), 0.5]), np.array([0.5, math.cos(math.pi / 6)])  # x, z
TURN = math.radians(210)  # rotation_y of the model: its +x is u, its -z is v
BED = FLOOR - 0.30  # the pit's bottom, under the model's floor
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))


def frame(x, z):
    dx, dz = np.asarray(x, float) - MIDDLE[0], np.asarray(z, float) - MIDDLE[1]
    return dx * U[0] + dz * U[1], dx * V[0] + dz * V[1]


def cut(u, v):
    """Metres outside the pit and the way down; less than nothing within."""
    pit = np.maximum.reduce([-6.05 - u, u - 5.95, np.abs(v) - 9.05])
    # The way down: 3.9 m wide between walls 70 cm thick, from the meadow at u 12.4 to the door at u 6.4.
    way = np.maximum.reduce([5.0 - u, u - 12.4, np.abs(v) - 2.0])
    return pit, way


def flank(x, z, ground):
    """The mound without its pit. The model lays turf along this over the gap outside its walls."""
    u, v = frame(x, z)
    h = np.asarray(ground, float)
    # The flanks: the land climbs to the eaves of the turf roof, 11.25, against back and sides, and runs out in 5 m.
    off = np.hypot(np.maximum(np.maximum(-6.8 - u, u - 5.4), 0), np.maximum(np.abs(v) - 9.7, 0))
    rise = (1 - smooth(1.5, 6.0, off)) * (1 - smooth(4.4, 6.6, u))
    h = h + np.maximum(11.25 - h, 0) * rise
    # Before the windows no higher than their sill (10.15).
    before = (u > 5.4) & (u < 9.5) & (np.abs(v) < 9.8)
    return np.where(before, np.minimum(h, 10.02), h)


def shaped(x, z, ground):
    u, v = frame(x, z)
    h = flank(x, z, ground)
    pit, way = cut(u, v)
    # The land has a point every half metre. Low right up to the walls' outer side, or its triangles look out at the foot of
    # the walls within (seen in the game, 28 December). The gap this leaves outside is covered by the model's turf.
    along = np.clip((u - 6.4) / 6.0, 0, 1)
    down = BED + (MEADOW - FLOOR) * along - 2.0 * along * (1 - along)  # well under the ramp, or the land looks out along its sides
    h = np.where(pit < 0.62, np.minimum(h, BED), h)
    return np.where((way < 0.62) & (u < 12.4), np.minimum(h, down), h)


def within(x, z):
    """No tree, bush, grass or stone: house, way down, and a step round them. The turf on the roof is the model's."""
    u, v = frame(x, z)
    return ((np.abs(u) < 7.4) & (np.abs(v) < 10.4)) | ((u >= 6) & (u < 13.0) & (np.abs(v) < 3.3))


if __name__ == "__main__":
    import sys
    G = np.load(sys.argv[1])
    X, Z = np.meshgrid(G["X"], G["Z"], indexing="ij")
    H = G["H"][:X.shape[0], :X.shape[1]]
    N = shaped(X, Z, H)
    at = lambda u, v: (MIDDLE[0] + u * U[0] + v * V[0], MIDDLE[1] + u * U[1] + v * V[1])
    pick = lambda F, p: F[np.abs(G["X"] - p[0]).argmin(), np.abs(G["Z"] - p[1]).argmin()]
    print("changed", int((np.abs(N - H) > 0.01).sum()) / 4, "square metres; lowest", N[np.abs(N - H) > 0.01].min().round(2), "highest", N[np.abs(N - H) > 0.01].max().round(2))
    for name, u, v in (("middle of the floor", 0, 0), ("door", 6.4, 0), ("half way up", 9.4, 0), ("top of the way", 12.6, 0), ("back wall, outside", -7, 0), ("back, 5 m off", -12, 0), ("left side, outside", 0, 10), ("right side, outside", 0, -10), ("before a window", 7.2, 6), ("corner", -6.7, 9.7)):
        p = at(u, v); print(f"{name:22} x {p[0]:8.2f} z {p[1]:7.2f}   now {pick(H, p):6.2f}   then {pick(N, p):6.2f}")
    if len(sys.argv) > 2:
        from PIL import Image
        g = np.gradient(N); s = np.clip(150 + (g[0] - g[1]) * 160, 0, 255)
        m = (np.abs(G["X"] - MIDDLE[0]) < 24), (np.abs(G["Z"] - MIDDLE[1]) < 24)
        Image.fromarray(s[m[0]][:, m[1]].astype(np.uint8)).resize((900, 900)).save(sys.argv[2])
