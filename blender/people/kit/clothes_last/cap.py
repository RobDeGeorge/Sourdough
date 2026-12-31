"""python3 cap.py <in.glb> <out.glb>: the waistcoat's armholes were closed by a flat fan of long triangles, and the sleeve came through it in rags. The fan goes; the shirt beneath (armhole.py, reach .09) is seen instead."""
import sys,json,struct,numpy as np
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); T={5126:'<f4',5123:'<u2',5125:'<u4'}
def A(i,k): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); return np.ndarray((a['count'],k),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize))
p=next(m for m in g['meshes'] if m['name']=='Top_Waistcoat')['primitives'][0]; P=A(p['attributes']['POSITION'],3).astype(float); F=A(p['indices'],1).reshape(-1,3).astype(int)
e=np.linalg.norm(P[F]-np.roll(P[F],1,1),axis=2).max(1); N=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); N/=np.linalg.norm(N,axis=1)[:,None]+1e-12; c=P[F].mean(1)
print('longest sides mm',(np.percentile(e,[50,90,95,98,99,100])*1e3).round(1))
for lim in(.03,.04,.05,.07): k=e>lim; print(lim,k.sum(),'of them sideways',(np.abs(N[k,0])>.6).sum(),'x',np.abs(c[k,0]).min().round(3) if k.any() else '','y',c[k,1].min().round(2),c[k,1].max().round(2))
cap=(e>.035)&(np.abs(c[:,0])>.10)&(c[:,1]>1.10)&(np.abs(N[:,0])>.5)
_,w=np.unique(P.round(5),axis=0,return_inverse=True); w=w.ravel(); ids=np.flatnonzero(cap); keep=np.zeros(len(F),bool)
for sd in(-1,1):        # only what hangs together, edge to edge, with the longest triangle there
    my=ids[c[ids,0]*sd>0]; have={}; [have.setdefault(tuple(sorted((w[F[t,i]],w[F[t,(i+1)%3]]))),[]).append(t) for t in my for i in range(3)]; todo=[my[np.argmax(e[my])]]; got=set(todo)
    while todo: t=todo.pop(); new=[q for i in range(3) for q in have[tuple(sorted((w[F[t,i]],w[F[t,(i+1)%3]])))] if q not in got]; got|=set(new); todo+=new
    keep[list(got)]=True
cap=keep; print('fan',cap.sum(),'x',np.abs(c[cap,0]).min().round(3),np.abs(c[cap,0]).max().round(3),'left',(c[cap,0]<0).sum(),'right',(c[cap,0]>0).sum())
_,w=np.unique(P.round(5),axis=0,return_inverse=True); w=w.ravel(); G=w[F[~cap]]; E=np.sort(np.r_[G[:,[0,1]],G[:,[1,2]],G[:,[2,0]]],1); u,q=np.unique(E,axis=0,return_counts=True); print('open edges after',(q==1).sum(),'before',(np.unique(np.sort(np.r_[w[F][:,[0,1]],w[F][:,[1,2]],w[F][:,[2,0]]],1),axis=0,return_counts=True)[1]==1).sum())
raw=F[~cap].reshape(-1).astype(T[g['accessors'][p['indices']]['componentType']]).tobytes()
while len(b)%4: b.append(0)
g['bufferViews'].append(dict(buffer=0,byteOffset=len(b),byteLength=len(raw))); a=dict(g['accessors'][p['indices']],bufferView=len(g['bufferViews'])-1,count=len(raw)//np.dtype(T[g['accessors'][p['indices']]['componentType']]).itemsize); [a.pop(k,None) for k in('byteOffset','min','max')]; g['accessors'].append(a); p['indices']=len(g['accessors'])-1; b+=raw
while len(b)%4: b.append(0)
g['buffers'][0]['byteLength']=len(b); j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(sys.argv[2],'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b))
