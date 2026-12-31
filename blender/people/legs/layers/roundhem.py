"""python3 roundhem.py <wardrobe.glb> <out.glb>: the hem of jersey and oilskin jacket goes with the trousers' seat (mend.py), and in a squat it folded under in one sharp crease, a dark lens seen from behind (note 120). Its pull is shared out upwards along the cloth. Not for shirt and waistcoat: there the trousers came through."""
import sys,json,struct; from check import *
TIMES,TOP,FADE=60,1.20,.10
raw=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',raw[12:16])[0]; G=json.loads(raw[20:20+n]); out=bytearray(raw); base=28+n; num={m['name']:i for i,m in enumerate(G['meshes'])}
ARMS=[i for i,b in enumerate(J) if b.startswith(('upper','fore','hand'))]
def write(name,key,a):
    q=G['accessors'][G['meshes'][num[name]]['primitives'][0]['attributes'][key]]; v=G['bufferViews'][q['bufferView']]; w=a.shape[1]; t=np.dtype({5126:'<f4',5123:'<u2',5121:'u1'}[q['componentType']]); s=v.get('byteStride',t.itemsize*w)
    np.ndarray((q['count'],w),t,out,base+v.get('byteOffset',0)+q.get('byteOffset',0),(s,t.itemsize))[:]=a
for t in ('Top_Gansey','Top_Oilskin'):
    x=M[t]; P=x['POSITION'].astype(float); one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); T=bk[x['F']]; n_=len(one); E=np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]]; E=E[E[:,0]!=E[:,1]]; E=np.unique(np.r_[E,E[:,::-1]],axis=0); deg=np.bincount(E[:,0],minlength=n_)
    first=np.zeros(n_,int); first[bk]=np.arange(len(P)); w=np.zeros((n_,len(J))); np.add.at(w,(np.arange(n_)[:,None],x['JOINTS_0'][first].astype(int)),x['WEIGHTS_0'][first]); w/=w.sum(1)[:,None]; k=np.clip((TOP-one[:,1])/FADE,0,1)*(w[:,ARMS].sum(1)<.02)
    for _ in range(TIMES): r=np.stack([np.bincount(E[:,0],w[E[:,1],b],n_) for b in range(len(J))],1)/np.maximum(deg,1)[:,None]; w=w+(r-w)*.5*k[:,None]
    q=w[bk]; i=np.argsort(-q,1)[:,:4]; v=np.take_along_axis(q,i,1); v/=v.sum(1,keepdims=True); f=(k[bk]>0)[:,None]; write(t,'JOINTS_0',np.where(f,i,x['JOINTS_0'])); write(t,'WEIGHTS_0',np.where(f,v,x['WEIGHTS_0'])); print(t,int(f.sum()),'of',len(P),'corners')
open(sys.argv[2],'wb').write(out)
