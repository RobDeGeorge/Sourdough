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


def woods_mesh(name, spots, seed=3):
    """Far trees, after the ones close by: every one with its own bends, forks and
    broken shelves. Needles are drawn by painted.wesl, as on `pine` in lib/scenery.py."""
    P, F, C, U, N, total = [], [], [], [], [], 0
    dark, light = np.array((0.022, 0.044, 0.026)), np.array((0.105, 0.140, 0.046))
    bark = np.array((0.105, 0.070, 0.052))
    rng = np.random.default_rng(seed)

    def limb(line, wide, sides):
        """A crooked stick through the points of `line`, thinner towards its end."""
        nonlocal total
        t = np.linspace(0, 2 * np.pi, sides, endpoint=False)
        ring = np.stack([np.cos(t), np.sin(t), 0 * t], -1)
        for k, (at, w) in enumerate(zip(line, wide)):
            P.append(at + ring * w)
            N.append(ring + (0, 0, 0.1))
            C.append(np.tile(bark * rng.uniform(0.8, 1.2), (sides, 1)))
            U.append(np.zeros((sides, 2)))
            if k:
                a = np.arange(sides) + total - sides
                b = np.roll(a, -1)
                F.append(np.concatenate([np.stack([a, b, b + sides], -1), np.stack([a, b + sides, a + sides], -1)]))
            total += sides

    def shoots(at, r, n, sun, tint):
        """A cloud of needles round `at`: n twigs."""
        nonlocal total
        u, h = rng.uniform(0, 2 * np.pi, n), rng.uniform(-0.4, 1.0, n)
        flat = np.sqrt(1 - h * h)
        d = np.stack([flat * np.cos(u), flat * np.sin(u), h], -1)
        deep = np.arange(n)[:, None] % 3 == 0  # the old dark ones inside
        root = at + d * (r, r, r * 0.45) * np.where(deep, rng.uniform(0.0, 0.3, (n, 1)), rng.uniform(0.25, 0.80, (n, 1)))
        way = d * (0.95, 0.95, 0.5) + (0.15, 0.0, 0.45) + rng.normal(0, 0.22, (n, 3))
        way *= (r * rng.uniform(0.60, 0.95, n) / np.linalg.norm(way, axis=1))[:, None]
        side = np.cross(way, rng.normal(size=(n, 3)))
        side *= (np.linalg.norm(way, axis=1) * 0.5 / np.maximum(np.linalg.norm(side, axis=1), 1e-6))[:, None]
        P.append(np.stack([root - side, root + side, root + side + way, root - side + way], 1).reshape(-1, 3))
        tone = (dark + (light - dark) * np.where(deep, 0, np.clip(sun + h[:, None] * 0.35 + rng.uniform(-0.14, 0.18, (n, 1)), 0, 1))) * tint
        # No shadow reaches this far, so what the crown above takes away is painted in.
        tone = tone * (0.56 + 0.26 * np.clip(h[:, None], 0, 1))
        C.append(np.repeat(tone, 4, 0))
        out = d + (0, 0, 0.55)
        N.append(np.repeat(out / np.linalg.norm(out, axis=1, keepdims=True), 4, 0))
        own = 20.0 + 4.0 * rng.integers(0, 12, n)
        U.append(np.stack([np.stack([own - 1, own + 1, own + 1, own - 1], 1), np.tile((1.0, 1.0, 0.0, 0.0), (n, 1))], -1).reshape(-1, 2))
        k = np.arange(n)[:, None] * 4 + total
        F.append(np.concatenate([k + (0, 1, 2), k + (0, 2, 3)]))
        total += 4 * n

    for x, y, z, tall, luck in spots:
        # Fewer strokes the further off they stand.
        far = np.hypot(x, y)
        near = far < 100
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
        shelves = int(rng.integers(11, 16)) if near else int(rng.integers(8, 11))
        tint = 1 + np.array((0.16, 0.03, -0.25)) * rng.uniform(-1, 1)
        turn = luck * 6
        for i in range(shelves):
            up = i / (shelves - 1)
            turn += 2.4 + rng.uniform(-0.7, 0.7)
            reach = tall * (0.36 - 0.28 * up ** 1.5) * rng.uniform(0.45, 1.25) * (1.15 - 0.4 * habit)
            stem = on(first + (1 - first) * up)
            at = stem + np.array([np.cos(turn) * reach + 0.06 * tall, np.sin(turn) * reach, tall * rng.uniform(-0.03, 0.09)])
            if near and i < shelves - 1:
                elbow = stem * 0.45 + at * 0.55 + rng.normal(0, 0.03 * tall, 3) - (0, 0, 0.03 * tall)
                limb([stem - (0, 0, 0.04 * tall), elbow, at], (w * 0.45, w * 0.32, w * 0.15), 3)
            shoots(at, tall * rng.uniform(0.09, 0.18) * (1.08 - 0.25 * up), 17 if near else 7, 0.02 + 0.34 * up, tint)
    me = bpy.data.meshes.new(name)
    faces = np.concatenate(F)
    me.from_pydata(np.concatenate(P).tolist(), [], faces.tolist())
    me.shade_smooth()
    c = np.concatenate(C)
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.hstack([c, np.zeros((len(c), 1))]).astype(np.float32).ravel())
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    corner = np.empty(len(me.loops), int)
    me.loops.foreach_get("vertex_index", corner)
    me.uv_layers.new(name="UVMap").data.foreach_set("uv", np.concatenate(U)[corner].astype(np.float32).ravel())
    n = np.concatenate(N)
    me.normals_split_custom_set_from_vertices((n / np.linalg.norm(n, axis=1, keepdims=True)).tolist())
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

    if far.woods is not None and len(far.woods):
        for o in [o for o in bpy.data.objects if o.name.startswith("Woods_")]:
            bpy.data.objects.remove(o)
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
