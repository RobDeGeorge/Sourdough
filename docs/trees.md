# Redwoods, oaks, rowans, alders

`blender/trees.py` grows them from the numbers in `blender/tree_kinds/<kind>.json`, one entry for each different tree.
`python3 blender/gather_growth.py twinmoon_cove <area>` puts every kind that the area's `strewn` names into its `growing.glb`.
Their needles and leaves are cut out of cards by `frond` and `leafy` in `painted.wesl`; change the cards and those together.

As planted in the trial of 27 December, for `strewn` in `area.json` (pines and birches there got
`"without": {"at": [-106, -14], "wide": 31}`; the pine wood at (-112, 26), 19 wide, overlaps that a little: move one of them):

    {"kind": "redwood", "apart": 7.5, "share": 0.95, "on": [0.1, 1, 0.5], "high": [3, 60], "steep": 0.7, "size": [0.72, 1.05], "sunk": 0.25, "within": {"at": [-106, -14], "wide": 31}},
    {"kind": "oak", "apart": 15, "share": 0.7, "on": [0, 1, 0.1], "high": [3, 45], "steep": 0.6, "size": [0.8, 1.05], "sunk": 0.15, "within": {"at": [50, 152], "wide": 38}},
    {"kind": "rowan", "apart": 7, "share": 0.45, "on": [0, 1, 0.1], "high": [3, 45], "steep": 0.7, "size": [0.8, 1.15], "sunk": 0.1, "within": {"at": [50, 152], "wide": 34}},
    {"kind": "alder", "apart": 5, "share": 0.7, "on": [0, 1, 0.1], "high": [1.0, 12], "steep": 0.7, "size": [0.8, 1.15], "sunk": 0.1, "within": {"at": [36, 140], "wide": 14}},

Not done: speeds on kora, a walk into the hollow and out again, memory. All four kinds make `growing.glb` 94 MB instead of 31.
To save: fewer different trees of a kind, `mid` and `sprays` in the recipes.
