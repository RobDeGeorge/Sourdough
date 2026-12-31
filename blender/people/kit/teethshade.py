"""python3 teethshade.py <islander.glb> [light=0.62]: changes the file, once. Teeth lie in the shade of the lips: less light in all, and ever less towards the corners of the mouth and
up to the gum; by a lamp they glowed in a dark face. After facelast.py."""
import sys,json,struct,numpy as np
f=sys.argv[1]; much=float(sys.argv[2]) if len(sys.argv)>2 else .62; d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); assert 'teethshade' not in g['asset'],'done already'; g['asset']['teethshade']=1
T={5126:'<f4',5123:'<u2',5121:'u1'}
def view(i,m):
    a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); return np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize))
p=next(p for p in g['meshes'][0]['primitives'] if g['materials'][p['material']]['name']=='Mouth'); P=view(p['attributes']['POSITION'],3); i=p['attributes']['COLOR_0']; C=view(i,{'VEC3':3,'VEC4':4}[g['accessors'][i]['type']]); top=1 if C.dtype.kind=='f' else np.iinfo(C.dtype).max
c=C[:,:3]/top; tooth=(c[:,1]>c[:,0]*.6)&(c[:,0]>.05)   # gum and tongue are red
S=lambda a,b_,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b_-a),0,1)); by=much*(1-.72*S(.006,.024,np.abs(P[:,0])))
C[tooth,:3]=(C[tooth,:3]*by[tooth,None]).astype(C.dtype); print('teeth points',tooth.sum(),'of',len(P),'| light left at the middle',by.max().round(2),'at the corners',by.min().round(2))
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(f,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b))
