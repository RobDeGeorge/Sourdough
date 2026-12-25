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


def woods_mesh(name, spots):
    """Far trees: a leaning trunk and a ragged crown each, seen through haze."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    ball = np.array([v.co for v in bm.verts])
    faces = np.array([[v.index for v in f.verts] for f in bm.faces])
    bm.free()
    P, F, C, total = [], [], [], 0
    dark, light = np.array((0.026, 0.050, 0.036)), np.array((0.125, 0.155, 0.064))
    rng = np.random.default_rng(3)
    for x, y, z, tall, luck in spots:
        lean = 0.10 + 0.16 * luck
        for i in range(5):
            at = np.array([x + tall * (lean + rng.uniform(-0.24, 0.28) * (1.1 - 0.16 * i)), y + tall * rng.uniform(-0.25, 0.25) * (1.1 - 0.16 * i), z + tall * (0.62 + 0.085 * i)])
            r = tall * rng.uniform(0.13, 0.22) * (1.1 - 0.08 * i)
            P.append(at + ball * (r, r, r * 0.62) * rng.uniform(0.45, 1.45, (12, 1)))
            C.append(dark + (light - dark) * np.clip(0.25 + ball[:, 2:] * 0.40 + 0.09 * i + (luck - 0.5) * 0.2, 0, 1))
            F.append(faces + total)
            total += 12
        w = tall * 0.028
        base, top = np.array([x, y, z - 0.5]), np.array([x + tall * lean, y, z + tall * 0.72])
        ring = np.array([(np.cos(a), np.sin(a), 0) for a in (0, 2.1, 4.2)])
        P += [base + ring * w * 1.4, top + ring * w * 0.6]
        C.append(np.tile((0.12, 0.085, 0.07), (6, 1)))
        F.append(np.array([(k, (k + 1) % 3, (k + 1) % 3 + 3) for k in range(3)] + [(k, (k + 1) % 3 + 3, k + 3) for k in range(3)]) + total)
        total += 6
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
        place("Woods_Far", woods_mesh("Woods_Far", far.woods), col, solid="none", material="Leaf_Far")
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
