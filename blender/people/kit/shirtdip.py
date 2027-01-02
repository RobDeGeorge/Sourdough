# shirtdip.py in.glb out.glb : the shirt that is worn under the waistcoat stood out over it at the bottom of its opening, up to 14 mm, as a
# ragged white lump. In the strip round the last buttons it is laid behind the waistcoat's front.
import json,struct,sys,numpy as np
b=bytearray(open(sys.argv[1],'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(bytes(b[20:20+n])); at=28+n
def view(i):
    a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t={5126:'<f4',5125:'<u4',5123:'<u2'}[a['componentType']]; c={'SCALAR':1,'VEC3':3}[a['type']]
    assert v.get('byteStride',np.dtype(t).itemsize*c)==np.dtype(t).itemsize*c
    return np.frombuffer(b,t,a['count']*c,at+v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,c)
def prim(name):
    d=[x for x in j['nodes'] if x.get('name')==name and 'mesh' in x]; assert len(d)==1; p=j['meshes'][d[0]['mesh']]['primitives']; assert len(p)==1; return p[0]
S,W=prim('Top_Shirt_Under'),prim('Top_Waistcoat'); P=view(S['attributes']['POSITION']); V=view(W['attributes']['POSITION']).astype(float)
# the waistcoat's front on either side of the opening, by height
rows=np.arange(.88,1.08,.01); F=[]
for y in rows:
    s=V[(abs(V[:,1]-y)<.010)&(V[:,2]<-.05)&(abs(V[:,0])<.07)&(abs(V[:,0])>.008)]; F.append(np.percentile(s[:,2],55) if len(s)>5 else np.nan)
F=np.array(F); ok=~np.isnan(F); print('front',dict(zip(rows[ok].round(2),F[ok].round(3))))
p=P.astype(float); front=np.interp(p[:,1],rows[ok],F[ok]); smooth=lambda a,c,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(c-a),0,1))
much=smooth(1.07,1.03,p[:,1])*smooth(.085,.055,abs(p[:,0]))*(p[:,2]<-.05)
want=front+float(sys.argv[3])
new=np.where(p[:,2]<want,p[:,2]+(want-p[:,2])*much,p[:,2]); moved=(new-p[:,2])*1e3
print('points moved',int((moved>.1).sum()),'most mm',moved.max().round(1),'lowest shirt there',p[much>0][:,1].min().round(3))
P[:,2]=new.astype('<f4'); a=j['accessors'][S['attributes']['POSITION']]
open(sys.argv[2],'wb').write(b)
