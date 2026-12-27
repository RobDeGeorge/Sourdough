"""Clay. Shapes are fields of distance that can be melted together, cut, and
wrinkled, then turned into one clean mesh. For anything soft or grown: people,
roots, carved stone, cloth.

    s = Clay(lo=(-1, -1, 0), hi=(1, 1, 2), step=0.01)
    body = s.ball((0, 0, 1), (0.2, 0.15, 0.3))
    arm = s.limb([(0.2, 0, 1.2), (0.3, 0, 1.0)], [0.06, 0.05])
    mesh = s.mesh("Thing", melt(body, arm, 0.05), color=lambda p, n: ...)
"""

import bpy
import numpy as np
from land import _hash, mix, smooth


def melt(a, b, k):
    """Join two shapes with a soft fillet about `k` wide."""
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return mix(b, a, h) - k * h * (1 - h)


def join(*shapes):
    return np.minimum.reduce(shapes)


def cut(a, b, k=0.0):
    """`a` with `b` taken out of it."""
    return -melt(-a, b, k) if k else np.maximum(a, -b)


def keep(a, b):
    """Only where both are."""
    return np.maximum(a, b)


def noise3(x, y, z, seed=0):
    """Smooth noise, -1..1, one feature per unit."""
    ix, iy, iz = np.floor(x), np.floor(y), np.floor(z)
    f = [t * t * (3 - 2 * t) for t in (x - ix, y - iy, z - iz)]
    at = lambda dx, dy, dz: _hash(ix + dx + (iz + dz) * 57, iy + dy + (iz + dz) * 113, seed)
    low = mix(mix(at(0, 0, 0), at(1, 0, 0), f[0]), mix(at(0, 1, 0), at(1, 1, 0), f[0]), f[1])
    high = mix(mix(at(0, 0, 1), at(1, 0, 1), f[0]), mix(at(0, 1, 1), at(1, 1, 1), f[0]), f[1])
    return mix(low, high, f[2]) * 2 - 1


class Clay:
    def __init__(self, lo, hi, step):
        self.lo, self.step = np.array(lo, float), step
        axes = [np.arange(a, b + step, step) for a, b in zip(lo, hi)]
        self.x, self.y, self.z = np.meshgrid(*axes, indexing="ij")

    def ball(self, at, r):
        r = np.broadcast_to(np.asarray(r, float), 3)
        q = np.stack([(self.x - at[0]) / r[0], (self.y - at[1]) / r[1], (self.z - at[2]) / r[2]])
        long = np.sqrt((q**2).sum(0))
        # Close to true distance near the surface, which is all that melting needs.
        grad = np.sqrt(((q / r[:, None, None, None]) ** 2).sum(0))
        return long * (long - 1) / np.maximum(grad, 1e-9)

    def limb(self, points, radii):
        """A chain of tapering tubes with round ends."""
        out = None
        for a, b, ra, rb in zip(points, points[1:], radii, radii[1:]):
            a, d = np.asarray(a, float), np.subtract(b, a).astype(float)
            t = np.clip(((self.x - a[0]) * d[0] + (self.y - a[1]) * d[1] + (self.z - a[2]) * d[2]) / max(d @ d, 1e-12), 0, 1)
            dist = np.sqrt((self.x - a[0] - d[0] * t) ** 2 + (self.y - a[1] - d[1] * t) ** 2 + (self.z - a[2] - d[2] * t) ** 2)
            tube = dist - mix(ra, rb, t)
            out = tube if out is None else np.minimum(out, tube)
        return out

    def ring(self, at, r, thick, squash=1.0):
        """A torus lying flat; `r` is (across, front to back)."""
        q = np.hypot((self.x - at[0]) / r[0], (self.y - at[1]) / r[1])
        return np.hypot((q - 1) * min(r), (self.z - at[2]) / squash) - thick

    def noise(self, size, seed=0):
        return noise3(self.x / size, self.y / size, self.z / size, seed)

    def mesh(self, name, field, color, material="Paint", faces=None):
        """The skin of a shape. `color(points, normals)` gives (n, 3) linear colours.
        `faces` thins it to about that many triangles."""
        P, quads = _skin(field)
        P = self.lo + P * self.step
        me = bpy.data.meshes.new(name)
        me.from_pydata(P.tolist(), [], quads.tolist())
        me.validate()
        if faces and len(quads) * 2 > faces:
            o = bpy.data.objects.new("thin", me)
            bpy.context.scene.collection.objects.link(o)
            m = o.modifiers.new("d", "DECIMATE")
            m.ratio = faces / (len(quads) * 2)
            thin = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            bpy.data.objects.remove(o)
            thin.validate()
            bpy.data.meshes.remove(me)
            me = thin
            me.name = name
        me.shade_smooth()
        n = len(me.vertices)
        at, normal = np.empty(n * 3), np.empty(n * 3)
        me.vertices.foreach_get("co", at)
        me.vertices.foreach_get("normal", normal)
        c = np.ones((n, 4), np.float32)
        c[:, :3] = np.clip(color(at.reshape(-1, 3), normal.reshape(-1, 3)), 0, 1)
        layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", c.ravel())
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        me.materials.clear()
        me.materials.append(paint_material(material))
        return me


def paint_material(name="Paint", rough=0.85):
    """Coloured by its vertices alone."""
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
        b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        b.inputs["Base Color"].default_value = (1, 1, 1, 1)
        b.inputs["Roughness"].default_value = rough
    return m


def _skin(f):
    """Surface nets: one point in every cell the surface passes through."""
    inside = f < 0
    corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    n = np.array(f.shape) - 1
    part = lambda a, c: a[c[0]:c[0] + n[0], c[1]:c[1] + n[1], c[2]:c[2] + n[2]]
    count = sum(part(inside, c).astype(np.int8) for c in corners)
    cells = np.argwhere((count > 0) & (count < 8))
    index = np.full(n, -1)
    index[tuple(cells.T)] = np.arange(len(cells))
    total, hits = np.zeros((len(cells), 3)), np.zeros(len(cells))
    for a in corners:
        for axis in range(3):
            if a[axis]:
                continue
            b = tuple(1 if i == axis else v for i, v in enumerate(a))
            fa, fb = f[tuple((cells + a).T)], f[tuple((cells + b).T)]
            cross = (fa < 0) != (fb < 0)
            t = np.where(cross, fa / np.where(cross, fa - fb, 1), 0)
            p = np.array(a, float) + np.eye(3)[axis] * t[:, None]
            total += p * cross[:, None]
            hits += cross
    P = cells + total / hits[:, None]
    quads = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        step = np.eye(3, dtype=int)
        a = inside[tuple(slice(0, -1) if i == axis else slice(None) for i in range(3))]
        b = inside[tuple(slice(1, None) if i == axis else slice(None) for i in range(3))]
        at = np.argwhere(a != b)
        at = at[(at[:, u] > 0) & (at[:, v] > 0) & (at[:, u] < n[u]) & (at[:, v] < n[v])]
        q = np.stack([index[tuple((at - du * step[u] - dv * step[v]).T)] for du, dv in ((1, 1), (0, 1), (0, 0), (1, 0))], -1)
        out = a[tuple(at.T)]
        q[~out] = q[~out][:, ::-1]
        quads.append(q)
    return P, np.concatenate(quads)
