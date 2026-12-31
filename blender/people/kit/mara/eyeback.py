"""python3 eyeback.py <mm back> <ball wide mm> <times as far shut> [mm down] [heavy lids, radians]: the old man's lids lie 2 mm nearer to the middle of the eye than the others': eye, lids and their turning points go back together. From ../fisher-json-before-back.json, in the top of the repository."""
import sys,json,numpy as np
b,wide,shut=[float(x) for x in sys.argv[1:4]]; down=float(sys.argv[4]) if len(sys.argv)>4 else 0; D=json.load(open('../fisher-json-before-back.json')); J=D['bones']
for s in 'lr':
    for k in('eye_','lid_','low_'): v=D['made'][J.index(k+s)]; v[2]=round(v[2]+b*1e-3,5); v[1]=round(v[1]-down*1e-3,5)
D['sees']=[[x,round(y-down*1e-3,5),round(z+b*1e-3,5)] for x,y,z in D['sees']]; D['eye_wide']=round(wide*1e-3,5); D['face']['shut']=[round(q*shut,4) for q in D['face']['shut']]; D['face']['heavy']=float(sys.argv[5]) if len(sys.argv)>5 else 0; json.dump(D,open('assets/things/people/islander-fisher-b.json','w'),separators=(',',':'))
