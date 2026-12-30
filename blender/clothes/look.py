"""Pictures of a finished garment on its dummy, from the .glb files themselves.   python blender/clothes/look.py shirt sailor [name ...]
Faces seen from behind are left out, as in the game."""
import pathlib, sys
import bpy
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import fit, kit
from mathutils import Vector

what, who, *names = sys.argv[1:]; HOME = fit.HERE.parents[1] / "assets_src/models" / what
SHOTS = {"1-front": ("stand", (0, 4.4, 1.35), (0, 0, 1.12), 85, 0), "2-back": ("stand", (-1.2, -4.2, 1.5), (0, 0, 1.12), 85, 0), "3-side": ("stand", (4.4, .6, 1.3), (0, .03, 1.12), 85, 0), "4-arms-up": ("up", (1.3, 4.2, 1.4), (0, 0, 1.27), 70, 0),
         "5-seated": ("seated", (2.7, 3.4, 1.5), (0, .15, 1.0), 75, 0), "6-reaching": ("reach", (-1.6, 4., 1.5), (0, .05, 1.2), 75, 0), "7-close": ("rest", (1.1, 2.2, 1.6), (0, .04, 1.34), 125, 0), "8-from-3m": ("stand", (1.6, 4.0, 1.4), (0, 0, 1.12), 85, 1)}
for name, (pose, at, to, lens, far) in SHOTS.items():
    if names and name not in names: continue
    s = kit.fresh(); arm, d = fit.dummy(who); old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=str(HOME / f"{what}-{who}{'-3m' if far else ''}.glb")); new = [o for o in bpy.data.objects if o not in old]; arm2 = next(o for o in new if o.type == "ARMATURE")
    for o in new:
        if o.name.startswith("Icosphere"): bpy.data.objects.remove(o); continue
        for m in (o.data.materials if o.type == "MESH" else []):
            if not m.use_backface_culling: continue
            n, l = m.node_tree.nodes, m.node_tree.links; out = next(x for x in n if x.type == "OUTPUT_MATERIAL"); mix = n.new("ShaderNodeMixShader"); g = n.new("ShaderNodeNewGeometry"); l.new(out.inputs[0].links[0].from_socket, mix.inputs[1]); l.new(n.new("ShaderNodeBsdfTransparent").outputs[0], mix.inputs[2]); l.new(g.outputs["Backfacing"], mix.inputs[0]); l.new(mix.outputs[0], out.inputs[0])
    skin = bpy.data.materials.new("dummy"); n, _ = kit.nodes(skin); b = next(x for x in n if x.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value = (.36, .31, .27, 1), .7; d.data.materials.clear(); d.data.materials.append(skin)
    for a in (arm, arm2): fit.pose(a, pose)
    kit.day(floor=pose != "seated"); s.view_settings.exposure = .35; kit.LOOK = HOME / "pictures"; kit.shot(f"{who}-{name}", at, to, lens, (900, 1000))
