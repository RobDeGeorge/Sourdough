"""python3 farbeard.py <full islander.glb> <skin.png> <far islander.glb>...: changes the far files, once. From 3 m on a beard is one sheet, not strands: it takes hair and skin
mixed as thick as the strands really grow at each point, and ends where hardly any grow. Before, a short beard turned into a black one at 3 m."""
import sys,json,struct,numpy as np; from PIL import Image
T={5126:'<f4',5125:'<u4',5123:'<u2',5121:'u1',5122:'<i2',5120:'i1'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4,MAT4=16)
class File:
    def __init__(s,f): d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; s.f,s.g,s.b=f,json.loads(d[20:20+n]),bytearray(d[28+n:]); s.by={s.g['materials'][p['material']]['name']:p for p in s.g['meshes'][0]['primitives']}
    def view(s,i): a=s.g['accessors'][i]; v=s.g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; return np.ndarray((a['count'],m),t,s.b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize))
    def at(s,nm,k): return s.view(s.by[nm]['attributes'][k])
    def save(s):
        while len(s.b)%4: s.b.append(0)
        s.g['buffers'][0]['byteLength']=len(s.b); j=json.dumps(s.g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(s.f,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(s.b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(s.b),0x004E4942)+bytes(s.b))
full=File(sys.argv[1]); im=np.asarray(Image.open(sys.argv[2]).convert('RGB')).astype(float)/255; lin=np.where(im<=.04045,im/12.92,((im+.055)/1.055)**2.4)
SP=full.at('Skin','POSITION').astype(float); UV=full.at('Skin','TEXCOORD_0').astype(float); H=full.at('Strands','POSITION').astype(float); HF=full.view(full.by['Strands']['indices']).reshape(-1,3).astype(int); hc=np.median(full.at('Strands','COLOR_0')[:,:3].astype(float),0); hc=hc/(1 if hc.max()<=1 else 65535 if hc.max()>255 else 255)
area=np.linalg.norm(np.cross(H[HF[:,1]]-H[HF[:,0]],H[HF[:,2]]-H[HF[:,0]]),axis=1)/2; hm=H[HF].mean(1); face=(hm[:,1]<1.61)&(hm[:,2]<-.03); hm,area=hm[face],area[face]
for f in sys.argv[3:]:
    q=File(f); assert 'farbeard' not in q.g['asset'],'done already'; q.g['asset']['farbeard']=1; p=q.by['Hair']; P=q.at('Hair','POSITION').astype(float); C=q.at('Hair','COLOR_0'); F=q.view(p['indices']); tri=F.reshape(-1,3).astype(int); top=1 if C.dtype.kind=='f' else np.iinfo(C.dtype).max
    b=(P[:,1]<1.605)&(P[:,2]<-.045); k=np.flatnonzero(b); d=np.linalg.norm(P[k][:,None]-hm[None],axis=-1); thick=(area*np.exp(-(d/.006)**2)).sum(1)/(np.pi*.006**2); full_=np.percentile(thick,85); t=np.clip(thick/full_,0,1)
    n=np.linalg.norm(P[k][:,None]-SP[None],axis=-1).argmin(1); u=UV[n]%1; h,w=lin.shape[:2]; px=np.array([lin[max(0,int(y*h)-6):int(y*h)+7,max(0,int(x*w)-6):int(x*w)+7].reshape(-1,3).mean(0) for x,y in u]); mix=px*(1-.62*t[:,None])+hc*.62*t[:,None]
    C[k,:3]=(mix*top).astype(C.dtype); thin=np.zeros(len(P)); thin[k]=t; drop=b[tri].all(1)&(thin[tri].mean(1)<.30); keep=tri[~drop]
    F[:len(keep)*3]=keep.reshape(-1,1); q.g['accessors'][p['indices']]['count']=len(keep)*3; q.g['materials'][p['material']]['pbrMetallicRoughness']['roughnessFactor']=.95
    print(f[-8:],'beard points',len(k),'thickness 10/50/90 %',np.percentile(t,[10,50,90]).round(2),'triangles',len(tri),'->',len(keep),'| color of the beard',np.median(mix,0).round(3),'skin there',np.median(px,0).round(3),'hair',hc.round(3)); q.save()
