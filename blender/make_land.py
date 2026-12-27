"""Rebuild an area's ground from its recipe. Everything else in the file stays.

    blender --background blender/areas/<id>.blend --python blender/make_land.py

Objects with a `sit` property are put back on the ground, `sit` metres above it.
"""

import importlib.util
import os
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import scenery
from land import Land, noise, smooth

FAR = 330  # how far the distant land reaches
FAR_STEP = 7.5


def mesh(name, land, keep=None, rough=True):
    n, m = land.x.shape
    P = np.stack([land.x, land.y, land.z], -1)
    w = land.materials()
    if rough:
        # Push steep ground outwards in blocky strata, so cliffs have ledges and
        # overhanging lips that a height map alone cannot give.
        gy, gx = np.gradient(land.z, land.y[:, 0], land.x[0])
        size = np.maximum(np.hypot(gx, gy), 1e-6)
        band = land.z / 1.3 + noise(land.x / 9, land.y / 9, 3) * 0.8
        block = noise(land.x / 2.6 + np.floor(band) * 5.3, land.y / 2.6, 8)
        push = w[..., 2] * (0.48 * block + 0.32 * (smooth(0.0, 0.25, band % 1) - 0.5))
        inner = np.zeros_like(push)
        inner[2:-2, 2:-2] = 1
        P[..., 0] -= gx / size * push * inner
        P[..., 1] -= gy / size * push * inner

    idx = np.arange(n * m).reshape(n, m)
    q = np.stack([idx[:-1, :-1], idx[:-1, 1:], idx[1:, 1:], idx[1:, :-1]], -1)
    if keep is not None:
        k = keep[:-1, :-1] | keep[:-1, 1:] | keep[1:, 1:] | keep[1:, :-1]
        q = q[k]
    q = q.reshape(-1, 4)
    # Split each square along its flatter diagonal: ridges stay crisp.
    z = P[..., 2].ravel()
    flip = np.abs(z[q[:, 0]] - z[q[:, 2]]) > np.abs(z[q[:, 1]] - z[q[:, 3]])
    tris = np.where(flip[:, None], q[:, [0, 1, 3, 1, 2, 3]], q[:, [0, 1, 2, 0, 2, 3]]).reshape(-1, 3)
    used, tris = np.unique(tris, return_inverse=True)
    tris = tris.reshape(-1, 3)

    me = bpy.data.meshes.new(name)
    me.vertices.add(len(used))
    me.vertices.foreach_set("co", P.reshape(-1, 3)[used].astype(np.float32).ravel())
    me.loops.add(tris.size)
    me.loops.foreach_set("vertex_index", tris.ravel().astype(np.int32))
    me.polygons.add(len(tris))
    me.polygons.foreach_set("loop_start", np.arange(0, tris.size, 3, dtype=np.int32))
    me.update(calc_edges=True)
    me.validate()
    me.shade_smooth()
    # The game reads: red sand, green grass, blue rock, alpha openness; path is what is left.
    color = np.concatenate([w[..., :3], land.openness()[..., None]], -1).reshape(-1, 4)[used]
    layer = me.color_attributes.new("Ground", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", color.astype(np.float32).ravel())
    me.color_attributes.active_color_index = 0
    me.color_attributes.render_color_index = 0
    return me


def sea_mesh(name, land, keep=None):
    """The water's surface, knowing how deep it is and how far the shore is."""
    n, m = land.x.shape
    depth = land.water - land.z
    gy, gx = np.gradient(land.z, land.y[:, 0], land.x[0])
    shore = np.clip(depth / np.maximum(np.hypot(gx, gy), 0.06), -20, 40)
    idx = np.arange(n * m).reshape(n, m)
    q = np.stack([idx[:-1, :-1], idx[:-1, 1:], idx[1:, 1:], idx[1:, :-1]], -1)
    corners = [np.s_[:-1, :-1], np.s_[:-1, 1:], np.s_[1:, 1:], np.s_[1:, :-1]]
    wet = np.max([depth[c] for c in corners], 0) > -1.4
    if keep is not None:
        wet &= np.any([keep[c] for c in corners], 0)
    used, faces = np.unique(q[wet].reshape(-1, 4), return_inverse=True)
    P = np.stack([land.x, land.y, np.full_like(land.x, land.water)], -1).reshape(-1, 3)[used]
    me = bpy.data.meshes.new(name)
    me.from_pydata(P.tolist(), [], faces.reshape(-1, 4).tolist())
    me.shade_smooth()
    # Red: depth over 9 m, with the water's edge at 1/9 so the land side is known too. Green: metres to the shore over 40, offset so land is below 0.25.
    color = np.stack([np.clip((depth + 1) / 9, 0, 1), np.clip(shore / 40 + 0.25, 0, 1), depth * 0, depth * 0 + 1], -1).reshape(-1, 4)[used]
    layer = me.color_attributes.new("Sea", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", color.astype(np.float32).ravel())
    me.color_attributes.active_color_index = 0
    me.color_attributes.render_color_index = 0
    return me


def woods_shape(spots, seed=3):
    """Far trees, after the ones close by: every one with its own bends, forks and broken shelves.
    A crown is a few ragged pads that lie over each other, not many small tufts: those fell apart
    into flecks from further off, and cost eight times as much. Points, corners, colours, normals;
    `scripts/look/woods.py` draws some without Blender."""
    P, F, C, N, total = [], [], [], [], 0
    dark, light = np.array((0.020, 0.040, 0.022)), np.array((0.112, 0.142, 0.036))
    bark = np.array((0.105, 0.070, 0.052))
    rng = np.random.default_rng(seed)

    def add(points, colours, normals, faces):
        nonlocal total
        P.append(points)
        C.append(colours)
        N.append(normals)
        F.append(np.asarray(faces) + total)
        total += len(points)

    def limb(line, wide, sides):
        """A crooked stick through the points of `line`, thinner towards its end."""
        t = np.linspace(0, 2 * np.pi, sides, endpoint=False)
        ring = np.stack([np.cos(t), np.sin(t), 0 * t], -1)
        points, tones, faces = [], [], []
        for k, (at, w) in enumerate(zip(line, wide)):
            points.append(at + ring * w)
            tones.append(np.tile(bark * rng.uniform(0.8, 1.2), (sides, 1)))
            if k:
                a = np.arange(sides) + (k - 1) * sides
                b = np.roll(a, -1)
                faces += [np.stack([a, b, b + sides], -1), np.stack([a, b + sides, a + sides], -1)]
        add(np.concatenate(points), np.concatenate(tones), np.tile(ring + (0, 0, 0.1), (len(line), 1)), np.concatenate(faces))

    def pad(at, r, sun, tint, n, tufts):
        """A shelf of needles: a low dome with a torn rim that droops, and tufts standing up from it."""
        turn, squeeze = rng.uniform(0, 2 * np.pi), rng.uniform(0.68, 1.0)
        lean = rng.normal(0, 0.13, 2)
        def put(angle, out, up):
            x, y = np.cos(angle) * out, np.sin(angle) * out * squeeze
            x, y = x * np.cos(turn) - y * np.sin(turn), x * np.sin(turn) + y * np.cos(turn)
            return np.stack([x, y, up + x * lean[0] + y * lean[1]], -1) * r
        inner = (np.arange(n) + rng.uniform(-0.3, 0.3, n)) * 2 * np.pi / n
        outer = (np.arange(2 * n) + rng.uniform(-0.38, 0.38, 2 * n)) * np.pi / n
        tip = np.arange(2 * n) % 2 == 0
        reach = np.where(tip, rng.uniform(0.92, 1.34, 2 * n), rng.uniform(0.58, 0.84, 2 * n))
        points = [put(np.zeros(1), np.zeros(1), np.array([rng.uniform(0.34, 0.50)])),
                  put(inner, rng.uniform(0.42, 0.62, n), rng.uniform(0.20, 0.40, n)),
                  put(outer, reach, np.where(tip, rng.uniform(-0.14, 0.12, 2 * n), rng.uniform(-0.16, 0.0, 2 * n)))]
        lit = [np.array([0.85]), rng.uniform(0.35, 1.0, n), np.where(tip, rng.uniform(0.25, 0.75, 2 * n), rng.uniform(-0.25, 0.1, 2 * n))]
        faces = []
        for k in range(n):
            a, b, o = 1 + k, 1 + (k + 1) % n, 1 + n + 2 * k
            faces += [(0, a, b), (a, o, o + 1), (a, o + 1, b), (b, o + 1, 1 + n + (2 * k + 2) % (2 * n))]
        first = 1 + 3 * n
        for k in range(tufts):
            # Spread over the pad, or they stand in a heap; short, leaning out, near the rim as well.
            way, foot = 2.4 * k + rng.uniform(-0.5, 0.5), 0.92 * ((k + 0.5) / tufts) ** 0.5
            wide, base = 0.11 / max(foot, 0.2), 0.36 - 0.38 * foot
            points.append(put(np.array([way - wide, way + wide, way + rng.uniform(-0.2, 0.2)]), np.array([foot, foot, foot + rng.uniform(0.10, 0.34)]), np.array([base, base, base + rng.uniform(0.20, 0.40)])))
            lit.append(np.array([0.0, 0.0, rng.uniform(0.7, 1.2)]))
            faces.append((first + 3 * k, first + 3 * k + 1, first + 3 * k + 2))
        points, lit = np.concatenate(points), np.concatenate(lit)
        tone = (dark + (light - dark) * np.clip(sun + 0.55 * lit, 0, 1)[:, None]) * tint
        # No shadow reaches this far, so what the crown above takes away is painted in.
        tone = tone * (0.68 + 0.32 * np.clip(lit, 0, 1))[:, None]
        normals = points / r * (0.8, 0.8, 0.6) + (0, 0, 0.75)
        add(points + at, tone, normals, faces)

    for x, y, z, tall, luck in spots:
        # Fewer pads the further off they stand.
        near = np.hypot(x, y) < 100
        first_rows = max(abs(x), abs(y)) < 80  # one can walk to within some ten metres of these
        tall = tall * rng.uniform(0.62, 1.22)
        habit = rng.uniform()  # low: spreading and bare below; high: bushy from the ground up
        bend = np.array([rng.uniform(0.02, 0.34), rng.uniform(-0.16, 0.16)]) * tall
        kink = tall * (0.045 if near else 0.03)
        joints = 6 if near else 4
        t = np.linspace(0, 1, joints)
        line = np.stack([x + bend[0] * t ** 1.4, y + bend[1] * t ** 1.4, z - 0.5 + (tall * 0.9 + 0.5) * t], -1)
        line[1:, :2] += np.cumsum(rng.normal(0, kink, (joints - 1, 2)), 0) * 0.7
        w = tall * rng.uniform(0.018, 0.032)
        limb(line, w * (1.35 - 1.05 * t), 5 if near else 3)
        on = lambda k: np.array([np.interp(k, t, line[:, i]) for i in range(3)])
        first = 0.48 - 0.30 * habit + rng.uniform(-0.05, 0.05)
        shelves = int(rng.integers(9, 13)) if near else int(rng.integers(7, 10))
        tint = 1 + np.array((0.16, 0.03, -0.25)) * rng.uniform(-1, 1)
        turn = luck * 6
        for i in range(shelves):
            up = i / (shelves - 1)
            turn += 2.4 + rng.uniform(-0.7, 0.7)
            reach = tall * (0.30 - 0.24 * up ** 1.5) * rng.uniform(0.45, 1.25) * (1.15 - 0.4 * habit)
            stem = on(first + (1 - first) * up)
            at = stem + np.array([np.cos(turn) * reach + 0.06 * tall * (1 - up), np.sin(turn) * reach, tall * rng.uniform(-0.03, 0.07)])
            if near and i < shelves - 1:
                elbow = stem * 0.45 + at * 0.55 + rng.normal(0, 0.03 * tall, 3) - (0, 0, 0.03 * tall)
                limb([stem - (0, 0, 0.04 * tall), elbow, at], (w * 0.45, w * 0.32, w * 0.15), 3)
            r, sun = tall * rng.uniform(0.13, 0.21) * (1.10 - 0.35 * up), 0.02 + 0.34 * up
            pad(at, r, sun, tint, (9 if first_rows else 7) if near else 5, (20 if first_rows else 7) if near else 0)
            # Smaller ones beside and over it, so no shelf ends in one clean line.
            for _ in range(2 if near else 1):
                way = rng.uniform(0, 2 * np.pi)
                off = np.array([np.cos(way) * 0.75, np.sin(way) * 0.75, rng.uniform(-0.30, 0.35)]) * r
                pad(at + off, r * rng.uniform(0.50, 0.75), sun, tint, 6 if near else 4, (9 if first_rows else 3) if near else 0)
    n = np.concatenate(N)
    return np.concatenate(P), np.concatenate(F), np.concatenate(C), n / np.linalg.norm(n, axis=1, keepdims=True)


def woods_mesh(name, spots, seed=3):
    points, faces, colours, normals = woods_shape(spots, seed)
    me = bpy.data.meshes.new(name)
    me.from_pydata(points.tolist(), [], faces.tolist())
    me.shade_smooth()
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.hstack([colours, np.zeros((len(colours), 1))]).astype(np.float32).ravel())
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    me.normals_split_custom_set_from_vertices(normals.tolist())
    return me


def place(name, me, col, **tags):
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old)
    o = bpy.data.objects.new(name, me)
    o.data.name = name
    kind = tags.pop("material", "Land")
    m = bpy.data.materials.get(kind) or bpy.data.materials.new(kind)
    me.materials.append(m)
    for k, v in tags.items():
        o[k] = v
    col.objects.link(o)
    return o


def main():
    area = Path(bpy.data.filepath).stem
    spec = importlib.util.spec_from_file_location("recipe", HERE / "land" / f"{area}.py")
    recipe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(recipe)

    world = bpy.data.collections["World"]
    col = bpy.data.collections.get("Land")
    if col is None:
        col = bpy.data.collections.new("Land")
        world.children.link(col)

    half = recipe.SIZE / 2
    a = np.arange(-half, half + 1e-6, recipe.STEP)
    near = Land(*np.meshgrid(a, a), seed=recipe.SEED)
    recipe.build(near)
    ground = place("Ground", mesh("Ground", near), col, ground=True)

    b = np.arange(-FAR, FAR + 1e-6, FAR_STEP)
    far = Land(*np.meshgrid(b, b), seed=recipe.SEED, near=False)
    recipe.build(far)
    reach = np.maximum(np.abs(far.x), np.abs(far.y))
    # Tuck the coarse land under the edge of the fine land.
    far.z -= 1.2 * (1 - smooth(half, half + 14, reach))
    place("Ground_Far", mesh("Ground_Far", far, keep=reach > half - 2, rough=False), col, solid="none")

    edge = ()
    if far.woods is not None and len(far.woods):
        for o in [o for o in bpy.data.objects if o.name.startswith("Woods_")]:
            bpy.data.objects.remove(o)
        # Within forty metres of where one can stand they are pines like the near ones, and simple ones only behind them.
        stand = (near.z > 0.8) & (near.slope() < 0.8)
        walk = np.stack([near.x[stand], near.y[stand]], -1)[::7]
        close = np.array([np.hypot(*(walk - w[:2]).T).min() < 40 for w in far.woods])
        edge, far.woods = far.woods[close], far.woods[~close]
        # On the ground as it is drawn: tucked under the edge of the fine land.
        edge[:, 2] -= 1.2 * (1 - smooth(half, half + 14, np.maximum(np.abs(edge[:, 0]), np.abs(edge[:, 1]))))
        # In slices, so that only what you face is drawn.
        slices = 10
        which = ((np.arctan2(far.woods[:, 1], far.woods[:, 0]) / (2 * np.pi) + 0.5) * slices).astype(int) % slices
        for i in range(slices):
            if (which == i).any():
                place(f"Woods_Far_{i}", woods_mesh(f"Woods_Far_{i}", far.woods[which == i], 3 + i), col, solid="none", material="Leaf_Far")
    if near.water is not None:
        place("Sea", sea_mesh("Sea", near), col, solid="none", material="Sea")
        place("Sea_Far", sea_mesh("Sea_Far", far, keep=reach > half - 2), col, solid="none", material="Sea")
    count = scenery.plant(near.things)
    if len(edge):
        print(f"edge of the woods: {len(edge)} pines of {scenery.edge_of_the_woods(edge, col)} shapes; {len(far.woods)} simple ones behind them")

    bpy.context.view_layer.update()
    for o in bpy.context.scene.objects:
        if "sit" in o:
            at = o.matrix_world.translation
            hit, spot, *_ = ground.ray_cast((at.x, at.y, 200), (0, 0, -1))
            if hit:
                o.location.z += spot.z + float(o["sit"]) - at.z
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_mainfile(compress=True)
    print(f"created ground for {area}: {len(ground.data.polygons)} triangles, "
          f"{count} things on it, height {near.z.min():.1f} to {near.z.max():.1f} m")


try:
    main()
except Exception:
    traceback.print_exc()
    print("PROBLEM: the ground was not rebuilt")
    sys.stdout.flush()
    os._exit(1)
