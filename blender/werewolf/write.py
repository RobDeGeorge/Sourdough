"""write.py <werewolf.glb> <out.glb>: puts `lope` and `gallop` (gait.py) into the model in the place of `four`, or of what an earlier run of this put there."""
import sys; import os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from gait import *
src,dst=sys.argv[1:3]; r=Rig(src); g,b=r.g,bytearray(r.b[:r.g['buffers'][0]['byteLength']])
def put(a,kind):
    a=np.asarray(a,np.float32); 
    while len(b)%4: b.append(0)
    g['bufferViews'].append({'buffer':0,'byteOffset':len(b),'byteLength':a.nbytes}); b.extend(a.tobytes())
    x={'bufferView':len(g['bufferViews'])-1,'componentType':5126,'count':len(a),'type':kind}
    if kind=='SCALAR': x['min'],x['max']=[float(a.min())],[float(a.max())]
    g['accessors'].append(x); return len(g['accessors'])-1
was=[a for a in g['animations'] if a['name'] in ('four',*GAITS)]; old=was[0]; new=[]
for n in GAITS:
    out,T,_,miss=make(r,n); print(n,'worst reach %.3f'%max(m[0] for m in miss))
    t=put(np.linspace(0,T,FRAMES+1),'SCALAR'); t2=put([0,T],'SCALAR'); an={'name':n,'channels':[],'samplers':[]}
    for c in old['channels']:
        i,path=c['target']['node'],c['target']['path']; k={'translation':0,'rotation':1,'scale':2}[path]
        v=np.array([L[i][k] for L in out]); moves=np.ptp(v,0).max()>1e-5
        if k==1:
            for j in range(1,len(v)):
                if v[j]@v[j-1]<0: v[j]=-v[j]
        an['samplers'].append({'input':t if moves else t2,'interpolation':'LINEAR','output':put(v if moves else v[[0,-1]],'VEC4' if k==1 else 'VEC3')})
        an['channels'].append({'sampler':len(an['samplers'])-1,'target':{'node':i,'path':path}})
    new.append(an)
i=g['animations'].index(old); g['animations'][i:i+len(was)]=new
while len(b)%4: b.append(0)
g['buffers'][0]['byteLength']=len(b); j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4)
open(dst,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b)); print('written',28+len(j)+len(b))
