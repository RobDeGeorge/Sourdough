"""python3 shellcut.py <islander-x-b> [write]: from 3 m on hair is one closed shell. Where the near figure has no hair, below the nose and in front of the ears, the shell goes: Mara had a beard from 3 m on."""
import sys,json,struct,numpy as np
T={5126:'<f4',5123:'<u2',5121:'u1',5125:'<u4'}
def load(f):
    d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; return json.loads(d[20:20+n]),bytearray(d[28+n:])
def A(g,b,i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); k=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)[a['type']]; return np.ndarray((a['count'],k),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize))
of=lambda g,name:next(p for p in g['meshes'][0]['primitives'] if g['materials'][p['material']]['name']==name)
g,b=load(sys.argv[1]+'.glb'); p=of(g,'Strands'); H=A(g,b,p['attributes']['POSITION']).astype(float)[np.unique(A(g,b,p['indices']))]
for k in('3','9','25'):
    f=sys.argv[1]+k+'.glb'; g,b=load(f); p=of(g,'Hair'); P=A(g,b,p['attributes']['POSITION']).astype(float); I=A(g,b,p['indices']); F=I.reshape(-1,3).copy(); c=P[F.astype(int)].mean(1); away=np.array([np.sqrt(((H-x)**2).sum(1).min()) for x in c]); cut=(away>.012)&(c[:,1]<1.60)&(c[:,2]<-.055); keep=F[~cut]
    print(f.split('/')[-1],'shell',len(F),'goes',cut.sum(),'left below the nose in front',((P[keep.astype(int)].mean(1)[:,1]<1.585)&(P[keep.astype(int)].mean(1)[:,2]<-.09)).sum())
    if len(sys.argv)>2 and cut.any():
        I.reshape(-1)[:keep.size]=keep.reshape(-1); a=g['accessors'][p['indices']]; a['count']=int(keep.size); [a.pop(q,None) for q in('min','max')]; j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(f,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b))
