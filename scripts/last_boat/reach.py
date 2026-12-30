#!/usr/bin/env python3
"""How far the light of each lamp in Last Boat gets, every way it shines: scripts/last_boat/reach.py assets/areas/last_boat
The same sum as blender/lib/reach.py, without Blender: `reaches` in painted.wesl reads it. Needs trimesh and embreex."""
import base64, json, pathlib, sys

import numpy as np
import trimesh

SIDE, FARTHEST = 96, 40.0
area = pathlib.Path(sys.argv[1])
layout = json.loads((area / "layout.json").read_text())

k = (np.arange(SIDE) + 0.5) / SIDE * 2 - 1
a, b = np.meshgrid(k, k)
down = 1 - abs(a) - abs(b)
fold = down < 0
x = np.where(fold, (1 - abs(b)) * np.where(a < 0, -1, 1), a)
z = np.where(fold, (1 - abs(a)) * np.where(b < 0, -1, 1), b)
ways = np.stack([x, -down, z], -1).reshape(-1, 3)
ways /= np.linalg.norm(ways, axis=1, keepdims=True)

scene = trimesh.load(area / "scene.glb")
parts = []
for node in scene.graph.nodes_geometry:
    at, shape = scene.graph[node]
    # A piece is called after its thing, or hangs under it.
    up, names = node, []
    while up is not None:
        names.append(up)
        up = scene.graph.transforms.parents.get(up)
    solid = [layout["solids"][n]["shape"] for n in names if n in layout["solids"]]
    if "loose" in solid or any(n.startswith(("lamp_", "Sea")) for n in names):
        continue
    parts.append(scene.geometry[shape].copy().apply_transform(at))
world = trimesh.util.concatenate([trimesh.Trimesh(p.vertices, p.faces, process=False) for p in parts])
rays = trimesh.ray.ray_pyembree.RayMeshIntersector(world)

out = np.full((len(layout["lights"]), SIDE * SIDE), 65535, ">u2")
for i, lamp in enumerate(layout["lights"]):
    at = np.tile(lamp["pos"], (len(ways), 1))
    hit, ray, _ = rays.intersects_location(at, ways, multiple_hits=False)
    out[i, ray] = np.minimum(65535, np.round(np.linalg.norm(hit - at[ray], axis=1) / FARTHEST * 65535))
layout["reach"] = base64.b64encode(out.tobytes()).decode()
(area / "layout.json").write_text(json.dumps(layout, separators=(",", ":")) + "\n")
print(f"{len(layout['lights'])} lamps, {len(world.faces)} triangles, {np.mean(out < 65535) * 100:.0f} % of the ways end on something")
