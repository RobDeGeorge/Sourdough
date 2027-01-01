"""lines.py <hairs.npz> <out.glb> <step>: the middle line of every strand, as figure.rs unfolds it"""
import sys
NAME = 'Beard' if any(w in sys.argv[2].split('/')[-1] for w in ('beard', '-full')) else 'Hair'   # as OWN_HAIR in figure.rs asks for it
import sys,json,struct,numpy as np
d=np.load(sys.argv[1]);o=sys.argv[2];step=int(sys.argv[3]);u_=d['U'][:,1];K=int(np.argmax(u_!=u_[0]))//2;print("points",K);n=len(d['P'])//(K*2);f=lambda a:a.reshape(n,K,2,-1)
P=f(d['P']).mean(2);N=f(d['N']).mean(2);N/=np.linalg.norm(N,axis=2,keepdims=True)+1e-9;U=f(d['U'])[:,:,0];C=f(d['C'] if d['C'].ndim==2 else d['C'][:,None].repeat(3,1))[:,:,0]
long=np.linalg.norm(P[:,0]-P[:,-1],axis=1)>1e-4;P,N,U,C=(a[long] for a in(P,N,U,C));n=int(long.sum());assert np.isfinite(P).all() and np.isfinite(N).all()
assert np.allclose(U[:,:1,1],U[:,:,1]);P,N,U,C=(a[:,::step].reshape(-1,a.shape[2]) for a in(P,N,U,C))
# the outermost first: what they hide costs no paint
w=P.reshape(n,-1,3);r=np.where(w[:,:,1]>1.63,np.linalg.norm(w-(0,1.63,.012),axis=2),np.hypot(w[:,:,0],w[:,:,2]-.012)).mean(1);o_=np.argsort(-r);P,N,U,C=(a.reshape(n,-1,a.shape[1])[o_].reshape(-1,a.shape[1]) for a in(P,N,U,C))
# rounded, so that it packs: places to 1/65536 m, ways to 1/64, thickness to 1/256 mm
P=np.round(P*65536)/65536;N=np.round(N*64)/64;U=np.c_[np.round(U[:,0]*256)/256,np.round(U[:,1]*65536)/65536]
k_=len(U)//n;y=U[::k_,1].copy()   # by its number a strand is told from the next: no two neighbours with the same
for i in range(1,n):
    if y[i]==y[i-1]: y[i]=(y[i]+1/65536)%1
U[:,1]=y.repeat(k_)
c=np.round(np.clip(np.c_[np.sqrt(np.clip(C*(.115,.070,.045),0,1)),np.ones(len(C))],0,1)*255).astype('u1')
blob=b'';views=[];acc=[]
for a,kind,comp in((P.astype('<f4'),'VEC3',5126),(N.astype('<f4'),'VEC3',5126),(U.astype('<f4'),'VEC2',5126),(c,'VEC4',5121)):
    views.append(dict(buffer=0,byteOffset=len(blob),byteLength=a.nbytes,target=34962));e=dict(bufferView=len(acc),componentType=comp,count=len(a),type=kind)
    if comp==5121:e['normalized']=True
    if not acc:e|=dict(min=a.min(0).tolist(),max=a.max(0).tolist())
    acc.append(e);blob+=a.tobytes()
g=dict(asset=dict(version='2.0'),scene=0,scenes=[dict(nodes=[0])],nodes=[dict(name=NAME,mesh=0)],materials=[dict(name='PaintHair',pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=.5),doubleSided=True)],meshes=[dict(name=NAME,primitives=[dict(mode=0,attributes=dict(POSITION=0,NORMAL=1,TEXCOORD_0=2,COLOR_0=3),material=0)])],buffers=[dict(byteLength=len(blob))],bufferViews=views,accessors=acc)
j=json.dumps(g,separators=(',',':')).encode();j+=b' '*(-len(j)%4);open(o,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(blob))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(blob),0x4E4942)+blob);print(o,n,'strands',round(len(blob)/1e6,1),'MB')
