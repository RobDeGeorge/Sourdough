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
    """Far trees: a leaning trunk and a ragged crown each, seen through haze."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    ball = np.array([v.co for v in bm.verts])
    faces = np.array([[v.index for v in f.verts] for f in bm.faces])
    bm.free()
    P, F, C, total = [], [], [], 0
    dark, light = np.array((0.026, 0.050, 0.036)), np.array((0.135, 0.165, 0.066))
    bark = np.array((0.105, 0.070, 0.052))
    rng = np.random.default_rng(seed)

    def limb(a, b, wide, narrow, sides=3):
        """A tapering stick from a to b."""
        nonlocal total
        ring = np.array([(np.cos(t), np.sin(t), 0) for t in np.linspace(0, 2 * np.pi, sides, endpoint=False)])
        P.extend([a + ring * wide, b + ring * narrow])
        C.append(np.tile(bark, (2 * sides, 1)))
        F.append(np.array([t for k in range(sides) for t in ((k, (k + 1) % sides, (k + 1) % sides + sides), (k, (k + 1) % sides + sides, k + sides))]) + total)
        total += 2 * sides

    for x, y, z, tall, luck in spots:
        # The same shore pines as close by: a crooked trunk under broken shelves
        # of needles. Fewer strokes the further off they stand.
        near = np.hypot(x, y) < 100
        lean = np.array([0.08 + 0.20 * luck, rng.uniform(-0.08, 0.08), 0.0]) * tall
        root = np.array([x, y, z - 0.5])
        knee = np.array([x, y, z + tall * 0.42]) + lean * 0.35 + rng.uniform(-0.05, 0.05, 3) * tall
        top = np.array([x, y, z + tall * 0.88]) + lean
        w = tall * 0.030
        limb(root, knee, w * 1.4, w, 5 if near else 3)
        limb(knee, top, w, w * 0.4, 5 if near else 3)
        shelves = 9 if near else 6
        for i in range(shelves):
            up = i / (shelves - 1)
            t = i * 2.4 + luck * 6
            reach = tall * (0.34 - 0.24 * up) * rng.uniform(0.7, 1.2)
            stem = knee + (top - knee) * (0.25 + 0.75 * up)
            at = stem + np.array([np.cos(t) * reach + 0.05 * tall, np.sin(t) * reach, tall * rng.uniform(0.0, 0.07)])
            if near and i < shelves - 1:
                limb(stem - (0, 0, 0.05 * tall), at, w * 0.45, w * 0.2)
            r = tall * rng.uniform(0.11, 0.17) * (1.05 - 0.25 * up)
            sun = 0.12 + 0.42 * up + (luck - 0.5) * 0.15
            P.append(at + ball * (r, r, r * 0.42) * rng.uniform(0.55, 1.05, (12, 1)))
            C.append(dark + (light - dark) * np.clip(sun + ball[:, 2:] * 0.25, 0, 0.8) * 0.75)
            F.append(faces + total)
            total += 12
            # Ragged edges: shoots of needles standing out of each shelf.
            n = 22 if near else 8
            u, h = rng.uniform(0, 2 * np.pi, n), rng.uniform(-0.35, 1.0, n)
            flat = np.sqrt(1 - h * h)
            d = np.stack([flat * np.cos(u), flat * np.sin(u), h], -1)
            foot = at + d * (r, r, r * 0.42) * rng.uniform(0.6, 0.95, (n, 1))
            way = d * (1.0, 1.0, 0.45) + (0.12, 0.0, 0.42) + rng.uniform(-0.25, 0.25, (n, 3))
            way *= r * rng.uniform(0.45, 0.85, (n, 1)) * (1.0 if near else 1.25)
            side = np.cross(way, rng.normal(size=(n, 3)))
            side *= r * (0.16 if near else 0.28) / np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-6)
            P.append(np.stack([foot - side, foot + side, foot + way], 1).reshape(-1, 3))
            tone = dark + (light - dark) * np.clip(sun + h[:, None] * 0.35 + rng.uniform(-0.12, 0.16, (n, 1)), 0, 1)
            C.append((tone[:, None, :] * np.array([0.65, 0.65, 1.25])[None, :, None]).reshape(-1, 3))
            F.append(np.arange(3 * n).reshape(-1, 3) + total)
            total += 3 * n
    me = bpy.data.meshes.new(name)
    me.from_pydata(np.concatenate(P).tolist(), [], np.concatenate(F).tolist())
    me.shade_smooth()
    c = np.concatenate(C)
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.hstack([c, np.zeros((len(c), 1))]).astype(np.float32).ravel())
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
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
