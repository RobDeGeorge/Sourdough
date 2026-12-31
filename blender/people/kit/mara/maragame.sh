# bash maragame.sh: Mara's new head with hair and cap, near and far, as islander-mara-b in the worktree w. All inside one mt spare.
set -e -o pipefail; export PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=2; G=$HOME/mindtide-work/.tmp/jr/gnm; L=$HOME/mindtide-work/.tmp/jr/light; T=$G/three/mara; O=$T/game; K=$G/w/blender/people/kit; A=$G/w/assets/things/people; J=$HOME/mindtide-work/jr-review/blender/people/kit; cd $G; mkdir -p $O/clothes $O/cap/clothes $O/cap/hair $O/raw $O/capped $O/light/real/lids $O/light/final/clothes $O/light/final/hair
step(){ echo "== $1 $(date +%T)"; }
step hair; mkdir -p $T/hair6; KNOT=1.574 python3 $J/tufts3.py $T/suit.npz $T/masks/mara-h-c.png $T/hair6/hair.npz $T/hair6/hair.png tied | tail -1
step skin; SOFT=8 SCALP=.88 LAYER=layer-game.png python3 layer.py $T/masks/mara-h-c.png $T/skin .035,.020,.012
step graft; HAIR=hair6 LAYER=layer-game.png python3 graft.py mara $L $T $O
step lighter; [ -s $O/less-25.npz ] && [ $O/less-25.npz -nt $T/suit.npz ] || { (cd $HOME/mindtide-work/models/kit; python3 $K/lighter.py mara $O/suit.npz $O/less | tail -3); }
step export; cd $G/w; export WHO=mara CLOTHES=$O/clothes FAR=$L/mend/c/far DYE=.080,.047,.029
full(){ python3 blender/people/bones/export.py $O/suit.npz islander-mara-b $O/face.npz $O/hair.npz; }
full | tail -2; for k in 3 9 25; do python3 blender/people/bones/export.py $O/less-$k.npz islander-mara-b$k $O/hair.npz | tail -1; done; full > /dev/null; python3 blender/people/bones/lashes.py $A/islander-mara-b | tail -1
step cap; for k in "" 3 9 25; do cp $A/islander-mara-b$k.glb $O/raw/islander-mara$k.glb; done; cp $A/islander-mara-b.json $O/raw/islander-mara.json; cp $O/suit.npz $O/light/real/lids/suit-mara.npz; cp $L/final/clothes/mara-Hat_Beanie.npz $O/light/final/clothes/; cp $L/final/hair/*-mara.npz $O/light/final/hair/; cp $K/capfit.py $K/capglb.py $O/cap/; (cd $O/cap; PRESS=.012 python3 capglb.py mara $O/raw $O/capped $O/light)
step face; F=$O/capped/islander-mara; js=$A/islander-mara-b.json; python3 $K/eyeball.py $F.glb $js .96 .85 .8 | tail -1; COLLAR=0 python3 $K/facelast.py $F.glb $js; python3 $K/eyeball.py $F.glb $js .974 1 1 | tail -1; python3 $K/teethshade.py $F.glb .75
python3 - $F.glb $js <<'P'
import sys,json,struct
f,js=sys.argv[1:]; d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); [m['pbrMetallicRoughness'].update(baseColorFactor=[.42,.405,.39,1],roughnessFactor=.45) for m in g['materials'] if m['name']=='White']
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); r=d[20+n:]; open(f,'wb').write(struct.pack('<III',0x46546C67,2,20+len(j)+len(r))+struct.pack('<II',len(j),0x4E4F534A)+j+r)
s=open(js).read(); D=json.loads(s); print('lids shut, as made',D['face']['shut']); D['face']['shut']=[round(q*1.10,4) for q in D['face']['shut']]; open(js,'w').write(json.dumps(D,separators=(',',':')))
P
step files; for k in "" 3 9 25; do cp $O/capped/islander-mara$k.glb $A/islander-mara-b$k.glb; done; cp $O/skin.png $A/skin/islander-mara-b.png; cp $T/hair6/hair.png $A/skin/tufts-tied-b.png; ls -la $A/islander-mara-b* $A/skin/*-b.png | cut -c24-; python3 $K/shellcut.py $A/islander-mara-b write; echo READY
