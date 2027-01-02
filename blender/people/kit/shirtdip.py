# shirtdip.py in.glb out.glb : beside the last buttons single points of the shirt stood out through the waistcoat as white dots, and
# there was little room between that and the oilskin trousers. Now they lie in order: trousers, shirt, waistcoat.
import json,struct,sys,numpy as np
b=bytearray(open(sys.argv[1],'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(bytes(b[20:20+n])); at=28+n
SHIRT,VEST=.002,.0085
def prim(name):
    d=[x for x in j['nodes'] if x.get('name')==name and 'mesh' in x]; assert len(d)==1; p=j['meshes'][d[0]['mesh']]['primitives']; assert len(p)==1; return p[0]
def view(name):
    a=j['accessors'][prim(name)['attributes']['POSITION']]; v=j['bufferViews'][a['bufferView']]; assert v.get('byteStride',12)==12
    return a,np.frombuffer(b,'<f4',a['count']*3,at+v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,3)
smooth=lambda a,c,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(c-a),0,1))
# the front of the trousers as a smooth height over x and y
X,Y=np.meshgrid(np.arange(-.12,.121,.006),np.arange(.86,1.10,.006)); H=np.full(X.shape,-9.)
for name in ('Bottom_Oilskin_Under','Bottom_Work_Under','Bottom_Work_Tucked'):
    q=view(name)[1].astype(float); q=q[(q[:,2]<-.03)&(q[:,1]>.84)&(q[:,1]<1.02)&(abs(q[:,0])<.14)]
    for p in q: H=np.maximum(H,np.where((X-p[0])**2+(Y-p[1])**2<.013**2,-p[2],-9.))
bad=H<0; print('without trousers above y',Y[~bad].max().round(3))
K=np.where(bad,0,H); W=(~bad).astype(float)
for _ in range(3):
    for ax in (0,1):
        K=(np.roll(K,1,ax)+2*K+np.roll(K,-1,ax))/4; W=(np.roll(W,1,ax)+2*W+np.roll(W,-1,ax))/4
S=np.where(W>.3,K/np.maximum(W,1e-9),0)
def front(p):
    fx=np.clip((p[:,0]+.12)/.006,0,X.shape[1]-1.001); fy=np.clip((p[:,1]-.86)/.006,0,X.shape[0]-1.001); i,k=fx.astype(int),fy.astype(int); u,v=fx-i,fy-k
    c=[S[k,i],S[k,i+1],S[k+1,i],S[k+1,i+1]]; return np.where(np.min(c,0)>0,c[0]*(1-u)*(1-v)+c[1]*u*(1-v)+c[2]*(1-u)*v+c[3]*u*v,0)
for name,room in(('Top_Shirt_Under',SHIRT),('Top_Waistcoat',VEST)):
    a,P=view(name); p=P.astype(float); f=front(p); much=smooth(.985,.965,p[:,1])*smooth(.095,.060,abs(p[:,0]))*(p[:,2]<-.05)*(f>0); z=-p[:,2]
    # the shirt's tail lies close over the trousers, 2 to 4 mm: further out it comes through the waistcoat at a run
    new=np.clip(z,f+room,f+.004) if name=='Top_Shirt_Under' else np.maximum(z,f+room); d=(new-z)*much
    P[:,2]=(-(z+d)).astype('<f4'); a['min'],a['max']=[float(x) for x in P.min(0)],[float(x) for x in P.max(0)]
    print(name,'moved',int((abs(d)>1e-4).sum()),'mm from',(d.min()*1e3).round(1),'to',(d.max()*1e3).round(1))
# what still is not 6 mm behind the waistcoat's front there goes behind it
P=view('Top_Shirt_Under')[1]; V=view('Top_Waistcoat')[1].astype(float); q=j['accessors'][prim('Top_Waistcoat')['indices']]; w=j['bufferViews'][q['bufferView']]
U=np.frombuffer(b,{5125:'<u4',5123:'<u2'}[q['componentType']],q['count'],at+w.get('byteOffset',0)+q.get('byteOffset',0)).reshape(-1,3); A,B,C=(V[U[:,k]] for k in range(3))
D=(B[:,0]-A[:,0])*(C[:,1]-A[:,1])-(C[:,0]-A[:,0])*(B[:,1]-A[:,1]); ok=(abs(D)>1e-12)&(A[:,2]<-.05); A,B,C,D=A[ok],B[ok],C[ok],D[ok]; n=0
for i in np.where((P[:,2]<-.05)&(abs(P[:,0])<.10)&(P[:,1]>.89)&(P[:,1]<1.08))[0]:
    x,y=float(P[i,0]),float(P[i,1]); u=((x-A[:,0])*(C[:,1]-A[:,1])-(C[:,0]-A[:,0])*(y-A[:,1]))/D; v=((B[:,0]-A[:,0])*(y-A[:,1])-(x-A[:,0])*(B[:,1]-A[:,1]))/D; m=(u>=0)&(v>=0)&(u+v<=1)
    if m.any():
        z=(A[:,2]+u*(B[:,2]-A[:,2])+v*(C[:,2]-A[:,2]))[m].min()
        # 6 mm behind it, or a heavy figure's belly brings it out beside the opening; but never nearer than 2 mm to the trousers, and 3 at least
        f=front(P[i:i+1].astype(float))[0]; z=max(z+.003,min(z+.006,-(f+SHIRT)) if f>0 else z+.006)
        if P[i,2]<z: P[i,2]=z; n+=1
print('behind the front',n); a=j['accessors'][prim('Top_Shirt_Under')['attributes']['POSITION']]; a['min'],a['max']=[float(x) for x in P.min(0)],[float(x) for x in P.max(0)]
J=json.dumps(j,separators=(',',':')).encode(); J+=b' '*(-len(J)%4); body=bytes(b[at:])
open(sys.argv[2],'wb').write(struct.pack('<4sIIII',b'glTF',2,28+len(J)+len(body),len(J),0x4E4F534A)+J+struct.pack('<I4s',len(body),b'BIN\0')+body)
