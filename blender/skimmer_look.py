"""Pictures of assets/things/skimmer.glb as it was exported, ridden by the dummy the clothes are made on.
    python blender/skimmer_look.py angle|side|front|back|above|dash|engine|under|sea|pair|plain [quick]      # into assets_src/models/skimmer/pictures"""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector
HERE = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(HERE / "clothes"), str(HERE / "oilskins")]
import fit, kit
kit.fresh(); V, deg = Vector, math.radians; what = sys.argv[1]; quick = "quick" in sys.argv


def flat(name, rgb, rough):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (*rgb, 1); b.inputs["Roughness"].default_value = rough; return m


def bring(file, at=(0, 0, 0), turn=Matrix.Identity(4), plain=False):
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=str(HERE.parent / "assets/things" / file)); new = [o for o in bpy.data.objects if o not in old]; out = {o.name: o for o in new}
    for o in new:
        if o.parent is None: o.matrix_world = Matrix.Translation(at) @ turn @ o.matrix_world
    names = [n for n in out if ("Plain" in n) != plain and "Fan" not in n and "Glow" not in n or n.split(".")[0].endswith("_Shade")] if plain else [n for n in out if "Plain" in n or n.split(".")[0].endswith("_Shade")]
    for n in names: out[n].hide_render = True
    return out


fit.POSES["ride"] = {"spine_1": [("x", -32)], "spine_2": [("x", -14)], "head": [("x", 38)], "thigh_r": [("x", 46), ("z", -31)], "thigh_l": [("x", 46), ("z", 31)], "shin_r": [("x", -62), ("y", -8)], "shin_l": [("x", -62), ("y", 8)], "upper_r": [("y", 26), ("x", 70)], "upper_l": [("y", -26), ("x", 70)], "fore_r": [("x", 6)], "fore_l": [("x", 6)]}
def person(pose, hip, turn=Matrix.Identity(4)):
    old = set(bpy.data.objects); arm, d = fit.dummy("sailor"); fit.pose(arm, pose); P, _, T = fit.bent(d); k = 1.72 / fit.still(d)[0][:, 2].max(); bones = arm.pose.bones; place = lambda b, tail=False: arm.matrix_world @ (bones[b].tail if tail else bones[b].head); mid = (place("thigh_r") + place("thigh_l")) / 2
    where = {b: (place(b) - mid) * k for b in ("hand_r", "hand_l", "foot_r", "foot_l", "head")}; P = (P - np.array(mid)) * k; me = bpy.data.meshes.new("person"); me.from_pydata(P.tolist(), [], T.tolist()); me.shade_smooth()
    for o in [o for o in bpy.data.objects if o not in old]: bpy.data.objects.remove(o)
    me.materials.append(flat("dummy", (.20, .21, .22), .8)); o = kit.put("person", me); hip = V(hip) if len(hip) == 3 else V((*hip, -P[:, 2].min())); o.matrix_world = turn @ Matrix.Translation(hip)
    for b, w in where.items(): print(pose, b, [round(x, 3) for x in hip + w])
    return o


kit.day(floor=False); s = bpy.context.scene; s.view_settings.exposure = .3; bpy.ops.mesh.primitive_plane_add(size=400); ground = bpy.context.object; ground.data.materials.append(flat("sand", (.40, .33, .24), .95)); eye = s.camera; cam = eye.data
RIDER = (0, -.29, 1.045); turn, at, size, lens = Matrix.Identity(4), V((0, 0, 0)), (1200, 850), 55
if what == "sea": turn = Matrix.Rotation(deg(-16), 4, "Y"); at = V((0, 0, 1.0)); ground.data.materials[0] = flat("water", (.030, .085, .105), .10)
hers = bring("skimmer.glb", at, turn, what == "plain")
if what in ("sea",): hers["Skim_Skids"].hide_render = True
bpy.context.view_layer.update(); bar = hers["Skim_Bar"]
if what == "sea": bar.matrix_world = bar.matrix_world @ Matrix.Rotation(deg(6), 4, "Z")
if what in ("sea", "side", "ride", "pair"): person("ride", RIDER, Matrix.Translation(at) @ turn)
look = dict(angle=((3.1, 4.6, 1.9), (0, .15, .70), 50), side=((9, 0, 1.0), (0, 0, .85), 56), ride=((2.3, 2.9, 1.75), (0, -.15, .95), 55), front=((0, 9, 1.0), (0, 0, .75), 80), back=((-3.0, -4.7, 2.0), (0, -.2, .7), 58), above=((0, -.01, 9), (0, 0, 0), 58), dash=((.42, -.62, 1.72), (0, .60, .97), 42),
            engine=((1.5, -.10, 1.75), (0, -1.45, .92), 50), under=((1.9, 2.4, .16), (.35, .1, .30), 40), sea=((4.0, 5.4, 2.7), (0, .1, 1.60), 50), pair=((1.6, 13.5, 3.0), (-2.6, 0, 1.45), 44), plain=((3.1, 4.6, 1.9), (0, .15, .70), 50))[what]
if what == "pair": bring("petrel.glb", (-6.0, -1.5, 1.05), Matrix.Rotation(deg(-12), 4, "Z")); person("stand", (1.9, .9)); size = (1500, 750)
if "culled" in sys.argv:          # as the game draws: nothing from behind; what faces the wrong way shows red
    for m in {m for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("Skim_") for m in o.data.materials}:
        if "Glass" in m.name: continue
        t = m.node_tree; end = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL"); a, g, e = (t.nodes.new("ShaderNode" + k) for k in ("MixShader", "NewGeometry", "Emission")); e.inputs[0].default_value = (1, 0, .02, 1); e.inputs[1].default_value = 3; t.links.new(g.outputs["Backfacing"], a.inputs[0]); t.links.new(end.inputs[0].links[0].from_socket, a.inputs[1]); t.links.new(e.outputs[0], a.inputs[2]); t.links.new(a.outputs[0], end.inputs[0])
if "numbers" in sys.argv: sys.exit()
r = s.render; f = .6 if quick else 1; r.resolution_x, r.resolution_y = int(size[0] * f), int(size[1] * f); s.cycles.samples, s.cycles.use_denoising = 20 if quick else 48, True
eye.location, cam.lens = V(look[0]), look[2]; eye.rotation_euler = (V(look[1]) - V(look[0])).to_track_quat("-Z", "Y").to_euler()
if what == "above": eye.rotation_euler = (0, 0, 0)
out = HERE.parent / "assets_src/models/skimmer/pictures"; out.mkdir(parents=True, exist_ok=True); r.image_settings.file_format, r.image_settings.quality, r.filepath = "JPEG", 90, str((pathlib.Path(sys.argv[-1]) if "culled" in sys.argv else out) / f"{what}.jpg"); bpy.ops.render.render(write_still=True)
