# python3 vestedge.py in.glb out.glb : the waistcoat's armhole edge at the shoulder lies closer to the shirt, on both sides alike
import sys,json,struct,numpy as np
from glbdiff import rd
b=bytearray(open(sys.argv[1],'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]); o=28+n; d=rd(sys.argv[1]); S=d['Top_Shirt_Under']; Q,SN=S['POSITION'],S['NORMAL']; sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
x=j['accessors'][next(m for m in j['meshes'] if m['name']=='Top_Waistcoat')['primitives'][0]['attributes']['POSITION']]; v=j['bufferViews'][x['bufferView']]; P=np.ndarray((x['count'],3),'<f4',b,o+v.get('byteOffset',0)+x.get('byteOffset',0),(v.get('byteStride',12),4)); P0=P.copy()
t=sm(.092,.122,abs(P0[:,0]))*sm(1.31,1.37,P0[:,1]); much=float(sys.argv[3])
# in front the shirt needs its room; on top and behind, where the edge stood up like a little wing, it lies close
back=sm(-.035,.000,P0[:,2]); t=t*(.45+.55*back); keep=.0050-.0030*back; much=much*(1-.5*back)
for i in np.where(t>0)[0]:
    r=np.linalg.norm(Q-P0[i],axis=1); k=np.argsort(r)[:6]; w=1/(r[k]+1e-4); w/=w.sum(); m=(SN[k]*w[:,None]).sum(0); m/=np.linalg.norm(m); gap=(P0[i]-(Q[k]*w[:,None]).sum(0))@m
    if gap>keep[i]: P[i]=P0[i]-m*(gap-keep[i])*(1-much[i])*t[i]
# beside the collar it was too tight: there the shirt's collar came through on whoever is broad
up=sm(.040,.060,np.hypot(P0[:,0],P0[:,2]))*sm(.125,.095,np.hypot(P0[:,0],P0[:,2]))*sm(1.385,1.415,P0[:,1])*float(sys.argv[4])
VN=d['Top_Waistcoat']['NORMAL'].astype(float)
for i in np.where(up>0)[0]:
    r=np.linalg.norm(Q-P0[i],axis=1); k=np.argsort(r)[:6]; m=SN[k].mean(0); m/=np.linalg.norm(m); P[i]+=m*up[i]
print('moved',(np.linalg.norm(P-P0,axis=1)>1e-5).sum(),'most mm %.1f'%(1000*np.linalg.norm(P-P0,axis=1).max())); x['min'],x['max']=[[float(c) for c in f(0)] for f in(P.min,P.max)]
J=json.dumps(j,separators=(',',':')).encode(); J+=b' '*(-len(J)%4); body=bytes(b[o:]); open(sys.argv[2],'wb').write(struct.pack('<4sIIII',b'glTF',2,28+len(J)+len(body),len(J),0x4E4F534A)+J+struct.pack('<II',len(body),0x004E4942)+body)
