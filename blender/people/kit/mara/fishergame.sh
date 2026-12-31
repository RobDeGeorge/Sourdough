# bash fishergame.sh [prepare]: The old man's new head with hair and cap, near and far, as islander-fisher-b in the worktree w. All inside one mt spare.
set -e -o pipefail; export PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=2; G=$HOME/mindtide-work/.tmp/jr/gnm; L=$HOME/mindtide-work/.tmp/jr/light; T=$G/three/fisher; O=$T/game; K=$G/w/blender/people/kit; A=$G/w/assets/things/people; J=$HOME/mindtide-work/jr-review/blender/people/kit; cd $G; mkdir -p $O/clothes $O/cap/clothes $O/cap/hair $O/raw $O/capped $O/light/real/lids $O/light/final/clothes $O/light/final/hair
step(){ echo "== $1 $(date +%T)"; }
step hair; mkdir -p $T/hair-game; python3 $J/tufts3.py $T/suit.npz $T/masks/fisher-f-c.png $T/hair-game/hair.npz $T/hair-game/hair.png full | tail -1
step skin; SOFT=8 SCALP=.62 BEARD=.60 LAYER=layer-game.png python3 layer.py $T/masks/fisher-f-c.png $T/skin .42,.40,.37
step graft; HAIR=hair-game LAYER=layer-game.png python3 graft.py fisher $L $T $O
step lighter; [ -s $O/less-25.npz ] && [ $O/less-25.npz -nt $T/suit.npz ] || { (cd $HOME/mindtide-work/models/kit; python3 $K/lighter.py fisher $O/suit.npz $O/less | tail -3); }
[ "$1" = prepare ] && { echo PREPARED; exit 0; }
step export; cd $G/w; export WHO=fisher CLOTHES=$O/clothes FAR=$L/mend/c/far DYE=.74,.71,.66
full(){ python3 blender/people/bones/export.py $O/suit.npz islander-fisher-b $O/face.npz $O/hair.npz; }
full | tail -2; for k in 3 9 25; do python3 blender/people/bones/export.py $O/less-$k.npz islander-fisher-b$k $O/hair.npz | tail -1; done; full > /dev/null; python3 blender/people/bones/lashes.py $A/islander-fisher-b | tail -1
step cap; for k in "" 3 9 25; do cp $A/islander-fisher-b$k.glb $O/raw/islander-fisher$k.glb; done; cp $A/islander-fisher-b.json $O/raw/islander-fisher.json; cp $O/suit.npz $O/light/real/lids/suit-fisher.npz; cp $L/final/clothes/fisher-Hat_Beanie.npz $O/light/final/clothes/; cp $L/final/hair/*-fisher.npz $O/light/final/hair/; cp $K/capfit.py $K/capglb.py $O/cap/; (cd $O/cap; PRESS=.012 python3 capglb.py fisher $O/raw $O/capped $O/light)
step face; F=$O/capped/islander-fisher; js=$A/islander-fisher-b.json; python3 $K/eyeball.py $F.glb $js .96 .85 .8 | tail -1; python3 $K/facelast.py $F.glb $js; python3 $K/eyeball.py $F.glb $js .974 1 1 | tail -1; python3 $K/teethshade.py $F.glb .75
python3 - $F.glb $js <<'P'
import sys,json,struct
f,js=sys.argv[1:]; d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); [m['pbrMetallicRoughness'].update(baseColorFactor=[.42,.405,.39,1],roughnessFactor=.45) for m in g['materials'] if m['name']=='White']
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); r=d[20+n:]; open(f,'wb').write(struct.pack('<III',0x46546C67,2,20+len(j)+len(r))+struct.pack('<II',len(j),0x4E4F534A)+j+r)
s=open(js).read(); D=json.loads(s); print('lids shut, as made',D['face']['shut']); D['face']['shut']=[round(q*1.10,4) for q in D['face']['shut']]; open(js,'w').write(json.dumps(D,separators=(',',':')))
P
EYES="${EYES:-.35 15.4}"; python3 $K/eyeset.py $A/islander-fisher-b $A/page/fisher.glb $EYES; cp $A/islander-fisher-b.json $G/fisher-json-before-back.json; python3 $G/eyeback.py 2.5 30.2 1.05 .5 -.09
for k in "" 3 9; do python3 $K/scalpin.py $O/capped/islander-fisher$k.glb; done
step files; for k in "" 3 9 25; do cp $O/capped/islander-fisher$k.glb $A/islander-fisher-b$k.glb; done; cp $O/skin.png $A/skin/islander-fisher-b.png; cp $T/hair-game/hair.png $A/skin/tufts-full-b.png; cp $T/skin/normal.png $A/skin/islander-fisher-b-folds.png; ls -la $A/islander-fisher-b* $A/skin/*-b.png | cut -c24-; echo READY
