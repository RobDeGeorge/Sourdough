"""python3 pit.py <wardrobe.glb> <out.glb>: under the armpit the pull of the arm is shared out over a hand's breadth of cloth and more, or a raised arm tears it;
and a waistcoat goes there as the shirt beneath it does."""
import sys,json,struct; from hem import *
S=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
raw=open(sys.argv[1],'rb').read(); n0=struct.unpack('<I',raw[12:16])[0]; G=json.loads(raw[20:20+n0]); body=bytearray(raw[28+n0:])[:G['buffers'][0]['byteLength']]; num={m['name']:i for i,m in enumerate(G['meshes'])}
def write(name,key,a):
    q=G['accessors'][G['meshes'][num[name]]['primitives'][0]['attributes'][key]]; v=G['bufferViews'][q['bufferView']]; w=a.shape[1]; t=np.dtype({5126:'<f4',5123:'<u2',5121:'u1'}[q['componentType']]); s=v.get('byteStride',t.itemsize*w); np.ndarray((q['count'],w),t,body,v.get('byteOffset',0)+q.get('byteOffset',0),(s,t.itemsize))[:]=a
def full(x): a=np.zeros((len(x['POSITION']),len(J))); np.add.at(a,(np.arange(len(a))[:,None],x['JOINTS_0'].astype(int)),x['WEIGHTS_0']); return a/a.sum(1)[:,None]
R0,R1=[float(v) for v in (sys.argv[4] if len(sys.argv)>4 else '.10,.20').split(',')]
def zone(P,r0=R0,r1=R1):
    c=np.array([.165,1.20,.015]); d=np.linalg.norm((np.c_[np.abs(P[:,0]),P[:,1:]]-c)*[1,.85,.8],axis=1); return (1-S(r0,r1,d))*(1-S(1.30,1.36,P[:,1]))
def put(t,W2):
    j=np.argsort(-W2,1)[:,:4]; w=np.take_along_axis(W2,j,1); w/=w.sum(1,keepdims=True); write(t,'JOINTS_0',j); write(t,'WEIGHTS_0',w.astype('f4')); M[t]['JOINTS_0'],M[t]['WEIGHTS_0']=j,w
TIMES=int(sys.argv[3]) if len(sys.argv)>3 else 120; shirt=None
for t in('Top_Shirt','Top_Gansey','Top_Oilskin','Top_Waistcoat'):
    x=M[t]; P=x['POSITION'].astype(float); W=full(x); z=zone(P)
    if t=='Top_Waistcoat': Y=near_weights(x,M['Top_Shirt'])[0]; W2=W+(Y-W)*z[:,None]
    else:
        one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); w1=np.zeros((len(one),len(J))); w1[bk]=W; z1=zone(one)[:,None]; T=bk[x['F']]; E=np.unique(np.sort(np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]],1),axis=0); E=E[E[:,0]!=E[:,1]]; deg=np.maximum(np.bincount(E.ravel(),minlength=len(one)),1)[:,None]
        for _ in range(TIMES): s=np.zeros_like(w1); np.add.at(s,E[:,0],w1[E[:,1]]); np.add.at(s,E[:,1],w1[E[:,0]]); w1=w1+(s/deg-w1)*.5*z1
        W2=w1[bk]
        if t=='Top_Shirt': shirt=(P,W2)
    print(t,'points changed',(np.abs(W2-W).sum(1)>.02).sum()); put(t,W2)
js=json.dumps(G,separators=(',',':')).encode(); js+=b' '*(-len(js)%4); body.extend(b'\0'*(-len(body)%4)); open(sys.argv[2],'wb').write(struct.pack('<4sII',b'glTF',2,28+len(js)+len(body))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(body),b'BIN\0')+bytes(body))
