#!/usr/bin/env python3
"""
Mindtide — Biome 1: Twinmoon Cove (Photorealism V2 Upgrade)
Blender 5.3.1 Photorealism World Architect & Cycles Cinematographer Builder

Uses real Poly Haven CC0 photogrammetry models, real 1K PBR texture packs,
aarfontein_dusk_2k.hdr twilight sky IBL, cratered Luma & Vesper lunar maps,
wispy stardust veil ribbon, and dual-scale normal-mapped twilight ocean!

Generates:
  - /home/kora/mindtide/blender/twinmoon_cove.blend
  - /home/kora/mindtide/assets/biomes/twinmoon_cove.glb
  - /home/kora/mindtide/assets/biomes/twinmoon_cove_meta.json
  - /home/kora/mindtide/cinematics/twinmoon_cove_hero_cycles.png
  - /home/kora/mindtide/cinematics/twinmoon_cove_porch_cycles.png
"""

import sys

if "--i-know-this-replaces-everything" not in sys.argv:
    sys.exit(
        "Retired. The cove is now edited in blender/areas/twinmoon_cove.blend.\n"
        "This script builds the old scene from nothing and would not include any later work."
    )

import json
import math
import os
import random
import subprocess
import sys
import bpy
import bmesh
from mathutils import Vector, Matrix, Euler

# ---------------------------------------------------------------------------
# Paths & Constants
# ---------------------------------------------------------------------------
ROOT_DIR = "/home/kora/mindtide"
BLEND_PATH = os.path.join(ROOT_DIR, "blender", "twinmoon_cove.blend")
GLB_PATH = os.path.join(ROOT_DIR, "assets", "biomes", "twinmoon_cove.glb")
META_PATH = os.path.join(ROOT_DIR, "assets", "biomes", "twinmoon_cove_meta.json")
HERO_RENDER_PATH = os.path.join(ROOT_DIR, "cinematics", "twinmoon_cove_hero_cycles.png")
PORCH_RENDER_PATH = os.path.join(ROOT_DIR, "cinematics", "twinmoon_cove_porch_cycles.png")

OPT_MODELS = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "optimized", "models")
OPT_TEXTURES = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "optimized", "textures")
HDRI_PATH = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "hdris", "aarfontein_dusk_2k.hdr")
CUSTOM_TEX_DIR = os.path.join(ROOT_DIR, "assets", "textures")

for d in [
    os.path.dirname(BLEND_PATH),
    os.path.dirname(GLB_PATH),
    os.path.dirname(HERO_RENDER_PATH),
]:
    os.makedirs(d, exist_ok=True)

SEED = 42077
RNG = random.Random(SEED)

# Twin Moons directions in Blender Z-up (open ocean is +Y)
LUMA_DIR_B = Vector((0.38, 0.86, 0.34)).normalized()
VESPER_DIR_B = Vector((0.26, 0.84, 0.47)).normalized()

# Landmark Anchors (Blender Z-up — preserved 1-to-1 for Bevy metadata contract!)
DOCK_X = -2.0
DOCK_Y_START = 1.2
DOCK_Y_END = 16.2
DOCK_Z = 1.05
DOCK_WIDTH = 2.8

HEARTH_POS = Vector((6.0, -8.0, 3.20))
LIGHTHOUSE_POS = Vector((14.0, -14.0, 6.50))
PORCH_DIR = Vector((-0.85, 0.52, 0.0)).normalized()  # Faces WNW toward arriving path, dock & bay
MARA_POS = Vector((11.4, -11.6, 6.55))
ROWBOAT_POS = Vector((1.8, 14.3, -0.18))

# Winding Stone Cliff Path control waypoints (x_b, y_b, z_b)
PATH_WAYPOINTS = [
    Vector((-2.0,  1.0, 0.98)),   # P0: Dock landward entrance
    Vector(( 0.3, -2.0, 1.48)),   # P1: Upper crescent sand
    Vector(( 3.0, -5.2, 2.35)),   # P2: Lower cliff slope
    Vector(( 6.0, -8.0, 3.20)),   # P3: Hearthside Nook terrace
    Vector(( 5.2, -11.8, 4.10)),  # P4: Cozy hillside curve
    Vector(( 7.6, -14.8, 5.05)),  # P5: Scenic mid-cliff turn
    Vector(( 9.7, -12.8, 5.95)),  # P6: Plateau ascent
    Vector((10.6, -10.9, 6.48)),  # P7: Lighthouse Porch arrival
]


# ---------------------------------------------------------------------------
# Coordinate Conversion (Blender Z-up -> Bevy Y-up)
# ---------------------------------------------------------------------------
def b2g(v):
    """Convert Blender (x_b, y_b, z_b) to Bevy glTF Y-up (x_g, y_g, z_g)."""
    return [round(float(v[0]), 4), round(float(v[2]), 4), round(float(-v[1]), 4)]


def b2g_dir(v):
    u = Vector(v).normalized()
    return [round(float(u.x), 5), round(float(u.z), 5), round(float(-u.y), 5)]


# ---------------------------------------------------------------------------
# Deterministic Math & Terrain Height Function (100% preserved contract!)
# ---------------------------------------------------------------------------
def clamp(x, lo, hi):
    return lo if x < lo else (hi if x > hi else x)


def smoothstep(edge0, edge1, x):
    if edge1 == edge0:
        return 0.0 if x < edge0 else 1.0
    t = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def hash2(ix, iy):
    n = math.sin(ix * 127.1 + iy * 311.7 + 19.31) * 43758.5453123
    return n - math.floor(n)


def value_noise2(x, y):
    ix = math.floor(x)
    iy = math.floor(y)
    fx = x - ix
    fy = y - iy
    ux = fx * fx * (3.0 - 2.0 * fx)
    uy = fy * fy * (3.0 - 2.0 * fy)
    a = hash2(ix, iy)
    b = hash2(ix + 1, iy)
    c = hash2(ix, iy + 1)
    d = hash2(ix + 1, iy + 1)
    return (a * (1.0 - ux) + b * ux) * (1.0 - uy) + (c * (1.0 - ux) + d * ux) * uy


def fbm2(x, y, octaves=4):
    val = 0.0
    amp = 0.5
    freq = 1.0
    for _ in range(octaves):
        val += amp * (value_noise2(x * freq, y * freq) * 2.0 - 1.0)
        freq *= 2.03
        amp *= 0.5
    return val


def catmull_rom(p0, p1, p2, p3, t):
    t2 = t * t
    t3 = t2 * t
    return 0.5 * (
        (2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3
    )


def sample_path_dense(samples_per_seg=18):
    pts = []
    n = len(PATH_WAYPOINTS)
    for i in range(n - 1):
        p0 = PATH_WAYPOINTS[max(0, i - 1)]
        p1 = PATH_WAYPOINTS[i]
        p2 = PATH_WAYPOINTS[i + 1]
        p3 = PATH_WAYPOINTS[min(n - 1, i + 2)]
        steps = samples_per_seg if i < n - 2 else samples_per_seg + 1
        for s in range(steps):
            t = s / float(samples_per_seg)
            pts.append(catmull_rom(p0, p1, p2, p3, t))
    return pts


PATH_SAMPLES = sample_path_dense(18)


def closest_path_info(x, y):
    best_d2 = 1e9
    best_z = 0.0
    for i in range(len(PATH_SAMPLES) - 1):
        a = PATH_SAMPLES[i]
        b = PATH_SAMPLES[i + 1]
        abx = b.x - a.x
        aby = b.y - a.y
        ab_len2 = abx * abx + aby * aby
        if ab_len2 < 1e-8:
            t = 0.0
        else:
            t = clamp(((x - a.x) * abx + (y - a.y) * aby) / ab_len2, 0.0, 1.0)
        px = a.x + abx * t
        py = a.y + aby * t
        d2 = (x - px) ** 2 + (y - py) ** 2
        if d2 < best_d2:
            best_d2 = d2
            best_z = a.z + (b.z - a.z) * t
    return math.sqrt(best_d2), best_z


def terrain_height(x, y):
    cx = (x + 1.5) / 17.5
    cy = (y - 16.5) / 17.0
    cove_r = math.sqrt(cx * cx + cy * cy)

    open_sea = smoothstep(5.0, 26.0, y) * (1.0 - smoothstep(14.0, 26.0, abs(x + 1.0)))
    base = -3.4 + 4.9 * smoothstep(0.62, 1.18, cove_r)

    beach_band = (1.0 - smoothstep(12.0, 21.0, abs(x + 1.0))) * (1.0 - smoothstep(4.5, 11.0, abs(y + 1.5)))
    beach_target = 0.85 - 0.16 * (y - 1.2)
    base = base * (1.0 - 0.55 * beach_band) + beach_target * (0.55 * beach_band)

    west_wall = smoothstep(-11.0, -25.0, x) * (1.0 - smoothstep(14.0, 28.0, y))
    south_wall = smoothstep(-13.0, -28.0, y)
    east_wall = smoothstep(8.5, 22.0, x) * (1.0 - smoothstep(6.0, 22.0, y))

    cliff_mask = clamp(max(west_wall, south_wall, east_wall) + 0.35 * (west_wall * south_wall + east_wall * south_wall), 0.0, 1.35)

    macro_n = fbm2(x * 0.045, y * 0.045, octaves=4)
    detail_n = fbm2(x * 0.14 + 7.3, y * 0.14 - 4.1, octaves=3)

    cliff_h = cliff_mask * (9.2 + 2.4 * macro_n)
    terrace = math.sin(cliff_h * 1.45) * 0.24 * smoothstep(2.0, 6.0, cliff_h)

    h = base + cliff_h + terrace + detail_n * (0.28 + 0.45 * cliff_mask)

    sea_depth = -3.6 + 0.35 * macro_n
    h = h * (1.0 - open_sea) + sea_depth * open_sea

    far_north = smoothstep(22.0, 34.0, y)
    h = h * (1.0 - far_north) + (-3.8 + 0.25 * macro_n) * far_north

    # Grounded feature pads
    d_dock = math.hypot(x - (-2.0), y - 1.0)
    w_dock = 1.0 - smoothstep(1.8, 4.5, d_dock)
    h = h * (1.0 - w_dock) + 0.98 * w_dock

    if y > 2.2:
        d_chan = abs(x - (-0.8))
        w_chan = (1.0 - smoothstep(4.0, 9.5, d_chan)) * smoothstep(2.2, 7.5, y)
        chan_z = -0.3 - 2.3 * smoothstep(3.0, 14.0, y)
        h = h * (1.0 - w_chan) + min(h, chan_z) * w_chan

    d_hearth = math.hypot(x - HEARTH_POS.x, y - HEARTH_POS.y)
    w_hearth = 1.0 - smoothstep(2.4, 5.4, d_hearth)
    h = h * (1.0 - w_hearth) + HEARTH_POS.z * w_hearth

    d_lh = math.hypot(x - LIGHTHOUSE_POS.x, y - LIGHTHOUSE_POS.y)
    d_porch = math.hypot(x - MARA_POS.x, y - MARA_POS.y)
    d_plat = min(d_lh, d_porch + 1.5)
    w_plat = 1.0 - smoothstep(4.2, 8.8, d_plat)
    h = h * (1.0 - w_plat) + LIGHTHOUSE_POS.z * w_plat

    p_dist, p_z = closest_path_info(x, y)
    w_path = 1.0 - smoothstep(1.35, 3.6, p_dist)
    h = h * (1.0 - w_path) + p_z * w_path

    return float(h)


def terrain_normal(x, y, eps=0.35):
    hx1 = terrain_height(x + eps, y)
    hx0 = terrain_height(x - eps, y)
    hy1 = terrain_height(x, y + eps)
    hy0 = terrain_height(x, y - eps)
    return Vector((-(hx1 - hx0) / (2.0 * eps), -(hy1 - hy0) / (2.0 * eps), 1.0)).normalized()


# ---------------------------------------------------------------------------
# Scene & Collection Helpers
# ---------------------------------------------------------------------------
def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def get_or_create_collection(name, parent=None):
    if name in bpy.data.collections:
        return bpy.data.collections[name]
    col = bpy.data.collections.new(name)
    if parent is None:
        bpy.context.scene.collection.children.link(col)
    else:
        parent.children.link(col)
    return col


def link_obj(obj, col):
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)


def set_smooth(mesh, smooth=True):
    mesh.polygons.foreach_set("use_smooth", [smooth] * len(mesh.polygons))
    mesh.update()


def assign_box_uvs(bm, scale=0.5):
    """Assign clean triplanar box-projected UVs to every face in a bmesh."""
    uv_layer = bm.loops.layers.uv.verify()
    for f in bm.faces:
        n = f.normal
        ax, ay, az = abs(n.x), abs(n.y), abs(n.z)
        for loop in f.loops:
            p = loop.vert.co
            if az >= ax and az >= ay:
                u, v = p.x * scale, p.y * scale
            elif ax >= ay and ax >= az:
                u, v = p.y * scale, p.z * scale
            else:
                u, v = p.x * scale, p.z * scale
            loop[uv_layer].uv = (u, v)


def assign_cylindrical_uvs(bm, center_xy, radius_scale=1.0, z_scale=0.35):
    """Assign seamless cylindrical UVs around a vertical axis (for lighthouse tower/plinth)."""
    uv_layer = bm.loops.layers.uv.verify()
    cx, cy = center_xy
    for f in bm.faces:
        # Handle seam wrapping cleanly per face
        angs = [math.atan2(l.vert.co.y - cy, l.vert.co.x - cx) for l in f.loops]
        if max(angs) - min(angs) > math.pi:
            angs = [a + 2.0 * math.pi if a < 0 else a for a in angs]
        for l, a in zip(f.loops, angs):
            u = (a / (2.0 * math.pi)) * radius_scale
            v = l.vert.co.z * z_scale
            l[uv_layer].uv = (u, v)


# ---------------------------------------------------------------------------
# Poly Haven Optimized Asset Prototype Loader (Shared Mesh Instancing!)
# ---------------------------------------------------------------------------
PROTOS = {}


def load_proto_mesh(name):
    """Load an optimized Poly Haven .glb ONCE and return its bpy.types.Mesh for zero-cost instancing."""
    if name in PROTOS:
        return PROTOS[name]
    path = os.path.join(OPT_MODELS, f"{name}.glb")
    assert os.path.exists(path), f"Missing optimized prototype {path} — run prepare_polyhaven_cache.py first!"

    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new_objs = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new_objs if o.type == 'MESH']
    assert len(meshes) >= 1, f"No mesh found in {path}"

    # Bake any root glTF transform into mesh data and remove temporary import objects
    proto_obj = meshes[0]
    mw = proto_obj.matrix_world.copy()
    mesh_data = proto_obj.data
    if mw != Matrix.Identity(4):
        mesh_data.transform(mw)
        mesh_data.update()
    mesh_data.name = f"Proto_{name}"

    # Ensure foliage, lantern, barrel & bench materials look photorealistic in both Cycles & WebGL2!
    for mat in mesh_data.materials:
        if mat is None:
            continue
        mlow = mat.name.lower()
        if "needles" in mlow or "twig" in mlow:
            mat.blend_method = 'CLIP'
            if hasattr(mat, "alpha_threshold"):
                mat.alpha_threshold = 0.35
            mat.use_backface_culling = False
        elif "glass" in mlow and "lantern" in mlow:
            if mat.use_nodes and mat.node_tree:
                for n in mat.node_tree.nodes:
                    if n.type == 'BSDF_PRINCIPLED':
                        n.inputs["Base Color"].default_value = (1.0, 0.88, 0.65, 1.0)
                        n.inputs["Roughness"].default_value = 0.08
                        if "Alpha" in n.inputs:
                            n.inputs["Alpha"].default_value = 0.28
                        if "Transmission Weight" in n.inputs:
                            n.inputs["Transmission Weight"].default_value = 0.82
                        n.inputs["Emission Color"].default_value = (1.0, 0.68, 0.25, 1.0)
                        n.inputs["Emission Strength"].default_value = 2.0
            mat.blend_method = 'BLEND'
        elif "barrel" in mlow:
            # Weather the bright cherry-red oil drum into a salt-weathered dark maritime charcoal/bronze drum!
            if mat.use_nodes and mat.node_tree:
                nt = mat.node_tree
                bsdf = next((n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'), None)
                if bsdf and bsdf.inputs["Base Color"].is_linked:
                    src_sock = bsdf.inputs["Base Color"].links[0].from_socket
                    hsv = nt.nodes.new("ShaderNodeHueSaturation")
                    hsv.inputs["Hue"].default_value = 0.54
                    hsv.inputs["Saturation"].default_value = 0.22
                    hsv.inputs["Value"].default_value = 0.28
                    nt.links.new(src_sock, hsv.inputs["Color"])
                    nt.links.new(hsv.outputs["Color"], bsdf.inputs["Base Color"])
        elif "bench" in mlow:
            # Mellow the bench paint gently into weathered coastal cedar/driftwood tone
            if mat.use_nodes and mat.node_tree:
                nt = mat.node_tree
                bsdf = next((n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'), None)
                if bsdf and bsdf.inputs["Base Color"].is_linked:
                    src_sock = bsdf.inputs["Base Color"].links[0].from_socket
                    hsv = nt.nodes.new("ShaderNodeHueSaturation")
                    hsv.inputs["Saturation"].default_value = 0.62
                    hsv.inputs["Value"].default_value = 0.72
                    nt.links.new(src_sock, hsv.inputs["Color"])
                    nt.links.new(hsv.outputs["Color"], bsdf.inputs["Base Color"])
        elif "fern" in mlow or "grass" in mlow:
            mat.use_backface_culling = False
            if mat.use_nodes and mat.node_tree:
                for n in mat.node_tree.nodes:
                    if n.type == 'BSDF_PRINCIPLED':
                        n.inputs["Roughness"].default_value = 0.68
            mat.blend_method = 'OPAQUE'

    for o in new_objs:
        bpy.data.objects.remove(o, do_unlink=True)

    PROTOS[name] = mesh_data
    return mesh_data


def spawn_instance(proto_name, obj_name, col, loc, rot_euler=(0, 0, 0), scale=(1, 1, 1)):
    """Create a lightweight shared-mesh instance of a Poly Haven prototype."""
    mesh = load_proto_mesh(proto_name)
    obj = bpy.data.objects.new(obj_name, mesh)
    obj.location = Vector(loc)
    obj.rotation_euler = Euler(rot_euler, 'XYZ')
    if isinstance(scale, (int, float)):
        obj.scale = Vector((scale, scale, scale))
    else:
        obj.scale = Vector(scale)
    link_obj(obj, col)
    return obj


# ---------------------------------------------------------------------------
# PBR Material Library (Real Poly Haven 1K Textures + Architectural Shaders)
# ---------------------------------------------------------------------------
MATS = {}


def make_pbr_mat(
    name,
    pack_id,
    uv_scale=(1.0, 1.0),
    tint=None,
    normal_strength=0.95,
    roughness_mult=1.0,
    use_vcol_mul=False,
):
    """Build a real glTF-native PBR material using compact Poly Haven diffuse + nor_gl + arm.jpg."""
    if name in MATS:
        return MATS[name]
    pack_dir = os.path.join(OPT_TEXTURES, pack_id)
    diff_path = os.path.join(pack_dir, "diffuse.jpg")
    nor_path = os.path.join(pack_dir, "nor_gl.jpg")
    arm_path = os.path.join(pack_dir, "arm.jpg")

    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (640, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (300, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    # UV Mapping
    tc = nt.nodes.new("ShaderNodeTexCoord")
    tc.location = (-860, 0)
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.location = (-640, 0)
    mp.inputs["Scale"].default_value = (uv_scale[0], uv_scale[1], 1.0)
    nt.links.new(tc.outputs["UV"], mp.inputs["Vector"])

    # Diffuse
    t_diff = nt.nodes.new("ShaderNodeTexImage")
    t_diff.location = (-360, 220)
    t_diff.image = bpy.data.images.load(diff_path, check_existing=True)
    color_out = t_diff.outputs["Color"]
    nt.links.new(mp.outputs["Vector"], t_diff.inputs["Vector"])

    if tint is not None:
        m_tint = nt.nodes.new("ShaderNodeMix")
        m_tint.data_type = 'RGBA'
        m_tint.blend_type = 'MULTIPLY'
        m_tint.inputs["Factor"].default_value = 1.0
        m_tint.inputs["B"].default_value = (*tint[:3], 1.0)
        m_tint.location = (-60, 220)
        nt.links.new(color_out, m_tint.inputs["A"])
        color_out = m_tint.outputs["Result"]

    if use_vcol_mul:
        vcol = nt.nodes.new("ShaderNodeVertexColor")
        vcol.layer_name = "Col"
        vcol.location = (-280, 420)
        m_vc = nt.nodes.new("ShaderNodeMix")
        m_vc.data_type = 'RGBA'
        m_vc.blend_type = 'MULTIPLY'
        m_vc.inputs["Factor"].default_value = 1.0
        m_vc.location = (80, 240)
        nt.links.new(color_out, m_vc.inputs["A"])
        nt.links.new(vcol.outputs["Color"], m_vc.inputs["B"])
        color_out = m_vc.outputs["Result"]

    nt.links.new(color_out, bsdf.inputs["Base Color"])

    # ARM (R=AO, G=Roughness, B=Metallic)
    t_arm = nt.nodes.new("ShaderNodeTexImage")
    t_arm.location = (-360, -40)
    t_arm.image = bpy.data.images.load(arm_path, check_existing=True)
    t_arm.image.colorspace_settings.name = 'Non-Color'
    nt.links.new(mp.outputs["Vector"], t_arm.inputs["Vector"])

    sep = nt.nodes.new("ShaderNodeSeparateColor")
    sep.location = (-100, -40)
    nt.links.new(t_arm.outputs["Color"], sep.inputs["Color"])

    if abs(roughness_mult - 1.0) > 1e-3:
        rmul = nt.nodes.new("ShaderNodeMath")
        rmul.operation = 'MULTIPLY'
        rmul.use_clamp = True
        rmul.inputs[1].default_value = roughness_mult
        rmul.location = (90, -40)
        nt.links.new(sep.outputs["Green"], rmul.inputs[0])
        nt.links.new(rmul.outputs["Value"], bsdf.inputs["Roughness"])
    else:
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])

    # Normal Map
    t_nor = nt.nodes.new("ShaderNodeTexImage")
    t_nor.location = (-360, -320)
    t_nor.image = bpy.data.images.load(nor_path, check_existing=True)
    t_nor.image.colorspace_settings.name = 'Non-Color'
    nt.links.new(mp.outputs["Vector"], t_nor.inputs["Vector"])

    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.location = (20, -320)
    nmap.inputs["Strength"].default_value = normal_strength
    nt.links.new(t_nor.outputs["Color"], nmap.inputs["Color"])
    nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])

    MATS[name] = mat
    return mat


def make_mat(
    name,
    base_color=(0.5, 0.5, 0.5, 1.0),
    roughness=0.75,
    metallic=0.0,
    emission_color=None,
    emission_strength=0.0,
    bump_scale=0.0,
    bump_strength=0.0,
    transmission=0.0,
    ior=1.45,
    coat=0.0,
    alpha=1.0,
):
    if name in MATS:
        return MATS[name]
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (420, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (100, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    bsdf.inputs["Base Color"].default_value = base_color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["IOR"].default_value = ior
    if "Transmission Weight" in bsdf.inputs:
        bsdf.inputs["Transmission Weight"].default_value = transmission
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
    if "Alpha" in bsdf.inputs:
        bsdf.inputs["Alpha"].default_value = alpha
        if alpha < 0.99:
            mat.blend_method = 'BLEND'

    if emission_color is not None and emission_strength > 0.0:
        bsdf.inputs["Emission Color"].default_value = (*emission_color[:3], 1.0)
        bsdf.inputs["Emission Strength"].default_value = emission_strength

    if bump_scale > 0.0 and bump_strength > 0.0:
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = bump_scale
        noise.inputs["Detail"].default_value = 5.0
        noise.inputs["Roughness"].default_value = 0.65
        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = bump_strength
        bump.inputs["Distance"].default_value = 0.04
        nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])
        nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    MATS[name] = mat
    return mat


def build_materials():
    # --- Real Poly Haven 1K PBR Surface Packs ---
    make_pbr_mat("PBR_Beach", "aerial_beach_01", uv_scale=(1.0, 1.0), tint=(0.94, 0.90, 0.84), normal_strength=0.95, use_vcol_mul=True)
    make_pbr_mat("PBR_GrassRock", "aerial_grass_rock", uv_scale=(1.0, 1.0), tint=(0.88, 0.92, 0.84), normal_strength=1.05, use_vcol_mul=True)
    make_pbr_mat("PBR_CliffRock", "coast_land_rocks_01", uv_scale=(1.0, 1.0), tint=(0.92, 0.86, 0.82), normal_strength=1.15, use_vcol_mul=True)

    make_pbr_mat("PBR_DockPlanks", "brown_planks_07", uv_scale=(1.0, 1.0), tint=(0.90, 0.86, 0.82), normal_strength=1.0)
    make_pbr_mat("PBR_DarkTimber", "brown_planks_07", uv_scale=(1.0, 1.0), tint=(0.48, 0.42, 0.36), normal_strength=0.95)
    make_pbr_mat("PBR_StoneSlates", "castle_wall_slates", uv_scale=(1.0, 1.0), tint=(0.88, 0.86, 0.84), normal_strength=1.10)
    make_pbr_mat("PBR_LighthouseStucco", "beige_wall_001", uv_scale=(1.0, 1.0), tint=(0.92, 0.88, 0.82), normal_strength=0.95)

    # --- Architectural & Fine Accent Materials ---
    make_mat("Trim_Terracotta", base_color=(0.40, 0.21, 0.14, 1.0), roughness=0.82, bump_scale=8.0, bump_strength=0.14)
    make_mat("Roof_SlateShingle", base_color=(0.14, 0.13, 0.14, 1.0), roughness=0.78, bump_scale=14.0, bump_strength=0.22)
    make_mat("Copper_Patina", base_color=(0.16, 0.36, 0.31, 1.0), roughness=0.46, metallic=0.74, bump_scale=9.0, bump_strength=0.12)
    make_mat("Iron_Forged", base_color=(0.05, 0.055, 0.062, 1.0), roughness=0.44, metallic=0.88, bump_scale=18.0, bump_strength=0.08)
    make_mat("Brass_Aged", base_color=(0.68, 0.48, 0.20, 1.0), roughness=0.32, metallic=0.90)
    make_mat("Rope_Hemp", base_color=(0.38, 0.29, 0.18, 1.0), roughness=0.94, bump_scale=28.0, bump_strength=0.25)

    # --- Glass & Warm Natural Emissives (Balanced — NO blown-out flat white!) ---
    make_mat("Glass_WindowPane", base_color=(0.16, 0.20, 0.24, 1.0), roughness=0.06, ior=1.50, transmission=0.84, alpha=0.28)
    make_mat("Glass_LanternRoom", base_color=(0.76, 0.84, 0.90, 1.0), roughness=0.05, ior=1.48, transmission=0.88, alpha=0.26)
    make_mat("Emissive_WindowInterior", base_color=(0.95, 0.66, 0.34, 1.0), roughness=0.45, emission_color=(1.0, 0.60, 0.22), emission_strength=2.6)
    make_mat("Emissive_Filament", base_color=(1.0, 0.82, 0.46, 1.0), roughness=0.15, emission_color=(1.0, 0.68, 0.24), emission_strength=16.0)
    make_mat("Emissive_Fresnel", base_color=(1.0, 0.88, 0.56, 1.0), roughness=0.12, metallic=0.2, emission_color=(1.0, 0.74, 0.30), emission_strength=18.0)
    make_mat("Emissive_Embers", base_color=(0.95, 0.30, 0.06, 1.0), roughness=0.72, emission_color=(1.0, 0.30, 0.05), emission_strength=11.0)
    make_mat("Charred_Log", base_color=(0.07, 0.05, 0.04, 1.0), roughness=0.94, bump_scale=16.0, bump_strength=0.26)
    make_mat("SeaGlass_Bottle", base_color=(0.24, 0.62, 0.58, 1.0), roughness=0.10, transmission=0.76, ior=1.52, alpha=0.78)

    # --- Realistic Coastal Keeper Mara Materials (Matte, grounded linear tones — NO glowing egg face!) ---
    make_mat("Mara_Skin", base_color=(0.54, 0.36, 0.26, 1.0), roughness=0.66, bump_scale=45.0, bump_strength=0.03)
    make_mat("Mara_Brows", base_color=(0.14, 0.08, 0.05, 1.0), roughness=0.75)
    make_mat("Mara_Lips", base_color=(0.44, 0.24, 0.19, 1.0), roughness=0.58)
    make_mat("Mara_Hair", base_color=(0.11, 0.065, 0.042, 1.0), roughness=0.56, bump_scale=34.0, bump_strength=0.12)
    make_mat("Mara_Coat", base_color=(0.42, 0.15, 0.085, 1.0), roughness=0.90, bump_scale=36.0, bump_strength=0.18)
    make_mat("Mara_CoatBelt", base_color=(0.10, 0.06, 0.038, 1.0), roughness=0.54)
    make_mat("Mara_Scarf", base_color=(0.66, 0.58, 0.46, 1.0), roughness=0.92, bump_scale=32.0, bump_strength=0.16)
    make_mat("Mara_Trousers", base_color=(0.08, 0.10, 0.14, 1.0), roughness=0.86, bump_scale=30.0, bump_strength=0.10)
    make_mat("Mara_Boots", base_color=(0.10, 0.058, 0.035, 1.0), roughness=0.50, bump_scale=22.0, bump_strength=0.08)
    make_mat("Mara_Mug", base_color=(0.16, 0.18, 0.20, 1.0), roughness=0.34, coat=0.35)
    make_mat("Mara_Tea", base_color=(0.35, 0.16, 0.06, 1.0), roughness=0.12, emission_color=(0.9, 0.48, 0.16), emission_strength=0.45)


# ---------------------------------------------------------------------------
# Mesh Building Helpers
# ---------------------------------------------------------------------------
def add_box(bm, center, size, rot=Matrix.Identity(4), mat_idx=0, bevel=0.0):
    m = Matrix.Translation(center) @ rot @ Matrix.Diagonal((size[0], size[1], size[2], 1.0))
    ret = bmesh.ops.create_cube(bm, size=1.0, matrix=m)
    verts = ret["verts"]
    faces = list({f for v in verts for f in v.link_faces})
    for f in faces:
        f.material_index = mat_idx
    if bevel > 0.0:
        edges = list({e for f in faces for e in f.edges})
        bmesh.ops.bevel(bm, geom=edges, offset=bevel, segments=1, affect='EDGES')
    return verts


def add_cylinder(bm, p0, p1, r0, r1=None, segs=12, mat_idx=0, cap=True):
    if r1 is None:
        r1 = r0
    v0 = Vector(p0)
    v1 = Vector(p1)
    axis = v1 - v0
    length = axis.length
    if length < 1e-6:
        return []
    mid = (v0 + v1) * 0.5
    q = Vector((0, 0, 1)).rotation_difference(axis.normalized())
    m = Matrix.Translation(mid) @ q.to_matrix().to_4x4()
    ret = bmesh.ops.create_cone(
        bm,
        cap_ends=cap,
        cap_tris=False,
        segments=segs,
        radius1=r0,
        radius2=r1,
        depth=length,
        matrix=m,
    )
    verts = ret["verts"]
    for f in {f for v in verts for f in v.link_faces}:
        f.material_index = mat_idx
    return verts


def add_uv_sphere(bm, center, radius, scale=(1, 1, 1), segs=14, rings=10, mat_idx=0, rot=Matrix.Identity(4)):
    m = Matrix.Translation(center) @ rot @ Matrix.Diagonal((scale[0], scale[1], scale[2], 1.0))
    ret = bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=radius, matrix=m)
    verts = ret["verts"]
    for f in {f for v in verts for f in v.link_faces}:
        f.material_index = mat_idx
    return verts


def spawn_real_lantern(col, name, anchor_pos, scale=2.1, standing=False, yaw=0.0):
    """
    Place a real Poly Haven Lantern_01 instance + glowing tungsten filament bulb inside!
    Lantern_01 has local Z in [-0.29, 0.0] (origin at top hanging ring!).
    Returns world-space bulb center position.
    """
    p = Vector(anchor_pos)
    if standing:
        loc = p + Vector((0.0, 0.0, 0.29 * scale))
    else:
        loc = p
    spawn_instance("Lantern_01", name, col, loc=loc, rot_euler=(0.0, 0.0, yaw), scale=scale)
    # Lantern glass center sits at local z = -0.195 * scale
    bulb_pos = loc + Vector((0.0, 0.0, -0.195 * scale))

    # Add a tiny warm glowing filament core mesh inside the brass lantern glass
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=8, v_segments=6, radius=0.024 * scale)
    me = bpy.data.meshes.new(f"{name}_Bulb")
    bm.to_mesh(me)
    bm.free()
    set_smooth(me, True)
    me.materials.append(MATS["Emissive_Filament"])
    ob = bpy.data.objects.new(f"{name}_Bulb", me)
    ob.location = bulb_pos
    link_obj(ob, col)
    return bulb_pos


# ---------------------------------------------------------------------------
# 1. Sculpted Cove Terrain with Seamless Blended 2048px Poly Haven PBR!
# ---------------------------------------------------------------------------
def bake_seamless_terrain_pbr(size=100.0, res=2048):
    """
    Composite a seamless 2048x2048 terrain diffuse + normal + roughness PBR pack
    directly from Poly Haven's aerial_beach_01, aerial_grass_rock, and coast_land_rocks_01
    using our exact terrain_height(x, y) & slope — eliminating EVERY jagged face seam
    in both Cycles and Bevy WebGL2!
    """
    import numpy as np
    from PIL import Image

    out_dir = os.path.join(OPT_TEXTURES, "terrain_cove_baked")
    os.makedirs(out_dir, exist_ok=True)
    diff_out = os.path.join(out_dir, "diffuse.jpg")
    nor_out = os.path.join(out_dir, "nor_gl.jpg")
    arm_out = os.path.join(out_dir, "arm.jpg")

    # Sample terrain height & slope on a fast 256x256 grid then bilinear-upsample to 2048x2048
    g_res = 256
    xs = np.linspace(-size * 0.5, size * 0.5, g_res)
    ys = np.linspace(-size * 0.5, size * 0.5, g_res)
    H = np.zeros((g_res, g_res), dtype=np.float32)
    P = np.zeros((g_res, g_res), dtype=np.float32)
    N_jit = np.zeros((g_res, g_res), dtype=np.float32)
    for iy, y in enumerate(ys):
        for ix, x in enumerate(xs):
            H[iy, ix] = terrain_height(float(x), float(y))
            pd, _ = closest_path_info(float(x), float(y))
            P[iy, ix] = pd
            N_jit[iy, ix] = fbm2(float(x) * 0.14, float(y) * 0.14, octaves=2)

    dx = size / float(g_res - 1)
    gy, gx = np.gradient(H, dx, dx)
    nz = 1.0 / np.sqrt(gx * gx + gy * gy + 1.0)
    slope = np.clip(1.0 - nz, 0.0, 1.0)

    def _sstep(e0, e1, v):
        t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0)
        return t * t * (3.0 - 2.0 * t)

    # Smooth organic elevation & slope weights (ZERO hard triangle boundaries!)
    w_beach = 1.0 - _sstep(1.05, 2.35, H + N_jit * 0.45)
    w_rock = _sstep(0.14, 0.34, slope + N_jit * 0.05) * (1.0 - w_beach * 0.85)
    w_grass = np.clip(1.0 - w_beach - w_rock, 0.0, 1.0)
    w_sum = np.maximum(w_beach + w_rock + w_grass, 1e-5)
    w_beach /= w_sum
    w_rock /= w_sum
    w_grass /= w_sum

    # Wet sand darkening below waterline & subtle compacted path warmth
    wet_mask = 1.0 - _sstep(-0.25, 0.50, H)
    path_mask = (1.0 - _sstep(0.75, 2.15, P)) * _sstep(1.1, 1.8, H)

    def upsample_map(arr2d, target):
        # Note: image row 0 is top (v=1 -> y=+size/2), so flip vertically!
        im = Image.fromarray((np.clip(arr2d[::-1, :], 0.0, 1.0) * 255.0).astype(np.uint8), "L")
        im = im.resize((target, target), Image.Resampling.BILINEAR)
        return np.array(im, dtype=np.float32) / 255.0

    def load_tiled(pack, fname, tiles, target):
        im = Image.open(os.path.join(OPT_TEXTURES, pack, fname)).convert("RGB")
        tile_px = max(64, target // tiles)
        im = im.resize((tile_px, tile_px), Image.Resampling.LANCZOS)
        arr = np.array(im, dtype=np.float32) / 255.0
        rep = (target // tile_px) + 2
        tiled = np.tile(arr, (rep, rep, 1))[:target, :target, :]
        return tiled

    # Composite Diffuse (2048x2048)
    wb = upsample_map(w_beach, res)[..., None]
    wg = upsample_map(w_grass, res)[..., None]
    wr = upsample_map(w_rock, res)[..., None]
    wm = upsample_map(wet_mask, res)[..., None]
    pm = upsample_map(path_mask, res)[..., None]

    d_beach = load_tiled("aerial_beach_01", "diffuse.jpg", 14, res) * np.array([0.88, 0.84, 0.78])
    d_grass = load_tiled("aerial_grass_rock", "diffuse.jpg", 14, res) * np.array([0.78, 0.84, 0.74])
    d_rock = load_tiled("coast_land_rocks_01", "diffuse.jpg", 12, res) * np.array([0.82, 0.76, 0.72])
    diff = d_beach * wb + d_grass * wg + d_rock * wr
    # Darken wet sand along water edge & subtly compact dirt along walking path
    diff *= (1.0 - wm * 0.56)
    diff = diff * (1.0 - pm * 0.25) + np.array([0.38, 0.30, 0.22]) * (pm * 0.25)
    Image.fromarray((np.clip(diff, 0.0, 1.0) * 255.0).astype(np.uint8), "RGB").save(diff_out, "JPEG", quality=88, optimize=True)

    # Composite Normal (1024x1024)
    n_res = 1024
    wb_n = upsample_map(w_beach, n_res)[..., None]
    wg_n = upsample_map(w_grass, n_res)[..., None]
    wr_n = upsample_map(w_rock, n_res)[..., None]
    n_beach = load_tiled("aerial_beach_01", "nor_gl.jpg", 14, n_res)
    n_grass = load_tiled("aerial_grass_rock", "nor_gl.jpg", 14, n_res)
    n_rock = load_tiled("coast_land_rocks_01", "nor_gl.jpg", 12, n_res)
    nor = n_beach * wb_n + n_grass * wg_n + n_rock * wr_n
    Image.fromarray((np.clip(nor, 0.0, 1.0) * 255.0).astype(np.uint8), "RGB").save(nor_out, "JPEG", quality=90, optimize=True)

    # Composite ARM (1024x1024) — wet sand gets lower roughness for subtle twilight sheen!
    wm_n = upsample_map(wet_mask, n_res)
    a_beach = load_tiled("aerial_beach_01", "arm.jpg", 14, n_res)
    a_grass = load_tiled("aerial_grass_rock", "arm.jpg", 14, n_res)
    a_rock = load_tiled("coast_land_rocks_01", "arm.jpg", 12, n_res)
    arm = a_beach * wb_n + a_grass * wg_n + a_rock * wr_n
    arm[..., 1] = arm[..., 1] * (1.0 - wm_n * 0.65) + 0.16 * (wm_n * 0.65)
    Image.fromarray((np.clip(arm, 0.0, 1.0) * 255.0).astype(np.uint8), "RGB").save(arm_out, "JPEG", quality=85, optimize=True)
    return "terrain_cove_baked"


def build_terrain(col):
    size = 100.0
    segs = 96

    pack_id = bake_seamless_terrain_pbr(size=size, res=2048)
    terrain_mat = make_pbr_mat(
        "PBR_Terrain_Seamless",
        pack_id,
        uv_scale=(1.0, 1.0),
        normal_strength=1.15,
        use_vcol_mul=False,
    )

    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    verts_grid = []
    for iy in range(segs + 1):
        row = []
        y = -size * 0.5 + size * iy / segs
        for ix in range(segs + 1):
            x = -size * 0.5 + size * ix / segs
            z = terrain_height(x, y)
            row.append(bm.verts.new((x, y, z)))
        verts_grid.append(row)

    for iy in range(segs):
        for ix in range(segs):
            v00 = verts_grid[iy][ix]
            v10 = verts_grid[iy][ix + 1]
            v11 = verts_grid[iy + 1][ix + 1]
            v01 = verts_grid[iy + 1][ix]
            f = bm.faces.new((v00, v10, v11, v01))
            f.material_index = 0
            for loop in f.loops:
                p = loop.vert.co
                u = (p.x + size * 0.5) / size
                v = (p.y + size * 0.5) / size
                loop[uv_layer].uv = (u, v)

    mesh = bpy.data.meshes.new("TwinmoonCove_Terrain")
    bm.to_mesh(mesh)
    bm.free()
    set_smooth(mesh, True)
    mesh.materials.append(terrain_mat)

    obj = bpy.data.objects.new("TwinmoonCove_Terrain", mesh)
    link_obj(obj, col)
    return obj


# ---------------------------------------------------------------------------
# 2. The Lantern Dock (Real brown_planks_07 PBR + Real Lantern_01 & Barrel_01!)
# ---------------------------------------------------------------------------
def build_lantern_dock(col, lanterns_out):
    bm_planks = bmesh.new()
    bm_struct = bmesh.new()

    y = DOCK_Y_START
    plank_w = DOCK_WIDTH
    plank_d = 0.22
    plank_gap = 0.035
    plank_thick = 0.075

    while y <= DOCK_Y_END:
        jitter_z = RNG.uniform(-0.006, 0.006)
        jitter_x = RNG.uniform(-0.018, 0.018)
        pitch = RNG.uniform(-0.012, 0.012)
        roll = RNG.uniform(-0.010, 0.010)
        rot = Euler((pitch, roll, RNG.uniform(-0.006, 0.006)), 'XYZ').to_matrix().to_4x4()
        w_var = plank_w + RNG.uniform(-0.05, 0.05)
        add_box(
            bm_planks,
            Vector((DOCK_X + jitter_x, y, DOCK_Z - plank_thick * 0.5 + jitter_z)),
            (w_var, plank_d, plank_thick),
            rot=rot,
            mat_idx=0,
            bevel=0.007,
        )
        y += plank_d + plank_gap

    # Gentle shore transition planks at landward end
    for step_i, sy in enumerate([DOCK_Y_START - 0.26, DOCK_Y_START - 0.52]):
        sz = DOCK_Z - 0.055 * (step_i + 1)
        add_box(
            bm_planks,
            Vector((DOCK_X, sy, sz - 0.035)),
            (plank_w - 0.14, 0.24, 0.07),
            mat_idx=0,
            bevel=0.007,
        )

    assign_box_uvs(bm_planks, scale=0.42)
    mesh_planks = bpy.data.meshes.new("LanternDock_Planks")
    bm_planks.to_mesh(mesh_planks)
    bm_planks.free()
    set_smooth(mesh_planks, False)
    mesh_planks.materials.append(MATS["PBR_DockPlanks"])
    obj_planks = bpy.data.objects.new("LanternDock_Planks", mesh_planks)
    link_obj(obj_planks, col)

    # Under-deck longitudinal stringers, crossbeams, timber pilings & bollards
    # Mats: 0=PBR_DarkTimber, 1=Iron_Forged, 2=Rope_Hemp
    dock_len = (DOCK_Y_END - DOCK_Y_START) + 0.4
    dock_mid_y = (DOCK_Y_START + DOCK_Y_END) * 0.5
    for sx in [-1.05, 0.0, 1.05]:
        add_box(bm_struct, Vector((DOCK_X + sx, dock_mid_y, DOCK_Z - 0.16)), (0.16, dock_len, 0.18), mat_idx=0)

    piling_ys = [2.2, 5.0, 7.8, 10.6, 13.4, 16.0]
    for i, py in enumerate(piling_ys):
        add_box(bm_struct, Vector((DOCK_X, py, DOCK_Z - 0.26)), (DOCK_WIDTH + 0.28, 0.18, 0.18), mat_idx=0)
        for side in [-1.0, 1.0]:
            px = DOCK_X + side * (DOCK_WIDTH * 0.5 + 0.06)
            is_bollard = i in (1, 3, 5)
            top_z = DOCK_Z + (0.50 if is_bollard else 0.16)
            add_cylinder(bm_struct, (px, py, -4.2), (px, py, top_z), 0.14, 0.125, segs=12, mat_idx=0)
            add_uv_sphere(bm_struct, (px, py, top_z), 0.125, scale=(1, 1, 0.45), segs=12, rings=6, mat_idx=0)
            if is_bollard:
                for rz in [DOCK_Z + 0.14, DOCK_Z + 0.21, DOCK_Z + 0.28]:
                    add_cylinder(bm_struct, (px, py, rz - 0.03), (px, py, rz + 0.03), 0.15, 0.15, segs=12, mat_idx=2)

    # 4 Forged Dark-Iron & Timber Dock Lantern Posts hanging REAL Poly Haven Lantern_01!
    lantern_posts = [
        (DOCK_X - DOCK_WIDTH * 0.5 - 0.04, 3.6, +1.0),
        (DOCK_X + DOCK_WIDTH * 0.5 + 0.04, 7.8, -1.0),
        (DOCK_X - DOCK_WIDTH * 0.5 - 0.04, 11.8, +1.0),
        (DOCK_X + DOCK_WIDTH * 0.5 + 0.04, 15.6, -1.0),
    ]
    for idx, (px, py, inward) in enumerate(lantern_posts):
        post_base = Vector((px, py, DOCK_Z - 0.45))
        post_top = Vector((px, py, DOCK_Z + 2.62))
        add_cylinder(bm_struct, post_base, post_top, 0.088, 0.068, segs=10, mat_idx=0)
        add_box(bm_struct, Vector((px, py, DOCK_Z + 0.08)), (0.22, 0.22, 0.16), mat_idx=0)
        # Forged iron bracket cap & graceful arched hook arm
        add_cylinder(bm_struct, post_top - Vector((0, 0, 0.08)), post_top + Vector((0, 0, 0.10)), 0.082, 0.045, segs=8, mat_idx=1)
        arm_pts = [
            Vector((px, py, DOCK_Z + 2.45)),
            Vector((px + inward * 0.26, py, DOCK_Z + 2.66)),
            Vector((px + inward * 0.60, py, DOCK_Z + 2.66)),
            Vector((px + inward * 0.78, py, DOCK_Z + 2.48)),
        ]
        for a, b in zip(arm_pts[:-1], arm_pts[1:]):
            add_cylinder(bm_struct, a, b, 0.024, 0.020, segs=7, mat_idx=1)
        # Iron scroll diagonal brace
        add_cylinder(
            bm_struct,
            Vector((px, py, DOCK_Z + 1.98)),
            Vector((px + inward * 0.42, py, DOCK_Z + 2.58)),
            0.018,
            0.018,
            segs=6,
            mat_idx=1,
        )
        # Short chain + REAL Poly Haven Lantern_01 (scaled 2.15 -> ~0.62m nautical brass lantern!)
        hook_pt = arm_pts[-1] - Vector((0, 0, 0.12))
        add_cylinder(bm_struct, arm_pts[-1], hook_pt, 0.010, 0.010, segs=6, mat_idx=1)
        bulb = spawn_real_lantern(col, f"Dock_Lantern_{idx + 1}", hook_pt, scale=2.15, standing=False, yaw=RNG.uniform(0, 6.28))
        lanterns_out.append({
            "name": f"dock_lantern_{idx + 1}",
            "pos_b": bulb,
            "color": [1.0, 0.68, 0.28],
            "intensity": 55.0,
            "radius": 0.16,
        })

    assign_box_uvs(bm_struct, scale=0.45)
    mesh_struct = bpy.data.meshes.new("LanternDock_Structure")
    bm_struct.to_mesh(mesh_struct)
    bm_struct.free()
    set_smooth(mesh_struct, True)
    for m_name in ["PBR_DarkTimber", "Iron_Forged", "Rope_Hemp"]:
        mesh_struct.materials.append(MATS[m_name])
    obj_struct = bpy.data.objects.new("LanternDock_Structure", mesh_struct)
    link_obj(obj_struct, col)

    # Nautical Barrel_01 clusters on the dock edge (clear of walking center!)
    spawn_instance("Barrel_01", "Dock_Barrel_1", col, loc=(DOCK_X - 1.02, 4.45, DOCK_Z), rot_euler=(0, 0, 0.4), scale=0.92)
    spawn_instance("Barrel_01", "Dock_Barrel_2", col, loc=(DOCK_X + 1.02, 13.85, DOCK_Z), rot_euler=(0, 0, 1.9), scale=0.88)

    bollard_pos = Vector((DOCK_X + DOCK_WIDTH * 0.5 + 0.06, 16.0, DOCK_Z + 0.24))
    return obj_planks, obj_struct, bollard_pos


# ---------------------------------------------------------------------------
# 3. Moored Coastal Vessel (Real Poly Haven `ship_pinnace`!)
# ---------------------------------------------------------------------------
def build_rowboat(col, bollard_pos, lanterns_out):
    # ship_pinnace optimized length along Y is ~39.7m, height ~32.4m.
    # At scale 0.145 -> ~5.75m classic moored wooden coastal pinnace/skiff with twin masts & rigging!
    boat_scale = 0.145
    boat_rot = (math.radians(1.5), math.radians(-2.2), math.radians(18.0))
    obj = spawn_instance(
        "ship_pinnace",
        "Moored_CoastalPinnace",
        col,
        loc=ROWBOAT_POS,
        rot_euler=boat_rot,
        scale=boat_scale,
    )

    # Hang a warm glowing Lantern_01 at the stern/bow area of the pinnace
    mat_w = Matrix.Translation(ROWBOAT_POS) @ Euler(boat_rot, 'XYZ').to_matrix().to_4x4()
    lantern_hook = mat_w @ Vector((0.0, 1.75, 1.38))
    bulb_w = spawn_real_lantern(col, "Pinnace_Lantern", lantern_hook, scale=1.55, standing=False, yaw=0.5)
    lanterns_out.append({
        "name": "rowboat_lantern",
        "pos_b": bulb_w,
        "color": [1.0, 0.70, 0.30],
        "intensity": 28.0,
        "radius": 0.12,
    })

    # Catenary hemp mooring rope connecting bow to the dock bollard
    bow_ring_w = mat_w @ Vector((-0.35, 2.45, 0.92))
    bm_rope = bmesh.new()
    rope_segs = 14
    prev = bow_ring_w
    for s in range(1, rope_segs + 1):
        t = s / float(rope_segs)
        p = bow_ring_w.lerp(bollard_pos, t)
        p.z -= 0.32 * math.sin(math.pi * t)
        add_cylinder(bm_rope, prev, p, 0.024, 0.024, segs=6, mat_idx=0)
        prev = p
    mesh_rope = bpy.data.meshes.new("Pinnace_MooringRope")
    bm_rope.to_mesh(mesh_rope)
    bm_rope.free()
    set_smooth(mesh_rope, True)
    mesh_rope.materials.append(MATS["Rope_Hemp"])
    obj_rope = bpy.data.objects.new("Pinnace_MooringRope", mesh_rope)
    link_obj(obj_rope, col)
    return obj


# ---------------------------------------------------------------------------
# 4. Winding Stone Cliff Path (castle_wall_slates PBR + Real Lantern_01!)
# ---------------------------------------------------------------------------
def build_cliff_path(col, lanterns_out):
    bm_stones = bmesh.new()
    bm_plinths = bmesh.new()

    arc = [0.0]
    for i in range(1, len(PATH_SAMPLES)):
        arc.append(arc[-1] + (PATH_SAMPLES[i] - PATH_SAMPLES[i - 1]).length)
    total_len = arc[-1]

    def eval_path_dist(d):
        d = clamp(d, 0.0, total_len)
        for i in range(len(arc) - 1):
            if arc[i + 1] >= d:
                span = max(1e-6, arc[i + 1] - arc[i])
                t = (d - arc[i]) / span
                p = PATH_SAMPLES[i].lerp(PATH_SAMPLES[i + 1], t)
                tan = (PATH_SAMPLES[i + 1] - PATH_SAMPLES[i]).normalized()
                return p, tan
        return PATH_SAMPLES[-1], (PATH_SAMPLES[-1] - PATH_SAMPLES[-2]).normalized()

    # Lay ~34 coastal slate flagstones embedded cleanly into the path
    d = 0.65
    idx = 0
    while d < total_len - 0.55:
        p, tan = eval_path_dist(d)
        right = Vector((tan.y, -tan.x, 0.0)).normalized()
        lat = (0.16 if idx % 2 == 0 else -0.16) + RNG.uniform(-0.07, 0.07)
        sx = p.x + right.x * lat
        sy = p.y + right.y * lat
        if math.hypot(sx - 5.45, sy - (-7.25)) > 1.25:
            sz = terrain_height(sx, sy)
            nrm = terrain_normal(sx, sy)
            q_slope = Vector((0, 0, 1)).rotation_difference(nrm)
            q_yaw = Euler((0, 0, math.atan2(tan.y, tan.x) + RNG.uniform(-0.35, 0.35)), 'XYZ').to_quaternion()
            rot = (q_slope @ q_yaw).to_matrix().to_4x4()
            rx = RNG.uniform(0.45, 0.64)
            ry = RNG.uniform(0.36, 0.52)
            m = Matrix.Translation(Vector((sx, sy, sz + 0.02))) @ rot @ Matrix.Diagonal((rx, ry, 0.14, 1.0))
            ret = bmesh.ops.create_cone(bm_stones, cap_ends=True, segments=8, radius1=1.0, radius2=0.88, depth=1.0, matrix=m)
            for f in {f for v in ret["verts"] for f in v.link_faces}:
                f.material_index = 0
        d += RNG.uniform(0.78, 0.96)
        idx += 1

    assign_box_uvs(bm_stones, scale=0.65)
    mesh_stones = bpy.data.meshes.new("CliffPath_SteppingStones")
    bm_stones.to_mesh(mesh_stones)
    bm_stones.free()
    set_smooth(mesh_stones, False)
    mesh_stones.materials.append(MATS["PBR_StoneSlates"])
    obj_stones = bpy.data.objects.new("CliffPath_SteppingStones", mesh_stones)
    link_obj(obj_stones, col)

    # 6 Low Stone Bollard Plinths topped with REAL instanced Poly Haven Lantern_01!
    lantern_fracs = [0.06, 0.22, 0.37, 0.57, 0.76, 0.92]
    sides = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0]
    for i, (frac, side) in enumerate(zip(lantern_fracs, sides)):
        p, tan = eval_path_dist(frac * total_len)
        right = Vector((tan.y, -tan.x, 0.0)).normalized()
        lx = p.x + right.x * side * 1.22
        ly = p.y + right.y * side * 1.22
        lz = terrain_height(lx, ly)
        base = Vector((lx, ly, lz - 0.14))
        top_z = lz + 0.34
        add_cylinder(bm_plinths, base, (lx, ly, top_z), 0.17, 0.14, segs=8, mat_idx=0)
        add_box(bm_plinths, Vector((lx, ly, top_z + 0.025)), (0.30, 0.30, 0.05), mat_idx=0, bevel=0.008)
        bulb = spawn_real_lantern(
            col,
            f"Path_Lantern_{i + 1}",
            Vector((lx, ly, top_z + 0.05)),
            scale=1.45,
            standing=True,
            yaw=RNG.uniform(0, 6.28),
        )
        lanterns_out.append({
            "name": f"path_lantern_{i + 1}",
            "pos_b": bulb,
            "color": [1.0, 0.65, 0.25],
            "intensity": 26.0,
            "radius": 0.12,
        })

    assign_box_uvs(bm_plinths, scale=0.8)
    mesh_plinths = bpy.data.meshes.new("CliffPath_LanternPlinths")
    bm_plinths.to_mesh(mesh_plinths)
    bm_plinths.free()
    set_smooth(mesh_plinths, True)
    mesh_plinths.materials.append(MATS["PBR_StoneSlates"])
    obj_plinths = bpy.data.objects.new("CliffPath_LanternPlinths", mesh_plinths)
    link_obj(obj_plinths, col)
    return obj_stones, obj_plinths


# ---------------------------------------------------------------------------
# 5. The Hearthside Nook (Real painted_wooden_bench + Stone Hearth + Fire!)
# ---------------------------------------------------------------------------
def build_hearthside_nook(col, lanterns_out):
    bm = bmesh.new()
    # Mats: 0=PBR_StoneSlates, 1=Charred_Log, 2=Emissive_Embers, 3=PBR_DarkTimber

    fire_center = Vector((5.45, -7.25, HEARTH_POS.z))

    # Two Real Poly Haven `painted_wooden_bench` instances angled warmly around the campfire,
    # facing North-West toward the cove, dock & Twin Moons! (+Y is bench seat front!)
    bench_specs = [
        (fire_center + Vector((1.55, -1.25, -0.02)), math.radians(48.0), 1.24),
        (fire_center + Vector((0.22, -1.95, -0.02)), math.radians(12.0), 1.24),
    ]
    for bi, (bpos, byaw, bsc) in enumerate(bench_specs):
        spawn_instance(
            "painted_wooden_bench",
            f"Hearth_WoodenBench_{bi + 1}",
            col,
            loc=bpos,
            rot_euler=(0.0, 0.0, byaw),
            scale=bsc,
        )

    # Low stone hearth fire-ring (14 textured coastal slate stones embedded into gravel pad)
    add_cylinder(bm, fire_center - Vector((0, 0, 0.08)), fire_center + Vector((0, 0, 0.03)), 0.92, 0.88, segs=18, mat_idx=0)
    ring_r = 0.72
    for k in range(14):
        ang = k * (2.0 * math.pi / 14.0) + RNG.uniform(-0.07, 0.07)
        sx = fire_center.x + math.cos(ang) * ring_r
        sy = fire_center.y + math.sin(ang) * ring_r
        rot = Euler((RNG.uniform(-0.14, 0.14), RNG.uniform(-0.14, 0.14), ang), 'XYZ').to_matrix().to_4x4()
        add_box(
            bm,
            Vector((sx, sy, fire_center.z + 0.10)),
            (RNG.uniform(0.24, 0.34), RNG.uniform(0.26, 0.36), RNG.uniform(0.18, 0.25)),
            rot=rot,
            mat_idx=0,
            bevel=0.045,
        )

    # Glowing bed of warm orange-amber embers
    add_uv_sphere(bm, fire_center + Vector((0, 0, 0.04)), 0.54, scale=(1.0, 1.0, 0.22), segs=12, rings=6, mat_idx=2)
    for _ in range(12):
        ang = RNG.uniform(0, 2 * math.pi)
        rr = RNG.uniform(0.05, 0.38)
        add_uv_sphere(
            bm,
            fire_center + Vector((math.cos(ang) * rr, math.sin(ang) * rr, RNG.uniform(0.07, 0.18))),
            RNG.uniform(0.055, 0.10),
            scale=(1.2, 0.9, 0.65),
            segs=7,
            rings=5,
            mat_idx=2,
        )

    # 6 Crossed charred campfire logs leaning in a cozy stack
    for k in range(6):
        ang = k * (2.0 * math.pi / 6.0) + 0.22
        p_out = fire_center + Vector((math.cos(ang) * 0.50, math.sin(ang) * 0.50, 0.08))
        p_in = fire_center + Vector((-math.cos(ang) * 0.12, -math.sin(ang) * 0.12, 0.35 + (k % 2) * 0.06))
        add_cylinder(bm, p_out, p_in, 0.068, 0.052, segs=8, mat_idx=1)

    # Small stack of spare split firewood beside the bench
    wood_stack = fire_center + Vector((2.15, 0.35, 0.0))
    for row in range(3):
        for col_i in range(3 - row):
            off_y = (col_i - (2 - row) * 0.5) * 0.14
            p0 = wood_stack + Vector((-0.26, off_y, 0.07 + row * 0.11))
            p1 = wood_stack + Vector(( 0.26, off_y, 0.07 + row * 0.11))
            add_cylinder(bm, p0, p1, 0.058, 0.055, segs=7, mat_idx=3)

    assign_box_uvs(bm, scale=0.85)
    mesh = bpy.data.meshes.new("Hearthside_Nook")
    bm.to_mesh(mesh)
    bm.free()
    set_smooth(mesh, True)
    for m_name in ["PBR_StoneSlates", "Charred_Log", "Emissive_Embers", "PBR_DarkTimber"]:
        mesh.materials.append(MATS[m_name])
    obj = bpy.data.objects.new("Hearthside_Nook", mesh)
    link_obj(obj, col)

    lanterns_out.append({
        "name": "hearth_campfire",
        "pos_b": fire_center + Vector((0.0, 0.0, 0.42)),
        "color": [1.0, 0.44, 0.14],
        "intensity": 135.0,
        "radius": 0.32,
    })
    return obj, fire_center


# ---------------------------------------------------------------------------
# 6. Architectural Cove Lighthouse + Porch + Real Props (Zero Flat Rectangles!)
# ---------------------------------------------------------------------------
def add_recessed_window(bm, center, fwd, right, width, height, depth, mat_frame, mat_sill, mat_back, mat_glass):
    """
    Build a true 3D recessed architectural coastal window alcove:
      - Deep timber surround jambs, head & base
      - Projecting beveled stone sill
      - Recessed warm interior backlit wall plane
      - Reflective glass pane + delicate wooden mullions in front!
    """
    yaw = math.atan2(fwd.y, fwd.x)
    rot = Euler((0, 0, yaw), 'XYZ').to_matrix().to_4x4()
    frame_t = 0.085
    # Outer perimeter box frame (4 sides forming a real 3D recessed cavity!)
    # Top lintel
    add_box(bm, center + Vector((0, 0, height * 0.5 - frame_t * 0.5)), (depth, width, frame_t), rot=rot, mat_idx=mat_frame, bevel=0.01)
    # Bottom frame
    add_box(bm, center - Vector((0, 0, height * 0.5 - frame_t * 0.5)), (depth, width, frame_t), rot=rot, mat_idx=mat_frame, bevel=0.01)
    # Left & right deep jambs
    for s in [-1.0, 1.0]:
        add_box(
            bm,
            center + right * (s * (width * 0.5 - frame_t * 0.5)),
            (depth, frame_t, height - frame_t * 1.8),
            rot=rot,
            mat_idx=mat_frame,
            bevel=0.01,
        )
    # Projecting weathered stone sill beneath window
    add_box(
        bm,
        center + fwd * (depth * 0.22) - Vector((0, 0, height * 0.5 + 0.055)),
        (depth + 0.16, width + 0.14, 0.11),
        rot=rot,
        mat_idx=mat_sill,
        bevel=0.015,
    )
    # Recessed warm interior glowing room wall (sits back inside the alcove!)
    add_box(
        bm,
        center - fwd * (depth * 0.28),
        (0.04, width - frame_t * 1.9, height - frame_t * 1.9),
        rot=rot,
        mat_idx=mat_back,
    )
    # Subtle reflective glass pane recessed slightly behind outer edge
    add_box(
        bm,
        center + fwd * (depth * 0.16),
        (0.018, width - frame_t * 1.9, height - frame_t * 1.9),
        rot=rot,
        mat_idx=mat_glass,
    )
    # Crisp 6-pane wooden mullions (1 vertical + 2 horizontal bars)
    add_box(bm, center + fwd * (depth * 0.22), (0.045, 0.042, height - frame_t * 1.8), rot=rot, mat_idx=mat_frame)
    for hz in [-height * 0.15, height * 0.15]:
        add_box(bm, center + fwd * (depth * 0.22) + Vector((0, 0, hz)), (0.045, width - frame_t * 1.8, 0.040), rot=rot, mat_idx=mat_frame)


def build_lighthouse(col, lanterns_out):
    c = LIGHTHOUSE_POS
    z0 = c.z  # 6.50

    # Build cylindrical masonry tower & plinth in their own mesh for seamless cylindrical PBR UV mapping!
    bm_tower = bmesh.new()
    # Mats: 0=PBR_StoneSlates, 1=PBR_LighthouseStucco, 2=Trim_Terracotta
    add_cylinder(bm_tower, (c.x, c.y, z0 - 2.2), (c.x, c.y, z0 + 1.10), 3.40, 2.86, segs=28, mat_idx=0)
    add_cylinder(bm_tower, (c.x, c.y, z0 + 1.06), (c.x, c.y, z0 + 1.26), 2.96, 2.82, segs=28, mat_idx=0)

    tower_bot = z0 + 1.22   # 7.72
    tower_top = z0 + 11.20  # 17.70
    add_cylinder(bm_tower, (c.x, c.y, tower_bot), (c.x, c.y, tower_top), 2.66, 1.88, segs=32, mat_idx=1)

    # Architectural stone belt bands
    for band_frac, thick in [(0.30, 0.22), (0.64, 0.20), (0.94, 0.26)]:
        bz = tower_bot + (tower_top - tower_bot) * band_frac
        br = 2.66 + (1.88 - 2.66) * band_frac + 0.07
        add_cylinder(bm_tower, (c.x, c.y, bz - thick * 0.5), (c.x, c.y, bz + thick * 0.5), br + 0.03, br, segs=32, mat_idx=0)

    # Upper stone gallery deck
    gal_z = tower_top
    add_cylinder(bm_tower, (c.x, c.y, gal_z - 0.16), (c.x, c.y, gal_z + 0.22), 2.38, 2.54, segs=32, mat_idx=0)

    assign_cylindrical_uvs(bm_tower, (c.x, c.y), radius_scale=3.8, z_scale=0.38)
    mesh_tower = bpy.data.meshes.new("Cove_Lighthouse_Tower")
    bm_tower.to_mesh(mesh_tower)
    bm_tower.free()
    set_smooth(mesh_tower, True)
    for m_name in ["PBR_StoneSlates", "PBR_LighthouseStucco", "Trim_Terracotta"]:
        mesh_tower.materials.append(MATS[m_name])
    obj_tower = bpy.data.objects.new("Cove_Lighthouse_Tower", mesh_tower)
    link_obj(obj_tower, col)

    # --- Architectural Details, Gallery, Lantern Room, Recessed Windows & Cozy Porch ---
    bm = bmesh.new()
    # Mats:
    # 0=PBR_StoneSlates, 1=PBR_LighthouseStucco, 2=Trim_Terracotta, 3=PBR_DarkTimber,
    # 4=PBR_DockPlanks, 5=Roof_SlateShingle, 6=Copper_Patina, 7=Iron_Forged, 8=Brass_Aged,
    # 9=Glass_LanternRoom, 10=Glass_WindowPane, 11=Emissive_WindowInterior, 12=Emissive_Fresnel,
    # 13=SeaGlass_Bottle

    # 14 Carved Stone Corbels under Gallery Deck
    for k in range(14):
        ang = k * (2.0 * math.pi / 14.0)
        rot = Euler((0, 0, ang), 'XYZ').to_matrix().to_4x4()
        pos = Vector((c.x + math.cos(ang) * 2.08, c.y + math.sin(ang) * 2.08, gal_z - 0.36))
        add_box(bm, pos, (0.58, 0.17, 0.54), rot=rot, mat_idx=0, bevel=0.02)

    # Wrought-Iron Gallery Balusters & Handrails (24 slender iron stanchions)
    rail_r = 2.40
    rail_bot = gal_z + 0.22
    stanchions = 24
    for k in range(stanchions):
        a0 = k * (2.0 * math.pi / stanchions)
        a1 = (k + 1) * (2.0 * math.pi / stanchions)
        p0 = Vector((c.x + math.cos(a0) * rail_r, c.y + math.sin(a0) * rail_r, rail_bot))
        p1 = Vector((c.x + math.cos(a1) * rail_r, c.y + math.sin(a1) * rail_r, rail_bot))
        add_cylinder(bm, p0, p0 + Vector((0, 0, 1.04)), 0.024, 0.022, segs=6, mat_idx=7)
        add_cylinder(bm, p0 + Vector((0, 0, 1.02)), p1 + Vector((0, 0, 1.02)), 0.032, 0.032, segs=6, mat_idx=7)
        add_cylinder(bm, p0 + Vector((0, 0, 0.52)), p1 + Vector((0, 0, 0.52)), 0.018, 0.018, segs=6, mat_idx=7)

    # Framed Glass Lantern Room & Multi-Ring Brass Fresnel Lens
    lr_bot = rail_bot
    lr_parapet = lr_bot + 0.65
    lr_top = lr_parapet + 1.68
    add_cylinder(bm, (c.x, c.y, lr_bot), (c.x, c.y, lr_parapet), 1.72, 1.70, segs=20, mat_idx=7)
    add_cylinder(bm, (c.x, c.y, lr_parapet), (c.x, c.y, lr_top), 1.62, 1.62, segs=12, mat_idx=9, cap=False)
    for k in range(12):
        ang = k * (2.0 * math.pi / 12.0)
        mx = c.x + math.cos(ang) * 1.64
        my = c.y + math.sin(ang) * 1.64
        add_cylinder(bm, (mx, my, lr_parapet), (mx, my, lr_top), 0.042, 0.042, segs=6, mat_idx=7)
    add_cylinder(bm, (c.x, c.y, lr_top - 0.06), (c.x, c.y, lr_top + 0.14), 1.82, 1.88, segs=20, mat_idx=7)

    # Multi-Ring Brass Fresnel Lens Assembly
    beacon_pos = Vector((c.x, c.y, (lr_parapet + lr_top) * 0.5))
    add_cylinder(bm, (c.x, c.y, lr_parapet), (c.x, c.y, beacon_pos.z - 0.52), 0.54, 0.42, segs=16, mat_idx=8)
    add_cylinder(bm, (c.x, c.y, beacon_pos.z - 0.46), (c.x, c.y, beacon_pos.z + 0.46), 0.62, 0.62, segs=18, mat_idx=12)
    add_uv_sphere(bm, beacon_pos, 0.52, segs=16, rings=10, mat_idx=12)
    for rz in [-0.46, -0.24, 0.0, 0.24, 0.46]:
        add_cylinder(bm, (c.x, c.y, beacon_pos.z + rz - 0.025), (c.x, c.y, beacon_pos.z + rz + 0.025), 0.69, 0.69, segs=18, mat_idx=8)
    for k in range(6):
        ang = k * math.pi / 3.0
        bx = c.x + math.cos(ang) * 0.68
        by = c.y + math.sin(ang) * 0.68
        add_cylinder(bm, (bx, by, beacon_pos.z - 0.48), (bx, by, beacon_pos.z + 0.48), 0.022, 0.022, segs=6, mat_idx=8)

    # Oxidized Patina Copper Cupola Dome Roof & Spire Finial
    dome_base = lr_top + 0.12
    dome_r = 1.86
    rings = 8
    prev_z = dome_base
    prev_r = dome_r
    for r_i in range(1, rings + 1):
        phi = (math.pi * 0.5) * (r_i / rings)
        nz = dome_base + math.sin(phi) * 1.48
        nr = max(0.08, math.cos(phi) * dome_r)
        add_cylinder(bm, (c.x, c.y, prev_z), (c.x, c.y, nz), prev_r, nr, segs=20, mat_idx=6, cap=(r_i == rings))
        prev_z, prev_r = nz, nr
    spire_base = dome_base + 1.48
    add_uv_sphere(bm, (c.x, c.y, spire_base + 0.18), 0.24, segs=14, rings=8, mat_idx=8)
    add_cylinder(bm, (c.x, c.y, spire_base + 0.36), (c.x, c.y, spire_base + 1.28), 0.042, 0.012, segs=8, mat_idx=8)
    add_cylinder(bm, (c.x - 0.46, c.y, spire_base + 0.90), (c.x + 0.46, c.y, spire_base + 0.90), 0.018, 0.018, segs=6, mat_idx=8)

    # Recessed 3D Architectural Tower Windows
    tower_windows = [
        (math.radians(135.0), z0 + 5.8),
        (math.radians(195.0), z0 + 8.6),
        (math.radians(60.0),  z0 + 7.4),
    ]
    for w_ang, wz in tower_windows:
        frac = (wz - tower_bot) / (tower_top - tower_bot)
        wr = 2.66 + (1.88 - 2.66) * frac
        w_fwd = Vector((math.cos(w_ang), math.sin(w_ang), 0.0))
        w_right = Vector((w_fwd.y, -w_fwd.x, 0.0)).normalized()
        wc = Vector((c.x, c.y, wz)) + w_fwd * (wr + 0.04)
        add_recessed_window(bm, wc, w_fwd, w_right, width=0.82, height=1.24, depth=0.26, mat_frame=3, mat_sill=0, mat_back=11, mat_glass=10)

    # --- Attached Timber-and-Stone Entrance Porch ---
    porch_yaw = math.atan2(PORCH_DIR.y, PORCH_DIR.x)
    porch_rot = Euler((0, 0, porch_yaw), 'XYZ').to_matrix().to_4x4()
    porch_fwd = PORCH_DIR
    porch_right = Vector((porch_fwd.y, -porch_fwd.x, 0.0)).normalized()

    porch_deck_center = Vector((c.x, c.y, z0)) + porch_fwd * 3.15
    # Grounded stone porch foundation skirt
    add_box(bm, porch_deck_center - Vector((0, 0, 0.62)), (2.88, 4.54, 1.24), rot=porch_rot, mat_idx=0, bevel=0.03)
    # Individual weathered timber porch deck planks at z = 6.55
    for pi in range(11):
        pd = 1.85 + pi * 0.255
        pc = Vector((c.x, c.y, z0 + 0.02)) + porch_fwd * pd
        add_box(bm, pc, (0.235, 4.58, 0.07), rot=porch_rot, mat_idx=4, bevel=0.008)

    # Stone entrance steps leading down toward the cliff path
    add_box(bm, Vector((c.x, c.y, z0 - 0.06)) + porch_fwd * 4.78, (0.48, 2.05, 0.20), rot=porch_rot, mat_idx=0, bevel=0.018)
    add_box(bm, Vector((c.x, c.y, z0 - 0.16)) + porch_fwd * 5.18, (0.48, 2.20, 0.16), rot=porch_rot, mat_idx=0, bevel=0.018)

    # Attached stucco entry cottage vestibule hugging the tower
    vest_c = Vector((c.x, c.y, z0 + 1.55)) + porch_fwd * 2.15
    add_box(bm, vest_c, (1.55, 4.10, 3.10), rot=porch_rot, mat_idx=1, bevel=0.03)

    # Paneled Arched Dark-Timber Lighthouse Door
    door_pos = Vector((c.x, c.y, z0 + 1.18)) + porch_fwd * 2.94 - porch_right * 0.58
    add_box(bm, door_pos, (0.22, 1.24, 2.28), rot=porch_rot, mat_idx=0, bevel=0.02)
    add_box(bm, door_pos + porch_fwd * 0.05, (0.12, 1.02, 2.10), rot=porch_rot, mat_idx=3, bevel=0.015)
    # Recessed lower door panels & brass handle
    add_box(bm, door_pos + porch_fwd * 0.11 - Vector((0, 0, 0.48)), (0.04, 0.72, 0.76), rot=porch_rot, mat_idx=3, bevel=0.01)
    add_uv_sphere(bm, door_pos + porch_fwd * 0.15 + porch_right * 0.34 - Vector((0, 0, 0.08)), 0.048, segs=8, rings=6, mat_idx=8)
    # Recessed small warm porthole window on door (smooth 24-segment turned brass nautical bezel!)
    ph_c = door_pos + Vector((0, 0, 0.42)) + porch_fwd * 0.12
    ph_r = 0.165
    for k in range(24):
        a0 = k * (2.0 * math.pi / 24.0)
        a1 = (k + 1) * (2.0 * math.pi / 24.0)
        p0 = ph_c + porch_right * (math.cos(a0) * ph_r) + Vector((0, 0, math.sin(a0) * ph_r))
        p1 = ph_c + porch_right * (math.cos(a1) * ph_r) + Vector((0, 0, math.sin(a1) * ph_r))
        add_cylinder(bm, p0, p1, 0.017, 0.017, segs=8, mat_idx=8, cap=False)
    add_box(bm, ph_c - porch_fwd * 0.018, (0.02, 0.24, 0.24), rot=porch_rot, mat_idx=11)
    add_box(bm, ph_c + porch_fwd * 0.010, (0.012, 0.25, 0.25), rot=porch_rot, mat_idx=10)

    # Recessed 3D Cottage Window to the right of the door (behind Mara!)
    win_pos = Vector((c.x, c.y, z0 + 1.56)) + porch_fwd * 2.98 + porch_right * 1.02
    add_recessed_window(bm, win_pos, porch_fwd, porch_right, width=1.22, height=1.24, depth=0.24, mat_frame=3, mat_sill=0, mat_back=11, mat_glass=10)

    # Wide-open panoramic coastal porch: two sturdy outer corner timber posts with diagonal knee braces!
    post_ys = [-2.05, 2.05]
    for py_off in post_ys:
        p_bot = Vector((c.x, c.y, z0 + 0.05)) + porch_fwd * 4.38 + porch_right * py_off
        p_top = p_bot + Vector((0, 0, 2.74))
        add_box(bm, (p_bot + p_top) * 0.5, (0.16, 0.16, 2.74), rot=porch_rot, mat_idx=3, bevel=0.01)
        brace_dir = -1.0 if py_off > 0 else 1.0
        add_cylinder(
            bm,
            p_top - Vector((0, 0, 0.48)),
            p_top - Vector((0, 0, 0.08)) + porch_right * (brace_dir * 0.42),
            0.036,
            0.036,
            segs=6,
            mat_idx=3,
        )

    # Low wooden porch railing on northeast cliff-drop side (+1)
    r_mid = Vector((c.x, c.y, z0 + 0.84)) + porch_fwd * 3.65 + porch_right * 2.05
    add_box(bm, r_mid, (1.50, 0.09, 0.08), rot=porch_rot, mat_idx=3)
    add_box(bm, r_mid - Vector((0, 0, 0.36)), (1.50, 0.07, 0.06), rot=porch_rot, mat_idx=3)
    fw_mid = Vector((c.x, c.y, z0 + 0.84)) + porch_fwd * 4.38 + porch_right * 1.50
    add_box(bm, fw_mid, (0.09, 1.12, 0.08), rot=porch_rot, mat_idx=3)
    add_box(bm, fw_mid - Vector((0, 0, 0.36)), (0.07, 1.12, 0.06), rot=porch_rot, mat_idx=3)

    # Porch header beam & pitched slate-shingle lean-to roof + exposed rafters
    add_box(bm, Vector((c.x, c.y, z0 + 2.80)) + porch_fwd * 4.38, (0.20, 4.50, 0.22), rot=porch_rot, mat_idx=3)
    roof_tilt = Matrix.Rotation(math.radians(17.5), 4, 'Y')
    roof_center = Vector((c.x, c.y, z0 + 3.26)) + porch_fwd * 3.15
    add_box(bm, roof_center, (3.48, 4.98, 0.16), rot=porch_rot @ roof_tilt, mat_idx=5, bevel=0.02)
    add_box(bm, Vector((c.x, c.y, z0 + 3.84)) + porch_fwd * 1.62, (0.30, 4.78, 0.22), rot=porch_rot, mat_idx=2)

    # Sturdy Wooden Porch Table for Mara's Visitor Logbook & Sea-Glass Bottle
    table_pos = Vector((c.x, c.y, z0 + 0.05)) + porch_fwd * 3.55 + porch_right * 1.54
    add_box(bm, table_pos + Vector((0, 0, 0.84)), (0.76, 1.05, 0.07), rot=porch_rot, mat_idx=4, bevel=0.012)
    for lx in [-0.28, 0.28]:
        for ly in [-0.40, 0.40]:
            leg_p = table_pos + porch_fwd * lx + porch_right * ly + Vector((0, 0, 0.42))
            add_box(bm, leg_p, (0.07, 0.07, 0.84), rot=porch_rot, mat_idx=3)

    # Sea-glass keepsake bottle on the table corner
    btl_p = table_pos + Vector((0, 0, 0.88)) + porch_fwd * 0.18 + porch_right * 0.34
    add_cylinder(bm, btl_p, btl_p + Vector((0, 0, 0.16)), 0.046, 0.043, segs=12, mat_idx=13)
    add_cylinder(bm, btl_p + Vector((0, 0, 0.16)), btl_p + Vector((0, 0, 0.24)), 0.022, 0.018, segs=10, mat_idx=13)

    # Iron wall bracket for door lantern
    door_lantern_anchor = Vector((c.x, c.y, z0 + 2.38)) + porch_fwd * 3.24 - porch_right * 1.48
    add_cylinder(bm, door_lantern_anchor - porch_fwd * 0.30, door_lantern_anchor, 0.022, 0.022, segs=6, mat_idx=7)

    assign_box_uvs(bm, scale=0.32)
    # Fix timber UV grain orientation so vertical posts & porch planks show natural elongated wood grain!
    uv_l = bm.loops.layers.uv.verify()
    for f in bm.faces:
        if f.material_index in (3, 4):
            for l in f.loops:
                u, v = l[uv_l].uv
                l[uv_l].uv = (u * 0.55, v * 0.55)
    mesh = bpy.data.meshes.new("Cove_Lighthouse_Details")
    bm.to_mesh(mesh)
    bm.free()
    set_smooth(mesh, True)
    for m_name in [
        "PBR_StoneSlates",
        "PBR_LighthouseStucco",
        "Trim_Terracotta",
        "PBR_DarkTimber",
        "PBR_DockPlanks",
        "Roof_SlateShingle",
        "Copper_Patina",
        "Iron_Forged",
        "Brass_Aged",
        "Glass_LanternRoom",
        "Glass_WindowPane",
        "Emissive_WindowInterior",
        "Emissive_Fresnel",
        "SeaGlass_Bottle",
    ]:
        mesh.materials.append(MATS[m_name])

    obj = bpy.data.objects.new("Cove_Lighthouse_Details", mesh)
    link_obj(obj, col)

    # --- Real Poly Haven Porch Props! ---
    # 1. Open Visitor Logbook (`binder_notebook`) resting on the porch table!
    book_pos = table_pos + Vector((0, 0, 0.88)) - porch_right * 0.14
    spawn_instance(
        "binder_notebook",
        "Porch_VisitorLogbook",
        col,
        loc=book_pos,
        rot_euler=(0.0, 0.0, porch_yaw + math.radians(82.0)),
        scale=1.35,
    )

    # 2. Weathered Barrel_01 tucked neatly by the southwest porch corner
    barrel_p = Vector((c.x, c.y, z0 + 0.05)) + porch_fwd * 3.32 - porch_right * 1.88
    spawn_instance("Barrel_01", "Porch_Barrel", col, loc=barrel_p, rot_euler=(0, 0, 0.9), scale=0.82)

    # 3. Real Hanging Poly Haven Lantern_01 on porch beam & beside door!
    porch_lantern_anchor = Vector((c.x, c.y, z0 + 2.70)) + porch_fwd * 4.22 + porch_right * 0.65
    porch_bulb = spawn_real_lantern(col, "Porch_HangingLantern", porch_lantern_anchor, scale=1.95, standing=False, yaw=0.4)
    lanterns_out.append({
        "name": "lighthouse_porch_lantern",
        "pos_b": porch_bulb,
        "color": [1.0, 0.72, 0.34],
        "intensity": 68.0,
        "radius": 0.16,
    })

    door_bulb = spawn_real_lantern(col, "Door_WallLantern", door_lantern_anchor, scale=1.70, standing=False, yaw=1.1)
    lanterns_out.append({
        "name": "lighthouse_door_lantern",
        "pos_b": door_bulb,
        "color": [1.0, 0.68, 0.30],
        "intensity": 42.0,
        "radius": 0.14,
    })

    logbook_world = book_pos + Vector((0, 0, 0.1))
    door_world = door_pos + porch_fwd * 0.3
    return obj, beacon_pos, logbook_world, door_world, porch_deck_center


# ---------------------------------------------------------------------------
# 7. Mara (The Lighthouse Keeper) — Realistic Proportioned Coastal Silhouette!
# ---------------------------------------------------------------------------
def build_mara(col):
    """
    Build Mara cleanly at MARA_POS (~1.68m tall realistic human proportions):
      - Natural head-to-body ratio (~1:7.5), slender neck, subtle jawline & facial planes
      - Tailored long terracotta-rust wool fisherman coat with lapels, waist belt & brass buttons
      - Slim folded knit scarf (NO chunky snowman balls!)
      - Natural arms/hands cradling a dark glazed stoneware mug
      - Matte coastal skin & wool materials so her face NEVER blows out white!
    """
    bm = bmesh.new()
    # Mats:
    # 0=Mara_Skin, 1=Mara_Brows, 2=Mara_Lips, 3=Mara_Hair, 4=Mara_Coat,
    # 5=Mara_CoatBelt, 6=Mara_Scarf, 7=Mara_Trousers, 8=Mara_Boots,
    # 9=Brass_Aged, 10=Mara_Mug, 11=Mara_Tea

    # Weathered leather coastal boots (planted naturally, slight contrapposto)
    foot_pos = [(-0.088, -0.015), (0.092, 0.025)]
    for sx, sy in foot_pos:
        # Boot sole + heel + vamp + ankle shaft
        add_box(bm, Vector((sx, sy + 0.04, 0.016)), (0.086, 0.22, 0.032), mat_idx=8, bevel=0.010)
        add_uv_sphere(bm, (sx, sy + 0.065, 0.048), 0.052, scale=(0.86, 1.55, 0.72), segs=12, rings=8, mat_idx=8)
        add_cylinder(bm, (sx, sy - 0.01, 0.03), (sx, sy - 0.005, 0.24), 0.050, 0.048, segs=12, mat_idx=8)

    # Tailored dark coastal trousers (realistic ankle -> calf -> knee -> thigh taper)
    for sx, sy in foot_pos:
        add_cylinder(bm, (sx, sy - 0.005, 0.22), (sx * 0.96, sy * 0.6, 0.50), 0.052, 0.064, segs=12, mat_idx=7)
        add_cylinder(bm, (sx * 0.96, sy * 0.6, 0.50), (sx * 0.88, 0.0, 0.84), 0.064, 0.082, segs=12, mat_idx=7)

    # Tailored Long Rust-Terracotta Fisherman Coat (flared mid-thigh coat hem -> nipped waist -> chest -> shoulders)
    # Coat skirt (z = 0.60 -> 0.98)
    add_cylinder(bm, (0.0, -0.01, 0.60), (0.0, 0.0, 0.98), 0.225, 0.162, segs=20, mat_idx=4)
    # Waist -> Chest (z = 0.96 -> 1.33), naturally slightly oval front-to-back
    coat_rings = [
        (0.96, 0.158, 0.112),
        (1.08, 0.152, 0.114),
        (1.20, 0.172, 0.124),
        (1.31, 0.188, 0.115),
        (1.37, 0.155, 0.095),
    ]
    ring_verts = []
    segs_t = 20
    for rz, rx, ry in coat_rings:
        rv = []
        for k in range(segs_t):
            ang = k * (2.0 * math.pi / segs_t)
            rv.append(bm.verts.new((math.cos(ang) * rx, math.sin(ang) * ry, rz)))
        ring_verts.append(rv)
    for i in range(len(ring_verts) - 1):
        r0, r1 = ring_verts[i], ring_verts[i + 1]
        for k in range(segs_t):
            kn = (k + 1) % segs_t
            f = bm.faces.new((r0[k], r0[kn], r1[kn], r1[k]))
            f.material_index = 4
    # Cap top shoulder slope
    f_top = bm.faces.new(ring_verts[-1])
    f_top.material_index = 4

    # Dark leather coat belt at waist + brass buckle
    belt_z = 1.01
    for k in range(20):
        a0 = k * (2.0 * math.pi / 20.0)
        a1 = (k + 1) * (2.0 * math.pi / 20.0)
        p0 = Vector((math.cos(a0) * 0.163, math.sin(a0) * 0.118, belt_z))
        p1 = Vector((math.cos(a1) * 0.163, math.sin(a1) * 0.118, belt_z))
        add_cylinder(bm, p0, p1, 0.018, 0.018, segs=6, mat_idx=5)
    add_box(bm, Vector((0.0, 0.126, belt_z)), (0.044, 0.018, 0.040), mat_idx=9, bevel=0.004)

    # Coat shoulder-collar & subtle brass buttons (natural soft sloped shoulders — NO boxy blocks!)
    add_uv_sphere(bm, (0.0, 0.0, 1.32), 0.168, scale=(1.15, 0.72, 0.58), segs=16, rings=10, mat_idx=4)
    for bz in [0.78, 0.89, 1.11, 1.21]:
        add_uv_sphere(bm, (0.014, 0.125, bz), 0.009, scale=(1.0, 0.45, 1.0), segs=8, rings=6, mat_idx=9)

    # Slim, Naturally Draped Cream Knit Scarf (smooth cozy wrap + slim folded tail)
    scarf_loop = []
    for k in range(18):
        ang = k * (2.0 * math.pi / 18.0)
        scarf_loop.append(Vector((math.cos(ang) * 0.092, math.sin(ang) * 0.088 + 0.006, 1.385 + 0.010 * math.cos(ang))))
    for k in range(18):
        add_cylinder(bm, scarf_loop[k], scarf_loop[(k + 1) % 18], 0.034, 0.034, segs=8, mat_idx=6)
    tail_pts = [
        Vector((-0.052, 0.090, 1.37)),
        Vector((-0.068, 0.128, 1.24)),
        Vector((-0.066, 0.135, 1.10)),
        Vector((-0.062, 0.126, 0.96)),
    ]
    for a, b in zip(tail_pts[:-1], tail_pts[1:]):
        mid = (a + b) * 0.5
        axis = (b - a)
        q = Vector((0, 0, -1)).rotation_difference(axis.normalized())
        add_box(bm, mid, (0.064, 0.022, axis.length + 0.014), rot=q.to_matrix().to_4x4(), mat_idx=6, bevel=0.008)

    # Natural Arms & Sleeves (smooth sloped shoulder transition, realistic elbow bend cradling mug)
    l_sh = Vector((-0.168, 0.00, 1.30))
    l_el = Vector((-0.205, 0.04, 1.05))
    l_wr = Vector((-0.098, 0.21, 1.08))
    add_uv_sphere(bm, l_sh, 0.052, scale=(1.0, 0.92, 0.92), segs=12, rings=8, mat_idx=4)
    add_cylinder(bm, l_sh, l_el, 0.049, 0.042, segs=12, mat_idx=4)
    add_uv_sphere(bm, l_el, 0.042, segs=10, rings=8, mat_idx=4)
    add_cylinder(bm, l_el, l_wr, 0.042, 0.036, segs=12, mat_idx=4)
    add_uv_sphere(bm, l_wr + Vector((0.035, 0.035, 0.005)), 0.033, scale=(1.15, 0.95, 0.85), segs=10, rings=8, mat_idx=0)

    r_sh = Vector((0.168, 0.00, 1.30))
    r_el = Vector((0.202, 0.06, 1.06))
    r_wr = Vector((0.080, 0.23, 1.10))
    add_uv_sphere(bm, r_sh, 0.052, scale=(1.0, 0.92, 0.92), segs=12, rings=8, mat_idx=4)
    add_cylinder(bm, r_sh, r_el, 0.049, 0.042, segs=12, mat_idx=4)
    add_uv_sphere(bm, r_el, 0.042, segs=10, rings=8, mat_idx=4)
    add_cylinder(bm, r_el, r_wr, 0.042, 0.036, segs=12, mat_idx=4)
    add_uv_sphere(bm, r_wr + Vector((-0.028, 0.030, 0.0)), 0.033, scale=(1.15, 0.95, 0.85), segs=10, rings=8, mat_idx=0)

    # Dark Glazed Stoneware Tea Mug
    mug_c = Vector((0.005, 0.265, 1.095))
    add_cylinder(bm, mug_c - Vector((0, 0, 0.052)), mug_c + Vector((0, 0, 0.054)), 0.044, 0.047, segs=14, mat_idx=10)
    add_cylinder(bm, mug_c + Vector((0, 0, 0.040)), mug_c + Vector((0, 0, 0.052)), 0.038, 0.038, segs=12, mat_idx=11)

    # Naturally Proportioned Neck & Sculpted Head (graceful oval face seated warmly above scarf)
    add_cylinder(bm, (0.0, 0.005, 1.37), (0.0, 0.014, 1.475), 0.047, 0.043, segs=14, mat_idx=0)
    head_c = Vector((0.0, 0.020, 1.555))
    add_uv_sphere(bm, head_c + Vector((0.0, -0.004, 0.012)), 0.095, scale=(0.92, 1.02, 1.08), segs=20, rings=14, mat_idx=0)
    add_uv_sphere(bm, head_c + Vector((0.0, 0.008, -0.040)), 0.074, scale=(0.82, 0.92, 0.95), segs=16, rings=12, mat_idx=0)
    add_uv_sphere(bm, head_c + Vector((0.0, 0.092, -0.008)), 0.013, scale=(0.75, 1.15, 1.15), segs=10, rings=8, mat_idx=0)
    add_uv_sphere(bm, head_c + Vector((0.0, 0.084, -0.042)), 0.012, scale=(1.35, 0.35, 0.35), segs=10, rings=6, mat_idx=2)

    # Graceful Swept-Back Dark-Chestnut Hair (sleek coastal part tucked cleanly back into low chignon!)
    add_uv_sphere(bm, head_c + Vector((0.0, -0.018, 0.024)), 0.100, scale=(0.98, 1.06, 1.02), segs=20, rings=14, mat_idx=3)
    for sx, z_off in [(-0.072, 0.008), (0.072, 0.006)]:
        rot_h = Euler((0.28, 0.0, sx * 1.4), 'XYZ').to_matrix().to_4x4()
        add_uv_sphere(bm, head_c + Vector((sx, -0.004, z_off)), 0.042, scale=(0.55, 1.38, 1.28), segs=14, rings=10, mat_idx=3, rot=rot_h)
    add_uv_sphere(bm, head_c + Vector((0.0, -0.112, -0.022)), 0.056, scale=(1.06, 0.92, 0.94), segs=14, rings=10, mat_idx=3)

    # Delicate Thin Aged-Brass Spectacles
    for sx in [-0.034, 0.034]:
        rim_c = head_c + Vector((sx, 0.098, 0.008))
        r_spec = 0.022
        for k in range(12):
            a0 = k * (2.0 * math.pi / 12.0)
            a1 = (k + 1) * (2.0 * math.pi / 12.0)
            p0 = rim_c + Vector((math.cos(a0) * r_spec, 0.0, math.sin(a0) * r_spec))
            p1 = rim_c + Vector((math.cos(a1) * r_spec, 0.0, math.sin(a1) * r_spec))
            add_cylinder(bm, p0, p1, 0.0028, 0.0028, segs=5, mat_idx=9)
    add_cylinder(bm, head_c + Vector((-0.012, 0.099, 0.010)), head_c + Vector((0.012, 0.099, 0.010)), 0.0025, 0.0025, segs=5, mat_idx=9)

    mesh = bpy.data.meshes.new("Mara_Keeper")
    bm.to_mesh(mesh)
    bm.free()
    set_smooth(mesh, True)
    for m_name in [
        "Mara_Skin",
        "Mara_Brows",
        "Mara_Lips",
        "Mara_Hair",
        "Mara_Coat",
        "Mara_CoatBelt",
        "Mara_Scarf",
        "Mara_Trousers",
        "Mara_Boots",
        "Brass_Aged",
        "Mara_Mug",
        "Mara_Tea",
    ]:
        mesh.materials.append(MATS[m_name])

    obj = bpy.data.objects.new("Mara_Keeper", mesh)
    obj.location = MARA_POS
    # Face warmly 3/4 toward the arriving cliff path & dock
    aim_dir = Vector((-0.82, -0.57, 0.0)).normalized()
    yaw = math.atan2(aim_dir.y, aim_dir.x) - math.pi * 0.5
    obj.rotation_euler = Euler((0.0, 0.0, yaw), 'XYZ')
    link_obj(obj, col)
    return obj


# ---------------------------------------------------------------------------
# 8. Real Poly Haven Photogrammetry Cliffs, Boulders, Pines, Ferns & Grass!
# ---------------------------------------------------------------------------
def build_photogrammetry_rocks(col):
    """
    Replace EVERY icosphere boulder with real Poly Haven photogrammetry coastal cliffs & rocks,
    properly oriented front-side-out (coastal_cliff_01 front is -Y!) and deeply embedded so
    ZERO backsides or floating edges ever appear!
    """
    # --- A. Dramatic Headland Sea-Cliff (`coastal_cliff_01`, front normal = -Y -> yaw=+90 faces +X into cove!) ---
    cliff_specs = [
        # West headland cliff wall facing East (+X) into the cove, buried smoothly into West cliff terrain
        ("Cliff_WestHeadland", (-23.0, 5.0, -0.8), (0.0, 0.0, math.radians(82.0)), (0.28, 0.55, 0.85)),
    ]
    for name, loc, rot, sc in cliff_specs:
        spawn_instance("coastal_cliff_01", name, col, loc=loc, rot_euler=rot, scale=sc)

    # --- B. Craggy Shoreline Rock Ledges (`coast_rocks_01` & `coast_rocks_03`) ---
    shelf_specs = [
        # West shoreline rocky shelf emerging from twilight sea
        ("coast_rocks_03", "ShoreRocks_WestShelf", (-14.2, 8.8, -0.70), (0.0, 0.0, math.radians(24.0)), (0.44, 0.42, 0.65)),
        # Foreground southwest rocky shore point (anchors left edge of hero shot!)
        ("coast_rocks_03", "ShoreRocks_SWPoint", (-11.8, -1.0, -0.45), (0.0, 0.0, math.radians(118.0)), (0.36, 0.34, 0.58)),
        # East shoreline rocky reef wrapping cleanly around the base of the East bluff point!
        ("coast_rocks_01", "ShoreRocks_EastCove", (12.8, 5.2, -0.60), (0.0, 0.0, math.radians(-26.0)), (0.25, 0.24, 0.78)),
    ]
    for proto, name, loc, rot, sc in shelf_specs:
        spawn_instance(proto, name, col, loc=loc, rot_euler=rot, scale=sc)

    # --- C. Solid 3D Craggy Coastal Land Outcrops (`coast_land_rocks_02`, top-up solid photogrammetry mass!) ---
    outcrop_specs = [
        (( 8.6,  0.4),  math.radians(38.0),  (1.25, 1.05, 2.25), -0.85),
        ((12.4, -1.8),  math.radians(18.0),  (1.35, 1.15, 2.45), -0.95),
        ((15.2,  3.2),  math.radians(62.0),  (1.05, 0.92, 1.35), -1.35),
        ((10.5, -5.4),  math.radians(-22.0), (0.92, 0.78, 1.55), -0.55),
        ((18.2, -14.8), math.radians(110.0), (0.95, 0.85, 1.55), -0.55),
    ]
    for i, ((rx, ry), yaw, sc, z_embed) in enumerate(outcrop_specs):
        rz = terrain_height(rx, ry) + z_embed
        nrm = terrain_normal(rx, ry)
        pitch = clamp(math.asin(clamp(-nrm.y, -0.5, 0.5)) * 0.55, -0.35, 0.35)
        roll = clamp(math.asin(clamp(nrm.x, -0.5, 0.5)) * 0.55, -0.35, 0.35)
        spawn_instance("coast_land_rocks_02", f"CoastalOutcrop_{i + 1}", col, loc=(rx, ry, rz), rot_euler=(pitch, roll, yaw), scale=sc)

    # --- D. Individual Real Photogrammetry Coastal Boulders (`boulder_01`, 1,400 tris each!) ---
    boulder_specs = [
        # West beach & tide rocks
        (-8.6,  5.8, 1.65, 0.4),
        (-9.8,  2.4, 1.35, 1.8),
        (-13.5, 14.5, 2.10, 0.9),
        # East bluff shoreline & rocky hillside shoulders (covers cliff base naturally!)
        ( 5.4,  0.8, 1.55, 1.1),
        ( 7.6, -2.5, 1.75, 2.3),
        (11.6,  2.4, 1.95, 0.7),
        # Framing Hearthside Nook (without blocking view or path!)
        ( 9.2, -8.5, 1.35, 0.6),
        ( 3.2, -10.8, 1.15, 2.1),
        # Framing Lighthouse plateau & porch perimeter
        (16.6, -10.6, 1.55, 1.4),
        (13.8, -18.5, 1.65, 2.9),
        ( 9.8, -17.4, 1.20, 0.5),
        # Foreground SW bluff accent
        (-11.2, -9.5, 1.45, 1.2),
    ]
    for i, (bx, by, sc, yaw) in enumerate(boulder_specs):
        pd, _ = closest_path_info(bx, by)
        if pd < 1.9:
            continue
        bz = terrain_height(bx, by) - 0.32 * sc  # Deeply grounded, NEVER floating!
        spawn_instance(
            "boulder_01",
            f"CoastalBoulder_{i + 1}",
            col,
            loc=(bx, by, bz),
            rot_euler=(RNG.uniform(-0.12, 0.12), RNG.uniform(-0.12, 0.12), yaw),
            scale=(sc * RNG.uniform(0.9, 1.15), sc * RNG.uniform(0.9, 1.15), sc * RNG.uniform(0.85, 1.12)),
        )

    # --- E. Beach Pebble & Small Sand-Rock Clusters (`sand_rocks_small_01`) ---
    sand_rock_specs = [
        (-5.2,  2.8, 0.95, 0.3),
        ( 2.2,  2.2, 0.90, 1.7),
        ( 5.8,  2.4, 1.05, 2.8),
        (-7.4, -0.5, 0.85, 0.9),
    ]
    for i, (sx, sy, sc, yaw) in enumerate(sand_rock_specs):
        sz = terrain_height(sx, sy) - 0.08
        nrm = terrain_normal(sx, sy)
        q = Vector((0, 0, 1)).rotation_difference(nrm)
        eul = (q @ Euler((0, 0, yaw), 'XYZ').to_quaternion()).to_euler()
        spawn_instance("sand_rocks_small_01", f"BeachRocks_{i + 1}", col, loc=(sx, sy, sz), rot_euler=eul, scale=sc)


def build_photogrammetry_foliage(col):
    """
    Place real Poly Haven coastal pines (`pine_tree_01`, `pine_sapling_medium`),
    real ferns (`fern_02`), and real coastal grass (`grass_medium_01`) using shared mesh instances!
    Budgeted cleanly so total instanced scene triangles stay under ~200k for silky-smooth WebGL2!
    """
    # --- A. Real Photogrammetry Coastal Pines (10 signature trees framing headlands & lighthouse!) ---
    tree_specs = [
        # West headland framing (left of hero frame)
        ("pine_tree_01_b", -21.0,  6.2, 0.62,  25),
        ("pine_sapling_b", -22.5, -2.5, 0.92, 140),
        ("pine_sapling_c", -22.8, 12.2, 0.95, 210),
        # South amphitheater ridge behind the cove
        ("pine_sapling_b",  -5.8, -22.0, 0.95,  60),
        ("pine_sapling_c",   2.2, -21.5, 0.95, 175),
        # Lighthouse east/northeast promontory framing (iconic Pacific NW coastal silhouette!)
        ("pine_tree_01_b",  19.8, -10.8, 0.62,  95),
        ("pine_tree_01_c",  21.0, -18.5, 0.68, 315),
        ("pine_sapling_b",  15.6, -22.8, 0.95,  45),
        ("pine_sapling_c",  18.0,  -5.8, 0.88, 160),
        # Cozy coastal sapling on the headland crest above Hearthside Nook (breaks up smooth hill profile!)
        ("pine_sapling_c",  11.8,  -3.2, 0.78, 285),
    ]
    for i, (proto, tx, ty, sc, yaw_d) in enumerate(tree_specs):
        tz = terrain_height(tx, ty) - 0.38
        spawn_instance(
            proto,
            f"CoastalPine_{i + 1}",
            col,
            loc=(tx, ty, tz),
            rot_euler=(math.radians(RNG.uniform(-4.5, -1.5)), math.radians(RNG.uniform(1.0, 3.5)), math.radians(yaw_d)),
            scale=sc,
        )

    # --- B. Real Poly Haven Ferns (`fern_02_a/b/c`) around boulders, nook, path borders & porch ---
    fern_protos = ["fern_02_a", "fern_02_b", "fern_02_c"]
    fern_spots = [
        ( 7.6, -6.2), ( 8.4, -9.2), ( 4.2, -9.4), ( 3.4, -7.2),
        ( 6.8, -4.4), ( 4.6, -3.8), ( 1.8, -5.8), ( 2.5, -11.4),
        ( 6.2, -13.5), ( 8.8, -16.2), (10.2, -15.8), (12.8, -9.2),
        (14.8, -9.8), ( 8.2, -11.2), (-4.5, -3.5), ( 9.5, -4.2),
    ]
    for i, (fx, fy) in enumerate(fern_spots):
        pd, _ = closest_path_info(fx, fy)
        if pd < 1.05:
            continue
        fz = terrain_height(fx, fy) - 0.04
        if fz < 0.9:
            continue
        sc = RNG.uniform(1.10, 1.60)
        spawn_instance(
            fern_protos[i % len(fern_protos)],
            f"CoastalFern_{i + 1}",
            col,
            loc=(fx, fy, fz),
            rot_euler=(RNG.uniform(-0.08, 0.08), RNG.uniform(-0.08, 0.08), RNG.uniform(0, 6.28)),
            scale=sc,
        )

    # --- C. Real Poly Haven Coastal Grass Tufts (`grass_tall_a/b`, `grass_mid_b`) ---
    grass_protos = ["grass_tall_a", "grass_tall_b", "grass_mid_b"]
    placed_grass = 0
    for _ in range(200):
        gx = RNG.uniform(-16.0, 18.0)
        gy = RNG.uniform(-18.5, 4.0)
        gz = terrain_height(gx, gy)
        if gz < 0.88 or gz > 8.2:
            continue
        if abs(gx - DOCK_X) < 2.2 and gy > 0.3:
            continue
        if math.hypot(gx - LIGHTHOUSE_POS.x, gy - LIGHTHOUSE_POS.y) < 3.6:
            continue
        if math.hypot(gx - MARA_POS.x, gy - MARA_POS.y) < 2.4:
            continue
        if math.hypot(gx - HEARTH_POS.x, gy - HEARTH_POS.y) < 2.3:
            continue
        pd, _ = closest_path_info(gx, gy)
        if pd < 1.15:
            continue
        if terrain_normal(gx, gy).z < 0.74:
            continue
        proto = grass_protos[placed_grass % len(grass_protos)]
        sc = RNG.uniform(2.0, 3.0)
        spawn_instance(
            proto,
            f"CoastalGrass_{placed_grass + 1}",
            col,
            loc=(gx, gy, gz - 0.03),
            rot_euler=(0.0, 0.0, RNG.uniform(0, 6.28)),
            scale=(sc, sc, sc * RNG.uniform(0.95, 1.30)),
        )
        placed_grass += 1
        if placed_grass >= 30:
            break


# ---------------------------------------------------------------------------
# 9. Cycles-Only Physical Twilight Ocean (`Water_CyclesOnly`)
# ---------------------------------------------------------------------------
def build_cycles_water(col):
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    bmesh.ops.create_grid(
        bm,
        x_segments=48,
        y_segments=48,
        size=1800.0,
        matrix=Matrix.Translation((0.0, 900.0, 0.0)),
    )
    # World-space meter UVs so water_normal.png tiles seamlessly across the cove & horizon!
    for f in bm.faces:
        for loop in f.loops:
            p = loop.vert.co
            loop[uv_layer].uv = (p.x * 0.14, p.y * 0.14)

    mesh = bpy.data.meshes.new("Cycles_OceanWater")
    bm.to_mesh(mesh)
    bm.free()
    set_smooth(mesh, True)

    mat = bpy.data.materials.new("Water_TwilightOcean")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    # Deep physical dark twilight ocean water — crisp Fresnel reflections of Luma, Vesper, dusk clouds & lanterns!
    bsdf.inputs["Base Color"].default_value = (0.004, 0.012, 0.026, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.072
    bsdf.inputs["IOR"].default_value = 1.333
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.62
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = 0.30
        bsdf.inputs["Coat Roughness"].default_value = 0.035

    water_nor_img = bpy.data.images.load(os.path.join(CUSTOM_TEX_DIR, "water_normal.png"), check_existing=True)
    water_nor_img.colorspace_settings.name = 'Non-Color'

    tc = nt.nodes.new("ShaderNodeTexCoord")

    # Layer 1: Broad coastal swells stretched parallel to shore (non-harmonic scale breaks tiling!)
    mp1 = nt.nodes.new("ShaderNodeMapping")
    mp1.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(11.0))
    mp1.inputs["Scale"].default_value = (0.32, 0.92, 1.0)
    t1 = nt.nodes.new("ShaderNodeTexImage")
    t1.image = water_nor_img

    # Layer 2: Finer cross-ripples rotated 53 deg at prime-ratio scale for completely organic ocean sparkle!
    mp2 = nt.nodes.new("ShaderNodeMapping")
    mp2.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(53.0))
    mp2.inputs["Scale"].default_value = (1.17, 2.63, 1.0)
    t2 = nt.nodes.new("ShaderNodeTexImage")
    t2.image = water_nor_img

    mix_n = nt.nodes.new("ShaderNodeMix")
    mix_n.data_type = 'RGBA'
    mix_n.inputs["Factor"].default_value = 0.46

    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.inputs["Strength"].default_value = 0.28

    # Organic long-wave sea swell procedural bump so reflections stretch smoothly without grid regularity!
    mp_n = nt.nodes.new("ShaderNodeMapping")
    mp_n.inputs["Scale"].default_value = (0.28, 1.35, 1.0)
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 0.85
    noise.inputs["Detail"].default_value = 6.0
    noise.inputs["Roughness"].default_value = 0.58
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.14
    bump.inputs["Distance"].default_value = 0.08

    nt.links.new(tc.outputs["UV"], mp1.inputs["Vector"])
    nt.links.new(mp1.outputs["Vector"], t1.inputs["Vector"])
    nt.links.new(tc.outputs["UV"], mp2.inputs["Vector"])
    nt.links.new(mp2.outputs["Vector"], t2.inputs["Vector"])
    nt.links.new(t1.outputs["Color"], mix_n.inputs["A"])
    nt.links.new(t2.outputs["Color"], mix_n.inputs["B"])
    nt.links.new(mix_n.outputs["Result"], nmap.inputs["Color"])
    nt.links.new(tc.outputs["Object"], mp_n.inputs["Vector"])
    nt.links.new(mp_n.outputs["Vector"], noise.inputs["Vector"])
    nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(nmap.outputs["Normal"], bump.inputs["Normal"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    mesh.materials.append(mat)
    obj = bpy.data.objects.new("Cycles_OceanWater", mesh)
    link_obj(obj, col)
    return obj


# ---------------------------------------------------------------------------
# 10. Cycles-Only Photorealistic Twilight HDRI Sky, Cratered Twin Moons & Veil
# ---------------------------------------------------------------------------
def make_cratered_moon_material(name, albedo_path, normal_path, sun_dir, strength, dark_sky_tint, warm_tint):
    """
    Photorealistic oblique-lit lunar shader using real crater albedo + normal maps:
      - Crisp 3D normal-mapped crater relief + waxing-gibbous terminator
      - Shadowed crescent fades smoothly into atmospheric transparency (just like a real moon
        hanging in a coastal twilight sky — ZERO pasted-on dark sphere edge!)
    """
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    transp = nt.nodes.new("ShaderNodeBsdfTransparent")
    em = nt.nodes.new("ShaderNodeEmission")
    em.inputs["Strength"].default_value = strength

    tc = nt.nodes.new("ShaderNodeTexCoord")

    t_alb = nt.nodes.new("ShaderNodeTexImage")
    t_alb.image = bpy.data.images.load(albedo_path, check_existing=True)

    t_nor = nt.nodes.new("ShaderNodeTexImage")
    t_nor.image = bpy.data.images.load(normal_path, check_existing=True)
    t_nor.image.colorspace_settings.name = 'Non-Color'

    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.inputs["Strength"].default_value = 1.45

    bc = nt.nodes.new("ShaderNodeBrightContrast")
    bc.inputs["Bright"].default_value = -0.04
    bc.inputs["Contrast"].default_value = 0.24

    tint_mix = nt.nodes.new("ShaderNodeMix")
    tint_mix.data_type = 'RGBA'
    tint_mix.blend_type = 'MULTIPLY'
    tint_mix.inputs["Factor"].default_value = 1.0
    tint_mix.inputs["B"].default_value = (*warm_tint, 1.0)

    # Oblique sunlight dot product against normal-mapped lunar surface normal
    dot = nt.nodes.new("ShaderNodeVectorMath")
    dot.operation = 'DOT_PRODUCT'
    sd = Vector(sun_dir).normalized()
    dot.inputs[1].default_value = (sd.x, sd.y, sd.z)

    # Lit crescent/gibbous phase factor (0 on shadow limb -> 1 on sunlit highlands!)
    mr_lit = nt.nodes.new("ShaderNodeMapRange")
    mr_lit.interpolation_type = 'SMOOTHSTEP'
    mr_lit.inputs["From Min"].default_value = -0.18
    mr_lit.inputs["From Max"].default_value = 0.65
    mr_lit.inputs["To Min"].default_value = 0.0
    mr_lit.inputs["To Max"].default_value = 1.0
    mr_lit.clamp = True

    # Atmospheric opacity: sunlit side = 1.0 solid moon, dark limb = 0.14 subtle earthshine blending into twilight sky!
    mr_opac = nt.nodes.new("ShaderNodeMapRange")
    mr_opac.interpolation_type = 'SMOOTHSTEP'
    mr_opac.inputs["From Min"].default_value = -0.18
    mr_opac.inputs["From Max"].default_value = 0.22
    mr_opac.inputs["To Min"].default_value = 0.14
    mr_opac.inputs["To Max"].default_value = 1.0
    mr_opac.clamp = True

    # Color on lit side = cratered lunar albedo * tint; on dark limb = soft faint twilight earthshine
    mix_col = nt.nodes.new("ShaderNodeMix")
    mix_col.data_type = 'RGBA'
    mix_col.inputs["A"].default_value = (*dark_sky_tint, 1.0)

    # Prevent rays through the semi-transparent dark limb from hitting the inner backfaces of the sphere!
    geom_m = nt.nodes.new("ShaderNodeNewGeometry")
    inv_bf = nt.nodes.new("ShaderNodeMath")
    inv_bf.operation = 'SUBTRACT'
    inv_bf.inputs[0].default_value = 1.0
    opac_front = nt.nodes.new("ShaderNodeMath")
    opac_front.operation = 'MULTIPLY'

    mix_s = nt.nodes.new("ShaderNodeMixShader")

    nt.links.new(tc.outputs["UV"], t_alb.inputs["Vector"])
    nt.links.new(tc.outputs["UV"], t_nor.inputs["Vector"])
    nt.links.new(t_nor.outputs["Color"], nmap.inputs["Color"])
    nt.links.new(t_alb.outputs["Color"], bc.inputs["Color"])
    nt.links.new(bc.outputs["Color"], tint_mix.inputs["A"])
    nt.links.new(nmap.outputs["Normal"], dot.inputs[0])
    nt.links.new(dot.outputs["Value"], mr_lit.inputs["Value"])
    nt.links.new(dot.outputs["Value"], mr_opac.inputs["Value"])
    nt.links.new(mr_lit.outputs["Result"], mix_col.inputs["Factor"])
    nt.links.new(tint_mix.outputs["Result"], mix_col.inputs["B"])
    nt.links.new(mix_col.outputs["Result"], em.inputs["Color"])
    nt.links.new(geom_m.outputs["Backfacing"], inv_bf.inputs[1])
    nt.links.new(mr_opac.outputs["Result"], opac_front.inputs[0])
    nt.links.new(inv_bf.outputs["Value"], opac_front.inputs[1])
    nt.links.new(opac_front.outputs["Value"], mix_s.inputs["Fac"])
    nt.links.new(transp.outputs["BSDF"], mix_s.inputs[1])
    nt.links.new(em.outputs["Emission"], mix_s.inputs[2])
    nt.links.new(mix_s.outputs["Shader"], out.inputs["Surface"])
    return mat


def create_uv_moon(name, radius, loc, mat, rot_euler, col):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=48, v_segments=28, radius=radius)
    uv_layer = bm.loops.layers.uv.new("UVMap")
    for f in bm.faces:
        us = []
        vs = []
        for l in f.loops:
            n = l.vert.co.normalized()
            u = 0.5 + math.atan2(n.y, n.x) / (2.0 * math.pi)
            v = 0.5 + math.asin(clamp(n.z, -1.0, 1.0)) / math.pi
            us.append(u)
            vs.append(v)
        if max(us) - min(us) > 0.5:
            us = [u + 1.0 if u < 0.5 else u for u in us]
        for l, u, v in zip(f.loops, us, vs):
            l[uv_layer].uv = (u, v)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    set_smooth(me, True)
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    ob.location = loc
    ob.rotation_euler = Euler(rot_euler, 'XYZ')
    ob.visible_shadow = False
    link_obj(ob, col)
    return ob


def build_stardust_veil_ribbon(col, luma_pos, vesper_pos):
    """
    Build a delicate curved translucent cosmic ribbon sweeping around and linking Luma & Vesper,
    textured with `stardust_veil.png` (ZERO polka-dot icospheres!).
    """
    center_m = (luma_pos + vesper_pos) * 0.5
    axis_major = vesper_pos - luma_pos
    semi_a = axis_major.length * 0.94
    u_ax = axis_major.normalized()
    view_ax = center_m.normalized()
    v_ax = u_ax.cross(view_ax).normalized()
    w_ax = u_ax.cross(v_ax).normalized()
    semi_b = semi_a * 0.34

    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    segs_u = 96
    segs_v = 4
    ribbon_half_w = 5.4

    grid = []
    for iu in range(segs_u + 1):
        uf = iu / float(segs_u)
        ang = uf * 2.0 * math.pi
        # Graceful figure-ellipse looping softly behind Luma and in front of Vesper
        p_c = (
            center_m
            + u_ax * (math.cos(ang) * semi_a)
            + v_ax * (math.sin(ang) * semi_b)
            + w_ax * (math.sin(ang) * 8.0)
        )
        # Tangent & billboard-ish normal facing viewer so ribbon reads cleanly across the sky
        tan = (
            -u_ax * (math.sin(ang) * semi_a)
            + v_ax * (math.cos(ang) * semi_b)
            + w_ax * (math.cos(ang) * 8.0)
        ).normalized()
        width_dir = tan.cross(view_ax).normalized()
        # Gently taper width along the loop for organic wispy nebula dynamics
        w_cur = ribbon_half_w * (0.72 + 0.36 * math.sin(ang * 2.0 + 0.6))
        row = []
        for iv in range(segs_v + 1):
            vf = iv / float(segs_v)
            p = p_c + width_dir * ((vf - 0.5) * 2.0 * w_cur)
            row.append(bm.verts.new(p))
        grid.append(row)

    for iu in range(segs_u):
        for iv in range(segs_v):
            f = bm.faces.new((
                grid[iu][iv],
                grid[iu + 1][iv],
                grid[iu + 1][iv + 1],
                grid[iu][iv + 1],
            ))
            uvs = [
                (iu / float(segs_u) * 2.0, iv / float(segs_v)),
                ((iu + 1) / float(segs_u) * 2.0, iv / float(segs_v)),
                ((iu + 1) / float(segs_u) * 2.0, (iv + 1) / float(segs_v)),
                (iu / float(segs_u) * 2.0, (iv + 1) / float(segs_v)),
            ]
            for l, uv in zip(f.loops, uvs):
                l[uv_layer].uv = uv

    me = bpy.data.meshes.new("Stardust_VeilRibbon")
    bm.to_mesh(me)
    bm.free()
    set_smooth(me, True)

    mat = bpy.data.materials.new("Mat_StardustVeil")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    transp = nt.nodes.new("ShaderNodeBsdfTransparent")
    em = nt.nodes.new("ShaderNodeEmission")
    em.inputs["Color"].default_value = (1.0, 0.90, 0.72, 1.0)
    em.inputs["Strength"].default_value = 2.65

    tc = nt.nodes.new("ShaderNodeTexCoord")
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(os.path.join(CUSTOM_TEX_DIR, "stardust_veil.png"), check_existing=True)

    rgb2bw = nt.nodes.new("ShaderNodeRGBToBW")
    mul = nt.nodes.new("ShaderNodeMath")
    mul.operation = 'MULTIPLY'
    mul.inputs[1].default_value = 0.78
    mul.use_clamp = True

    mix_s = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(tc.outputs["UV"], tex.inputs["Vector"])
    nt.links.new(tex.outputs["Color"], rgb2bw.inputs["Color"])
    nt.links.new(rgb2bw.outputs["Val"], mul.inputs[0])
    nt.links.new(mul.outputs["Value"], mix_s.inputs["Fac"])
    nt.links.new(transp.outputs["BSDF"], mix_s.inputs[1])
    nt.links.new(em.outputs["Emission"], mix_s.inputs[2])
    nt.links.new(mix_s.outputs["Shader"], out.inputs["Surface"])

    me.materials.append(mat)
    ob = bpy.data.objects.new("Stardust_VeilRibbon", me)
    ob.visible_shadow = False
    ob.visible_diffuse = False
    link_obj(ob, col)
    return ob


def build_cycles_sky_and_atmosphere(col, beacon_pos, lanterns):
    # --- A. Cratered Luma & Vesper with Real Oblique Twilight Phase Shading! ---
    dist = 230.0
    luma_pos = LUMA_DIR_B * dist
    vesper_pos = VESPER_DIR_B * dist

    # Oblique sunset/twilight sunlight vector lighting both moons from lower-west-front (waxing gibbous!)
    moon_sun_dir = Vector((-0.64, -0.58, 0.50)).normalized()

    mat_luma = make_cratered_moon_material(
        "Mat_Luma_Cratered",
        os.path.join(CUSTOM_TEX_DIR, "luma_albedo.png"),
        os.path.join(CUSTOM_TEX_DIR, "luma_normal.png"),
        sun_dir=moon_sun_dir,
        strength=1.45,
        dark_sky_tint=(0.032, 0.038, 0.072),
        warm_tint=(1.0, 0.92, 0.80),
    )
    create_uv_moon("Moon_Luma", 13.8, luma_pos, mat_luma, (0.25, -0.18, 1.1), col)

    mat_vesper = make_cratered_moon_material(
        "Mat_Vesper_Cratered",
        os.path.join(CUSTOM_TEX_DIR, "vesper_albedo.png"),
        os.path.join(CUSTOM_TEX_DIR, "vesper_normal.png"),
        sun_dir=moon_sun_dir,
        strength=1.65,
        dark_sky_tint=(0.025, 0.032, 0.068),
        warm_tint=(0.86, 0.93, 1.0),
    )
    create_uv_moon("Moon_Vesper", 7.0, vesper_pos, mat_vesper, (-0.15, 0.30, 2.4), col)

    # --- B. Wispy Translucent Stardust Veil Ribbon ---
    build_stardust_veil_ribbon(col, luma_pos, vesper_pos)

    # --- C. Subtle Atmospheric Sea-Mist Lighthouse Beacon Shaft (NOT a hard plastic cone!) ---
    beam_dir = Vector((-0.78, 0.58, -0.22)).normalized()
    beam_len = 28.0
    bm_beam = bmesh.new()
    p0 = beacon_pos + beam_dir * 1.25
    p1 = beacon_pos + beam_dir * beam_len
    add_cylinder(bm_beam, p0, p1, 0.65, 3.60, segs=32, mat_idx=0, cap=False)
    m_beam = bpy.data.meshes.new("Lighthouse_BeaconMist")
    bm_beam.to_mesh(m_beam)
    bm_beam.free()
    set_smooth(m_beam, True)

    mat_beam = bpy.data.materials.new("Mat_BeaconMist")
    mat_beam.use_nodes = True
    nt = mat_beam.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    transp = nt.nodes.new("ShaderNodeBsdfTransparent")
    em = nt.nodes.new("ShaderNodeEmission")
    em.inputs["Color"].default_value = (1.0, 0.78, 0.38, 1.0)
    em.inputs["Strength"].default_value = 0.72

    # Ultra-soft cubic edge fade so the cone edges dissolve invisibly into twilight mist
    lw = nt.nodes.new("ShaderNodeLayerWeight")
    lw.inputs["Blend"].default_value = 0.50
    inv_lw = nt.nodes.new("ShaderNodeMath")
    inv_lw.operation = 'SUBTRACT'
    inv_lw.inputs[0].default_value = 1.0
    pow_lw = nt.nodes.new("ShaderNodeMath")
    pow_lw.operation = 'POWER'
    pow_lw.inputs[1].default_value = 3.8

    geom = nt.nodes.new("ShaderNodeNewGeometry")
    vec_dist = nt.nodes.new("ShaderNodeVectorMath")
    vec_dist.operation = 'DISTANCE'
    vec_dist.inputs[1].default_value = (beacon_pos.x, beacon_pos.y, beacon_pos.z)

    map_d = nt.nodes.new("ShaderNodeMapRange")
    map_d.inputs["From Min"].default_value = 1.5
    map_d.inputs["From Max"].default_value = beam_len
    map_d.inputs["To Min"].default_value = 0.085
    map_d.inputs["To Max"].default_value = 0.0
    map_d.clamp = True

    # Subtle sea-mist noise texture so the shaft feels atmospheric
    mist_n = nt.nodes.new("ShaderNodeTexNoise")
    mist_n.inputs["Scale"].default_value = 0.22
    mist_n.inputs["Detail"].default_value = 3.0
    mist_mr = nt.nodes.new("ShaderNodeMapRange")
    mist_mr.inputs["From Min"].default_value = 0.25
    mist_mr.inputs["From Max"].default_value = 0.75
    mist_mr.inputs["To Min"].default_value = 0.55
    mist_mr.inputs["To Max"].default_value = 1.15
    mist_mr.clamp = True

    mul1 = nt.nodes.new("ShaderNodeMath")
    mul1.operation = 'MULTIPLY'
    mul2 = nt.nodes.new("ShaderNodeMath")
    mul2.operation = 'MULTIPLY'

    mix_s = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(lw.outputs["Facing"], inv_lw.inputs[1])
    nt.links.new(inv_lw.outputs["Value"], pow_lw.inputs[0])
    nt.links.new(geom.outputs["Position"], vec_dist.inputs[0])
    nt.links.new(geom.outputs["Position"], mist_n.inputs["Vector"])
    nt.links.new(mist_n.outputs["Fac"], mist_mr.inputs["Value"])
    nt.links.new(vec_dist.outputs["Value"], map_d.inputs["Value"])
    nt.links.new(pow_lw.outputs["Value"], mul1.inputs[0])
    nt.links.new(map_d.outputs["Result"], mul1.inputs[1])
    nt.links.new(mul1.outputs["Value"], mul2.inputs[0])
    nt.links.new(mist_mr.outputs["Result"], mul2.inputs[1])
    nt.links.new(mul2.outputs["Value"], mix_s.inputs["Fac"])
    nt.links.new(transp.outputs["BSDF"], mix_s.inputs[1])
    nt.links.new(em.outputs["Emission"], mix_s.inputs[2])
    nt.links.new(mix_s.outputs["Shader"], out.inputs["Surface"])

    m_beam.materials.append(mat_beam)
    obj_beam = bpy.data.objects.new("Lighthouse_BeaconMist", m_beam)
    obj_beam.visible_shadow = False
    obj_beam.visible_diffuse = False
    link_obj(obj_beam, col)

    # --- D. Deep Blue-Hour / Golden-Dusk Photographic Twilight HDRI (`aarfontein_dusk_2k.hdr`) + Stars! ---
    # Preserves authentic photographic cloud wisps & IBL from aarfontein_dusk_2k.hdr while grading
    # from overcast daytime grey into rich warm-apricot sea-horizon afterglow -> deep starry twilight indigo!
    world = bpy.data.worlds.new("Twinmoon_TwilightHDRI")
    bpy.context.scene.world = world
    world.use_nodes = True
    wnt = world.node_tree
    wnt.nodes.clear()

    w_out = wnt.nodes.new("ShaderNodeOutputWorld")
    w_bg = wnt.nodes.new("ShaderNodeBackground")
    w_bg.inputs["Strength"].default_value = 0.78

    w_tc = wnt.nodes.new("ShaderNodeTexCoord")
    w_mp = wnt.nodes.new("ShaderNodeMapping")
    w_mp.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(-50.0))

    w_env = wnt.nodes.new("ShaderNodeTexEnvironment")
    w_env.image = bpy.data.images.load(HDRI_PATH, check_existing=True)

    # Extract photographic cloud luminance/texture from the HDRI so real clouds modulate our twilight gradient!
    w_bw = wnt.nodes.new("ShaderNodeRGBToBW")
    w_cloud_mr = wnt.nodes.new("ShaderNodeMapRange")
    w_cloud_mr.inputs["From Min"].default_value = 0.08
    w_cloud_mr.inputs["From Max"].default_value = 0.85
    w_cloud_mr.inputs["To Min"].default_value = 0.55
    w_cloud_mr.inputs["To Max"].default_value = 1.48
    w_cloud_mr.clamp = True

    w_sep = wnt.nodes.new("ShaderNodeSeparateXYZ")

    # Elevation-driven true coastal blue-hour twilight palette!
    w_ramp = wnt.nodes.new("ShaderNodeValToRGB")
    cr = w_ramp.color_ramp
    cr.interpolation = 'B_SPLINE'
    cr.elements[0].position = 0.0
    cr.elements[0].color = (0.04, 0.05, 0.11, 1.0)
    cr.elements[1].position = 0.024
    cr.elements[1].color = (0.88, 0.36, 0.16, 1.0)   # Glowing warm coastal sunset horizon (masks distant land mesa!)
    e2 = cr.elements.new(0.085)
    e2.color = (0.38, 0.17, 0.25, 1.0)               # Dusky rose-plum cloud band
    e3 = cr.elements.new(0.20)
    e3.color = (0.055, 0.068, 0.165, 1.0)            # Deep twilight blue-hour
    e4 = cr.elements.new(0.45)
    e4.color = (0.016, 0.024, 0.075, 1.0)            # Starry coastal midnight indigo zenith

    # Modulate twilight gradient by photographic HDRI cloud structure (blend 75% graded clouds + 25% smooth dusk haze near horizon)
    w_cloud_mul = wnt.nodes.new("ShaderNodeMix")
    w_cloud_mul.data_type = 'RGBA'
    w_cloud_mul.blend_type = 'MULTIPLY'

    # Keep the very lowest horizon (z < 0.035) smoothly free of the HDRI's flat inland mesa silhouette!
    w_mesa_mask = wnt.nodes.new("ShaderNodeMapRange")
    w_mesa_mask.inputs["From Min"].default_value = 0.025
    w_mesa_mask.inputs["From Max"].default_value = 0.095
    w_mesa_mask.inputs["To Min"].default_value = 0.0
    w_mesa_mask.inputs["To Max"].default_value = 0.78
    w_mesa_mask.clamp = True

    # Crisp fine twilight stars in the deep upper indigo sky (z > 0.14)
    w_vor = wnt.nodes.new("ShaderNodeTexVoronoi")
    w_vor.inputs["Scale"].default_value = 215.0
    w_star_mr = wnt.nodes.new("ShaderNodeMapRange")
    w_star_mr.inputs["From Min"].default_value = 0.0
    w_star_mr.inputs["From Max"].default_value = 0.036
    w_star_mr.inputs["To Min"].default_value = 1.95
    w_star_mr.inputs["To Max"].default_value = 0.0
    w_star_mr.clamp = True

    w_elev = wnt.nodes.new("ShaderNodeMapRange")
    w_elev.inputs["From Min"].default_value = 0.14
    w_elev.inputs["From Max"].default_value = 0.30
    w_elev.inputs["To Min"].default_value = 0.0
    w_elev.inputs["To Max"].default_value = 1.0
    w_elev.clamp = True

    w_star_mul = wnt.nodes.new("ShaderNodeMath")
    w_star_mul.operation = 'MULTIPLY'

    w_add = wnt.nodes.new("ShaderNodeMix")
    w_add.data_type = 'RGBA'
    w_add.blend_type = 'ADD'
    w_add.inputs["B"].default_value = (1.0, 0.95, 0.88, 1.0)

    wnt.links.new(w_tc.outputs["Generated"], w_mp.inputs["Vector"])
    wnt.links.new(w_mp.outputs["Vector"], w_env.inputs["Vector"])
    wnt.links.new(w_env.outputs["Color"], w_bw.inputs["Color"])
    wnt.links.new(w_bw.outputs["Val"], w_cloud_mr.inputs["Value"])
    wnt.links.new(w_tc.outputs["Generated"], w_sep.inputs["Vector"])
    wnt.links.new(w_sep.outputs["Z"], w_ramp.inputs["Fac"])
    wnt.links.new(w_sep.outputs["Z"], w_mesa_mask.inputs["Value"])
    wnt.links.new(w_mesa_mask.outputs["Result"], w_cloud_mul.inputs["Factor"])
    wnt.links.new(w_ramp.outputs["Color"], w_cloud_mul.inputs["A"])
    wnt.links.new(w_cloud_mr.outputs["Result"], w_cloud_mul.inputs["B"])

    wnt.links.new(w_tc.outputs["Generated"], w_vor.inputs["Vector"])
    wnt.links.new(w_vor.outputs["Distance"], w_star_mr.inputs["Value"])
    wnt.links.new(w_sep.outputs["Z"], w_elev.inputs["Value"])
    wnt.links.new(w_star_mr.outputs["Result"], w_star_mul.inputs[0])
    wnt.links.new(w_elev.outputs["Result"], w_star_mul.inputs[1])
    wnt.links.new(w_star_mul.outputs["Value"], w_add.inputs["Factor"])
    wnt.links.new(w_cloud_mul.outputs["Result"], w_add.inputs["A"])
    wnt.links.new(w_add.outputs["Result"], w_bg.inputs["Color"])
    wnt.links.new(w_bg.outputs["Background"], w_out.inputs["Surface"])

    # --- E. Cinematic Key, Dusk Rim & Practical Warm Lights ---
    def add_light(name, ltype, loc, color, energy, radius=0.2, rot=None, spot_size=0.45):
        ld = bpy.data.lights.new(name=name, type=ltype)
        ld.color = color
        ld.energy = energy
        if ltype == 'POINT':
            ld.shadow_soft_size = radius
        elif ltype == 'SUN':
            ld.angle = math.radians(4.0)
        elif ltype == 'SPOT':
            ld.shadow_soft_size = radius
            ld.spot_size = spot_size
            ld.spot_blend = 0.65
        lo = bpy.data.objects.new(name=name, object_data=ld)
        lo.location = loc
        if rot is not None:
            lo.rotation_euler = rot
        link_obj(lo, col)
        return lo

    # Crisp cool-silver Twin-Moon key sun aligned with Luma
    moon_q = Vector((0, 0, -1)).rotation_difference((-LUMA_DIR_B).normalized())
    add_light("Moon_KeyLight", 'SUN', (0, 0, 30), (0.78, 0.86, 1.0), 0.58, rot=moon_q.to_euler())

    # Warm golden-apricot horizon afterglow rim raking across the photogrammetry cliffs & pines!
    dusk_dir = Vector((-0.55, 0.80, 0.18)).normalized()
    dusk_q = Vector((0, 0, -1)).rotation_difference((-dusk_dir).normalized())
    add_light("Dusk_HorizonRim", 'SUN', (0, 0, 30), (1.0, 0.52, 0.24), 0.54, rot=dusk_q.to_euler())

    # Practical warm point lights at every lantern & campfire (lush golden contrast against blue-hour dusk!)
    for lt in lanterns:
        add_light(
            f"Light_{lt['name']}",
            'POINT',
            lt["pos_b"],
            tuple(lt["color"]),
            lt["intensity"] * 1.55,
            radius=lt["radius"],
        )

    # Lighthouse Fresnel internal glow & directional sweeping beacon spot
    add_light("Light_BeaconCore", 'POINT', beacon_pos, (1.0, 0.78, 0.36), 820.0, radius=0.50)
    beam_q = Vector((0, 0, -1)).rotation_difference(beam_dir)
    add_light(
        "Light_BeaconSpot",
        'SPOT',
        beacon_pos + beam_dir * 1.4,
        (1.0, 0.78, 0.38),
        14000.0,
        radius=0.45,
        rot=beam_q.to_euler(),
        spot_size=math.radians(24.0),
    )

    # Gentle warm interior spill from cottage window illuminating Mara & logbook naturally
    win_spill_pos = LIGHTHOUSE_POS + PORCH_DIR * 3.65 + Vector((0, 0, 1.85))
    add_light("Light_PorchWarmFill", 'POINT', win_spill_pos, (1.0, 0.66, 0.32), 34.0, radius=0.55)


# ---------------------------------------------------------------------------
# 11. Cinematic Cameras & Cycles CPU/CUDA + AgX Setup
# ---------------------------------------------------------------------------
def create_aimed_camera(name, pos, target, lens=32.0, dof_fstop=2.8, col=None):
    cd = bpy.data.cameras.new(name)
    cd.lens = lens
    cd.clip_start = 0.1
    cd.clip_end = 1000.0
    cd.dof.use_dof = True
    cd.dof.focus_distance = (Vector(target) - Vector(pos)).length
    cd.dof.aperture_fstop = dof_fstop

    co = bpy.data.objects.new(name, cd)
    co.location = Vector(pos)
    direction = (Vector(target) - Vector(pos)).normalized()
    co.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()
    if col is not None:
        link_obj(co, col)
    return co


def configure_cycles_render(samples=64, width=1280, height=720):
    import shutil
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'

    prefs = bpy.context.preferences.addons['cycles'].preferences
    use_cuda = False
    try:
        prefs.compute_device_type = 'CUDA'
        prefs.get_devices()
        cuda_devs = [d for d in prefs.devices if d.type == 'CUDA']
        has_nvcc = shutil.which("nvcc") is not None
        has_pascal_gpu = any("1080" in d.name or "1070" in d.name or "1060" in d.name for d in cuda_devs)
        if cuda_devs and (has_nvcc or not has_pascal_gpu):
            for d in prefs.devices:
                d.use = (d.type == 'CUDA')
            scene.cycles.device = 'GPU'
            use_cuda = True
            print("[CYCLES] Using CUDA GPU:", [d.name for d in cuda_devs])
    except Exception as e:
        print(f"[CYCLES] CUDA init note: {e}")

    if not use_cuda:
        prefs.compute_device_type = 'NONE'
        scene.cycles.device = 'CPU'
        print("[CYCLES] Using multi-core Cycles CPU + OpenImageDenoise")

    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.025
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = 'OPENIMAGEDENOISE'
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 4
    scene.cycles.transmission_bounces = 6
    scene.cycles.volume_bounces = 0
    scene.cycles.transparent_max_bounces = 12  # Extra alpha bounces for lush overlapping pine needles!
    scene.cycles.sample_clamp_indirect = 8.0

    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'

    # Filmic AgX color management with refined twilight contrast
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.view_settings.exposure = 0.15

    # Subtle optical Fog Glow for warm lanterns & Fresnel beacon halation (higher threshold so moons stay crisp!)
    ng = bpy.data.node_groups.new("Mindtide_Compositor", 'CompositorNodeTree')
    ng.interface.new_socket(name='Image', in_out='OUTPUT', socket_type='NodeSocketColor')
    scene.compositing_node_group = ng
    rl = ng.nodes.new("CompositorNodeRLayers")
    glare = ng.nodes.new("CompositorNodeGlare")
    out = ng.nodes.new("NodeGroupOutput")
    glare.inputs["Type"].default_value = 'Fog Glow'
    glare.inputs["Threshold"].default_value = 2.0
    glare.inputs["Strength"].default_value = 0.28
    glare.inputs["Size"].default_value = 0.65
    ng.links.new(rl.outputs["Image"], glare.inputs["Image"])
    ng.links.new(glare.outputs["Image"], out.inputs["Image"])


# ---------------------------------------------------------------------------
# 12. Metadata JSON & Optimized glTF Export (Preserving 1-to-1 Schema!)
# ---------------------------------------------------------------------------
def write_metadata(beacon_pos, logbook_pos, door_pos, hearth_fire_pos, lanterns):
    min_x, max_x = -45.0, 45.0
    min_z, max_z = -45.0, 45.0
    cols, rows = 129, 129

    heights = []
    for r in range(rows):
        z_g = min_z + (max_z - min_z) * r / float(rows - 1)
        y_b = -z_g
        for c in range(cols):
            x_g = min_x + (max_x - min_x) * c / float(cols - 1)
            h = terrain_height(x_g, y_b)
            heights.append(round(h, 4))

    spawn_b = Vector((DOCK_X, 13.5, DOCK_Z))
    spawn_look_b = Vector((7.5, -9.5, 6.2))

    porch_min_b = Vector((9.5, -14.2, 6.0))
    porch_max_b = Vector((13.6, -9.6, 6.8))
    porch_min_g = [round(porch_min_b.x, 4), round(porch_min_b.z, 4), round(-porch_max_b.y, 4)]
    porch_max_g = [round(porch_max_b.x, 4), round(porch_max_b.z, 4), round(-porch_min_b.y, 4)]

    dock_min_g = [round(DOCK_X - DOCK_WIDTH * 0.5 - 0.15, 4), 0.0, round(-(DOCK_Y_END + 0.2), 4)]
    dock_max_g = [round(DOCK_X + DOCK_WIDTH * 0.5 + 0.15, 4), round(DOCK_Z + 0.25, 4), round(-(DOCK_Y_START - 0.5), 4)]

    meta = {
        "biome_id": "twinmoon_cove",
        "name": "Twinmoon Cove",
        "coordinate_system": "bevy_y_up_meters",
        "water_level_y": 0.0,
        "heightmap": {
            "min_x": min_x,
            "max_x": max_x,
            "min_z": min_z,
            "max_z": max_z,
            "cols": cols,
            "rows": rows,
            "heights": heights,
        },
        "walkable_surfaces": [
            {
                "name": "lantern_dock",
                "min": dock_min_g,
                "max": dock_max_g,
                "top_y": DOCK_Z,
            },
            {
                "name": "lighthouse_porch",
                "min": porch_min_g,
                "max": porch_max_g,
                "top_y": 6.55,
            },
        ],
        "spawn": {
            "pos": b2g(spawn_b),
            "look_at": b2g(spawn_look_b),
        },
        "mara": {
            "pos": b2g(MARA_POS),
            "interact_radius": 3.5,
        },
        "lanterns": [
            {
                "name": lt["name"],
                "pos": b2g(lt["pos_b"]),
                "color": lt["color"],
                "intensity": lt["intensity"],
            }
            for lt in lanterns
        ],
        "lighthouse_beacon": {
            "pos": b2g(beacon_pos),
        },
        "interactables": [
            {
                "id": "mara",
                "name": "Mara — Lighthouse Keeper",
                "pos": b2g(MARA_POS + Vector((0, 0, 1.1))),
                "radius": 3.5,
                "kind": "npc",
            },
            {
                "id": "hearth_nook",
                "name": "Hearthside Nook",
                "pos": b2g(hearth_fire_pos + Vector((0, 0, 0.5))),
                "radius": 3.4,
                "kind": "overlook",
            },
            {
                "id": "rowboat",
                "name": "Tethered Coastal Pinnace",
                "pos": b2g(ROWBOAT_POS + Vector((0, 0, 0.7))),
                "radius": 4.2,
                "kind": "travel",
            },
            {
                "id": "lighthouse_logbook",
                "name": "Mara's Visitor Logbook",
                "pos": b2g(logbook_pos),
                "radius": 2.6,
                "kind": "lore",
            },
            {
                "id": "lighthouse_door",
                "name": "Cove Lighthouse Study",
                "pos": b2g(door_pos),
                "radius": 2.8,
                "kind": "portal",
            },
        ],
        "moons": {
            "luma_dir": b2g_dir(LUMA_DIR_B),
            "vesper_dir": b2g_dir(VESPER_DIR_B),
        },
    }

    with open(META_PATH, "w", encoding="utf-8") as f:
        json.dump(meta, f, indent=2)
    print(f"[META] Wrote {META_PATH} ({os.path.getsize(META_PATH):,} bytes)")


def export_biome_glb(col_biome):
    bpy.ops.object.select_all(action='DESELECT')
    unique_meshes = {}
    instanced_tris = 0
    instanced_verts = 0
    obj_count = 0

    for obj in col_biome.objects:
        if obj.type == 'MESH':
            obj.select_set(True)
            obj_count += 1
            me = obj.data
            mt = sum(max(1, len(p.vertices) - 2) for p in me.polygons)
            mv = len(me.vertices)
            instanced_tris += mt
            instanced_verts += mv
            unique_meshes[me.name] = (mv, mt)

    unique_verts = sum(v for v, _ in unique_meshes.values())
    unique_tris = sum(t for _, t in unique_meshes.values())

    bpy.ops.export_scene.gltf(
        filepath=GLB_PATH,
        export_format='GLB',
        use_selection=True,
        export_yup=True,
        export_texcoords=True,
        export_normals=True,
        export_materials='EXPORT',
        export_attributes=True,
        export_image_format='AUTO',
        export_image_quality=84,
    )
    glb_size = os.path.getsize(GLB_PATH)
    print(
        f"[GLB] Exported {GLB_PATH} ({glb_size / (1024*1024):.2f} MB | "
        f"{obj_count} objects | unique={unique_tris:,} tris, {unique_verts:,} verts | "
        f"total_instanced={instanced_tris:,} tris)"
    )
    return unique_verts, unique_tris, instanced_tris, glb_size


# ---------------------------------------------------------------------------
# Main Build & Render Orchestrator
# ---------------------------------------------------------------------------
def main():
    clear_scene()
    build_materials()

    col_biome = get_or_create_collection("Biome_TwinmoonCove")
    col_water = get_or_create_collection("Water_CyclesOnly")
    col_sky = get_or_create_collection("Sky_CyclesOnly")

    lanterns = []

    print("[BUILD] Multi-Material PBR Cove Terrain...")
    build_terrain(col_biome)

    print("[BUILD] Lantern Dock (PBR Planks + Real Lantern_01 & Barrel_01)...")
    _, _, bollard_pos = build_lantern_dock(col_biome, lanterns)

    print("[BUILD] Moored Coastal Pinnace (ship_pinnace)...")
    build_rowboat(col_biome, bollard_pos, lanterns)

    print("[BUILD] Winding Slate Cliff Path & Real Path Lanterns...")
    build_cliff_path(col_biome, lanterns)

    print("[BUILD] Hearthside Nook (Real painted_wooden_bench + Fire Ring)...")
    _, hearth_fire_pos = build_hearthside_nook(col_biome, lanterns)

    print("[BUILD] Architectural Cove Lighthouse & Porch...")
    _, beacon_pos, logbook_pos, door_pos, _ = build_lighthouse(col_biome, lanterns)

    print("[BUILD] Realistic Coastal Keeper Mara...")
    build_mara(col_biome)

    print("[BUILD] Photogrammetry Cliffs, Coastal Rocks, Pines, Ferns & Grass...")
    build_photogrammetry_rocks(col_biome)
    build_photogrammetry_foliage(col_biome)

    print("[BUILD] Cycles Physical Ocean, HDRI Twilight Sky & Cratered Twin Moons...")
    build_cycles_water(col_water)
    build_cycles_sky_and_atmosphere(col_sky, beacon_pos, lanterns)

    # Signature Cinematic Cameras:
    # 1. Hero Establishing Shot (wide panoramic coastal twilight view!)
    hero_cam_pos = Vector((-16.2, -18.2, 9.2))
    hero_cam_pos.z = max(hero_cam_pos.z, terrain_height(hero_cam_pos.x, hero_cam_pos.y) + 2.2)
    hero_cam = create_aimed_camera(
        "Cam_HeroEstablishing",
        pos=hero_cam_pos,
        target=Vector((4.8, 2.5, 11.4)),
        lens=21.0,
        dof_fstop=8.0,
        col=col_sky,
    )

    # 2. Cozy Lighthouse Porch Medium Shot — mathematically verified architectural Rule-of-Thirds!
    #    Positioned just outside the wide-open front threshold so BOTH Luma & Vesper + Stardust Veil
    #    gleam unobstructed over the twilight sea (left third), the corner post & brass lantern frame
    #    the porch edge (center), and Mara + Visitor Logbook + recessed glowing window shine on the right!
    porch_cam_pos = Vector((8.95, -12.65, 7.85))
    porch_cam = create_aimed_camera(
        "Cam_LighthousePorch",
        pos=porch_cam_pos,
        target=porch_cam_pos + Vector((0.67, 0.74, 0.14)).normalized() * 3.2,
        lens=20.0,
        dof_fstop=4.5,
        col=col_sky,
    )

    # Screen-space framing diagnostics
    from bpy_extras.object_utils import world_to_camera_view
    bpy.context.view_layer.update()
    key_pts = {
        "Dock_Tip": Vector((DOCK_X, DOCK_Y_END, DOCK_Z)),
        "Pinnace": ROWBOAT_POS + Vector((0, 0, 1.5)),
        "Hearth_Fire": hearth_fire_pos,
        "Mara_Head": MARA_POS + Vector((0, 0, 1.58)),
        "LH_Base": LIGHTHOUSE_POS,
        "LH_Beacon": beacon_pos,
        "LH_Finial": LIGHTHOUSE_POS + Vector((0, 0, 16.5)),
        "Luma": LUMA_DIR_B * 230.0,
        "Vesper": VESPER_DIR_B * 230.0,
    }
    for cname, cam in [("Hero", hero_cam), ("Porch", porch_cam)]:
        bpy.context.scene.camera = cam
        print(f"[FRAME {cname}]")
        for k, pt in key_pts.items():
            co = world_to_camera_view(bpy.context.scene, cam, pt)
            print(f"  {k:12s}: u={co.x:+.2f}, v={co.y:+.2f}, z={co.z:+.1f}")

    bpy.context.scene.camera = hero_cam
    configure_cycles_render(samples=64, width=1280, height=720)

    # Export glTF & Metadata before rendering
    export_biome_glb(col_biome)
    write_metadata(beacon_pos, logbook_pos, door_pos, hearth_fire_pos, lanterns)

    # Save master .blend
    bpy.ops.wm.save_as_mainfile(filepath=BLEND_PATH)
    print(f"[BLEND] Saved {BLEND_PATH} ({os.path.getsize(BLEND_PATH) / (1024*1024):.2f} MB)")

    # Render Hero Establishing Shot
    bpy.context.scene.camera = hero_cam
    bpy.context.scene.render.filepath = HERO_RENDER_PATH
    print(f"[RENDER] Rendering Hero Shot -> {HERO_RENDER_PATH}")
    bpy.ops.render.render(write_still=True)

    # Render Cozy Porch Shot
    bpy.context.scene.camera = porch_cam
    bpy.context.scene.render.filepath = PORCH_RENDER_PATH
    print(f"[RENDER] Rendering Porch Shot -> {PORCH_RENDER_PATH}")
    bpy.ops.render.render(write_still=True)

    # Leave Hero cam active in saved .blend
    bpy.context.scene.camera = hero_cam
    bpy.ops.wm.save_as_mainfile(filepath=BLEND_PATH)
    print("[DONE] Twinmoon Cove Photorealism V2 build & Cycles cinematics complete!")


if __name__ == "__main__":
    main()
