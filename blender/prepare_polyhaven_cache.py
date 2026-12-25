#!/usr/bin/env python3
"""
Mindtide — Poly Haven Photogrammetry & PBR Texture Optimizer

Creates lightweight, WebGL2-ready, pivot-centered .glb prototypes and
compact 1024px/512px PBR textures in:
  /home/kora/mindtide/assets_src/polyhaven/optimized/

Run with Blender 5.3.1:
  blender --background --python /home/kora/mindtide/blender/prepare_polyhaven_cache.py
"""

import json
import math
import os
import random
import bpy
import bmesh
import numpy as np
from mathutils import Vector, Matrix, Euler
from PIL import Image, ImageFilter

ROOT_DIR = "/home/kora/mindtide"
PH_MODELS = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "models")
PH_TEXTURES = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "textures")
OPT_DIR = os.path.join(ROOT_DIR, "assets_src", "polyhaven", "optimized")
OPT_MODELS = os.path.join(OPT_DIR, "models")
OPT_TEXTURES = os.path.join(OPT_DIR, "textures")

os.makedirs(OPT_MODELS, exist_ok=True)
os.makedirs(OPT_TEXTURES, exist_ok=True)


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def downscale_image_file(src, dst, max_size=1024, quality=88, force_jpg=True):
    """Save a compact resized copy of src to dst."""
    if os.path.exists(dst):
        return dst
    img = Image.open(src)
    w, h = img.size
    if max(w, h) > max_size:
        scale = max_size / float(max(w, h))
        img = img.resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.Resampling.LANCZOS)
    if force_jpg:
        if img.mode != "RGB":
            img = img.convert("RGB")
        img.save(dst, "JPEG", quality=quality, optimize=True)
    else:
        img.save(dst, "PNG", optimize=True)
    return dst


def prepare_pbr_textures():
    """Convert 6 Poly Haven PBR texture sets to compact 1024px JPGs (diff, nor_gl, arm)."""
    print("[OPT] Preparing compact 1024px PBR texture packs...")
    packs = [
        "aerial_beach_01",
        "aerial_grass_rock",
        "beige_wall_001",
        "brown_planks_07",
        "castle_wall_slates",
        "coast_land_rocks_01",
    ]
    for pid in packs:
        src_dir = os.path.join(PH_TEXTURES, pid)
        dst_dir = os.path.join(OPT_TEXTURES, pid)
        os.makedirs(dst_dir, exist_ok=True)
        # Diffuse -> 1024px JPG
        downscale_image_file(
            os.path.join(src_dir, "diffuse.jpg"),
            os.path.join(dst_dir, "diffuse.jpg"),
            max_size=1024,
            quality=86,
            force_jpg=True,
        )
        # Normal -> 1024px high-quality JPG (saves ~5.5MB per texture vs 16-bit PNG!)
        downscale_image_file(
            os.path.join(src_dir, "nor_gl.png"),
            os.path.join(dst_dir, "nor_gl.jpg"),
            max_size=1024,
            quality=90,
            force_jpg=True,
        )
        # ARM (AO=R, Rough=G, Metal=B) -> 512px JPG
        downscale_image_file(
            os.path.join(src_dir, "arm.jpg"),
            os.path.join(dst_dir, "arm.jpg"),
            max_size=512,
            quality=85,
            force_jpg=True,
        )
    print("[OPT] PBR texture packs ready.")


def create_pine_sprig_textures():
    """
    Extract real photographic pine-needle twig sprigs from Poly Haven's
    pine_sapling_medium_twig_diff_1k.jpg + nor_gl_1k.jpg and build a clean
    512x512 RGBA alpha-cutout pine bough atlas (4 lush overlapping sprigs fanned
    into a dense coastal pine bough!).
    """
    diff_out = os.path.join(OPT_TEXTURES, "pine_bough_rgba.png")
    nor_out = os.path.join(OPT_TEXTURES, "pine_bough_nor.jpg")
    if os.path.exists(diff_out) and os.path.exists(nor_out):
        return diff_out, nor_out

    src_diff = os.path.join(PH_MODELS, "pine_sapling_medium", "textures", "pine_sapling_medium_twig_diff_1k.jpg")
    src_nor = os.path.join(PH_MODELS, "pine_sapling_medium", "textures", "pine_sapling_medium_twig_nor_gl_1k.jpg")

    im_d = Image.open(src_diff).convert("RGB")
    im_n = Image.open(src_nor).convert("RGB")
    w, h = im_d.size

    # Crop the gorgeous vertical pine sprig in upper-left: x in [20..240], y in [30..455]
    crop_box = (int(w * 0.02), int(h * 0.03), int(w * 0.24), int(h * 0.45))
    sprig_d = im_d.crop(crop_box)
    sprig_n = im_n.crop(crop_box)

    # Also crop the second sprig on the right: x in [640..960], y in [335..530], rotate 90deg upright
    crop_box2 = (int(w * 0.64), int(h * 0.33), int(w * 0.96), int(h * 0.52))
    sprig2_d = im_d.crop(crop_box2).rotate(90, expand=True)
    sprig2_n = im_n.crop(crop_box2).rotate(90, expand=True)

    def make_rgba_sprig(sd, sn):
        arr = np.array(sd, dtype=np.float32)
        h_s, w_s = arr.shape[:2]
        # Black moat completely encloses the sprig; stray UV-padding triangles touch the crop border!
        mx = arr.max(axis=2)
        fg = mx > 12.0
        # BFS from all border foreground pixels to strip away border-touching UV-padding islands!
        visited = np.zeros((h_s, w_s), dtype=bool)
        queue = []
        for x in range(w_s):
            if fg[0, x]:
                visited[0, x] = True; queue.append((0, x))
            if fg[h_s - 1, x]:
                visited[h_s - 1, x] = True; queue.append((h_s - 1, x))
        for y in range(h_s):
            if fg[y, 0] and not visited[y, 0]:
                visited[y, 0] = True; queue.append((y, 0))
            if fg[y, w_s - 1] and not visited[y, w_s - 1]:
                visited[y, w_s - 1] = True; queue.append((y, w_s - 1))
        head = 0
        while head < len(queue):
            cy, cx = queue[head]; head += 1
            for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                ny, nx = cy + dy, cx + dx
                if 0 <= ny < h_s and 0 <= nx < w_s and fg[ny, nx] and not visited[ny, nx]:
                    visited[ny, nx] = True
                    queue.append((ny, nx))

        clean_fg = fg & (~visited)
        alpha = np.where(clean_fg, np.clip((mx - 10.0) / 16.0, 0.0, 1.0), 0.0)
        # Slightly boost lush coastal pine green & de-darken needle edges
        rgb = arr.copy()
        mask = alpha > 0.05
        inv_a = np.where(mask, 1.0 / np.maximum(alpha, 0.35), 1.0)
        rgb[..., 0] = np.clip(rgb[..., 0] * np.minimum(inv_a, 1.35) * 0.86, 0, 255)
        rgb[..., 1] = np.clip(rgb[..., 1] * np.minimum(inv_a, 1.35) * 1.12, 0, 255)
        rgb[..., 2] = np.clip(rgb[..., 2] * np.minimum(inv_a, 1.35) * 0.84, 0, 255)
        rgba = np.dstack([rgb, alpha * 255.0]).astype(np.uint8)
        n_arr = np.array(sn, dtype=np.uint8)
        n_rgba = np.dstack([n_arr, (alpha * 255.0).astype(np.uint8)])
        return Image.fromarray(rgba, "RGBA"), Image.fromarray(n_rgba, "RGBA")

    s1_d, s1_n = make_rgba_sprig(sprig_d, sprig_n)
    s2_d, s2_n = make_rgba_sprig(sprig2_d, sprig2_n)

    # Compose a dense, lush 512x512 pine bough cluster made of 7 radiating real Poly Haven sprigs!
    # So each quad card looks like a rich feathery coastal pine bough, not a sparse single twig!
    canvas_d = Image.new("RGBA", (512, 512), (24, 42, 22, 0))
    canvas_n = Image.new("RGBA", (512, 512), (128, 128, 255, 255))

    placements = [
        # (sprig_idx, scale, angle_deg, cx, cy)
        (0, 0.92, -48, 165, 300),
        (1, 0.90,  46, 345, 300),
        (0, 1.05, -24, 210, 260),
        (1, 1.02,  22, 302, 258),
        (0, 1.10,   0, 256, 235),
        (1, 0.82, -68, 145, 355),
        (0, 0.82,  66, 365, 355),
        (1, 0.88, -10, 240, 315),
        (0, 0.86,  14, 275, 315),
    ]
    for si, sc, ang, cx, cy in placements:
        sd, sn = (s1_d, s1_n) if si == 0 else (s2_d, s2_n)
        nw = max(16, int(sd.width * sc))
        nh = max(16, int(sd.height * sc))
        rd = sd.resize((nw, nh), Image.Resampling.LANCZOS).rotate(ang, expand=True, resample=Image.Resampling.BICUBIC)
        rn = sn.resize((nw, nh), Image.Resampling.LANCZOS).rotate(ang, expand=True, resample=Image.Resampling.BICUBIC)
        px = int(cx - rd.width * 0.5)
        py = int(cy - rd.height * 0.5)
        canvas_d.alpha_composite(rd, (px, py))
        canvas_n.alpha_composite(rn, (px, py))

    # Color-bleed RGB behind transparent pixels so mipmaps never get dark halos!
    arr_c = np.array(canvas_d, dtype=np.uint8)
    alpha_ch = arr_c[..., 3]
    # Fill transparent background RGB with rich pine green before saving RGBA
    bg_rgb = np.array([32, 52, 28], dtype=np.uint8)
    transparent_mask = alpha_ch < 8
    arr_c[transparent_mask, :3] = bg_rgb
    Image.fromarray(arr_c, "RGBA").save(diff_out, "PNG", optimize=True)
    canvas_n.convert("RGB").save(nor_out, "JPEG", quality=88, optimize=True)
    print(f"[OPT] Created pine bough alpha sprite: {diff_out}")
    return diff_out, nor_out


def downscale_material_images(max_size=512, jpg_quality=85):
    """Downscale all packed/linked textures in the current Blender scene to keep GLBs compact."""
    done = set()
    for img in bpy.data.images:
        if img.name in done or img.size[0] == 0:
            continue
        done.add(img.name)
        w, h = img.size
        if max(w, h) > max_size:
            scale = max_size / float(max(w, h))
            img.scale(max(1, int(w * scale)), max(1, int(h * scale)))


def decimate_object(obj, target_tris):
    """Apply clean UV-preserving COLLAPSE decimate to bring obj down to target_tris."""
    cur_tris = sum(max(1, len(p.vertices) - 2) for p in obj.data.polygons)
    if cur_tris <= target_tris:
        return cur_tris
    # Weld split glTF vertices slightly so COLLAPSE decimate can freely reduce high-density scans
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    ratio = max(0.002, min(1.0, target_tris / float(cur_tris)))
    mod = obj.modifiers.new("DecimateOpt", 'DECIMATE')
    mod.decimate_type = 'COLLAPSE'
    mod.ratio = ratio
    mod.use_collapse_triangulate = True
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=mod.name)
    new_tris = sum(max(1, len(p.vertices) - 2) for p in obj.data.polygons)
    return new_tris


def bake_world_transforms_and_recenter(objs, recenter_xy=True, z_ground_frac=0.0):
    """Apply all world transforms to mesh data and shift origin so base is at Z=0."""
    bpy.context.view_layer.update()
    mins = Vector((1e9, 1e9, 1e9))
    maxs = Vector((-1e9, -1e9, -1e9))
    for o in objs:
        for c in o.bound_box:
            wc = o.matrix_world @ Vector(c)
            for i in range(3):
                mins[i] = min(mins[i], wc[i])
                maxs[i] = max(maxs[i], wc[i])

    cx = 0.5 * (mins.x + maxs.x) if recenter_xy else 0.0
    cy = 0.5 * (mins.y + maxs.y) if recenter_xy else 0.0
    cz = mins.z + (maxs.z - mins.z) * z_ground_frac
    offset = Vector((-cx, -cy, -cz))

    for o in objs:
        mw = o.matrix_world.copy()
        o.parent = None
        o.matrix_world = Matrix.Identity(4)
        o.data.transform(Matrix.Translation(offset) @ mw)
        o.data.update()
    return mins, maxs


def optimize_simple_model(mid, target_tris, tex_size=512, z_ground_frac=0.0, select_nodes=None, separate_variants=None):
    """Import a Poly Haven glTF, decimate, recenter, and save optimized GLB(s)."""
    gltf = os.path.join(PH_MODELS, mid, f"{mid}_1k.gltf")
    if separate_variants:
        all_exist = all(os.path.exists(os.path.join(OPT_MODELS, f"{vname}.glb")) for vname in separate_variants.values())
        if all_exist:
            print(f"[OPT] Cached variants for {mid} exist, skipping.")
            return
    else:
        out_path = os.path.join(OPT_MODELS, f"{mid}.glb")
        if os.path.exists(out_path):
            print(f"[OPT] Cached {mid}.glb exists, skipping.")
            return

    clear_scene()
    bpy.ops.import_scene.gltf(filepath=gltf)
    meshes = [o for o in bpy.context.scene.objects if o.type == 'MESH']

    if separate_variants:
        downscale_material_images(max_size=tex_size)
        for src_name, dst_name in separate_variants.items():
            matches = [o for o in meshes if src_name in o.name]
            if not matches:
                print(f"[WARN] Variant {src_name} not found in {mid} ({[o.name for o in meshes]})")
                continue
            obj = matches[0]
            nt = decimate_object(obj, target_tris)
            bake_world_transforms_and_recenter([obj], recenter_xy=True, z_ground_frac=z_ground_frac)
            bpy.ops.object.select_all(action='DESELECT')
            obj.select_set(True)
            out_p = os.path.join(OPT_MODELS, f"{dst_name}.glb")
            bpy.ops.export_scene.gltf(
                filepath=out_p,
                export_format='GLB',
                use_selection=True,
                export_yup=True,
                export_materials='EXPORT',
                export_image_format='JPEG',
                export_image_quality=85,
            )
            print(f"[OPT] Saved {dst_name}.glb ({nt:,} tris, {os.path.getsize(out_p)//1024} KB)")
        return

    if select_nodes:
        keep = [o for o in meshes if any(o.name == s or o.name.startswith(s + ".") for s in select_nodes)]
        if not keep:
            keep = [o for o in meshes if any(s in o.name and "closed" not in o.name.lower() for s in select_nodes)]
        drop = [o for o in meshes if o not in keep]
        for o in drop:
            bpy.data.objects.remove(o, do_unlink=True)
        meshes = keep

    # Distribute target_tris proportionally across sub-meshes
    raw_tris = [sum(max(1, len(p.vertices) - 2) for p in o.data.polygons) for o in meshes]
    tot_raw = max(1, sum(raw_tris))
    tot_new = 0
    for o, rt in zip(meshes, raw_tris):
        sub_target = max(300, int(target_tris * (rt / float(tot_raw))))
        tot_new += decimate_object(o, sub_target)

    bake_world_transforms_and_recenter(meshes, recenter_xy=True, z_ground_frac=z_ground_frac)
    downscale_material_images(max_size=tex_size)

    bpy.ops.object.select_all(action='DESELECT')
    for o in meshes:
        o.select_set(True)

    out_path = os.path.join(OPT_MODELS, f"{mid}.glb")
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format='GLB',
        use_selection=True,
        export_yup=True,
        export_materials='EXPORT',
        export_image_format='JPEG',
        export_image_quality=85,
    )
    print(f"[OPT] Saved {mid}.glb ({tot_raw:,} -> {tot_new:,} tris, {os.path.getsize(out_path)//1024} KB)")


def _read_gltf_accessor(g, buf, acc_idx):
    acc = g["accessors"][acc_idx]
    bv = g["bufferViews"][acc["bufferView"]]
    off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    count = acc["count"]
    ctype = acc["componentType"]
    dtype_map = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
    comp_map = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    dt = dtype_map[ctype]
    nc = comp_map[acc["type"]]
    stride = bv.get("byteStride", 0)
    item_bytes = np.dtype(dt).itemsize * nc
    if stride and stride != item_bytes:
        raw = np.frombuffer(buf, dtype=np.uint8, count=count * stride, offset=off).reshape(count, stride)
        arr = np.frombuffer(raw[:, :item_bytes].tobytes(), dtype=dt).reshape(count, nc)
    else:
        arr = np.frombuffer(buf, dtype=dt, count=count * nc, offset=off)
        if nc > 1:
            arr = arr.reshape(count, nc)
    return arr


def build_optimized_pine(mid, node_substr, out_name, trunk_target_tris, voxel_size, bough_size, max_boughs, seed):
    """
    Fast direct extraction of a real Poly Haven pine tree:
      - Reads REAL photogrammetry bark/trunk/branch geometry directly from .gltf/.bin (ignoring 6M raw needle tris!)
      - Samples REAL 3D twig cluster coordinates directly from the raw needle vertices via voxel hashing!
      - Populates each real twig cluster with lush, crossed/arched alpha-cutout pine bough cards textured
        with real Poly Haven pine twig photography!
    Result: Photorealistic Poly Haven coastal pine in ~5,000-7,500 tris, built in ~2 seconds!
    """
    out_path = os.path.join(OPT_MODELS, f"{out_name}.glb")
    if os.path.exists(out_path):
        print(f"[OPT] Cached {out_name}.glb exists, skipping.")
        return

    rng = random.Random(seed)
    gltf_path = os.path.join(PH_MODELS, mid, f"{mid}_1k.gltf")
    bin_path = os.path.join(PH_MODELS, mid, f"{mid}.bin")
    tex_dir = os.path.join(PH_MODELS, mid, "textures")
    bough_rgba, bough_nor = create_pine_sprig_textures()

    with open(gltf_path, "r") as f:
        g = json.load(f)
    with open(bin_path, "rb") as f:
        buf = f.read()

    # Locate requested tree node
    target_node = None
    for n in g["nodes"]:
        if node_substr in n.get("name", "") and "mesh" in n:
            target_node = n
            break
    assert target_node is not None, f"Node {node_substr} not found in {mid}"

    clear_scene()
    mesh_def = g["meshes"][target_node["mesh"]]
    mats_def = g.get("materials", [])

    # Build bark/trunk objects in Blender (glTF Y-up -> Blender Z-up: (x, -z, y))
    bark_objs = []
    twig_points_b = []

    for pi, pr in enumerate(mesh_def["primitives"]):
        mat_name = mats_def[pr["material"]]["name"] if "material" in pr else f"mat_{pi}"
        pos = _read_gltf_accessor(g, buf, pr["attributes"]["POSITION"])
        # Convert Y-up to Blender Z-up
        bx = pos[:, 0]
        by = -pos[:, 2]
        bz = pos[:, 1]

        if "twig" in mat_name.lower():
            # Subsample twig vertices rapidly (stride 17) and voxel-cluster to get exact real foliage volume!
            step = max(1, len(bx) // 180000)
            pts = np.stack([bx[::step], by[::step], bz[::step]], axis=1)
            twig_points_b.append(pts)
            continue

        # Trunk / bark / dead branches: build actual Blender mesh with real UVs!
        uvs = _read_gltf_accessor(g, buf, pr["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in pr["attributes"] else None
        idx = _read_gltf_accessor(g, buf, pr["indices"]).reshape(-1, 3)

        me = bpy.data.meshes.new(f"{out_name}_{mat_name}")
        verts_list = np.stack([bx, by, bz], axis=1).tolist()
        me.from_pydata(verts_list, [], idx.tolist())
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))

        if uvs is not None:
            uv_layer = me.uv_layers.new(name="UVMap")
            loop_vi = np.empty(len(me.loops), dtype=np.int32)
            me.loops.foreach_get("vertex_index", loop_vi)
            # glTF V is flipped vs Blender V
            uv_flat = np.empty((len(loop_vi), 2), dtype=np.float32)
            uv_flat[:, 0] = uvs[loop_vi, 0]
            uv_flat[:, 1] = 1.0 - uvs[loop_vi, 1]
            uv_layer.data.foreach_set("uv", uv_flat.ravel())

        # Create real PBR bark material from Poly Haven textures
        mat = bpy.data.materials.new(name=f"{out_name}_{mat_name}")
        mat.use_nodes = True
        nt = mat.node_tree
        nt.nodes.clear()
        m_out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        nt.links.new(bsdf.outputs["BSDF"], m_out.inputs["Surface"])

        # Match texture prefix (e.g., pine_tree_01_trunk_a, pine_tree_01_bark, pine_sapling_medium_bark)
        tex_prefix = mat_name
        if "dead_branches" in mat_name or not os.path.exists(os.path.join(tex_dir, f"{tex_prefix}_diff_1k.jpg")):
            tex_prefix = f"{mid}_bark"
        d_file = os.path.join(tex_dir, f"{tex_prefix}_diff_1k.jpg")
        n_file = os.path.join(tex_dir, f"{tex_prefix}_nor_gl_1k.jpg")
        a_file = os.path.join(tex_dir, f"{tex_prefix}_arm_1k.jpg")

        if os.path.exists(d_file):
            td = nt.nodes.new("ShaderNodeTexImage")
            td.image = bpy.data.images.load(d_file, check_existing=True)
            nt.links.new(td.outputs["Color"], bsdf.inputs["Base Color"])
        else:
            bsdf.inputs["Base Color"].default_value = (0.18, 0.12, 0.08, 1.0)
        if os.path.exists(n_file):
            tn = nt.nodes.new("ShaderNodeTexImage")
            tn.image = bpy.data.images.load(n_file, check_existing=True)
            tn.image.colorspace_settings.name = 'Non-Color'
            nmap = nt.nodes.new("ShaderNodeNormalMap")
            nmap.inputs["Strength"].default_value = 0.85
            nt.links.new(tn.outputs["Color"], nmap.inputs["Color"])
            nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])
        if os.path.exists(a_file):
            ta = nt.nodes.new("ShaderNodeTexImage")
            ta.image = bpy.data.images.load(a_file, check_existing=True)
            ta.image.colorspace_settings.name = 'Non-Color'
            sep = nt.nodes.new("ShaderNodeSeparateColor")
            nt.links.new(ta.outputs["Color"], sep.inputs["Color"])
            nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        else:
            bsdf.inputs["Roughness"].default_value = 0.88

        me.materials.append(mat)
        obj = bpy.data.objects.new(f"{out_name}_{mat_name}", me)
        bpy.context.scene.collection.objects.link(obj)
        bark_objs.append(obj)

    # Decimate trunk/bark cleanly while preserving silhouette & UVs
    raw_bark_tris = [len(o.data.polygons) for o in bark_objs]
    tot_bark = max(1, sum(raw_bark_tris))
    for o, rt in zip(bark_objs, raw_bark_tris):
        decimate_object(o, max(350, int(trunk_target_tris * (rt / float(tot_bark)))))

    # Voxel-cluster the REAL Poly Haven twig cloud into dense natural bough clusters!
    all_twig = np.vstack(twig_points_b)
    vkeys = np.floor(all_twig / voxel_size).astype(np.int32)
    # Average point per voxel
    uniq, inv, counts = np.unique(vkeys, axis=0, return_inverse=True, return_counts=True)
    # Keep voxels with real needle density (drop isolated outlier specks)
    min_cnt = max(2, int(np.percentile(counts, 25)))
    sums = np.zeros((len(uniq), 3), dtype=np.float64)
    np.add.at(sums, inv, all_twig)
    centers = sums / counts[:, None]
    keep_mask = counts >= min_cnt
    centers = centers[keep_mask]
    c_counts = counts[keep_mask]

    # If still more clusters than max_boughs, preferentially sample denser clusters evenly
    if len(centers) > max_boughs:
        order = np.argsort(-c_counts)
        # Keep top 40% densest + stride-sample the rest for full crown silhouette coverage
        top_n = max_boughs // 2
        rest_idx = order[top_n:]
        stride = max(1, len(rest_idx) // max(1, (max_boughs - top_n)))
        sel = np.concatenate([order[:top_n], rest_idx[::stride][: (max_boughs - top_n)]])
        centers = centers[sel]

    # Build crossed, gently arched pine-bough frond cards at every real twig cluster!
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    def add_arched_card(center, fwd, right, up, width, length, arch):
        # 2x2 subdivided curved pine bough card (4 quads = 8 tris) for natural 3D volume from every angle!
        v_grid = []
        for iv in range(3):
            vf = iv / 2.0  # 0 (stem) -> 1 (tip)
            # Droop slightly toward outer tip like real coastal pine needles
            z_arch = math.sin(vf * math.pi) * arch - (vf ** 1.6) * (arch * 0.55)
            row = []
            for iu in range(3):
                uf = iu / 2.0  # 0..1 across width
                lat = (uf - 0.5) * width
                # Slight cup shape across width
                cup = -abs(uf - 0.5) * width * 0.14
                p = center + fwd * ((vf - 0.25) * length) + right * lat + up * (z_arch + cup)
                row.append(bm.verts.new(p))
            v_grid.append(row)
        for iv in range(2):
            for iu in range(2):
                f = bm.faces.new((
                    v_grid[iv][iu],
                    v_grid[iv][iu + 1],
                    v_grid[iv + 1][iu + 1],
                    v_grid[iv + 1][iu],
                ))
                uvs_q = [
                    (iu / 2.0, iv / 2.0),
                    ((iu + 1) / 2.0, iv / 2.0),
                    ((iu + 1) / 2.0, (iv + 1) / 2.0),
                    (iu / 2.0, (iv + 1) / 2.0),
                ]
                for loop, uv in zip(f.loops, uvs_q):
                    loop[uv_layer].uv = uv

    # Compute crown centroid for outward radial orientation
    crown_xy = Vector((float(np.mean(centers[:, 0])), float(np.mean(centers[:, 1])), 0.0))
    for pt in centers:
        c = Vector((float(pt[0]), float(pt[1]), float(pt[2])))
        radial = Vector((c.x - crown_xy.x, c.y - crown_xy.y, 0.0))
        if radial.length < 0.15:
            ang = rng.uniform(0, 2 * math.pi)
            radial = Vector((math.cos(ang), math.sin(ang), 0.0))
        else:
            radial.normalize()

        # Place 2 intersecting angled pine boughs per cluster (cross-layered for lush fullness!)
        for k in range(2):
            yaw_off = rng.uniform(-0.75, 0.75) + (k * 1.15 - 0.55)
            pitch = rng.uniform(-0.22, 0.35)
            roll = rng.uniform(-0.45, 0.45) + (0.65 if k == 1 else -0.35)
            base_yaw = math.atan2(radial.y, radial.x) + yaw_off
            rot = Euler((roll, pitch, base_yaw), 'XYZ').to_matrix()
            fwd = rot @ Vector((1, 0, 0))
            right = rot @ Vector((0, 1, 0))
            up = rot @ Vector((0, 0, 1))
            sc = bough_size * rng.uniform(0.82, 1.24)
            add_arched_card(c, fwd, right, up, width=sc * 0.96, length=sc * 1.15, arch=sc * 0.18)

    me_fol = bpy.data.meshes.new(f"{out_name}_Needles")
    bm.to_mesh(me_fol)
    bm.free()
    me_fol.polygons.foreach_set("use_smooth", [True] * len(me_fol.polygons))

    # Crisp alpha-cutout Pine Needles PBR material (glTF MASK + Cycles Alpha!)
    mat_fol = bpy.data.materials.new(name=f"{out_name}_Needles")
    mat_fol.use_nodes = True
    mat_fol.blend_method = 'CLIP'
    if hasattr(mat_fol, "alpha_threshold"):
        mat_fol.alpha_threshold = 0.35
    mat_fol.use_backface_culling = False
    nt = mat_fol.node_tree
    nt.nodes.clear()
    f_out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = 0.68
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.30
    nt.links.new(bsdf.outputs["BSDF"], f_out.inputs["Surface"])

    td = nt.nodes.new("ShaderNodeTexImage")
    td.image = bpy.data.images.load(bough_rgba, check_existing=True)
    nt.links.new(td.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(td.outputs["Alpha"], bsdf.inputs["Alpha"])

    tn = nt.nodes.new("ShaderNodeTexImage")
    tn.image = bpy.data.images.load(bough_nor, check_existing=True)
    tn.image.colorspace_settings.name = 'Non-Color'
    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.inputs["Strength"].default_value = 0.55
    nt.links.new(tn.outputs["Color"], nmap.inputs["Color"])
    nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])

    me_fol.materials.append(mat_fol)
    obj_fol = bpy.data.objects.new(f"{out_name}_Needles", me_fol)
    bpy.context.scene.collection.objects.link(obj_fol)

    all_objs = bark_objs + [obj_fol]
    # Recenter X/Y on trunk base, Z=0 at trunk bottom!
    bake_world_transforms_and_recenter(all_objs, recenter_xy=True, z_ground_frac=0.0)
    downscale_material_images(max_size=512)

    # Join into a single clean multi-material mesh object for effortless 1-object instancing!
    bpy.ops.object.select_all(action='DESELECT')
    for o in all_objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = bark_objs[0]
    bpy.ops.object.join()
    joined = bpy.context.active_object
    joined.name = out_name
    joined.data.name = out_name

    tot_tris = sum(max(1, len(p.vertices) - 2) for p in joined.data.polygons)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format='GLB',
        use_selection=True,
        export_yup=True,
        export_materials='EXPORT',
        export_image_format='AUTO',
    )
    print(f"[OPT] Saved pine {out_name}.glb ({tot_tris:,} tris, {len(centers)} bough clusters, {os.path.getsize(out_path)//1024} KB)")


def optimize_lantern():
    """Optimize Lantern_01 with origin at top hanging ring and clean brass+glass materials."""
    out_path = os.path.join(OPT_MODELS, "Lantern_01.glb")
    if os.path.exists(out_path):
        print("[OPT] Cached Lantern_01.glb exists, skipping.")
        return
    clear_scene()
    bpy.ops.import_scene.gltf(filepath=os.path.join(PH_MODELS, "Lantern_01", "Lantern_01_1k.gltf"))
    meshes = [o for o in bpy.context.scene.objects if o.type == 'MESH']
    for o in meshes:
        if "glass" in o.name.lower():
            decimate_object(o, 240)
        else:
            decimate_object(o, 1100)
    # Put origin at XY center, Z = top of lantern (z_ground_frac=1.0) for easy hanging!
    bake_world_transforms_and_recenter(meshes, recenter_xy=True, z_ground_frac=1.0)
    downscale_material_images(max_size=512)

    bpy.ops.object.select_all(action='DESELECT')
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.join()
    obj = bpy.context.active_object
    obj.name = "Lantern_01"
    tot_tris = sum(max(1, len(p.vertices) - 2) for p in obj.data.polygons)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format='GLB',
        use_selection=True,
        export_yup=True,
        export_materials='EXPORT',
        export_image_format='JPEG',
        export_image_quality=85,
    )
    print(f"[OPT] Saved Lantern_01.glb ({tot_tris:,} tris, {os.path.getsize(out_path)//1024} KB)")


def optimize_ship_pinnace():
    """Optimize ship_pinnace (hull, deck, interior, aft, details, rigging, sails) to lean coastal skiff."""
    out_path = os.path.join(OPT_MODELS, "ship_pinnace.glb")
    if os.path.exists(out_path):
        print("[OPT] Cached ship_pinnace.glb exists, skipping.")
        return
    clear_scene()
    bpy.ops.import_scene.gltf(filepath=os.path.join(PH_MODELS, "ship_pinnace", "ship_pinnace_1k.gltf"))
    meshes = [o for o in bpy.context.scene.objects if o.type == 'MESH']
    # Drop huge unfurled square sails so it looks like a sleek moored coastal vessel at rest in the cove!
    # Keep hull, deck, interior, aft, details, and clean rigging masts/spars!
    keep = []
    for o in meshes:
        if "sail" in o.name.lower():
            bpy.data.objects.remove(o, do_unlink=True)
        else:
            keep.append(o)
    budgets = {
        "hull": 3200,
        "deck": 1800,
        "interior": 1200,
        "aft": 2400,
        "details": 2200,
        "rigging": 3200,
    }
    for o in keep:
        tgt = 1800
        for k, b in budgets.items():
            if k in o.name.lower():
                tgt = b
                break
        decimate_object(o, tgt)
    bake_world_transforms_and_recenter(keep, recenter_xy=True, z_ground_frac=0.0)
    downscale_material_images(max_size=512)
    bpy.ops.object.select_all(action='DESELECT')
    for o in keep:
        o.select_set(True)
    bpy.context.view_layer.objects.active = keep[0]
    bpy.ops.object.join()
    obj = bpy.context.active_object
    obj.name = "ship_pinnace"
    tot_tris = sum(max(1, len(p.vertices) - 2) for p in obj.data.polygons)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format='GLB',
        use_selection=True,
        export_yup=True,
        export_materials='EXPORT',
        export_image_format='JPEG',
        export_image_quality=82,
    )
    print(f"[OPT] Saved ship_pinnace.glb ({tot_tris:,} tris, {os.path.getsize(out_path)//1024} KB)")


def main():
    prepare_pbr_textures()
    create_pine_sprig_textures()

    # 1. Cliffs & Coastal Rocks (decimated cleanly with UVs + normal maps intact!)
    optimize_simple_model("coastal_cliff_01", target_tris=6500, tex_size=1024, z_ground_frac=0.08)
    optimize_simple_model("coast_land_rocks_02", target_tris=4500, tex_size=512, z_ground_frac=0.10)
    optimize_simple_model("coast_rocks_01", target_tris=5000, tex_size=1024, z_ground_frac=0.25)
    optimize_simple_model("coast_rocks_03", target_tris=4800, tex_size=1024, z_ground_frac=0.20)
    optimize_simple_model("boulder_01", target_tris=1400, tex_size=512, z_ground_frac=0.10)
    optimize_simple_model("sand_rocks_small_01", target_tris=2800, tex_size=512, z_ground_frac=0.12)

    # 2. Props & Architecture
    optimize_simple_model("Barrel_01", target_tris=1600, tex_size=512, z_ground_frac=0.0)
    optimize_simple_model("painted_wooden_bench", target_tris=630, tex_size=512, z_ground_frac=0.0)
    optimize_simple_model("binder_notebook", target_tris=2000, tex_size=512, z_ground_frac=0.0, select_nodes=["binder_notebook"])
    optimize_lantern()
    optimize_ship_pinnace()

    # 3. Ground Foliage (individual re-centered variants!)
    optimize_simple_model(
        "fern_02",
        target_tris=1200,
        tex_size=512,
        z_ground_frac=0.0,
        separate_variants={"fern_02_a": "fern_02_a", "fern_02_b": "fern_02_b", "fern_02_c": "fern_02_c"},
    )
    optimize_simple_model(
        "grass_medium_01",
        target_tris=650,
        tex_size=512,
        z_ground_frac=0.0,
        separate_variants={
            "grass_medium_01_tall_a": "grass_tall_a",
            "grass_medium_01_tall_b": "grass_tall_b",
            "grass_medium_01_mid_b": "grass_mid_b",
        },
    )

    # 4. Photorealistic Coastal Pine Trees (real Poly Haven photogrammetry trunks + real twig-sampled pine boughs!)
    build_optimized_pine(
        "pine_tree_01", "pine_tree_01_b_LOD0", "pine_tree_01_b",
        trunk_target_tris=2000, voxel_size=0.78, bough_size=1.50, max_boughs=200, seed=101,
    )
    build_optimized_pine(
        "pine_tree_01", "pine_tree_01_c_LOD0", "pine_tree_01_c",
        trunk_target_tris=2000, voxel_size=0.82, bough_size=1.55, max_boughs=210, seed=102,
    )
    build_optimized_pine(
        "pine_sapling_medium", "pine_sapling_medium_b_LOD0", "pine_sapling_b",
        trunk_target_tris=1500, voxel_size=0.60, bough_size=1.18, max_boughs=170, seed=201,
    )
    build_optimized_pine(
        "pine_sapling_medium", "pine_sapling_medium_c_LOD0", "pine_sapling_c",
        trunk_target_tris=1400, voxel_size=0.52, bough_size=1.02, max_boughs=150, seed=202,
    )
    print("[OPT] ALL Poly Haven optimized assets ready!")


if __name__ == "__main__":
    main()
