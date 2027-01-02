"""The Skimmer: a sledge that rides a metre over ground and sea, sister to the Petrel.

    python blender/skimmer.py            # or: blender --background --python blender/skimmer.py

Makes assets/things/skimmer.glb. She wears the Petrel's paint (assets_src/petrel) and is made with the Petrel's tools, taken
out of blender/petrel.py, so the two stay one family. Own design, after sketch B of the owner's note 105.

Metres. +Y is the bow (-Z in the game), z = 0 the ground she stands on with her engine off, under her middle.
Her measures are those of the stand-in in src/world/skimmer.rs: eye, grips, post, floats, engine, mouth, skids.
Names for the game: assets_src/models/skimmer/README.md.
"""
import ast, math, sys
from pathlib import Path
import bpy
import bmesh
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import shade  # noqa: E402
from slim import slim  # noqa: E402

PAINT, OUT = HERE.parent / "assets_src/petrel", HERE.parent / "assets/things/skimmer.glb"
rng, mats, INWARD, KNOTS = np.random.default_rng(23), {}, [], None
SOFT, RIM = .78, math.radians(60)
bpy.ops.wm.read_factory_settings(use_empty=True)
TOOLS = {"image", "material", "Part", "through", "lines", "side", "bottom", "outward", "section", "wing", "mark", "only", "copy", "fewer", "count"}
for node in ast.parse((HERE / "petrel.py").read_text()).body:
    call = isinstance(node, ast.Expr) and isinstance(node.value, ast.Call) and getattr(node.value.func, "id", "") == "material"
    bits = isinstance(node, (ast.Assign, ast.AugAssign)) and getattr(getattr(node, "target", None) or node.targets[0], "id", "") == "BITS"
    if call or bits or getattr(node, "name", "") in TOOLS:
        exec(compile(ast.Module([node], []), "petrel.py", "exec"))
# The Petrel's fire: the game turns it up and down.
tree_ = mats["Petrel_Glow"].node_tree
throat = tree_.nodes.new("ShaderNodeTexImage"); throat.image = image("throat_color")
tree_.links.new(throat.outputs["Color"], tree_.nodes["Principled BSDF"].inputs["Emission Color"])
CREAM, INK, BRASS, STEEL, IRON, RUBBER, LEATHER, BITS_, DIALS, LAMP = ("Petrel_" + n for n in ("Cream", "Ink", "Brass", "Steel", "Iron", "Rubber", "Leather", "Bits", "Dials", "Lamp"))
LAMP, SHEET, V, deg = "Emissive_Fresnel", 1.8, Vector, math.radians

root = bpy.data.objects.new("Skimmer", None)
bpy.context.scene.collection.objects.link(root)


def join(part, q, at=(0, 0, 0), turn=None, mirror=False):
    """Everything of `q` into `part`, moved, turned, or its other hand."""
    n, turn, at = len(part.v), turn or Matrix.Identity(3), V(at)
    for p in q.v:
        p = turn @ V(p)
        part.v.append(tuple(at + (V((-p.x, p.y, p.z)) if mirror else p)))
    part.f += [[n + i for i in (f[::-1] if mirror else f)] for f in q.f]
    part.uv += [u[::-1] if mirror else u for u in q.uv]
    part.m += q.m; part.smooth += q.smooth


def bolts(part, at, normal, r, many, size=.006, mat=STEEL):
    n = V(normal).normalized(); t = n.orthogonal().normalized(); b = n.cross(t)
    for k in range(many):
        a = k * math.tau / many + .2; p = V(at) + (t * math.cos(a) + b * math.sin(a)) * r
        part.tube([p, p + n * size * .8], size, mat, 6)


class Boat:
    """A hull through rows of (y, half wide, crown, chine, keel): blue below, cream above."""
    def __init__(self, rows): self.k = np.array(rows, float); self.a, self.b = self.k[0, 0], self.k[-1, 0]
    def on(self):
        global KNOTS
        KNOTS = self.k
        return self
    def skin(self, part, many, line=13, rail=.013, laps=.45):
        self.on()
        ys = np.unique(np.round(np.r_[np.linspace(self.a, self.b, many), self.a + .02, self.b - .02, self.b - .06], 4))
        ups = [deg(a) for a in (0, 5, line, 20, 28, 37, 46, 55, 64, 73, 82, 90)]
        girth = lambda P: np.r_[0, np.cumsum([(b - a).length for a, b in zip(P, P[1:])])]
        mid = (self.a + self.b) / 2
        gl, gh = girth([bottom(mid, t) for t in np.linspace(0, 1, 7)]), girth([side(mid, a) for a in ups])
        for s in (1, -1):
            f = lambda p: V((p.x * s, p.y, p.z)); off = .37 if s < 0 else 0
            part.grid([[f(bottom(y, t)) for t in np.linspace(0, 1, 7)] for y in ys], lambda i, j: (ys[i] / SHEET + off, gl[j] / SHEET + .3), INK, flip=s < 0)
            part.grid([[f(side(y, a)) for a in ups] for y in ys], lambda i, j: (ys[i] / SHEET + off, gh[j] / SHEET + .08 + off), lambda i, j: INK if j < 2 else CREAM, flip=s < 0)
            along = np.linspace(self.a + .04, self.b - .05, many)
            part.tube([f(side(y, 0)) + V((s * .004, 0, 0)) for y in along], [rail * (1 + .12 * rng.random()) * min(1, .35 + min(y - self.a, self.b - y) / .22) for y in along], BRASS, 6, flat=1.4)       # dented by docks
            part.tube([f(side(y, deg(line)) + outward(y, deg(line)) * .001) for y in along], rail * .42, BRASS, 5)
            for y in np.arange(self.a + laps * .8, self.b - .12, laps):                      # a plate lapped over the next, with its rivets
                P = []
                for a in np.linspace(deg(line + 3), math.pi / 2, 12):
                    p, n = side(y, a), outward(y, a) if a < 1.5 else V((0, 0, 1)); d = V((0, 1, 0))
                    P.append([f(p + d * dy + n * dz) for dy, dz in ((-.017, -.001), (-.015, .0024), (.015, .0024), (.017, -.001))])
                part.grid(P, lambda i, j: (y / SHEET + off + .009 * j, .08 + off + i * .035), CREAM, flip=s > 0)
        for y, way in ((self.a, -1), (self.b, 1)):                                          # beaten round, not sawn off
            p = [bottom(y, t) for t in np.linspace(0, 1, 7)] + [side(y, a) for a in ups[1:]]
            p += [V((-q.x, q.y, q.z)) for q in p[-2:0:-1]]; c = sum(p, V()) / len(p); r = min(.05, max((q - c).length for q in p) * .6)
            part.grid([[c + (q - c) * math.cos(t) + V((0, way * r * math.sin(t), 0)) for q in p] for t in np.linspace(0, 1.54, 6)], lambda i, j: (.01 * i, .3 + .01 * j), lambda i, j: INK if j < 8 or j > len(p) - 9 else CREAM, closed=True, flip=way < 0)
        part.tube([bottom(y, 0) + V((0, 0, -.006)) for y in np.linspace(self.a + .1, self.b - .1, many // 2)], rail * 1.3, STEEL, 6)


# --- the hull ---------------------------------------------------------------------
body = Boat([(-2.12, .20, .60, .50, .40), (-1.75, .29, .64, .47, .30), (-1.25, .375, .70, .455, .235), (-.60, .43, .77, .45, .20), (.10, .445, .785, .45, .19),
             (.80, .42, .80, .465, .205), (1.45, .335, .755, .49, .265), (2.00, .205, .665, .52, .36), (2.30, .105, .60, .535, .44), (2.40, .06, .575, .54, .49)])
hull = Part("Skim_Hull", under=root)
body.skin(hull, 46)
top = lambda y: side(y, math.pi / 2).z

# Lamp in the nose, as the Petrel's.
hull.lathe([(2.236, .06), (2.24, .125), (2.40, .118), (2.47, .112), (2.485, .100), (2.468, .088), (2.44, .084)], BRASS, 30, at=(0, 0, .548))
hull.disc((0, 2.452, .548), (0, 1, 0), .088, LAMP, 26)
for k in range(3): hull.tube([(math.cos(a) * .1, 2.478, .548 + math.sin(a) * .1) for a in (deg(90 + 120 * k - 3), deg(90 + 120 * k + 3))], .008, STEEL, 6)
# A cleat behind it with a line made fast, and a hoop to lift her by.
z = top(1.86); hull.tube([(0, 1.76, z + .040), (0, 1.86, z + .034), (0, 1.96, z + .036)], [.011, .013, .011], IRON, 8)
for y in (1.83, 1.89): hull.tube([(0, y, z - .02), (0, y, z + .036)], .011, IRON, 8)
hull.chip = "canvas"
coil = [V(((.088 + .012 * math.sin(a * .31)) * math.cos(a), 1.60 + (.105 + .010 * math.cos(a * .27)) * math.sin(a), top(1.60) + .012 + .0046 * a / math.tau * 2 + .004 * math.sin(a * 1.7))) for a in np.linspace(0, math.tau * 4.6, 120)]
hull.tube(coil + [V((.03, 1.76, z + .02)), V((-.012, 1.83, z + .024)), V((.012, 1.89, z + .024))], .0075, BITS_, 6, scale=.08)
hull.chip = None

# --- where one sits: a tank between the knees, a saddle for two ------------------------
tank = through([(0, .56, .79, .055, .050), (0, .50, .830, .115, .095), (0, .34, .862, .150, .125), (0, .16, .856, .152, .120), (0, .05, .835, .125, .095), (0, .005, .815, .06, .05)], 22)
ring_ = lambda q, k=28, flat=.86: [V((q[3] * math.copysign(abs(math.cos(a)) ** flat, math.cos(a)), q[1], q[2] + q[4] * math.copysign(abs(math.sin(a)) ** flat, math.sin(a)))) for a in (i * math.tau / k for i in range(k))]
hull.grid([ring_(q) for q in tank], lambda i, j: (tank[i][1] / SHEET + .2, j / 28 * .9 / SHEET), INK, closed=True, flip=True)
for q in (tank[0], tank[-1]): hull.poly(ring_(q), INK, SHEET, normal=(0, 1 if q[1] > .3 else -1, 0))
hull.lathe([(0, .036), (.012, .036), (.020, .030), (.024, .0)], BRASS, 22, "z", at=(0, .40, .978)); hull.ring((0, .40, .980), (0, 0, 1), .038, .005, STEEL, 22)
hull.slab((0, .40, 1.006), (.050, .010, .010), BRASS, .003)
for s in (1, -1):                                                                        # knee pads, sewn on
    hull.tube([(s * .108, .44, .862), (s * .121, .36, .866), (s * .124, .20, .862), (s * .108, .08, .856)], [.026, .047, .049, .030], LEATHER, 10, flat=.9, scale=.4)
    
seat = through([(0, .03, .855, .085, .045), (0, -.10, .872, .135, .070), (0, -.34, .868, .178, .080), (0, -.56, .880, .185, .083), (0, -.70, .915, .182, .086), (0, -.92, .918, .172, .084), (0, -1.06, .915, .145, .074), (0, -1.12, .905, .075, .040)], 34)
quilt = lambda q: 1 - .055 * max(0, math.cos(q[1] * math.tau / .115)) ** 6                   # stitched across
rows = [ring_((*q[:3], q[3] * (.985 + .015 * quilt(q)), q[4] * quilt(q)), 30, .8) for q in seat]
hull.grid(rows, lambda i, j: (seat[i][1] / .55, j / 30 * 2), LEATHER, closed=True, flip=True)
for q, w in ((rows[0], 1), (rows[-1], -1)): hull.poly(q, LEATHER, .5, normal=(0, w, 0))
for s in (1, -1): hull.tube([V((s * (q[3] + .001), q[1], q[2] - .008)) for q in seat[1:-1]], .0062, BRASS, 5)      # piping
pan = [[V((s * (q[3] - .012), q[1], z_)) for s, z_ in ((-1, top(q[1]) - .06), (-1, q[2] - .02), (1, q[2] - .02), (1, top(q[1]) - .06))] for q in seat[1:-1]]
hull.grid(pan, lambda i, j: (i * .08, j * .1), IRON); hull.poly(pan[0], IRON, normal=(0, 1, 0)); hull.poly(pan[-1], IRON, normal=(0, -1, 0))
for s in (1, -1):                                                                        # a rail to hold on to behind, and a rolled blanket under straps
    hull.tube([(s * .165, -.74, .83), (s * .218, -.80, .885), (s * .222, -.98, .905), (s * .165, -1.155, .925), (0, -1.185, .930)], .0115, STEEL, 8); hull.disc((s * .165, -.735, .83), (s, 0, 0), .02, STEEL, 10)

# --- cowl, screen and dials before the handlebar -----------------------------------------
cowl = through([(0, 1.34, .765, .10, .030), (0, 1.22, .790, .205, .075), (0, 1.06, .815, .262, .135), (0, .92, .830, .275, .180), (0, .84, .832, .270, .190)], 16)
half = lambda q, k=20: [V((q[3] * math.copysign(abs(math.cos(a)) ** .85, math.cos(a)), q[1], q[2] - .13 + (q[4] + .13) * max(math.sin(a), 0) ** .8)) for a in np.linspace(0, math.pi, k + 1)]
hull.grid([half(q) for q in cowl], lambda i, j: (cowl[i][1] / SHEET + .55, j / 20 * .8 / SHEET + .5), CREAM, flip=True)
hull.poly(half(cowl[0]), CREAM, SHEET, normal=(0, 1, 0))
edge = half(cowl[-1]); hull.tube(edge, .013, LEATHER, 8, scale=.3)
face = [V((p.x * .985, p.y + .022, p.z - .006)) for p in edge]; hull.poly(face, INK, SHEET, normal=(0, -1, 0)); hull.grid([edge, face], lambda i, j: (j * .02, i * .02), INK, flip=True)
back = V((0, -1, 0))
for k, (x, z_, r) in enumerate(((0, .932, .062), (-.128, .888, .044), (.128, .888, .044))):
    at = V((x, .857, z_)); hull.disc(at, back, r, DIALS, 30, uv=lambda c, s, k=k: (((k, 1, 3)[k] + .5 + c * .47) / 4, .5 + s * .47)); hull.ring(at + back * .004, back, r + .004, .0075, BRASS, 30); bolts(hull, at + back * .002, back, r + .017, 4, .0035)
    hull.tube([at + back * .005, at + back * .005 + V((-math.sin(a_ := (.9, -.7, 2.1)[k]), 0, math.cos(a_))) * r * .76], .0022, "Petrel_Needle", 5)
hull.plate((0, .8565, .842), (.045, 0, 0), (0, 0, .0115), "THROTTLE")
for k, x in enumerate((-.215, -.19, .19, .215)):
    at = V((x, .857, .822)); hull.tube([at, at + back * .008], .009, BRASS, 10); hull.tube([at + back * .006, at + back * .026 + V((0, 0, .010 if k % 2 else -.010))], .0035, STEEL, 6)
hull.chip = "red"; hull.disc((.066, .8555, .848), back, .008, BITS_, 12); hull.chip = "green"; hull.disc((-.066, .8555, .848), back, .008, BITS_, 12); hull.chip = None
# The post's collar, where the handlebar turns.
hull.lathe([(-.08, .062), (.0, .055), (.020, .050), (.028, .038), (.030, .0)], BRASS, 24, "z", at=(0, .62, .795)); bolts(hull, (0, .62, .806), (0, 0, 1), .054, 6, .005)
# The screen: one bent sheet in a brass frame.
pane = lambda x, h: V((x * (1 - .16 * h), 1.075 - .27 * h - .42 * (x / .29) ** 2 * .29, .945 - .080 * (x / .27) ** 2 + .30 * h * (1 - .16 * (x / .27) ** 4)))
glass = Part("Skim_Screen", under=root)
glass.grid([[pane(x, h) for x in np.linspace(-.25, .25, 15)] for h in np.linspace(0, 1, 8)], lambda i, j: (i * .1, j * .1), "Petrel_Glass")
frame = [pane(-.25, h) for h in np.linspace(0, .97, 8)] + [pane(x, 1) for x in np.linspace(-.24, .24, 17)] + [pane(.25, h) for h in np.linspace(.97, 0, 8)]
glass.tube(frame, .0068, BRASS, 6)
for s in (1, -1):
    p = pane(s * .25, .06); hull.slab(p + V((0, .012, -.014)), (.028, .046, .034), BRASS, .006); q = pane(s * .247, .72); glass.tube([q, V((s * .20, 1.17, .855))], .0055, STEEL, 6)

# --- arms, floats, what blows under her ---------------------------------------------------
FLOAT = V((1.25, -.15, 0))
float_ = Part("float"); fl = Boat([(-1.06, .045, .33, .27, .225), (-.78, .115, .375, .245, .165), (-.10, .172, .390, .230, .135), (.55, .150, .375, .245, .155), (.92, .085, .335, .27, .205), (1.08, .035, .305, .283, .262)])
fl.skin(float_, 24, rail=.009, laps=.40)
float_.lathe([(.996, .02), (1.00, .060), (1.09, .050), (1.13, .030), (1.145, .0)], BRASS, 18, at=(0, 0, .283), flip=False)
def lift(part, at, r, up=.05):
    """A mouth she stands on air with: a ring of brass, vanes across."""
    at, down = V(at), V((0, 0, -1)); part.lathe([(-.022, r * 1.02), (-.018, r * 1.10), (up, r * 1.16)], IRON, 24, "z", at=at); part.ring(at + down * .020, down, r * 1.05, .008, BRASS, 24); part.disc(at + down * .004, down, r * 1.06, RUBBER, 24)
    for k in range(5): x = (k - 2) * r * .36; w = math.sqrt(max(r * r - x * x, 0)) * .97; part.slab(at + V((x, 0, -.013)), (.006, 2 * w, .018), STEEL, .002, Matrix.Rotation(.5, 3, "Y"))
for y in (.42, -.42): lift(float_, (0, y, .150 if y > 0 else .148), .072)
for s in (1, -1): join(hull, float_, V((s * FLOAT.x, FLOAT.y, 0)), mirror=s < 0)
lift(hull, (0, 1.72, .285), .085, .13); lift(hull, (0, -1.60, .255), .10, .13)
for s in (1, -1):
    for y, c in ((.35, .27), (-.75, .30)):
        wing(hull, [(s * .30, y, .585, c * 1.25, .085), (s * .52, y - .005, .625, c * 1.05, .076), (s * .80, y - .015, .622, c, .070), (s * 1.06, y - .03, .505, c * .92, .064), (s * 1.25, y - .04, .345, c * .95, .066)], CREAM, 16, root=.14, flare=.03, scale=SHEET)
        n = V((s * .55, 0, .83)).normalized(); hull.slab((s * 1.232, y - .035, .384), (.075, c * 1.15, .014), STEEL, .005, Matrix.Rotation(s * .12, 3, "Y"))
        for dy in (-.46, .46): hull.tube([(s * 1.232, y - .035 + dy * c, .389), (s * 1.232, y - .035 + dy * c, .400)], .009, IRON, 6)
        hull.tube([(s * .66, y - .01, .588), (s * .56, y - .01, .50), (s * .405, y - .01, .462)], .013, STEEL, 8)
    # Running boards of ribbed rubber on two brackets, their edge bound in brass.
    hull.slab((s * .515, -.02, .372), (.23, 1.06, .022), IRON, .009); hull.tube([(s * .632, -.56, .374), (s * .634, -.02, .376), (s * .632, .52, .374)], .0095, BRASS, 6)
    for k in range(7): hull.slab((s * (.43 + .029 * k), -.02, .386), (.013, .98, .010), RUBBER, .004)
    for y in (-.42, .38): hull.tube([(s * .60, y, .358), (s * .44, y, .345), (s * .30, y, .315)], .013, IRON, 7)
    # Air pipe from the engine forward to the arms, lagged where it is hot.
    P = through([(s * .27, -1.50, .72), (s * .33, -1.30, .70), (s * .372, -1.02, .672), (s * .385, -.80, .655)], 14); hull.tube([V(q) for q in P], .021, STEEL, 9)
    hull.chip = "canvas"; hull.tube([V(q) for q in P[3:10]], [.027 + .002 * (k % 2) for k in range(7)], BITS_, 9, scale=.2); hull.chip = None

# --- skids -------------------------------------------------------------------------------
skids = Part("Skim_Skids", (0, 0, .30), root)
for s in (1, -1):
    P = through([(s * .30, 1.36, .175), (s * .30, 1.26, .085), (s * .30, 1.08, .034), (s * .30, .80, .024), (s * .30, -.80, .024), (s * .30, -1.22, .026), (s * .30, -1.38, .050)], 40)
    skids.tube([V(q) - skids.at for q in P], .024, STEEL, 10); skids.tube([V((q[0], q[1], .0085)) - skids.at for q in P if q[2] < .032], .0085, RUBBER, 6, flat=1)
    for y, hx, hz in ((.80, .19, .315), (-.90, .17, .325)):
        a, b = V((s * .30, y, .036)) - skids.at, V((s * hx, y + .03, hz)) - skids.at; skids.tube([a, a.lerp(b, .5)], .015, STEEL, 9); skids.tube([a.lerp(b, .42), b], .022, INK, 10); skids.ring(a.lerp(b, .43), b - a, .021, .005, BRASS, 14)
        skids.tube([V((s * .30, y - .20, .032)) - skids.at, a.lerp(b, .60)], .009, IRON, 6); skids.slab(V((s * .30, y, .034)) - skids.at, (.062, .10, .034), IRON, .010)
    skids.tube([V((s * .30, 1.36, .175)) - skids.at, V((s * .19, 1.40, .315)) - skids.at], .015, STEEL, 8)
skids_o = skids.make()

# --- the engine ----------------------------------------------------------------------------
AXIS, FRONT, MOUTH = .98, -1.28, -2.42
eng = Part("engine")
eng.lathe([(-1.42, .295), (-1.35, .305), (-1.305, .325), (FRONT, .350), (-1.292, .378), (-1.335, .398)], STEEL, 44, flip=True)
eng.lathe([(-1.335, .398), (-1.44, .414), (-1.62, .420), (-1.76, .417)], INK, 44, flip=True, scale=SHEET)
eng.lathe([(-1.76, .417), (-1.92, .400), (-2.08, .356), (-2.18, .310)], CREAM, 44, flip=True, scale=SHEET)
eng.lathe([(-1.64, .27), (-1.42, .295)], IRON, 40, flip=True)
for y, r in ((-1.44, .4155), (-1.76, .418), (-2.17, .316)): eng.ring((0, y, 0), (0, 1, 0), r, .010, BRASS, 44)
# Before it sits a rider: rings and spokes across the mouth.
for r in (.105, .180, .255): eng.ring((0, -1.315 + .02 * (1 - r / .3), 0), (0, 1, 0), r, .0045, STEEL, 36)
for k in range(8): a = k * math.tau / 8 + .2; e = V((math.cos(a), 0, math.sin(a))); eng.tube([e * .10 + V((0, -1.30, 0)), e * .20 + V((0, -1.303, 0)), e * .322 + V((0, -1.325, 0))], .0048, STEEL, 6)
eng.lathe([(-1.33, .100), (-1.300, .104), (-1.285, .085), (-1.278, .0)], BRASS, 24)
eng.disc((0, -1.63, 0), (0, 1, 0), .275, RUBBER, 28)
for k in range(12):                                                                       # petals round the nozzle, scorched and overlapping
    a0, a1 = k * math.tau / 12 - .02, (k + 1) * math.tau / 12 + .03; end, long = .212 + .014 * rng.random(), MOUTH + .02 - .03 * rng.random()
    shell = [(-2.16, .312), (-2.29, .266), (long, end + .004), (long, end - .005), (-2.29, .257), (-2.16, .303)]     # out, over the edge, and in again
    at_ = lambda a, y, r: V((math.cos(a) * (r + .004 * (k % 2)), y, math.sin(a) * (r + .004 * (k % 2))))
    eng.grid([[at_(a, y, r) for a in np.linspace(a0, a1, 4)] for y, r in shell], lambda i, j: (i * .2, j * .2), IRON, flip=True)
    for a, n in ((a0, 1), (a1, -1)): eng.poly([at_(a, y, r) for y, r in shell], IRON, normal=(math.sin(a) * n, 0, -math.cos(a) * n))
for k in range(5): a = deg(50 + 20 * k); eng.slab((math.cos(a) * .409, -1.87, math.sin(a) * .409), (.036, .15, .016), RUBBER, .006, Matrix.Rotation(a - math.pi / 2, 3, "Y").transposed())     # louvres
eng.slab((.3805, -1.655, .147), (.036, .13, .10), CREAM, .008, Matrix.Rotation(-.36, 3, "Y")); bolts(eng, (.399, -1.655, .154), (1, 0, .37), .050, 4, .005)
join(hull, eng, (0, 0, AXIS))
# What carries it: two cradles on a plinth, strapped over.
body.on()
for y in (-1.52, -1.96):
    r = .424 if y > -1.7 else .394; hull.ring((0, y, AXIS), (0, 1, 0), r, .012, STEEL, 40)
    foot, low, hi = side(y, deg(38)), V((0, 0, AXIS - r * .60)), V((0, 0, AXIS - r * .88))
    for s in (1, -1):
        hull.slab((s * (foot.x + .01), y, foot.z + .004), (.075, .10, .018), IRON, .006, Matrix.Rotation(s * .55, 3, "Y"))
        for dy, n in ((.012, 1), (-.012, -1)): hull.poly([(s * foot.x, y + dy, foot.z - .01), (s * r * .80, y + dy, low.z), (s * r * .47, y + dy, hi.z)], IRON, normal=(0, n, 0))
        hull.tube([(s * foot.x, y, foot.z - .01), (s * r * .80, y, low.z)], .014, STEEL, 8)
for a, b in ((-1.38, -2.06),): hull.slab((0, (a + b) / 2, .60), (.30, a - b, .10), IRON, .03)
wing(hull, [(0, -1.72, 1.36, .74, .085), (0, -1.80, 1.50, .60, .072), (0, -1.90, 1.68, .45, .058), (0, -1.98, 1.90, .32, .046)], (CREAM, INK), 14, tip=.10, root=.12, flare=.022, hinge=.62, scale=SHEET)

fan = Part("Skim_Fan", (0, -1.47, AXIS), root)                                             # turns about its own Y
fan.lathe([(-.10, .092), (.05, .088), (.10, .062), (.125, .030), (.132, .0)], BRASS, 22)
for k in range(13):
    a = k * math.tau / 13 + .05 * rng.random(); out, tv = V((math.cos(a), 0, math.sin(a))), V((-math.sin(a), 0, math.cos(a)))
    P = [[out * r + tv * (.036 * u + .02 * (r - .09) / .2) + V((0, -.032 * u, 0)) for u in (-1, 0, 1)] for r in (.082, .18, .282)]
    for f, dy in ((False, -.0025), (True, .0025)): fan.grid([[p + V((0, dy, 0)) for p in row] for row in P], lambda i, j: (i * .2, j * .2), STEEL, flip=f)
fan_o = fan.make()
glow = Part("Skim_Glow", (0, 0, AXIS), root)
line = [(MOUTH + .055, .216), (-2.34, .222), (-2.25, .238), (-2.13, .244), (-2.03, .240), (-1.96, .226), (-1.925, .200), (-1.92, .168), (-1.95, .136), (-2.03, .110), (-2.13, .072), (-2.21, .032), (-2.24, .0)]
way = np.cumsum([0.] + [math.dist(a, b) for a, b in zip(line, line[1:])]); way = .01 + .98 * way / way[-1]
glow.grid([[V((math.cos(a) * r, y, math.sin(a) * r)) for a in np.linspace(0, math.tau, 44, endpoint=False)] for y, r in line], lambda i, j: (way[i], j / 44), "Petrel_Glow", closed=True, flip=True)
glow_o = glow.make(); hull_o = hull.make(); glass_o = glass.make()

# --- the handlebar: turns about the z of its own zero, the post ------------------------------------
POST = V((0, .62, .70)); bar = Part("Skim_Bar", POST, root)
# The rider sits high, with the knees outside (note 169): so far up and back the grips come to the hands, and the stem leans with them.
UP, BACK = .09, .05
def lift(q):
    k = min(1, max(0, (q[2] - .80) / .26)); k = k * k * (3 - 2 * k); return V((q[0], q[1] - BACK * k, q[2] + UP * k))
at = lambda x, y, z_: lift((x, y, z_)) - POST
bar.tube([at(0, .62, .80), at(0, .60, .93), at(0, .555, 1.06)], [.026, .023, .024], STEEL, 12); bar.ring(at(0, .605, .90), (0, -.2, 1), .025, .006, BRASS, 18)
bar.slab(at(0, .548, 1.088), (.120, .062, .040), IRON, .012, Matrix.Rotation(-.32, 3, "X"))
for x in (-.040, .040): bar.tube([at(x, .545, 1.105), at(x, .541, 1.121)], .010, BRASS, 8)
for s in (1, -1):
    P = through([(0, .548, 1.096), (s * .11, .548, 1.098), (s * .19, .515, 1.118), (s * .27, .455, 1.124), (s * .34, .420, 1.120), (s * .425, .382, 1.114)], 22); P = [lift(q) - POST for q in P]
    bar.tube(P, .0125, BRASS, 10); G = P[11:]; bar.tube(G, [.0185 + .0014 * math.cos(k * 2.6) for k in range(len(G))], LEATHER, 12, scale=.25); bar.ring(G[0], G[1] - G[0], .0185, .005, BRASS, 16)
    e = G[-1]; w = (G[-1] - G[-2]).normalized(); bar.tube([e, e + w * .010, e + w * .016], [.021, .021, .010], BRASS, 12)
    bar.tube([P[9] + V((0, .010, -.004)), P[11] + V((s * .012, .042, -.010)), P[15] + V((0, .058, -.014)), P[19] + V((0, .050, -.012))], [.0065, .006, .0055, .007], STEEL, 7); bar.slab(P[9], (.030, .030, .032), IRON, .007)
    bar.tube([P[9] + V((0, .012, 0)), P[8] + V((-s * .03, .055, -.05)), at(s * .05, .60, .96), at(s * .02, .625, .815)], .0045, RUBBER, 6)
bar.lathe([(0, .0), (.002, .026), (.012, .025), (.022, .016), (.026, .0)], BRASS, 20, "z", at=at(-.155, .520, 1.128)); bar.tube([at(-.155, .52, 1.10), at(-.155, .52, 1.130)], .007, STEEL, 6)      # a bell
bar.chip = "red"; bar.tube([at(.150, .505, 1.126), at(.150, .495, 1.142)], .0095, BITS_, 10); bar.chip = None
bar_o = bar.make()

# --- places the game looks for: -Z there is +Y here ---------------------------------------------------
for name, p, turn in (("Skim_Lamp", (0, 2.455, .548), 0), ("Skim_Jet", (0, MOUTH, AXIS), math.pi), ("Skim_Seat", (0, -.42, .945), 0), ("Skim_Seat_2", (0, -.88, .998), 0), ("Skim_Step", (-.52, -.02, .392), 0), ("Skim_Eye", (0, -.25, 1.62), 0),
                      ("Skim_Spring_1", (0, 1.9, 0), 0), ("Skim_Spring_2", (0, -1.6, 0), 0), ("Skim_Spring_3", (1.1, -.15, 0), 0), ("Skim_Spring_4", (-1.1, -.15, 0), 0)): mark(name, p, root, turn)
for tag, s in (("R", 1), ("L", -1)): mark(f"Skim_Grip_{tag}", lift((s * .34, .42, 1.12)), bar_o)

# --- how much sky each corner sees; plainer from afar; her shadow -----------------------------------------
bpy.context.view_layer.update()
seen, moves = [hull_o, skids_o, glass_o], [bar_o, fan_o]
tree = shade._tree(seen)
for o in [*seen, *moves, glow_o]:
    me, m = o.data, o.matrix_world; turn = m.to_3x3(); a = np.ones(len(me.vertices) * 4, np.float32); layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    if o not in (glass_o, glow_o): a[3::4] = [max(.06, shade._open(tree, m @ v.co, (turn @ v.normal).normalized())) for v in me.vertices]
    layer.data.foreach_set("color", a); me.color_attributes.active_color = layer; me.color_attributes.render_color_index = 0
shade_o = copy(hull_o, "Skim_Shade", root); names = [m.name for m in shade_o.data.materials]
only(shade_o, [p.index for p in shade_o.data.polygons if names[p.material_index] in (CREAM, INK, LEATHER)]); shade_o.data.materials.clear(); shade_o.data.materials.append(mats[INK]); fewer(shade_o, .14)
for v, n in [(v, v.normal.copy()) for v in shade_o.data.vertices]: v.co -= n * .012
total = 0
for o, ratio in ((hull_o, .16), (skids_o, .25), (bar_o, .20), (glass_o, .3), (fan_o, .3)):
    plain = copy(o, "Skim_Plain_" + o.name.removeprefix("Skim_"), o); fewer(plain, ratio); total += count(o); print(f"  {o.name}: {count(o)} near, {count(plain)} afar")
print(f"  shade {count(shade_o)}, near in all {total + count(glow_o)}")
used = {m for o in bpy.data.objects if o.type == "MESH" for m in o.data.materials}
OUT.parent.mkdir(parents=True, exist_ok=True); bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=str(OUT), export_format="GLB", use_selection=True, export_yup=True, export_apply=True, export_texcoords=True, export_normals=True, export_materials="EXPORT",
                          export_vertex_color="ACTIVE", export_image_format="AUTO", export_image_quality=86)
slim(OUT)
print("facing inward:", *(f"{n} line {k}" for n, k in dict.fromkeys(INWARD))); print(f"exported skimmer: {OUT.stat().st_size / 1e6:.1f} MB")
