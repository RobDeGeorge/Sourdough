# After every new export of wardrobe.glb

`wardrobe.py` alone is not enough. Run over what it wrote, in this order:

1. `python3 retie.py in.glb out.glb`: the sides of the tops hang on the trunk, not on the arms (claude)
2. `python3 soften.py in.glb out.glb 40`: arm and trunk run softly into one another in the armpit (claude)

Not needed after a new export, only for a file made before 29 December: `loosen.py` (the hands) and `unshade.py` (the shirt).
