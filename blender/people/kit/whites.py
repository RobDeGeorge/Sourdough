"""python3 whites.py <islander.glb> <out.glb>: the whites of the eyes as they lie in a face: no brighter than real ones, and shaded by
lids and brow, reckoned with rays from the open eye (as made, looking ahead). Goes into the corners' colours."""
import sys,json,struct,numpy as np
WHITE=(.50,.455,.42)   # what a real white gives back, a little yellow and red; 0.75 shone by lamplight like a cat's
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); T={5126:'<f4',5125:'<u4',5123:'<u2',5121:'u1'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
def A(i):
    a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; return np.ndarray((a['count'],m),t,bytes(b),v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize)).copy()
prims=g['meshes'][0]['primitives']; by={g['materials'][p['material']]['name']:p for p in prims}; w=by['White']; P=A(w['attributes']['POSITION']).astype(float); Nn=A(w['attributes']['NORMAL']).astype(float)
S=A(by['Skin']['attributes']['POSITION']).astype(float); F=A(by['Skin']['indices']).reshape(-1,3).astype(int)
r=np.random.default_rng(3); open_=np.ones(len(P))
for side in(-1,1):
    m=P[:,0]*side>0; c=P[m].mean(0); t=S[F]; t=t[np.linalg.norm(t.mean(1)-c,axis=1)<.06]; e1,e2=t[:,1]-t[:,0],t[:,2]-t[:,0]
    U=r.normal(size=(240,3)); U/=np.linalg.norm(U,axis=1)[:,None]
    for i in np.flatnonzero(m):
        if Nn[i,2]>-.05: open_[i]=0; continue
        D=np.where((U@Nn[i])[:,None]<0,-U,U); o=P[i]+Nn[i]*.0004; h=np.cross(D[:,None],e2[None]); det=(e1*h).sum(-1); f=1/np.where(abs(det)<1e-15,np.inf,det); s=o-t[:,0]; u=f*(s*h).sum(-1); q=np.cross(s,e1); v=f*(D@q.T); k=f*(e2*q).sum(-1)
        free=~((u>=0)&(v>=0)&(u+v<=1)&(k>0)).any(1); cos=np.abs(D@Nn[i]); open_[i]=(cos*free).sum()/cos.sum()
front=Nn[:,2]<-.6; print('open, facing ahead: least, middle, most',np.percentile(open_[front],[5,50,95]).round(2)); lit=np.clip(open_,0,1)**.8*.9+.1
col=np.c_[lit,lit**1.12,lit**1.2,np.ones(len(lit))].astype('<f4').tobytes()   # shade in an eye is a little red
while len(b)%4: b.append(0)
g['bufferViews'].append(dict(buffer=0,byteOffset=len(b),byteLength=len(col))); g['accessors'].append(dict(bufferView=len(g['bufferViews'])-1,componentType=5126,count=len(P),type='VEC4')); b+=col; w['attributes']['COLOR_0']=len(g['accessors'])-1
g['materials'][w['material']]['pbrMetallicRoughness']['baseColorFactor']=[*WHITE,1]; g['buffers'][0]['byteLength']=len(b)
while len(b)%4: b.append(0)
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(sys.argv[2],'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b)); print('written',len(P),'corners')
