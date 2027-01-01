"""python3 -B unred.py <glb> ..: the red band at the end of Mara's scarf, which is only blotches, takes the scarf's color, in the far shapes too."""
import sys,json,struct,numpy as np
for f in sys.argv[1:]:
    d=bytearray(open(f,'rb').read()); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); T={5126:'<f4',5123:'<u2',5121:'u1'}
    def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); k=dict(VEC3=3,VEC4=4)[a['type']]; return np.ndarray((a['count'],k),t,d,28+n+v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize))
    for m in g['meshes']:
        for p in m['primitives']:
            if g['materials'][p['material']]['name']!='Suit': continue
            P,C=A(p['attributes']['POSITION']).astype(float),A(p['attributes']['COLOR_0']); c=C[:,:3].astype(float); near=(P[:,1]>1.16)&(P[:,1]<1.36)&(P[:,2]<-.1)&(abs(P[:,0])<.15); blue=c[:,2]/(c[:,0]+1e-9); r=near&(c[:,1]<.45*c[:,0])&(c[:,2]>.35*c[:,1])&(c[:,0]>.08*(255 if C.dtype=='u1' else 65535 if C.dtype=='<u2' else 1)); cream=near&(blue>.45)&(c[:,1]>.75*c[:,0]); print(f[-16:],'red',r.sum(),'cream',cream.sum(),(np.median(c[cream],0)).round(2)); C[r,:3]=np.median(c[cream],0)*.9
    open(f,'wb').write(d)
