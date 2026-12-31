# The werewolf's bones and clips, read from his model: names, places, a side view as lines, and which foot is down when.
import os
for v in('OPENBLAS_NUM_THREADS','OMP_NUM_THREADS'): os.environ[v]='1'
import json,struct,numpy as np
G=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../assets/things/werewolf.glb')
def load(p=G):
    f=open(p,'rb').read(); n=struct.unpack('<I',f[12:16])[0]; return json.loads(f[20:20+n]),bytearray(f[28+n:])
T={5126:np.float32,5123:np.uint16,5122:np.int16,5121:np.uint8,5120:np.int8,5125:np.uint32}; K={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}
def acc(g,b,i):
    a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); k=K[a['type']]; o=v.get('byteOffset',0)+a.get('byteOffset',0); w=t.itemsize*k; st=v.get('byteStride',w)
    r=np.frombuffer(bytes(b[o:o+st*(a['count']-1)+w]),np.uint8); d=r[np.arange(a['count'])[:,None]*st+np.arange(w)].copy().view(t).reshape(a['count'],k).astype(float)
    if a.get('normalized'): d=np.maximum(d/np.iinfo(t).max,-1)
    return d
def qm(q):
    a,b,c,w=np.array(q)/np.linalg.norm(q)
    return np.array([[1-2*(b*b+c*c),2*(a*b-c*w),2*(a*c+b*w)],[2*(a*b+c*w),1-2*(a*a+c*c),2*(b*c-a*w)],[2*(a*c-b*w),2*(b*c+a*w),1-2*(a*a+b*b)]])
def slerp(a,b,t):
    d=a@b
    if d<0: b=-b; d=-d
    if d>.9995: q=a+(b-a)*t
    else: h=np.arccos(d); q=(np.sin((1-t)*h)*a+np.sin(t*h)*b)/np.sin(h)
    return q/np.linalg.norm(q)
class Rig:
    def __init__(s,p=G):
        s.g,s.b=load(p); N=s.N=s.g['nodes']; s.par={c:i for i,x in enumerate(N) for c in x.get('children',[])}; s.id={x.get('name'):i for i,x in enumerate(N)}
        s.rest=[(np.array(x.get('translation',[0,0,0]),float),np.array(x.get('rotation',[0,0,0,1]),float),np.array(x.get('scale',[1,1,1]),float)) for x in N]
        s.clips={a['name']:[(c['target']['node'],c['target']['path'],acc(s.g,s.b,a['samplers'][c['sampler']]['input'])[:,0],acc(s.g,s.b,a['samplers'][c['sampler']]['output'])) for c in a['channels']] for a in s.g['animations']}
    def local(s,clip,share):
        L=[list(r) for r in s.rest]
        for n,path,t,v in s.clips[clip]:
            x=share*t[-1]; k=min(max(np.searchsorted(t,x,'right')-1,0),len(t)-2); f=min(max((x-t[k])/(t[k+1]-t[k]),0),1)
            i={'translation':0,'rotation':1,'scale':2}[path]; L[n][i]=slerp(v[k],v[k+1],f) if i==1 else v[k]+(v[k+1]-v[k])*f
        return L
    def world(s,L):
        W={}
        def go(i):
            if i in W: return W[i]
            t,q,c=L[i]; m=np.eye(4); m[:3,:3]=qm(q)*c; m[:3,3]=t
            W[i]=go(s.par[i])@m if i in s.par else m; return W[i]
        for i in range(len(L)): go(i)
        return W
BONES='Hips Spine Chest Neck Head Jaw Tail1 Tail2 Tail3 Collar_L Upper_L Fore_L Hand_L Fingers_L Collar_R Upper_R Fore_R Hand_R Fingers_R Thigh_L Shin_L Hock_L Toes_L Thigh_R Shin_R Hock_R Toes_R'.split()
