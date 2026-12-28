"""Note 47: a steak frying in an iron pan at the edge of the camp fire. After reference/steak (03 the crust, 02 the fat).

    scripts/rhea-blender blender/pan.py --name "Steak" --to <folder> --with blender/lib --with blender/camp.py --as NAME -- [quick]

Metres, about the middle of the fire on level ground; x is north, -y is east. The grate stands with two legs in the embers
and lies on a stone of the ring where the upper row has a gap: 22 degrees from north. src/world/camp.rs sets it down."""
import pathlib

# The tools of the camp: paints, tubes, balls.
exec(open(pathlib.Path(__file__).resolve().parent / "camp.py").read().split("# ---- the canvas ----")[0].split('"""', 2)[2])
WAY = np.array(Matrix.Rotation(-math.radians(22), 3, "Z")).T
IN, OUT_, SIDE, BARS = 0.335, 0.735, 0.145, 0.246  # the grate: from the fire's middle, half its width, how high its rods lie
AT = np.array([0.505, 0.008, BARS + 0.0045])  # the pan's middle, on the rods
turned_ = lambda p: np.asarray(p) @ WAY
IRON = paint("Tent_Iron", (0.030, 0.027, 0.025), 0.60, 0.55)

step("1 of 4: the grate")
rods = []
wob = lambda n_, k: 0.0014 * np.sin(np.linspace(0, 7, n_) + k * 2.3)
for k, y in enumerate(np.linspace(-SIDE, SIDE, 9)):
    x = np.linspace(IN, OUT_, 14)
    thick = 0.0042 if k in (0, 8) else 0.0030
    rods.append(tube(np.stack([x, y + wob(14, k), BARS + wob(14, k + 4)], -1), thick, 8))
for k, x in enumerate((IN, (IN + OUT_) / 2, OUT_)):
    y = np.linspace(-SIDE - 0.002, SIDE + 0.002, 12)
    rods.append(tube(np.stack([x + wob(12, k), y, BARS - 0.006 + 0 * y], -1), 0.0042, 8))
for y in (-SIDE, SIDE):  # legs, bent out of the frame's rods
    rods.append(tube([(IN, y, BARS), (IN - 0.006, y, BARS - 0.010), (IN - 0.010, y * 1.02, BARS - 0.05), (IN - 0.014, y * 1.06, 0.06)], 0.0044, 8))
    rods.append(tube([(OUT_, y, BARS), (OUT_ + 0.007, y, BARS - 0.010), (OUT_ + 0.010, y * 1.02, BARS - 0.045)], 0.0044, 8))
# Rust where the fire has been at it, soot over the embers.
grate = []
for p, f, d in rods:
    p = np.asarray(p)
    r = np.array([soft(0.05, 0.45, noise.noise(Vector(v) * 30)) for v in p])[:, None]
    grate.append((turned_(p), f, np.array([1.0, 1, 1]) * (1 - r) + np.array([3.4, 1.7, 0.9]) * r))
join("Pan_Grate", grate, IRON)

step("2 of 4: the pan")
CO = 64
prof = np.array([(0.001, 0.0), (0.060, 0.0), (0.100, 0.0), (0.106, 0.002), (0.112, 0.010), (0.121, 0.030), (0.1265, 0.044), (0.1290, 0.046), (0.1300, 0.049), (0.1285, 0.0515), (0.1255, 0.050),
                 (0.1215, 0.044), (0.1155, 0.028), (0.1075, 0.0095), (0.102, 0.0055), (0.060, 0.0050), (0.001, 0.0050)])
far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(prof, axis=0), axis=1))])
q = np.unique(np.concatenate([far, np.linspace(0, far[-1], 34)]))
pr, pz = np.interp(q, far, prof[:, 0]), np.interp(q, far, prof[:, 1])
g = np.arange(CO) / CO * 2 * np.pi
R = np.broadcast_to(pr[:, None], (len(pr), CO)).copy()
Z = np.broadcast_to(pz[:, None], R.shape).copy()
lip = np.exp(-((np.abs(np.sin(g)) - 1) / 0.035) ** 2)  # a lip to pour from on either side
high = soft(0.030, 0.050, Z)
R += 0.0075 * lip * high
Z -= 0.0040 * lip * high
P = np.stack([R * np.cos(g), R * np.sin(g), Z], -1).reshape(-1, 3)
P = np.array([v * (1 + 0.006 * noise.noise(Vector(v) * 40)) for v in P])
# The handle: out of the rim, narrow, then broad, with a hole to hang it by.
n_ = 26
s_ = np.linspace(0, 1, n_)
hx = 0.118 + 0.112 * s_
hz = 0.036 + 0.020 * s_ + 0.004 * np.sin(s_ * 3.1)
wide = 0.0200 - 0.0085 * np.sin(np.clip(s_ / 0.55, 0, 1) * np.pi / 2) + 0.0040 * soft(0.45, 1.0, s_)
thick = 0.0062 - 0.0012 * s_
a = np.arange(16) / 16 * 2 * np.pi
sq = lambda v, k: np.sign(v) * np.abs(v) ** k
H = np.stack([np.broadcast_to(hx[:, None], (n_, 16)), wide[:, None] * sq(np.cos(a), 0.7), hz[:, None] + thick[:, None] * sq(np.sin(a), 0.7) * (1 - 0.35 * np.cos(a) ** 2 * 0)], -1).reshape(-1, 3)
c = np.linspace(0, 2 * np.pi, 33)
loop = tube(np.stack([0.2475 + 0.0215 * np.cos(c), 0.0112 * np.sin(c), 0.0565 + 0.0035 * np.cos(c)], -1), 0.0052, 10, shut=False)
iron = []
for p, f, d in ((P, [tuple(v) for v in grid_faces(len(pr), CO, True)], None), (H, [tuple(v) for v in grid_faces(n_, 16, True)], None), loop):
    p = np.asarray(p)
    seasoned = np.array([1 + 0.35 * noise.noise(Vector(v) * 26) + 0.2 * noise.noise(Vector(v) * 80) for v in p])[:, None]
    iron.append((turned_(p + AT), f, np.array([0.020, 0.0175, 0.016]) * seasoned))
join("Pan_Iron", iron, paint("Pan_Seasoned", rough=0.40, metal=0.25))

step("3 of 4: the steak")
N = 512 if QUICK else 1024
ACROSS = 0.215  # metres the picture shows
LEAN = 0.5  # how the steak lies in the pan


def outline(t):
    """A rib eye: round on one side, drawn out on the other, with a dent where the cap begins."""
    return 1 + 0.085 * np.cos(2 * t + 0.4) + 0.075 * np.cos(3 * t - 0.9) + 0.030 * np.sin(5 * t + 1.0) + 0.014 * np.sin(9 * t) + 0.008 * np.sin(17 * t + 2) - 0.10 * np.exp(-((np.angle(np.exp(1j * (t - 2.25)))) / 0.20) ** 2)


LONG_, WIDE_ = 0.086, 0.066
u, v = np.meshgrid((np.arange(N) + 0.5) / N - 0.5, (np.arange(N) + 0.5) / N - 0.5)
X, Y = u * ACROSS, v * ACROSS
T = np.arctan2(Y / WIDE_, X / LONG_)
rho = np.hypot(X / LONG_, Y / WIDE_) / outline(T)
n = lambda cells, o, s: fbm(N, N, cells if isinstance(cells, tuple) else (cells, cells), o, s)
warp = 0.010 * n(5, 3, 1)
# The seam of fat between eye and cap, and the rim of fat along one side.
seam = np.abs(np.hypot(X - 0.014 + warp, (Y + 0.012 + warp) * 1.15) - 0.053 - 0.004 * n(7, 3, 2))
seam_on = soft(0.0052, 0.0012, seam) * soft(-0.4, 0.3, np.sin(T - 0.7) + 0.4 * n(4, 2, 3))
marbled = soft(0.72, 0.95, 1 - np.abs(n(13, 4, 4)) * 2.6) * soft(0.0, 0.5, n(4, 2, 5)) * 0.30
rim = soft(0.86, 0.93, rho + 0.025 * n(12, 3, 6)) * soft(-0.15, 0.35, np.sin(T - 0.35))
fat = np.clip(seam_on + marbled + rim, 0, 1)
# Fine wet wrinkles that run round the eye, as at reference/steak/03.jpg.
# Creases, short and broken, that lie across the fibre here and along it there: two sheets of ridges, taken in turn.
crease = lambda cells, s: soft(0.30, 0.0, np.abs(n(cells, 3, s))) - 0.45
turn_about = soft(-0.12, 0.12, n(4, 3, 7))
grain = crease((22, 52), 8) * turn_about + crease((48, 24), 9) * (1 - turn_about)
grain = 0.75 * grain + 0.45 * n((40, 40), 4, 16)
coarse, fine = n(6, 4, 10), n(70, 3, 11)
brown = np.array([0.150, 0.043, 0.015]) + (np.array([0.060, 0.018, 0.008]) - np.array([0.150, 0.043, 0.015])) * soft(-0.35, 0.40, coarse + 0.5 * grain)[..., None]
brown = brown * (1 + 0.42 * grain + 0.22 * fine)[..., None]
amber = np.array([0.42, 0.200, 0.058]) + (np.array([0.20, 0.075, 0.020]) - np.array([0.42, 0.200, 0.058])) * soft(-0.25, 0.45, n(18, 4, 12))[..., None]
skin = brown + (amber - brown) * (fat * 0.86)[..., None]
# Burnt where it touched the iron: along the edge, and in patches.
burnt = np.clip(soft(0.74, 0.97, rho + 0.13 * n(10, 4, 13)) * (1 - 0.45 * rim) + 0.80 * soft(0.22, 0.60, n(7, 5, 14)), 0, 1)
skin = skin + (np.array([0.020, 0.0095, 0.0060]) - skin) * (0.88 * burnt)[..., None]
r_ = np.random.default_rng(3)
pepper = np.zeros((N, N))
salt = np.zeros((N, N))
for k in range(210):
    px, py = r_.uniform(-0.09, 0.09), r_.uniform(-0.072, 0.072)
    size = r_.uniform(0.0004, 0.0010)
    d = np.hypot(X - px, (Y - py) * r_.uniform(0.7, 1.4))
    if k % 7:
        pepper = np.maximum(pepper, soft(size, size * 0.6, d))
    else:
        salt = np.maximum(salt, soft(size * 0.9, size * 0.5, d))
skin = skin + (np.array([0.010, 0.008, 0.006]) - skin) * (0.9 * pepper)[..., None]
skin = skin + (np.array([0.60, 0.50, 0.40]) - skin) * (0.7 * salt)[..., None]
lift = 0.00042 * grain + 0.0016 * coarse + 0.00016 * fine + 0.0005 * pepper + 0.0004 * salt + 0.0009 * soft(0.2, 0.9, fat) - 0.0005 * soft(0.5, 1, burnt) * n(40, 3, 15)
meat = paint("Pan_Steak", rough=0.52, image=picture("steak_colour", skin * np.array([0.62, 0.50, 0.42])), normal=picture("steak_bumps", bumps(lift * 0.28, (ACROSS, ACROSS)), data=True))
rings, sides = (30, 80) if QUICK else (46, 128)
# From the middle over the edge and down the side; `down` is 0 on top and 1 in the pan.
way_ = np.linspace(0, 1, rings)
rr = np.where(way_ < 0.72, 0.93 * (way_ / 0.72) ** 0.8, 0.93 + 0.07 * np.sin(np.clip((way_ - 0.72) / 0.28, 0, 1) * np.pi))
down = np.where(way_ < 0.66, 0, np.clip((way_ - 0.66) / 0.34, 0, 1) ** 1.25)
g = np.arange(sides) / sides * 2 * np.pi
THICK = 0.024
pts, uvs, tint = [], [], []
for k in range(rings):
    for t in g:
        o_ = outline(t)
        x, y = rr[k] * o_ * LONG_ * math.cos(t), rr[k] * o_ * WIDE_ * math.sin(t)
        top = THICK * (1 + 0.16 * noise.noise(Vector((x * 24, y * 24, 1))) + 0.05 * noise.noise(Vector((x * 70, y * 70, 5))) - 0.10 * rr[k] ** 4)
        bulge = 0.0016 * noise.noise(Vector((x * 60, y * 60, down[k] * 3))) * min(1, down[k] * 4)
        pts.append((x * (1 + bulge * 10), y * (1 + bulge * 10), top * (1 - down[k]) + 0.0002))
        uvs.append((x / ACROSS + 0.5, y / ACROSS + 0.5))
        side_ = soft(0.12, 0.40, down[k]) * soft(1.0, 0.72, down[k])  # the band that has not touched the iron is paler
        fatty = soft(-0.15, 0.35, math.sin(t - 0.35))
        tint.append(np.array([1.0, 1, 1]) + side_ * (np.array([3.4, 3.0, 2.8]) * (1 - fatty) + np.array([6.5, 7.0, 6.0]) * fatty) * (0.75 + 0.35 * noise.noise(Vector((x * 90, y * 90, down[k] * 2)))))
turn_ = np.array(Matrix.Rotation(LEAN, 3, "Z")).T
steak = mesh("Pan_Meat", turned_(np.array(pts) @ turn_ + (0.004, -0.004, 0.0062) + AT), [tuple(f)[::-1] for f in grid_faces(rings, sides, True)], uvs, np.clip(np.array(tint), 0, 8), meat)

# Fat in the pan, a film that has crept up round the meat, and the bubbles it throws there.
film = []
rows = 12
g = np.arange(CO) / CO * 2 * np.pi
P = np.array([(k / (rows - 1) * 0.1062 * math.cos(t), k / (rows - 1) * 0.1062 * math.sin(t), 0.0078 + 0.0004 * noise.noise(Vector((k * 0.6, math.cos(t) * 3, math.sin(t) * 3)))) for k in range(rows) for t in g])
film.append((turned_(P + AT), [tuple(f) for f in grid_faces(rows, CO, True)], np.array([[0.052, 0.026, 0.009]]) * np.array([1 + 0.5 * noise.noise(Vector(v) * 45) for v in P])[:, None]))
for k in range(320):
    t = r_.uniform(0, 6.283)
    o_ = outline(t) * (1.015 + abs(r_.normal(0, 0.050)))
    b_ = np.array([o_ * LONG_ * math.cos(t), o_ * WIDE_ * math.sin(t), 0]) @ turn_ + (0.004, -0.004, 0.0080)
    if math.hypot(b_[0], b_[1]) > 0.103:
        continue
    size = 0.0007 + 0.0022 * r_.random() ** 2.5
    p, f, d = ball(b_, (size, size, size * 0.75), rings=5, sides=7)
    film.append((turned_(p + AT), f, np.ones((len(p), 3)) * np.array([0.30, 0.165, 0.055]) * r_.uniform(0.6, 1.15)))
join("Pan_Fat", film, paint("Pan_Fat", (0.42, 0.40, 0.38), rough=0.22))
# A sprig of rosemary beside it.
leaf = []
stem = np.array([(-0.050 + 0.082 * k / 11, -0.071 - 0.013 * math.sin(k / 11 * 2.6), 0.0125 + 0.004 * math.sin(k * 0.7)) for k in range(12)])
leaf.append((turned_(tube(stem, 0.0009, 6)[0] + AT), tube(stem, 0.0009, 6)[1], np.ones((72, 3)) * (0.085, 0.050, 0.022)))
for k in range(64):
    at = stem[min(11, int(k / 64 * 12))] + (stem[min(11, int(k / 64 * 12) + 1)] - stem[min(11, int(k / 64 * 12))]) * (k / 64 * 12 % 1)
    roll, long_ = k * 2.4, r_.uniform(0.008, 0.015) * (1 - 0.4 * k / 64)
    to = np.array([0.62, math.cos(roll) * 0.8, 0.10 + abs(math.sin(roll)) * 0.45])
    to /= np.linalg.norm(to)
    line = [at + to * long_ * q_ + (0, 0, -0.0012 * q_ * q_) for q_ in np.linspace(0, 1, 5)]
    p, f, d = tube(line, [0.0005, 0.0009, 0.0009, 0.0007, 0.0002], 5)
    leaf.append((turned_(p + AT), f, np.ones((len(p), 3)) * np.array([0.040, 0.062, 0.020]) * r_.uniform(0.6, 1.3)))
join("Pan_Herb", leaf, paint("Pan_Herb", rough=0.5))

# The kettle's place: a flat stone by the ring, on the side of the tent. src/world/camp.rs sets the kettle on it.
p, f, d = ball((0, 0, 0), (0.19, 0.155, 0.075), rings=22, sides=34, power=(0.45, 0.85), rough=0.16, seed=4)
p[:, 2] += 0.035
p[:, 2] = np.where(p[:, 2] > 0.092, 0.092 + (p[:, 2] - 0.092) * 0.12, p[:, 2])
p += np.array([noise.noise(Vector(v) * 30) for v in p])[:, None] * 0.0025
grey = np.array([(1 + 0.45 * noise.noise(Vector(v) * 14) + 0.25 * noise.noise(Vector(v) * 60)) for v in p])[:, None] * np.array([0.165, 0.150, 0.130])
join("Pan_Stone", [(p + (-0.40, 0.99, 0), f, grey)], paint("Camp_Stone", rough=0.93))

step("4 of 4: shade")
for o in scene.objects:
    o.data.color_attributes.active_color = o.data.color_attributes[0]
shading.FAR = 0.12
print("shaded", shading.shade([o for o in scene.objects if o.type == "MESH"]), "shapes")
total = 0
for o in sorted(scene.objects, key=lambda o: o.name):
    o.data.calc_loop_triangles()
    total += len(o.data.loop_triangles)
    print(f"{o.name}: {len(o.data.loop_triangles)} triangles")
    o.select_set(True)
print("triangles", total)
bpy.ops.export_scene.gltf(filepath=str(OUT / "pan.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=True,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=90, export_vertex_color="ACTIVE",
                          export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "pan.glb"))
print(f"pan.glb {(OUT / 'pan.glb').stat().st_size / 1e6:.1f} MB")
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "pan.blend"), compress=True)
