"""python3 pitlight.py <in.glb> <out.glb>: in the armpit the shirt's normals point down, and with the arm hanging the fold there was a black slit. They are turned outward and the change fades out over a hand's breadth."""
import sys,json,struct,numpy as np
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); S=lambda a,c,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(c-a),0,1))
def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; assert a['componentType']==5126; return np.ndarray((a['count'],3),'<f4',b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',12),4))
done=set()
for name in('Top_Shirt','Top_Shirt_Under'):
    q=next(m for m in g['meshes'] if m['name']==name)['primitives'][0]['attributes']
    if q['NORMAL'] in done: print(name,'shares its normals'); continue
    done.add(q['NORMAL']); P=A(q['POSITION']).astype(float); N=A(q['NORMAL']); M=N.astype(float); sd=np.sign(P[:,0]); r=np.linalg.norm((np.c_[np.abs(P[:,0]),P[:,1:]]-[.165,1.20,.015])*[1,.85,.8],axis=1)
    z=(1-S(.06,.15,r))*S(-.15,-.55,M[:,1]); f=np.sign(P[:,2]-.015)*S(.01,.05,np.abs(P[:,2]-.015)); to=np.stack([sd*.75,np.full(len(P),-.1),f*.65],1); to/=np.linalg.norm(to,axis=1)[:,None]
    W=M+(to-M)*(z*.85)[:,None]; W/=np.linalg.norm(W,axis=1)[:,None]+1e-9; print(name,'turned',(z>.1).sum(),'down before',(M[r<.1,1]<-.5).sum(),'after',(W[r<.1,1]<-.5).sum(),'of',(r<.1).sum()); N[:]=W.astype('<f4')
open(sys.argv[2],'wb').write(d[:28+n]+bytes(b))
