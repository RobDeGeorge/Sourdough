"""The ties of arm and trunk run softly into one another in the armpit, along the cloth. soften.py in.glb out.glb [rounds]"""
import json,struct,sys,numpy as np
f,out=sys.argv[1:3]; R=int(sys.argv[3]) if len(sys.argv)>3 else 14; b=bytearray(open(f,'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]);o0=28+n
T={5126:np.float32,5123:np.uint16,5121:np.uint8,5125:np.uint32}; sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
names=[j['nodes'][i]['name'] for i in j['skins'][0]['joints']]; arm=np.array([('upper' in x or 'fore' in x or 'hand' in x) for x in names])
def view(i):
    a=j['accessors'][i];v=j['bufferViews'][a['bufferView']];k={'VEC3':3,'VEC4':4,'SCALAR':1}[a['type']];d=np.dtype(T[a['componentType']]);s=v.get('byteStride',d.itemsize*k)
    return np.ndarray((a['count'],k),d,b,o0+v.get('byteOffset',0)+a.get('byteOffset',0),(s,d.itemsize)),a
for m in j['meshes']:
    if not m['name'].startswith('Top') or m['name'] == 'Top_Shirt_Under': continue   # that one shares the points of Top_Shirt
    p=m['primitives'][0]; A=p['attributes'];P,_=view(A['POSITION']);J,_=view(A['JOINTS_0']);W,wa=view(A['WEIGHTS_0']);I=view(p['indices'])[0].astype(int).reshape(-1,3); one={5126:1.,5121:255.,5123:65535.}[wa['componentType']]
    _,w=np.unique(P.round(5),axis=0,return_inverse=True); w=w.ravel(); K=w.max()+1; F=np.zeros((len(P),len(names)))
    for k in range(4): np.add.at(F,(np.arange(len(P)),J[:,k].astype(int)),W[:,k]/one)
    G=np.zeros((K,len(names))); cnt=np.bincount(w,minlength=K); np.add.at(G,w,F); G/=cnt[:,None]; X=np.zeros((K,3)); X[w]=P
    E=w[np.concatenate([I[:,[0,1]],I[:,[1,2]],I[:,[2,0]]])]; E=np.unique(np.sort(E[E[:,0]!=E[:,1]],1),axis=0); deg=np.bincount(E.ravel(),minlength=K)
    x,y=np.abs(X[:,0]),X[:,1]; near=sm(.075,.115,x)*(1-sm(.235,.27,x))*sm(1.05,1.13,y)*(1-sm(1.36,1.42,y))
    def jump(): a=G[:,arm].sum(1)[w][I]; d=a.max(1)-a.min(1); return int((d>.5).sum()),int((d>.8).sum()),round(float(d.max()),2)
    was=jump()
    for _ in range(R):
        S=np.zeros_like(G); np.add.at(S,E[:,0],G[E[:,1]]); np.add.at(S,E[:,1],G[E[:,0]]); S/=np.maximum(deg,1)[:,None]; G+=(S-G)*(.6*near)[:,None]
    for i in np.where(near[w]>0)[0]:
        g=G[w[i]]; o=np.argsort(-g)[:4]; q=g[o]/g[o].sum(); J[i]=o
        if one==1: W[i]=q
        else: r=np.round(q*one); r[0]+=one-r.sum(); W[i]=r
    print(m['name'],'jumps before',was,'after',jump())
open(out,'wb').write(b)
