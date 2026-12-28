"""Somebody's head from their file of numbers: the shape from the base body (body.py), all that is seen on it ours.

The skin is a picture wrapped round the head like the paper of a tin, 0.25 mm to a dot, worked out from the shape: the red of
the lips and the edge of the lids go by the rings of the mesh (rings.py), so they fit every face. Pores and lines are a second
picture, for the light. How deep in a crease a point lies is the colour of the point itself, felt with rays."""

import math

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import rings
from face import bump
from sculpt import mix, noise3, paint_material, smooth

WIDE, HIGH = 2048, 1024
NECK = 0.0, -0.014, 0.0535  # its middle, x and y, and how thick
EYES_AT = 1.604  # where cap, hair and scarf expect the eyes


def picture(name, rgb, colour=True):
    """Rows from the bottom up, numbers as light."""
    h, w = rgb.shape[:2]
    img = bpy.data.images.new(name, w, h, alpha=False, float_buffer=False)
    img.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    c = np.clip(rgb, 0, 1)
    if colour:
        c = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)
    img.pixels.foreach_set(np.concatenate([c, np.ones((h, w, 1))], 2).astype(np.float32).ravel())
    img.pack()
    return img


def wears(name, rough, skin=None, relief=None):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = next(n for n in t.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Roughness"].default_value = rough
    if skin:
        n = t.nodes.new("ShaderNodeTexImage")
        n.image = skin
        t.links.new(n.outputs[0], b.inputs["Base Color"])
    if relief:
        n, k = t.nodes.new("ShaderNodeTexImage"), t.nodes.new("ShaderNodeNormalMap")
        n.image = relief
        t.links.new(n.outputs[0], k.inputs["Color"])
        t.links.new(k.outputs[0], b.inputs["Normal"])
    return m


class Head:
    def __init__(self, base, who, points, shut):
        """`points` and `shut` as body.person gives them."""
        self.who, self.r = who, np.random.default_rng(sum(map(ord, who["name"])))
        faces, maps = base.faces["body"], base.maps["body"]
        eyes = [np.array(base.group(f"helper-{s}-eye")) for s in "lr"]
        mid = points[np.concatenate(eyes)].mean(0)
        front = points[np.concatenate(eyes)][:, 1].max()
        self.P = points + (0, 0.0776 - front, EYES_AT - mid[2])
        self.S = shut + (0, 0.0776 - front, EYES_AT - mid[2])
        self.eyes = [(self.P[e].mean(0), np.ptp(self.P[e], 0).mean() / 2) for e in eyes]
        for p in (self.P, self.S):  # from under the jaw down it is the neck our collars and scarves were made for
            share = smooth(1.522, 1.482, p[:, 2]) * (np.hypot(p[:, 0], p[:, 1] + 0.02) < 0.16)
            way = np.c_[p[:, 0], p[:, 1] - NECK[1]]
            way /= np.linalg.norm(way, axis=1)[:, None] + 1e-9
            for k in (0, 1):
                p[:, k] = mix(p[:, k], NECK[k] + way[:, k] * NECK[2], share)
        self.under_hair = bool(who.get("hair", {}).get("over_ears"))
        if self.under_hair:  # ears lie flat beneath it
            for p in (self.P, self.S):
                far = np.abs(p[:, 0]) > 0.066
                far &= p[:, 2] > 1.52
                p[far, 0] = np.sign(p[far, 0]) * (0.066 + (np.abs(p[far, 0]) - 0.066) * 0.2)
        hides = lambda q: "cap" in who.get("wears", []) and (q[2] > 1.672 or self.under_hair and q[1] < -0.045 and q[2] > 1.50)
        neck = lambda q: q[2] > 1.505 or np.hypot(q[0], q[1] - NECK[1]) < 0.085  # and no shoulders
        keep = [k for k, f in enumerate(faces) if (lambda q: q[2] > 1.440 and neck(q) and not hides(q))(self.P[f].mean(0))]
        faces, maps = [faces[k] for k in keep], [maps[k] for k in keep]
        nose = max(range(len(faces)), key=lambda k: self.P[faces[k]][:, 1].mean())
        main = rings.island(faces, maps, nose)
        seen = set(main)
        f2, m2 = [faces[k] for k in main], [maps[k] for k in main]
        holes = rings.loops(f2, m2)
        middle = lambda l: self.P[l].mean(0)
        low = EYES_AT - 0.035
        self.mouth = min((l for l in holes if middle(l)[2] < low and middle(l)[1] > 0.05), key=lambda l: abs(middle(l)[0]))
        self.lids = [min((l for l in holes if len(l) < 60), key=lambda l: np.linalg.norm(middle(l) - self.eyes[k][0])) for k in (0, 1)]
        n = len(points)
        self.to_mouth = rings.rings(f2, self.mouth, n)
        self.to_lids = np.minimum(*[rings.rings(f2, l, n) for l in self.lids])
        # Not the inside of the mouth: nobody opens it yet. It hangs on the edge of the lips, in a piece of its own.
        edge, inner = set(self.mouth), set()
        for k, f in enumerate(faces):
            if k not in seen and k not in inner and edge & set(f):
                inner |= set(rings.island(faces, maps, k))
        self.faces = [f for k, f in enumerate(faces) if k not in inner]
        self.close_mouth()
        self.places()

    def close_mouth(self):
        """The base leaves the lips a little apart."""
        P = self.P
        loop = P[self.mouth]
        half = loop[:, 2] > np.interp(loop[:, 0], *self._line(loop))
        up, lo = loop[half], loop[~half]
        up, lo = up[np.argsort(up[:, 0])], lo[np.argsort(lo[:, 0])]
        near = np.flatnonzero(self.to_mouth < 9)
        x = P[near, 0]
        top, bottom = np.interp(x, up[:, 0], up[:, 2]), np.interp(x, lo[:, 0], lo[:, 2])
        share = smooth(8, 0, self.to_mouth[near]) * 0.56 * np.maximum(top - bottom, 0)
        move = np.where(P[near, 2] > (top + bottom) / 2, -share, share)
        P[near, 2] += move
        self.S[near, 2] += move

    @staticmethod
    def _line(loop):
        """The middle line of a slit, over x."""
        o = np.argsort(loop[:, 0])
        x = loop[o, 0]
        grid = np.linspace(x[0], x[-1], 13)
        z = [loop[np.argsort(np.abs(loop[:, 0] - g))[:4], 2].mean() for g in grid]
        return grid, np.array(z)

    def places(self):
        P = self.P
        front = P[np.unique(np.concatenate([np.array(f) for f in self.faces]))]
        mid = front[np.abs(front[:, 0]) < 0.006]
        self.lip_z = P[self.mouth][:, 2].mean()
        between = mid[(mid[:, 2] < EYES_AT - 0.01) & (mid[:, 2] > self.lip_z + 0.008)]
        self.nose = between[np.argmax(between[:, 1])]
        self.wide = np.abs(P[self.mouth][:, 0]).max()  # half the mouth
        self.corners = []  # of each eye: the inner, the outer
        for l in self.lids:
            q = P[l]
            o = np.argsort(np.abs(q[:, 0]))
            self.corners.append((q[o[0]], q[o[-1]]))
        self.top = max(P[l][:, 2].max() for l in self.lids)
        self.axis = (front[:, 1].max() + front[:, 1].min()) / 2 - 0.012
        self.low, self.high = front[:, 2].min() - 0.002, front[:, 2].max() + 0.002

    # --- the net, twice as fine as the base, with its places in the picture

    def net(self, name, points, faces, fine=1):
        used = sorted({i for f in faces for i in f})
        new = {i: k for k, i in enumerate(used)}
        me = bpy.data.meshes.new(name)
        me.from_pydata([tuple(points[i]) for i in used], [], [[new[i] for i in f] for f in faces])
        far = me.color_attributes.new("rings", "FLOAT_COLOR", "POINT")
        q = np.c_[np.minimum(self.to_mouth[used], 20), np.minimum(self.to_lids[used], 20), np.zeros(len(used)), np.ones(len(used))]
        far.data.foreach_set("color", q.astype(np.float32).ravel())
        o = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(o)
        s = o.modifiers.new("finer", "SUBSURF")
        s.levels = s.render_levels = fine
        done = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(o)
        done.name = name
        done.shade_smooth()
        return done

    def round(self, p):
        """Where a point lies in the picture: once round, finer in front than behind."""
        t = np.arctan2(p[:, 0], p[:, 1] - self.axis) / np.pi
        return 0.5 + 0.5 * (1.45 * t - 0.45 * t * np.abs(t)), (p[:, 2] - self.low) / (self.high - self.low)

    def lay(self, me):
        """Gives the net its places in the picture. A face over the seam goes on beyond the edge."""
        p = np.empty(len(me.vertices) * 3)
        me.vertices.foreach_get("co", p)
        p = p.reshape(-1, 3)
        u, v = self.round(p)
        at = np.empty(len(me.loops), int)
        me.loops.foreach_get("vertex_index", at)
        start = np.empty(len(me.polygons), int)
        me.polygons.foreach_get("loop_start", start)
        many = np.empty(len(me.polygons), int)
        me.polygons.foreach_get("loop_total", many)
        lu = u[at]
        whose = np.repeat(np.arange(len(start)), many)
        most = np.maximum.reduceat(lu, start)[whose]
        lu = np.where(most - lu > 0.5, lu + 1, lu)
        layer = me.uv_layers.new(name="UVMap")
        layer.data.foreach_set("uv", np.c_[lu, v[at]].astype(np.float32).ravel())
        return p, at.reshape(-1, 4) if (many == 4).all() else None, np.c_[lu, v[at]].reshape(-1, 4, 2)

    def spread(self, me):
        """For every dot of the picture the point of the skin there, which way it looks, and its rings. Of several, the outermost."""
        p, quads, uv = self.lay(me)
        far = np.empty(len(me.vertices) * 4, np.float32)
        me.color_attributes["rings"].data.foreach_get("color", far)
        nor = np.empty(len(me.vertices) * 3, np.float32)
        me.vertices.foreach_get("normal", nor)
        what = np.c_[p, nor.reshape(-1, 3), far.reshape(-1, 4)[:, :2]]
        out = np.full((HIGH, WIDE, 8), np.nan)
        depth = np.full((HIGH, WIDE), -1.0)
        for q, w in zip(quads, uv):
            for tri in ((0, 1, 2), (0, 2, 3)):
                a, b, c = w[list(tri)] * (WIDE, HIGH) - 0.5
                area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                if abs(area) < 1e-9:
                    continue
                x0, x1 = math.floor(min(a[0], b[0], c[0])), math.ceil(max(a[0], b[0], c[0]))
                y0, y1 = max(0, math.floor(min(a[1], b[1], c[1]))), min(HIGH - 1, math.ceil(max(a[1], b[1], c[1])))
                gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
                s = ((gx - a[0]) * (c[1] - a[1]) - (gy - a[1]) * (c[0] - a[0])) / area
                t = ((b[0] - a[0]) * (gy - a[1]) - (b[1] - a[1]) * (gx - a[0])) / area
                inside = (s >= -0.02) & (t >= -0.02) & (s + t <= 1.02)
                if not inside.any():
                    continue
                s, t, gx, gy = s[inside][:, None], t[inside][:, None], gx[inside] % WIDE, gy[inside]
                got = what[q[tri[0]]] * (1 - s - t) + what[q[tri[1]]] * s + what[q[tri[2]]] * t
                r = np.hypot(got[:, 0], got[:, 1] - self.axis)
                on = r > depth[gy, gx]
                depth[gy[on], gx[on]] = r[on]
                out[gy[on], gx[on]] = got[on]
        # What no face covers takes its neighbour's, or the edges show it.
        for _ in range(12):
            gap = np.isnan(out[..., 0])
            if not gap.any():
                break
            for way, ax in ((1, 1), (-1, 1), (1, 0), (-1, 0)):
                side = np.roll(out, way, ax)
                out = np.where((np.isnan(out[..., 0]) & ~np.isnan(side[..., 0]))[..., None], side, out)
        return np.nan_to_num(out)

    # --- the skin

    def arch(self, side, t):
        """The brow of one side, t from the nose (0) to the temple (1): x and height."""
        a, b = self.corners[side]
        x = (abs(a[0]) - 0.0045) + t * (abs(b[0]) - abs(a[0]) + 0.0125)
        z = self.top + self.who.get("brow_high", 0.0125) + 0.0070 * np.sin(np.pi * np.clip(t, 0, 1) ** 1.1 * 0.80) - 0.002 * t
        return x, z

    def paint(self, at):
        look = self.who.get("skin", {})
        p, n, lip, lid = at[..., :3], at[..., 3:6], at[..., 6:7], at[..., 7:8]
        x, y, z = p[..., 0:1], p[..., 1:2], p[..., 2:3]
        ax = np.abs(x)
        g = lambda size, seed=1: noise3(x[..., 0] / size, y[..., 0] / size, z[..., 0] / size, seed)[..., None]
        front = smooth(0.015, 0.050, y)
        lines, tired = look.get("lines", 0.4), look.get("tired", 0.4)
        tone = np.array(look.get("tone", (0.500, 0.300, 0.205)))
        lift = np.zeros_like(x)  # the relief, in metres

        c = tone * (1 + 0.07 * g(0.017) + 0.05 * g(0.0062, 3) + 0.035 * g(0.0021, 5))
        # More blood in some places: cheeks, nose, ears, chin, the lids. More yellow on the brow, bluer round the mouth.
        nose = self.nose
        cheek = bump(np.hypot((ax - 0.042) / 1.35, z - (nose[2] + 0.012)), 0.0165) * front
        tip = bump(np.linalg.norm(p - nose - (0, -0.006, 0), axis=-1, keepdims=True), 0.0125)
        ear = smooth(0.0700, 0.0770, ax) * (y < 0.030)
        chin = bump(np.hypot(x / 1.3, z - (self.lip_z - 0.030)), 0.0110) * front
        blood = np.clip((0.80 * cheek + 0.80 * tip + 0.75 * ear + 0.35 * chin) * (1 + 0.55 * g(0.0065, 5) + 0.30 * g(0.0024, 15)), 0, 1)
        c = mix(c, tone * np.array((1.04, 0.56, 0.52)), blood * look.get("red", 0.5))
        c = mix(c, tone * np.array((1.05, 1.03, 0.90)), 0.40 * front * smooth(self.top + 0.018, self.top + 0.035, z))
        vein = smooth(0.80, 0.97, 1 - np.abs(g(0.0055, 61) + 0.4 * g(0.0022, 62))) * cheek
        c = mix(c, tone * np.array((0.95, 0.42, 0.42)), vein * 0.40 * lines)
        # Round the eyes the skin is thin.
        under = bump(lid - 4.0, 3.2) * smooth(0.0030, -0.0040, z - EYES_AT)
        c = mix(c, tone * np.array((0.80, 0.65, 0.66)), under * 0.55 * tired)
        c = mix(c, tone * np.array((0.88, 0.70, 0.66)), smooth(6, 1, lid) * smooth(-0.002, 0.004, z - EYES_AT) * 0.55)
        c = mix(c, np.array((0.50, 0.235, 0.190)), smooth(1.4, 0.3, lid) * 0.75)  # the wet rim
        c = mix(c, np.array((0.055, 0.032, 0.024)), bump(lid - 1.7, 0.9) * smooth(-0.0012, 0.0016, z - EYES_AT) * 0.85)  # roots of the lashes
        c = mix(c, tone * 0.42, bump(lid - 1.8, 0.7) * smooth(0.001, -0.002, z - EYES_AT) * 0.35)
        c, lift = self.brow(c, lift, x, z, front)
        # Freckles, and two or three moles.
        speck = smooth(0.52, 0.74, noise3(x[..., 0] / 0.0019, y[..., 0] / 0.0030, z[..., 0] / 0.0019, 21)[..., None] + 0.30 * g(0.0060, 22)) * front * bump(z - (nose[2] + 0.016), 0.026) * bump(ax, 0.055)
        c = mix(c, c * np.array((0.64, 0.50, 0.40)), speck * look.get("freckles", 0.3) * (lip > 7))
        for _ in range(look.get("moles", 3)):
            a, h = self.r.uniform(-1.0, 1.0), self.r.uniform(self.lip_z - 0.02, self.top + 0.02)
            q = np.hypot((np.arctan2(x, y - self.axis) - a) * 0.085, z - h)
            c = mix(c, tone * np.array((0.30, 0.20, 0.17)), smooth(0.0013, 0.0007, q + 0.0003 * g(0.0008, 7)))
            lift += 0.0003 * smooth(0.0014, 0.0, q)
        # Lips.
        slit = np.interp(x[..., 0], *self._line(self.P[self.mouth]))[..., None]
        above = z > slit
        edge = np.where(above, 5.6, 5.9) + 0.45 * g(0.0021, 9)
        red = smooth(edge + 0.55, edge - 0.85, lip) * front
        crack = np.sin(x * 3600 + 2.5 * g(0.0042, 12) + 1.2 * g(0.0016, 13))
        rosy = np.array(look.get("lips", (0.385, 0.140, 0.118)))
        c = mix(c, rosy * (1 - 0.10 * smooth(0.2, 0.9, crack)) * (1 + 0.10 * g(0.003, 8)) * np.where(above, 0.86, 1.06), red * 0.84)
        c = mix(c, np.array((0.085, 0.026, 0.022)), smooth(0.95, 0.0, lip) * 0.80)
        lift += red * 0.00004 * crack * smooth(0.5, 2.5, lip)

        # Pores and the fine net of the skin.
        rough = 0.55 + 0.45 * front
        lift += rough * (0.000032 * g(0.00095, 41) + 0.000028 * g(0.0017, 42)) * (1 - red)
        pore = smooth(0.45, 0.80, g(0.0013, 43)) * (0.4 + 0.9 * np.clip(tip + cheek, 0, 1)) * front * (1 - red)
        lift -= 0.00007 * pore
        c = c * (1 - 0.10 * pore)
        fold = np.zeros_like(x)
        for side in (0, 1):  # crow's feet
            q = self.corners[side][1]
            s = 1 if q[0] > 0 else -1
            dx, dz = (x - q[0]) * s - 0.0015, z - q[2] - 0.0005
            r, a = np.hypot(dx, dz), np.arctan2(dz, dx)
            for k, turn in enumerate((0.62, 0.28, -0.06, -0.42)):
                way = a - turn - 0.10 * np.sin(r * 260 + k * 2)
                fold += bump(way * r, 0.00055 + 0.012 * r) * smooth(0.002, 0.006, r) * smooth(0.021 - 0.003 * abs(k - 1), 0.009, r) * (dx > 0) * 0.8
            # And the soft ones below the eye.
            a0, b0 = self.corners[side]
            t = np.clip((ax - abs(a0[0])) / (abs(b0[0]) - abs(a0[0])), 0, 1)
            for k, (deep, strong) in enumerate(((0.0105, 0.75), (0.0145, 0.45))):
                line = min(a0[2], b0[2]) - deep * np.sin(np.pi * (0.10 + 0.78 * t)) ** 0.8 + 0.001 * g(0.012, 70 + k)
                fold += bump(z - line, 0.0008) * strong * smooth(0, 0.18, t) * smooth(1, 0.72, t) * (x * s > 0)
        for k, h in enumerate((0.030, 0.0385, 0.047)):  # across the brow
            line = self.top + h + 0.0022 * np.cos(ax * 60 + k) + 0.0012 * g(0.014, 80 + k)
            fold += bump(z - line, 0.0010) * smooth(0.046, 0.024, ax + 0.004 * g(0.01, 90 + k)) * (0.62 - 0.12 * k) * front
        for s in (-1, 1):  # between the brows
            fold += bump(x - s * 0.0058 - 0.0015 * s * (z - self.top) * 60, 0.0009) * bump(z - self.top - 0.012, 0.0075) * 0.55 * front
        for k, h in enumerate((0.052, 0.069)):  # round the neck
            fold += bump(z - (self.lip_z - h) - 0.006 * np.cos(x * 22) - 0.0015 * g(0.02, 95 + k), 0.0013) * 0.55 * front
        fold = np.clip(fold, 0, 1) * lines
        lift -= 0.00042 * fold
        c = c * (1 - 0.20 * fold * np.array((0.75, 1.0, 1.0)))
        # Under the brows only a shadow; the hairs are their own.
        hair = np.array(self.who.get("hair", {}).get("colour", (0.115, 0.070, 0.045)))
        for side in (0, 1):
            t = np.linspace(0, 1, 40)
            bx, bz = self.arch(side, t)
            s = np.sign(self.corners[side][0][0])
            here = np.interp(ax, bx, t)
            shade = bump(z - np.interp(ax, bx, bz) - 0.0008, 0.0031 * (1 - 0.45 * here)) * smooth(bx[0] - 0.003, bx[0] + 0.006, ax) * smooth(bx[-1] + 0.001, bx[-1] - 0.010, ax) * (x * s > 0) * front
            c = mix(c, hair * 0.95, np.clip(shade * (0.80 + 0.20 * g(0.0016, 33)), 0, 1))
        # Hair begins under the cap.
        line = self.top + 0.062 - 0.55 * np.maximum(ax - 0.030, 0)
        scalp = np.where(y > 0.0, smooth(0.0, 0.012, z - line + 0.003 * g(0.004, 55)), smooth(-0.02, 0.0, z - EYES_AT + 0.02)) * (1 - ear)
        c = mix(c, hair * (0.8 + 0.3 * g(0.002, 56)), scalp * 0.9)
        return np.clip(c, 0.002, 1), lift[..., 0], p

    def brow(self, c, lift, x, z, front):
        """The brows, hair by hair, in the skin itself: strips of their own look like torn paper close by.
        Upright by the nose, then combed outwards; sparse at both ends, and the skin shows between them."""
        hair = self.who.get("hair", {})
        colour, thick = np.array(hair.get("brows", (0.085, 0.052, 0.035))), self.who.get("brow_thick", 1.0)
        near = (np.abs(z - self.arch(0, 0.5)[1]) < 0.022) & (front > 0)  # the rest of the skin has none
        whole, x, z = (c, lift), x[near], z[near]
        r, ink, shade = np.random.default_rng(8), np.zeros_like(x), np.zeros_like(x)
        for side in (0, 1):
            s = np.sign(self.corners[side][0][0])
            ends = self.arch(side, 0.0)[0], self.arch(side, 1.0)[0]
            t = (x * s - ends[0]) / (ends[1] - ends[0])
            half = 0.0034 * np.interp(t, (-0.05, 0.12, 0.45, 0.75, 1.05), (0.55, 1.0, 0.95, 0.62, 0.20))
            shade = np.maximum(shade, smooth(1.25, 0.1, np.abs(z - self.arch(side, np.clip(t, 0, 1))[1]) / half) * smooth(-0.06, 0.16, t) * smooth(1.06, 0.72, t))
            for _ in range(int(210 * thick)):
                a = r.beta(1.15, 1.35)
                x0, z0 = self.arch(side, a)
                wide = 0.0034 * np.interp(a, (0, 0.12, 0.45, 0.75, 1), (0.55, 1.0, 0.95, 0.62, 0.20))
                up = r.uniform(-1, 1)
                z0 += up * wide * 0.8 - 0.0012
                lean = np.clip(0.25 + 1.30 * a + 0.30 * up * (a > 0.2) + r.normal(0, 0.13), 0.05, 1.9)
                long = r.uniform(0.0045, 0.0080) * (1 - 0.30 * a)
                dx, dz = x * s - x0, z - z0
                along = dx * np.sin(lean) + dz * np.cos(lean)
                k = np.clip(along / long, 0, 1)
                off = np.hypot(dx - np.sin(lean) * k * long - 0.0005 * k * k, dz - np.cos(lean) * k * long)
                ink = np.maximum(ink, smooth(1.35, 0.35, off / (0.00034 * (1 - 0.65 * k))) * r.uniform(0.55, 1.0) * (1 - 0.35 * k))
        c, lift = whole[0].copy(), whole[1] + 0.0
        at = near[..., 0]
        ink, shade = (ink * front[near])[:, None], (shade * front[near])[:, None]
        skin = mix(c[at], c[at] * 0.45 + colour * 0.55, shade * 0.42)
        c[at] = mix(skin, colour, ink * 0.88)
        lift[at] += 0.00012 * ink
        return c, lift

    def relief(self, lift, p):
        """How the light falls on `lift`: the usual blue picture."""
        step = lambda a, ax: (np.roll(a, -1, ax) - np.roll(a, 1, ax)) / 2
        du, dv = np.linalg.norm(step(p, 1), axis=-1), np.linalg.norm(step(p, 0), axis=-1)
        du, dv = np.clip(du, 0.00012, 0.002), np.clip(dv, 0.00012, 0.002)
        n = np.stack([-step(lift, 1) / du, -step(lift, 0) / dv, np.ones_like(lift)], -1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        n[:2], n[-2:] = (0, 0, 1), (0, 0, 1)
        return n * 0.5 + 0.5

    def hollows(self, me, others, reach=0.030, rays=72):
        """How open every point lies: its colour, which the game multiplies the picture with."""
        v, f = [q.co.copy() for q in me.vertices], [tuple(q.vertices) for q in me.polygons]
        for o in others:
            k = len(v)
            v += [q.co.copy() for q in o.vertices]
            f += [tuple(i + k for i in q.vertices) for q in o.polygons]
        tree = BVHTree.FromPolygons(v, f)
        r = np.random.default_rng(3)
        ways = r.normal(size=(rays, 3))
        ways /= np.linalg.norm(ways, axis=1)[:, None]
        open_ = np.empty(len(me.vertices))
        for i, q in enumerate(me.vertices):
            n, got = q.normal, 0.0
            for w in ways:
                d = (n + Vector(w) * 0.98).normalized()
                hit = tree.ray_cast(q.co + n * 0.0006, d, reach)
                got += 1.0 if hit[0] is None else min(1.0, hit[3] / reach) ** 0.7 * 0.8
            open_[i] = got / rays
        o = np.clip(open_ * 1.06, 0.05, 1)[:, None]
        c = np.clip(np.c_[o ** 0.75, o ** 1.05, o ** 1.12], 0, 1)
        me.color_attributes.remove(me.color_attributes["rings"])
        layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", np.c_[c, np.ones(len(c))].astype(np.float32).ravel())
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0

    def skin(self):
        me = self.net("head", self.P, self.faces)
        at = self.spread(me)
        colour, lift, p = self.paint(at)
        name = self.who["name"]
        self.look = wears(f"PaintSkin_{name}", 0.52, picture(f"{name}_Skin", colour), picture(f"{name}_Relief", self.relief(lift, p), False))
        self.hollows(me, self.balls())
        self.tree = BVHTree.FromPolygons([q.co.copy() for q in me.vertices], [tuple(q.vertices) for q in me.polygons])
        me.materials.append(self.look)
        return me

    def shut_lids(self):
        near = [f for f in self.faces if self.to_lids[f].max() <= 8]
        out = self.S.copy()
        lift = smooth(8, 5, np.minimum(self.to_lids, 20)) * 0.0011
        me = self.net("lids", out + np.c_[np.zeros(len(out)), lift, np.zeros(len(out))], near)
        self.lay(me)
        self.hollows(me, [])
        me.materials.append(self.look)
        # The lashes lie along the line where the lids meet: the edge of the upper lid, once it has come down.
        # The innermost ring of the hole is no use for that: it lies behind the lids and never moves.
        at = np.empty(len(me.vertices) * 3)
        me.vertices.foreach_get("co", at)
        at = at.reshape(-1, 3)
        far = np.full(len(at), 1.0)
        for l in self.lids:
            hole = self.P[l]
            left, right, middle = hole[:, 0].min(), hole[:, 0].max(), hole[:, 2].mean()
            edge = np.where((self.to_lids == 3) & (self.P[:, 0] > left) & (self.P[:, 0] < right) & (self.P[:, 2] > middle))[0]
            edge = out[edge[np.argsort(out[edge, 0])]]
            line = np.interp(at[:, 0], edge[:, 0], edge[:, 2])
            inside = (at[:, 0] > left) & (at[:, 0] < right) & (at[:, 1] > np.interp(at[:, 0], edge[:, 0], edge[:, 1]) - 0.002)
            far = np.where(inside, np.minimum(far, np.abs(at[:, 2] - line)), far)
        layer = me.color_attributes["Color"]
        c = np.empty(len(at) * 4)
        layer.data.foreach_get("color", c)
        c = c.reshape(-1, 4)
        c[:, :3] *= (1 - 0.8 * smooth(0.0013, 0.0004, far))[:, None]
        layer.data.foreach_set("color", c.astype(np.float32).ravel())
        return me

    # --- the eyes

    def balls(self):
        out = []
        for middle, r in self.eyes:
            rows, n = 14, 28
            v, f = [], []
            for i in range(rows + 1):
                a = (i / rows) ** 1.15 * math.radians(112)
                for j in range(n):
                    t = math.tau * j / n
                    big = r * (1 + 0.075 * float(bump(max(0.0, a - 0.10), 0.27)))  # the clear skin in front stands out
                    v.append(middle + np.array((math.sin(a) * math.cos(t), math.cos(a), math.sin(a) * math.sin(t))) * big)
            for i in range(rows):
                for j in range(n):
                    k = (j + 1) % n
                    f.append((i * n + j, i * n + k, (i + 1) * n + k, (i + 1) * n + j))
            me = bpy.data.meshes.new("ball")
            me.from_pydata([tuple(q) for q in v], [], f)
            out.append(me)
        return out

    def eyeballs(self):
        """Both, with one picture seen straight from the front."""
        look = self.who.get("eyes", {})
        dots = 512
        r = self.eyes[0][1]
        s = (np.arange(dots) + 0.5) / dots * 2 - 1
        X, Z = np.meshgrid(s * r, s * r)
        X, Z = X[..., None], Z[..., None]
        d, turn = np.hypot(X, Z), np.arctan2(Z, X)
        g = lambda size, seed=1: noise3(X[..., 0] / size, Z[..., 0] / size, np.zeros_like(X[..., 0]) + seed, seed)[..., None]
        big = 0.00585 * look.get("iris", 1.0)
        c = np.array((0.56, 0.49, 0.44)) * (1 + 0.04 * g(0.003))
        c = mix(c, np.array((0.50, 0.25, 0.20)), smooth(0.0075, 0.0135, np.abs(X)) * 0.55)
        vein = smooth(0.86, 0.99, 1 - np.abs(g(0.0021, 5) + 0.5 * g(0.0009, 6))) * smooth(0.0068, 0.0110, d)
        c = mix(c, np.array((0.48, 0.10, 0.08)), vein * 0.30)
        a, b = np.array(look.get("outer", (0.060, 0.092, 0.088))), np.array(look.get("inner", (0.150, 0.150, 0.095)))
        q = d / big
        # Threads from the middle outwards, of no even length.
        th = lambda k, seed: noise3(np.cos(turn[..., 0]) * k, np.sin(turn[..., 0]) * k, q[..., 0] * 1.6, seed)[..., None]
        ray = 0.5 + 0.35 * th(9, 1) + 0.30 * th(21, 2)
        iris = mix(b, a, smooth(0.42, 0.80, q + 0.12 * th(6, 4))) * (0.62 + 0.80 * ray)
        iris = mix(iris, a * 0.22, smooth(0.80, 1.0, q) * 0.85)
        c = mix(c, iris, smooth(1.05, 0.95, q + 0.02 * th(5, 8)))
        c = mix(c, np.array((0.0035, 0.003, 0.003)), smooth(0.36, 0.32, q + 0.012 * th(4, 9)))
        lid = self.P[self.lids[0]]
        top, low = lid[:, 2].max() - self.eyes[0][0][2], lid[:, 2].min() - self.eyes[0][0][2]
        c = c * (1 - 0.62 * smooth(top - 0.0045, top + 0.0006, Z)) * (1 - 0.30 * smooth(low + 0.0022, low - 0.0006, Z))
        name = self.who["name"]
        look = wears(f"PaintWet_{name}", 0.10, picture(f"{name}_Eye", np.clip(c, 0, 1)))
        out = self.balls()
        for me, (middle, r) in zip(out, self.eyes):
            me.name = "eyes"
            me.shade_smooth()
            layer = me.uv_layers.new(name="UVMap")
            side = 1 if middle[0] > 0 else -1  # both look a hair inwards, as eyes do that look at somebody
            for l in me.loops:
                co = me.vertices[l.vertex_index].co
                layer.data[l.index].uv = ((co.x - middle[0] + side * 0.00035) / (2 * r) + 0.5, (co.z - middle[2]) / (2 * r) + 0.5)
            col = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
            col.data.foreach_set("color", np.ones(len(me.vertices) * 4, np.float32))
            me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
            me.materials.append(look)
        return out

    # --- hairs

    def lashes(self):
        """One dark fringe along each upper lid, nearly even: single hairs, and deep notches too, are crumbs in the game."""
        r, v, f = np.random.default_rng(4), [], []
        dark = np.array(self.who.get("hair", {}).get("lashes", (0.030, 0.019, 0.015)))
        for l in self.lids:
            q = self.P[l]
            rim = q[q[:, 2] > np.interp(q[:, 0], *self._line(q))]
            rim = rim[np.argsort(np.abs(rim[:, 0]))]
            s, many, first = np.sign(rim[0, 0]), 40, len(v)
            for k in range(many):
                t = k / (many - 1)
                root = np.array([np.interp((0.05 + 0.95 * t) * (len(rim) - 1), np.arange(len(rim)), rim[:, j]) for j in range(3)])
                hit = self.tree.ray_cast(Vector((root[0], 0.3, root[2] + 0.0004)), Vector((0, -1, 0)))
                if hit[0]:
                    root[1] = max(root[1], hit[0].y)
                fan = (t - 0.42) * 1.0
                long = 0.0036 * np.interp(t, (0, 0.15, 0.7, 1), (0.05, 0.55, 1.0, 0.10)) * r.uniform(0.86, 1.0)
                way = np.array((s * math.sin(fan), math.cos(fan), 0.0))
                v += [root + (0, -0.0006, 0.0005), root + way * long * 0.6 + (0, 0, long * 0.04), root + way * long + (0, 0, long * 0.20)]
            f += [(first + 3 * k + h, first + 3 * k + h + 1, first + 3 * k + h + 4, first + 3 * k + h + 3) for k in range(many - 1) for h in (0, 1)]
        me = bpy.data.meshes.new("lashes")
        me.from_pydata([tuple(q) for q in v], [], f)
        me.shade_smooth()
        layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", np.tile((*dark, 1), len(v)).astype(np.float32))
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        me.materials.append(paint_material("PaintWool"))
        return me
