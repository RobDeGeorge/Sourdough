import json,struct,sys,numpy as np
f,out=sys.argv[1:3]; b=bytearray(open(f,'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]);o0=28+n
T={5126:np.float32,5123:np.uint16,5121:np.uint8}
names=[j['nodes'][i]['name'] for i in j['skins'][0]['joints']]; arm=np.array([('upper' in x or 'fore' in x or 'hand' in x) for x in names]); sp,ch=names.index('spine'),names.index('chest'); hp=names.index('hips')
def view(i):
    a=j['accessors'][i];v=j['bufferViews'][a['bufferView']];k={'VEC3':3,'VEC4':4}[a['type']];d=np.dtype(T[a['componentType']]);s=v.get('byteStride',d.itemsize*k)
    return np.ndarray((a['count'],k),d,b,o0+v.get('byteOffset',0)+a.get('byteOffset',0),(s,d.itemsize)),a
sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
for m in j['meshes']:
    if not m['name'].startswith('Top'): continue
    p=m['primitives'][0]['attributes'];P,_=view(p['POSITION']);J,_=view(p['JOINTS_0']);W,wa=view(p['WEIGHTS_0']); one={5126:1.,5121:255.,5123:65535.}[wa['componentType']]
    y=P[:,1];x=np.abs(P[:,0]); edge=np.interp(y,[1.06,1.12,1.18,1.24,1.29],[.215,.200,.186,.157,.128]); wide=np.interp(y,[1.23,1.30],[.006,.030])
    t=np.clip((x-edge)/wide/2+.5,0,1); low=(y<1.30)&(y>1.0); c=0
    for i in np.where(low)[0]:
        w=np.zeros(27); np.add.at(w,J[i].astype(int),W[i]/one); a=w[arm].sum()
        if a<=t[i]+1e-3: continue
        k=t[i]/a; free=a-t[i]; w[arm]*=k; h=sm(1.12,1.24,y[i]); w[ch]+=free*h; w[sp]+=free*(1-h)
        o=np.argsort(-w)[:4]; q=w[o]/w[o].sum(); J[i]=o; W[i]=q if one==1 else np.round(q*one); c+=1
    print(m['name'],c)
open(out,'wb').write(b)
