# bash maragame.sh: Mara's new head with hair and cap, near and far, as islander-mara-b in the worktree w. All inside one mt spare.
set -e -o pipefail; export PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=2; G=/home/kora/mindtide-work/.tmp/jr/gnm; L=/home/kora/mindtide-work/.tmp/jr/light; T=$G/three/mara; O=$T/game; K=$G/w/blender/people/kit; A=$G/w/assets/things/people; J=/home/kora/mindtide-work/jr-review/blender/people/kit; cd $G; mkdir -p $O/clothes $O/cap/clothes $O/cap/hair $O/raw $O/capped $O/light/real/lids $O/light/final/clothes $O/light/final/hair
step(){ echo "== $1 $(date +%T)"; }
step cap; export WHO=mara; cd $G/w; cp $O/raw/islander-mara.json $A/islander-mara-b.json; cp $K/capfit.py $K/capglb.py $O/cap/; (cd $O/cap; PRESS=.012 python3 capglb.py mara $O/raw $O/capped $O/light)
step face; F=$O/capped/islander-mara; js=$A/islander-mara-b.json; python3 $K/eyeball.py $F.glb $js .96 .85 .8 | tail -1; COLLAR=0 python3 $K/facelast.py $F.glb $js; python3 $K/eyeball.py $F.glb $js .974 1 1 | tail -1; python3 $K/teethshade.py $F.glb .75
python3 - $F.glb $js <<'P'
import sys,json,struct
f,js=sys.argv[1:]; d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); [m['pbrMetallicRoughness'].update(baseColorFactor=[.42,.405,.39,1],roughnessFactor=.45) for m in g['materials'] if m['name']=='White']
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); r=d[20+n:]; open(f,'wb').write(struct.pack('<III',0x46546C67,2,20+len(j)+len(r))+struct.pack('<II',len(j),0x4E4F534A)+j+r)
s=open(js).read(); D=json.loads(s); print('lids shut, as made',D['face']['shut']); D['face']['shut']=[round(q*1.10,4) for q in D['face']['shut']]; open(js,'w').write(json.dumps(D,separators=(',',':')))
P
step files; for k in "" 3 9 25; do cp $O/capped/islander-mara$k.glb $A/islander-mara-b$k.glb; done; cp $O/skin.png $A/skin/islander-mara-b.png; cp $T/hair6/hair.png $A/skin/tufts-tied-b.png; ls -la $A/islander-mara-b* $A/skin/*-b.png | cut -c24-; echo READY
