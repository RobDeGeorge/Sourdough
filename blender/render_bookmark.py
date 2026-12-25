#!/usr/bin/env python3
"""
Mindtide — Camera Bookmark Cycles Renderer (Blender 5.3.1)

Usage:
  blender --background /home/kora/mindtide/blender/areas/twinmoon_cove.blend \
    --python /home/kora/mindtide/blender/render_bookmark.py -- \
    --pos X Y Z --target TX TY TZ --out /path/to/out.png \
    [--samples 64] [--width 1280] [--height 720] [--lens 35.0] [--fstop 2.8]

Coordinates passed to --pos and --target are Bevy Y-up (x_g, y_g, z_g)
and are converted to Blender Z-up (x_b = x_g, y_b = -z_g, z_b = y_g).
"""

import argparse
import os
import sys
import bpy
from mathutils import Vector


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []

    parser = argparse.ArgumentParser(description="Render a Bevy camera bookmark in Blender Cycles CUDA.")
    parser.add_argument("--pos", type=float, nargs=3, required=True, metavar=("X", "Y", "Z"), help="Camera position in Bevy Y-up")
    parser.add_argument("--target", type=float, nargs=3, required=True, metavar=("TX", "TY", "TZ"), help="Look-at target in Bevy Y-up")
    parser.add_argument("--out", type=str, required=True, help="Output PNG path")
    parser.add_argument("--samples", type=int, default=64, help="Cycles sample count (default: 64)")
    parser.add_argument("--width", type=int, default=1280, help="Render width in pixels (default: 1280)")
    parser.add_argument("--height", type=int, default=720, help="Render height in pixels (default: 720)")
    parser.add_argument("--lens", type=float, default=35.0, help="Camera focal length in mm (default: 35.0)")
    parser.add_argument("--fstop", type=float, default=2.8, help="Depth-of-field aperture f-stop (default: 2.8)")
    return parser.parse_args(argv)


def bevy_to_blender(v):
    """Convert Bevy Y-up (x, y, z) to Blender Z-up (x, -z, y)."""
    return Vector((float(v[0]), float(-v[2]), float(v[1])))


def configure_cuda_cycles(scene, samples, width, height):
    import shutil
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
    except Exception:
        pass

    if not use_cuda:
        prefs.compute_device_type = 'NONE'
        scene.cycles.device = 'CPU'

    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.025
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = 'OPENIMAGEDENOISE'
    scene.cycles.volume_bounces = 0
    scene.cycles.volume_step_rate = 3.0

    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'


def main():
    args = parse_args()
    out_dir = os.path.dirname(os.path.abspath(args.out))
    if out_dir:
        os.makedirs(out_dir, exist_ok=True)

    scene = bpy.context.scene
    configure_cuda_cycles(scene, args.samples, args.width, args.height)

    pos_b = bevy_to_blender(args.pos)
    target_b = bevy_to_blender(args.target)
    direction = target_b - pos_b
    if direction.length < 1e-5:
        direction = Vector((0.0, 1.0, 0.0))
    focus_dist = direction.length
    direction.normalize()

    cam_data = bpy.data.cameras.new("Cam_Bookmark")
    cam_data.lens = args.lens
    cam_data.clip_start = 0.1
    cam_data.clip_end = 1000.0
    cam_data.dof.use_dof = True
    cam_data.dof.focus_distance = focus_dist
    cam_data.dof.aperture_fstop = args.fstop

    cam_obj = bpy.data.objects.new("Cam_Bookmark", cam_data)
    cam_obj.location = pos_b
    cam_obj.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()
    scene.collection.objects.link(cam_obj)
    scene.camera = cam_obj

    scene.render.filepath = os.path.abspath(args.out)
    print(f"[BOOKMARK] Bevy pos={args.pos} target={args.target} -> Blender pos={tuple(round(c,3) for c in pos_b)} target={tuple(round(c,3) for c in target_b)}")
    print(f"[BOOKMARK] Rendering {args.width}x{args.height} @ {args.samples} samples -> {scene.render.filepath}")
    bpy.ops.render.render(write_still=True)
    print("[BOOKMARK] Render complete!")


if __name__ == "__main__":
    main()
