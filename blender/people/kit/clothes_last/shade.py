"""python3 shade.py wardrobe.glb Top_Shirt out.png: the brightness stored in a garment, from the front, the left and the back"""
import json,struct,sys,numpy as np; from PIL import Image
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=d[28+n:]; T={5126:'<f4',5123:'<u2',5121:'u1',5125:'<u4'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; x=np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize)).astype(float); return x/np.iinfo(t).max if a.get('normalized') else x
m=[m for m in g['meshes'] if m['name']==sys.argv[2]][0]['primitives'][0]; P=A(m['attributes']['POSITION']); C=A(m['attributes']['COLOR_0'])[:,:3]; F=A(m['indices']).astype(int).reshape(-1,3); print('points',len(P),'box',P.min(0).round(2),P.max(0).round(2),'colors',np.percentile(C,[1,50,99],axis=0).round(2).tolist())
out=[]
for ax,s in((0,1),(2,1),(0,-1)):
    H=700; W=700; dep=1 if 0 else None; u=P[:,ax]*s; z=P[:,2 if ax==0 else 0]*(1 if (ax==0 and s==1) else -1); y=P[:,1]; k=600; X=((u-u.mean())*k+W/2); Y=(P[:,1].max()+.03-y)*k; im=np.full((H,W,3),.5); zb=np.full((H,W),1e9)
    r=np.random.default_rng(0)
    for _ in range(40): a=r.random((len(F),2)); a=np.where(a.sum(1,keepdims=True)>1,1-a,a); w=np.c_[1-a.sum(1),a]; px=(X[F]*w).sum(1).astype(int).clip(0,W-1); py=(Y[F]*w).sum(1).astype(int).clip(0,H-1); pz=(z[F]*w).sum(1); c=(C[F]*w[...,None]).sum(1); o=np.argsort(-pz); px,py,pz,c=px[o],py[o],pz[o],c[o]; ok=pz<=zb[py,px]+.004; zb[py[ok],px[ok]]=np.minimum(zb[py[ok],px[ok]],pz[ok]); im[py[ok],px[ok]]=c[ok]
    out.append(im)
Image.fromarray((np.clip(np.hstack(out),0,1)**.4545*255).astype('u1')).save(sys.argv[3])
