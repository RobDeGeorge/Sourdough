# After every new export of wardrobe.glb

`wardrobe.py` alone is not enough. Run over what it wrote, in this order:

1. `python3 retie.py in.glb out.glb`: the sides of the tops hang on the trunk, not on the arms (claude)
2. `python3 soften.py in.glb out.glb 40`: arm and trunk run softly into one another in the armpit (claude)
3. `python3 hems.py in.glb out.glb`: narrower hems over the shoes, once only
4. `python3 under.py in.glb out.glb`: the shirt as it is worn under the waistcoat, without what nobody sees there
5. `python3 grip.py in.glb out.glb`: bare hands closed round a handle, Hand_Grip_L and Hand_Grip_R (shapes 16 and 17)
6. `python3 boots.py in.glb out.glb`: the laced boot's shaft goes inside the pants, a clean red band on the rubber boot, once only
7. `python3 ballhand.py in.glb out.glb`: a bare right hand closed round a ball, Hand_Ball_R (shape 23)

Not needed after a new export, only for a file made before 29 December: `loosen.py` (the hands) and `unshade.py` (the shirt).
