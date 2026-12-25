"""Turn photo textures into brushwork, in place, in the open .blend.

    blender --background blender/areas/<id>.blend --python blender/paint_textures.py

Each patch takes the colour of its calmest neighbour (a Kuwahara filter), which
wipes out grain and keeps edges, the way paint does. Images it has done are
marked, so running it again is harmless.
"""

import bpy
import numpy as np

SIZE = 512
SKIP = ("Mara", "Lantern")


def shrink(a, size):
    while a.shape[0] >= size * 2 and a.shape[1] >= size * 2:
        a = (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]) / 4
    return a


def box(a, r):
    """Mean over an (r+1)-square starting at each point, wrapping round."""
    out = np.zeros_like(a)
    for dy in range(r + 1):
        for dx in range(r + 1):
            out += np.roll(a, (-dy, -dx), (0, 1))
    return out / (r + 1) ** 2


def paint(rgb, r):
    grey = rgb.mean(-1, keepdims=True)
    mean, m1, m2 = box(rgb, r), box(grey, r), box(grey * grey, r)
    var = m2 - m1 * m1
    best, least = None, None
    for sy in (0, r):
        for sx in (0, r):
            m, v = np.roll(mean, (sy, sx), (0, 1)), np.roll(var, (sy, sx), (0, 1))
            if best is None:
                best, least = m, v
            else:
                best, least = np.where(v < least, m, best), np.minimum(v, least)
    return best


def source(socket, kind="TEX_IMAGE"):
    seen, todo = set(), [l.from_node for l in socket.links]
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        if n.type == kind:
            return n
        todo += [l.from_node for i in n.inputs for l in i.links]


def main():
    done = 0
    for m in bpy.data.materials:
        if not m.node_tree or m.name.startswith(SKIP) or any(s in m.name for s in SKIP):
            continue
        b = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if not b:
            continue
        bump = source(b.inputs["Normal"], "NORMAL_MAP")
        if bump:
            bump.inputs["Strength"].default_value = 0.35
        for socket, is_color in ((b.inputs["Base Color"], True), (b.inputs["Normal"], False), (b.inputs["Roughness"], False)):
            node = source(socket)
            if not node or not node.image or node.image.get("painted"):
                continue
            img = node.image
            w, h = img.size
            a = np.empty(w * h * 4, np.float32)
            img.pixels.foreach_get(a)
            a = shrink(a.reshape(h, w, 4), SIZE)
            if is_color:
                rgb = paint(paint(a[..., :3], 5), 3)
                calm = rgb.mean((0, 1), keepdims=True)
                a = np.concatenate([calm + (rgb - calm) * 0.85, a[..., 3:]], -1)
            else:
                a[..., :3] = paint(a[..., :3], 4)
            h, w = a.shape[:2]
            new = bpy.data.images.new(img.name + "_painted", w, h, alpha=False)
            new.colorspace_settings.name = img.colorspace_settings.name
            new.pixels.foreach_set(a.astype(np.float32).ravel())
            new.file_format = "JPEG"
            new.pack()
            new["painted"] = True
            img.user_remap(new)
            done += 1
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_mainfile(compress=True)
    print(f"created {done} painted textures")


main()
