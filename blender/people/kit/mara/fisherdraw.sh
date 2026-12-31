# the old man with his beard: hair, the shade under it in the hair's color, four pictures. Inside one mt spare --cap 3.
G=$HOME/mindtide-work/.tmp/jr/gnm; d=$G/three/fisher; V=${1:-1}; K=$HOME/mindtide-work/jr-review/blender/people/kit; H=$d/hair-b$V; mkdir -p $H $d/worn-b$V; cd $G; export OPENBLAS_NUM_THREADS=2 PYTHONDONTWRITEBYTECODE=1
python3 $K/tufts3.py $d/suit.npz $d/masks/fisher-f-c.png $H/hair.npz $H/hair.png full 2>&1 | tail -2; [ -s $H/hair.npz ] || exit 1
C=.42,.40,.37; SOFT=8 SCALP=.62 BEARD=.60 python3 layer.py $d/masks/fisher-f-c.png $d/skin $C
export PYTHONPATH=$G IRIS=.10,.12,.13 SPOTS=18 HAIR=$C SUIT=$d/suit.npz REGIONS=$G/real/skin/where.npz EYES=5 HAIR_AT=$H
for v in front half-left side-left hard; do ONLY=$v blender --background --python-exit-code 1 --python $G/frozen-mara/worn.py -- $d/shapes/views-head.npz $d/worn-b$V $d/face.json $d/suit.npz $d/skin > $H/$v.log 2>&1 || { tail -4 $H/$v.log; exit 1; }; done
cd $d/worn-b$V; magick side-left.png half-left.png front.png hard.png +append -resize 2400x $G/pics/fisher-b$V.png; echo SHEET
