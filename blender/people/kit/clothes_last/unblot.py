"""python3 unblot.py in.glb out.glb: the pale shirt carried the shade of a waistcoat baked into its color (dark hem, squares on chest and back), which showed when it is worn alone.
Each point's surroundings (12 mm, same side of the cloth, the middle value) are brought up to the cloth's own tone; seams and creases thinner than that stay."""
import json,struct,sys,numpy as np
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); T={5126:'<f4',5123:'<u2',5121:'u1'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; return np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize))
for m in g['meshes']:
    if m['name'] not in('Top_Shirt','Top_Shirt_Under'): continue
    a=m['primitives'][0]['attributes']; P,M,C=A(a['POSITION']).astype(float),A(a['NORMAL']).astype(float),A(a['COLOR_0']); top=np.iinfo(C.dtype).max if C.dtype.kind=='u' else 1; c=C[:,:3].astype(float)/top; M/=np.maximum(np.linalg.norm(M,axis=1,keepdims=True),1e-9)
    l=c.mean(1); want=np.percentile(l,60); near=np.empty(len(P))
    for k in np.array_split(np.arange(len(P)),max(1,len(P)//400)):
        far=np.linalg.norm(P[k][:,None]-P[None],axis=-1); far[M[k]@M.T<.3]=9
        for i,row in zip(k,far): q=np.flatnonzero(row<.012); q=q if len(q)>6 else np.argsort(row)[:7]; near[i]=np.median(l[q])
    f=np.clip(want*.97/np.maximum(near,1e-3),1,4); low=near<want*.86; f=np.where(low,f,1+(f-1)*np.clip((want*.97-near)/(want*.11),0,1)); e=np.clip(c*f[:,None],0,1); e*=np.minimum(1,want*1.18/np.maximum(e.mean(1),1e-6))[:,None]
    print(m['name'],'points',len(P),'lifted',low.sum(),'brightness 1/5/50/95 % before',np.percentile(l,[1,5,50,95]).round(2),'after',np.percentile(e.mean(1),[1,5,50,95]).round(2)); C[:,:3]=(e*top).round() if top>1 else e
open(sys.argv[2],'wb').write(d[:28+n]+bytes(b))
