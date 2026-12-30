#!/usr/bin/env python3
"""A whole night in Last Boat for the walker: scripts/last_boat/route.py assets/areas/last_boat > tests/routes/last_boat.json
Every thing of every order is fetched on foot from where it lies and put on the pallet, and once a wrong one."""
import json, pathlib, sys
import trimesh

area = pathlib.Path(sys.argv[1])
scene, orders = trimesh.load(area / "scene.glb"), json.loads((area / "orders.json").read_text())
at = {}
for node in scene.graph.nodes_geometry:
    up = node
    while up and not up.startswith("Stock_"):
        up = scene.graph.transforms.parents.get(up)
    # A thing of several materials comes in pieces, with a number behind its name.
    up = next((t for t in orders["says"] if up and (up == t or up.startswith(t + "_") and up[len(t) + 1:].isdigit())), None)
    if up and up not in at:
        place, shape = scene.graph[node]
        at[up] = scene.geometry[shape].copy().apply_transform(place).bounds.mean(0).round(2).tolist()

# From which side each lies nearer: the aisles run along x.
AISLES = [-8.6, -5.25, -1.9, 1.9, 5.25, 8.6]
legs = [{"name": "let things settle", "from": [12.4, 1.65, 0.9], "to": [12.2, 0.9], "expect": "reach", "linger": 1}]


def fetch(thing):
    x, y, z = at[thing]
    aisle = min(AISLES, key=lambda a: abs(a - z))
    # Round the pallet and into the aisle.
    end = 4.9 if abs(aisle) < 8 else 6.0
    legs.append({"name": f"to {thing}", "through": [[6.4, 0.0], [end, aisle]], "to": [x, aisle], "expect": "reach", "height": 1.6, "look": [x, y, z], "grab": True, "linger": 1})
    legs.append({"name": f"{thing} on the pallet", "through": [[end, aisle], [6.4, 0.0]], "to": [7.4, 0.0], "expect": "reach", "look": [9.0, 2.6, 0.4], "put_down": True, "linger": 0.6, "moves": thing})


for n, order in enumerate(orders["orders"]):
    if n == 0:
        fetch("Stock_ketchup")
    for thing in order["items"]:
        fetch(thing)
    legs.append({"name": f"wait for the next, {n + 1}", "to": [6.9, 0.0], "expect": "reach", "linger": 7})
print('{"area": "last_boat", "legs": [\n' + ",\n".join("  " + json.dumps(leg) for leg in legs) + "\n]}")
