"""The small pictures by which hair, beards and hats are chosen: cut from what `scripts/zion people skins-tiles.json` drew (near:day, a ponytail near:side:day).\nRun in the working folder; names after it, as cut-bob, redo only those."""
import glob,sys,os
from PIL import Image
P='assets/things/people/page/styles/'; os.makedirs(P,exist_ok=True); only=sys.argv[1:]
for f in sorted(glob.glob('target/zion/people-skins-tiles/*.png')):
    n=os.path.basename(f)[4:-4]
    if n=='cut-pony': continue
    n=n.replace('-side','')
    if only and n not in only: continue
    i=Image.open(f).convert('RGB'); w,h=i.size; top=int(h*.08) if n.startswith('hat') else int(h*(.25 if n.startswith('beard') else .11)); side=w if n.startswith('hat') else int(w*.86); x=(w-side)//2
    if n=='cut-pony': x=int(w*.04)
    i.crop((x,top,x+side,top+side)).resize((240,240),Image.LANCZOS).save(P+n+'.jpg',quality=86)
