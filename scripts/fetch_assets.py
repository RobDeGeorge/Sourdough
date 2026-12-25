#!/usr/bin/env python3
"""Download curated CC0 photogrammetry models, 1K PBR textures, and dusk HDRI
from Poly Haven + generate procedural cratered moon maps, water normal map,
and wispy stardust veil texture for Mindtide (outside Dropbox).
"""
import concurrent.futures
import json
import math
import os
import struct
import urllib.request
import zlib

BASE = "/home/kora/mindtide"
PH_DIR = os.path.join(BASE, "assets_src", "polyhaven")
TEX_DIR = os.path.join(BASE, "assets", "textures")
os.makedirs(PH_DIR, exist_ok=True)
os.makedirs(TEX_DIR, exist_ok=True)

HEADERS = {"User-Agent": "MindtideWorldBuilder/2.0 (CC0 asset fetch)"}

MODELS = [
    "coastal_cliff_01",
    "coast_land_rocks_02",
    "coast_rocks_01",
    "coast_rocks_03",
    "boulder_01",
    "sand_rocks_small_01",
    "pine_tree_01",
    "pine_sapling_medium",
    "fern_02",
    "grass_medium_01",
    "Lantern_01",
    "Barrel_01",
    "binder_notebook",
    "painted_wooden_bench",
    "ship_pinnace",
]

TEXTURES = [
    "aerial_grass_rock",
    "coast_land_rocks_01",
    "aerial_beach_01",
    "brown_planks_07",
    "beige_wall_001",
    "castle_wall_slates",
]

HDRIS = [
    "aarfontein_dusk",
]


def http_json(url):
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.loads(r.read().decode("utf-8"))


def download_file(url, dest):
    if os.path.exists(dest) and os.path.getsize(dest) > 0:
        return dest
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    tmp = dest + ".part"
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=45) as r, open(tmp, "wb") as f:
        while True:
            chunk = r.read(65536)
            if not chunk:
                break
            f.write(chunk)
    os.replace(tmp, dest)
    return dest


def fetch_model(asset_id):
    files = http_json(f"https://api.polyhaven.com/files/{asset_id}")
    gltf_block = files.get("gltf", {})
    # Prefer 1k for fast WebGL2 + clean Cycles PBR, fallback to 2k
    res = "1k" if "1k" in gltf_block else (next(iter(gltf_block.keys()), None))
    if not res:
        print(f"  [skip model] {asset_id}: no gltf")
        return
    entry = gltf_block[res].get("gltf")
    if not entry:
        print(f"  [skip model] {asset_id}: no gltf entry")
        return
    out_dir = os.path.join(PH_DIR, "models", asset_id)
    main_url = entry["url"]
    main_name = os.path.basename(main_url)
    download_file(main_url, os.path.join(out_dir, main_name))
    for rel_path, inc in (entry.get("include") or {}).items():
        download_file(inc["url"], os.path.join(out_dir, rel_path))
    print(f"  [model OK] {asset_id} ({res}) -> {main_name}")


def fetch_texture(asset_id):
    files = http_json(f"https://api.polyhaven.com/files/{asset_id}")
    out_dir = os.path.join(PH_DIR, "textures", asset_id)
    got = []
    for map_key, pref_exts in [
        ("Diffuse", ["jpg", "png"]),
        ("nor_gl", ["png", "jpg", "exr"]),
        ("Rough", ["png", "jpg"]),
        ("arm", ["jpg", "png"]),
        ("Displacement", ["png", "jpg"]),
    ]:
        block = files.get(map_key, {})
        res = "1k" if "1k" in block else ("2k" if "2k" in block else None)
        if not res:
            continue
        res_block = block[res]
        chosen = None
        for ext in pref_exts:
            if ext in res_block:
                chosen = (ext, res_block[ext]["url"])
                break
        if chosen:
            ext, url = chosen
            dest = os.path.join(out_dir, f"{map_key.lower()}.{ext}")
            download_file(url, dest)
            got.append(f"{map_key}:{ext}")
    print(f"  [tex OK] {asset_id}: {', '.join(got)}")


def fetch_hdri(asset_id):
    files = http_json(f"https://api.polyhaven.com/files/{asset_id}")
    hdri_block = files.get("hdri", {})
    res = "2k" if "2k" in hdri_block else "1k"
    res_block = hdri_block.get(res, {})
    for ext in ("hdr", "exr"):
        if ext in res_block:
            dest = os.path.join(PH_DIR, "hdris", f"{asset_id}_{res}.{ext}")
            download_file(res_block[ext]["url"], dest)
            print(f"  [hdri OK] {asset_id} ({res}.{ext})")
            return


# --- Fast pure-Python + numpy PNG writer for high-res Lunar, Water & Stardust maps ---
def write_png(path, width, height, rgba_bytes):
    def chunk(tag, data):
        return struct.pack("!I", len(data)) + tag + data + struct.pack("!I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride : (y + 1) * stride])
    ihdr = struct.pack("!IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def generate_celestial_and_water_textures():
    import numpy as np

    print("=== Generating Cratered Lunar Maps (Luma & Vesper), Water Normal & Stardust Veil ===")

    def fbm_sphere(w, h, seed, octaves=6):
        rng = np.random.default_rng(seed)
        u = np.linspace(0, 2 * np.pi, w, endpoint=False)[None, :]
        v = np.linspace(0, np.pi, h)[:, None]
        sx = np.sin(v) * np.cos(u)
        sy = np.sin(v) * np.sin(u)
        sz = np.cos(v) * np.ones_like(u)

        acc = np.zeros((h, w), dtype=np.float32)
        amp = 0.55
        freq = 2.2
        for _ in range(octaves):
            # Random 3D plane wave interference for seamless spherical fBm
            for _k in range(5):
                d = rng.normal(size=3).astype(np.float32)
                d /= np.linalg.norm(d) + 1e-6
                phase = rng.uniform(0, 2 * np.pi)
                acc += amp * 0.2 * np.sin((sx * d[0] + sy * d[1] + sz * d[2]) * freq + phase)
            freq *= 2.05
            amp *= 0.52
        return acc, sx, sy, sz

    def make_moon(prefix, seed, warm_tint, dark_tint, n_craters=85):
        w, h = 1024, 512
        rng = np.random.default_rng(seed)
        base, sx, sy, sz = fbm_sphere(w, h, seed, octaves=6)
        maria_mask = np.clip((base + 0.12) * 1.45, -1.0, 1.0)
        maria = 1.0 / (1.0 + np.exp(-3.4 * maria_mask))  # smooth highland vs dark basalt maria

        height_map = base * 0.35 + maria * 0.45

        # Add realistic impact craters with depressed bowls, raised rims & faint ejecta
        for i in range(n_craters):
            c = rng.normal(size=3).astype(np.float32)
            c /= np.linalg.norm(c) + 1e-6
            dot = np.clip(sx * c[0] + sy * c[1] + sz * c[2], -1.0, 1.0)
            ang = np.arccos(dot)
            rad = rng.uniform(0.025, 0.19 if i < 14 else 0.085)
            rn = ang / rad
            bowl = np.where(rn < 1.0, -0.26 * (1.0 - rn * rn), 0.0)
            rim = np.exp(-((rn - 1.0) / 0.16) ** 2) * 0.16
            ejecta = np.where((rn > 1.0) & (rn < 2.2), np.exp(-(rn - 1.0) * 2.4) * 0.04, 0.0)
            scale = (rad / 0.12) ** 0.5
            height_map += (bowl + rim + ejecta) * scale

        # Normalize height
        hn = (height_map - height_map.min()) / (height_map.max() - height_map.min() + 1e-6)
        fine, _, _, _ = fbm_sphere(w, h, seed + 777, octaves=4)
        albedo_scalar = np.clip(0.32 + 0.62 * maria + 0.24 * (hn - 0.5) + 0.08 * fine, 0.16, 0.98)

        rgb = np.zeros((h, w, 4), dtype=np.uint8)
        for ch in range(3):
            c_val = dark_tint[ch] * (1.0 - albedo_scalar) + warm_tint[ch] * albedo_scalar
            rgb[:, :, ch] = np.clip(c_val * 255.0, 0, 255).astype(np.uint8)
        rgb[:, :, 3] = 255
        write_png(os.path.join(TEX_DIR, f"{prefix}_albedo.png"), w, h, rgb.tobytes())

        # Tangent-space normal map from height gradients
        gx = (np.roll(hn, -1, axis=1) - np.roll(hn, 1, axis=1)) * 6.5
        gy = (np.roll(hn, -1, axis=0) - np.roll(hn, 1, axis=0)) * 6.5
        nx = -gx
        ny = -gy
        nz = np.ones_like(hn)
        inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-6)
        nmap = np.zeros((h, w, 4), dtype=np.uint8)
        nmap[:, :, 0] = np.clip((nx * inv_len * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
        nmap[:, :, 1] = np.clip((ny * inv_len * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
        nmap[:, :, 2] = np.clip((nz * inv_len * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
        nmap[:, :, 3] = 255
        write_png(os.path.join(TEX_DIR, f"{prefix}_normal.png"), w, h, nmap.tobytes())
        print(f"  [lunar OK] {prefix}_albedo.png & {prefix}_normal.png")

    make_moon("luma", seed=42, warm_tint=(0.97, 0.93, 0.86), dark_tint=(0.30, 0.27, 0.28), n_craters=95)
    make_moon("vesper", seed=137, warm_tint=(0.88, 0.92, 0.99), dark_tint=(0.24, 0.28, 0.38), n_craters=75)

    # Seamless tileable water ripple normal map (512x512)
    ws = 512
    rng = np.random.default_rng(909)
    y, x = np.mgrid[0:ws, 0:ws].astype(np.float32) / ws * (2.0 * np.pi)
    wh = np.zeros((ws, ws), dtype=np.float32)
    for freq_i in [2, 3, 5, 7, 11, 16, 23, 31]:
        for _ in range(4):
            kx = int(rng.integers(-freq_i, freq_i + 1))
            ky = int(rng.integers(-freq_i, freq_i + 1))
            if kx == 0 and ky == 0:
                kx = freq_i
            ph = rng.uniform(0, 2 * np.pi)
            amp = 1.0 / (math.hypot(kx, ky) ** 1.35)
            wh += amp * np.sin(kx * x + ky * y + ph)
    wh = (wh - wh.min()) / (wh.max() - wh.min() + 1e-6)
    gx = (np.roll(wh, -1, axis=1) - np.roll(wh, 1, axis=1)) * 4.2
    gy = (np.roll(wh, -1, axis=0) - np.roll(wh, 1, axis=0)) * 4.2
    nx, ny, nz = -gx, -gy, np.ones_like(wh)
    inv = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-6)
    wn = np.zeros((ws, ws, 4), dtype=np.uint8)
    wn[:, :, 0] = np.clip((nx * inv * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    wn[:, :, 1] = np.clip((ny * inv * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    wn[:, :, 2] = np.clip((nz * inv * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    wn[:, :, 3] = 255
    write_png(os.path.join(TEX_DIR, "water_normal.png"), ws, ws, wn.tobytes())
    print("  [water OK] water_normal.png")

    # Wispy translucent stardust nebula veil ribbon (1024x256, seamless along U, feathered along V)
    sw, sh = 1024, 256
    rng = np.random.default_rng(515)
    u = np.linspace(0, 2 * np.pi, sw, endpoint=False)[None, :]
    v = np.linspace(-1.0, 1.0, sh)[:, None]
    envelope = np.exp(-((v / 0.42) ** 2))
    wisps = np.zeros((sh, sw), dtype=np.float32)
    for k in [1, 2, 3, 5, 8, 13, 21]:
        ph1 = rng.uniform(0, 2 * np.pi)
        ph2 = rng.uniform(0, 2 * np.pi)
        wisp_band = np.exp(-(((v - 0.25 * np.sin(k * u + ph1)) / (0.18 + 0.2 / k)) ** 2))
        wisps += (0.55 / (k ** 0.55)) * wisp_band * (0.5 + 0.5 * np.sin((k + 1) * u + ph2))
    wisps = np.clip(wisps * envelope * 0.75, 0.0, 1.0)
    # Sprinkle microscopic pinpoint starlight dust sparkles inside the nebula veil
    stars = (rng.random((sh, sw)) > 0.9965).astype(np.float32) * envelope * rng.uniform(0.4, 1.0, (sh, sw))
    # Soft 1px bloom on pinpoint sparkles
    stars_glow = stars + 0.35 * (np.roll(stars, 1, 0) + np.roll(stars, -1, 0) + np.roll(stars, 1, 1) + np.roll(stars, -1, 1))
    alpha = np.clip(wisps * 0.48 + stars_glow * 0.95, 0.0, 1.0)
    sd = np.zeros((sh, sw, 4), dtype=np.uint8)
    # Warm pearl-gold to pale silver-blue tint along V
    warm_mix = np.clip(0.5 + 0.5 * v, 0.0, 1.0)
    sd[:, :, 0] = np.clip((0.86 + 0.14 * warm_mix) * 255.0, 0, 255).astype(np.uint8)
    sd[:, :, 1] = np.clip((0.88 + 0.06 * warm_mix) * 255.0, 0, 255).astype(np.uint8)
    sd[:, :, 2] = np.clip((0.99 - 0.16 * warm_mix) * 255.0, 0, 255).astype(np.uint8)
    sd[:, :, 3] = np.clip(alpha * 255.0, 0, 255).astype(np.uint8)
    write_png(os.path.join(TEX_DIR, "stardust_veil.png"), sw, sh, sd.tobytes())
    print("  [stardust OK] stardust_veil.png")


def main():
    print("=== Downloading Poly Haven CC0 Models, PBR Textures & Dusk HDRI ===")
    tasks = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
        for m in MODELS:
            tasks.append(ex.submit(fetch_model, m))
        for t in TEXTURES:
            tasks.append(ex.submit(fetch_texture, t))
        for h in HDRIS:
            tasks.append(ex.submit(fetch_hdri, h))
        for fut in concurrent.futures.as_completed(tasks):
            try:
                fut.result()
            except Exception as exc:
                print(f"  [WARN] fetch error: {exc}")

    generate_celestial_and_water_textures()
    print("=== Asset fetch & generation complete! ===")


if __name__ == "__main__":
    main()
