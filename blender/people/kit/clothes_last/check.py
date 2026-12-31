"""What comes through what, counted: every bottom with every pair of boots and every top, in 12 postures. python3 check.py <wardrobe.glb>"""
import sys; from w import *; from collections import defaultdict
o,g=load(sys.argv[1]); M={x['name']:x for x in o}; sk=g['skins'][0]; nd=g['nodes']; J=[nd[i]['name'] for i in sk['joints']]; up={c:i for i,n in enumerate(nd) for c in n.get('children',[])}
def world(i):
    t=np.eye(4); n=nd[i]
    if 'matrix' in n: t=np.array(n['matrix']).reshape(4,4).T
    else:
        t[:3,3]=n.get('translation',[0,0,0]); q=n.get('rotation')
        if q: x,y,z,w=q; t[:3,:3]=[[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]]
    return world(up[i])@t if i in up else t
A={n:world(i)[:3,3] for n,i in zip(J,sk['joints'])}; PA={n:(nd[up[i]]['name'] if up.get(i) in sk['joints'] else None) for n,i in zip(J,sk['joints'])}
if __name__=='__main__' and len(sys.argv)>2: print({n:(A[n].round(3).tolist(),PA[n]) for n in J})
def R(ax,deg): a=np.radians(deg); c,s=np.cos(a),np.sin(a); return np.array(dict(x=[[1,0,0],[0,c,-s],[0,s,c]],y=[[c,0,s],[0,1,0],[-s,0,c]],z=[[c,-s,0],[s,c,0],[0,0,1]])[ax])
def pose(thigh=(0,0),out=(0,0),knee=(0,0),foot=(0,0),lean=0.,arm=(0,0)):
    G={}   # turn of each bone in its own frame
    sd={'l':-1 if A['thigh_l'][0]<0 else 1,'r':1 if A['thigh_l'][0]<0 else -1}
    for i,s in enumerate('lr'):
        k=sd[s]; t=R('y',-k*out[i])@R('x',thigh[i]); G['thigh_'+s]=t; h=R('y',-k*out[i]/2)@R('x',thigh[i]/2); G['thigh_half_'+s]=h; G['shin_half_'+s]=R('x',-knee[i]/2); G['shin_'+s]=R('x',-knee[i]); G['foot_'+s]=R('x',foot[i])
        for b in ('upper_arm_','upper_'): G[b+s]=R('x',arm[i])
    for b in J:
        if b.startswith(('spine','chest')): G[b]=R('x',-lean/max(1,sum(q.startswith(('spine','chest')) for q in J)))
    W={}
    def w(b):
        if b in W: return W[b]
        p=w(PA[b]) if PA[b] else np.eye(4); t=np.eye(4); r=G.get(b,np.eye(3)); t[:3,:3]=r; t[:3,3]=A[b]-r@A[b]; W[b]=p@t; return W[b]
    return np.array([w(b) for b in J])
POSES=dict(stand={},stride=dict(thigh=(30,-22),knee=(8,26)),stride2=dict(thigh=(-22,30),knee=(26,8)),run=dict(thigh=(62,-24),knee=(88,38),foot=(-8,-26),lean=8),squat=dict(thigh=(105,105),out=(14,14),knee=(125,125),foot=(25,25),lean=20),crouch=dict(thigh=(75,60),out=(8,8),knee=(100,100),foot=(20,10),lean=15),sit=dict(thigh=(84,82),out=(7,9),knee=(80,86)),boat=dict(thigh=(95,95),out=(10,10),knee=(60,60),lean=15),slide=dict(thigh=(80,35),knee=(100,15),lean=-20),climb=dict(thigh=(95,10),knee=(105,15),lean=5,arm=(150,120)),climb2=dict(thigh=(10,95),knee=(15,105),lean=5,arm=(120,150)),kneel=dict(thigh=(90,0),knee=(90,95),foot=(0,-30)))
def bent(x,T):
    P=x['POSITION'].astype(float); j=x['JOINTS_0'].astype(int); W=x['WEIGHTS_0'].astype(float); W/=W.sum(1,keepdims=True); H=np.c_[P,np.ones(len(P))]; Q=np.einsum('nk,nkij,nj->ni',W,T[j][:,:,:3],H); N=np.einsum('nk,nkij,nj->ni',W,T[j][:,:,:3,:3],x['NORMAL'].astype(float)); return Q,N/(np.linalg.norm(N,axis=1)[:,None]+1e-12)
def hit(P,D,V,K,far,leaves=0):
    """First crossing of rays from P along D (unit) with the triangles, up to far; inf where none. leaves=1: only cloth crossed from its inside outwards counts, and only if it is the first that is met."""
    a,b,c=V[K[:,0]],V[K[:,1]],V[K[:,2]]; fn=np.cross(b-a,c-a); mid=(a+b+c)/3; big=np.linalg.norm(np.stack([a,b,c])-mid,axis=2).max(0); out=np.full(len(P),np.inf); cell=.04; box=defaultdict(list); r=int(np.ceil((far+.03)/cell))
    for i,q in enumerate(np.floor(mid/cell).astype(int)): box[tuple(q)].append(i)
    keys=defaultdict(list); [keys[tuple(q)].append(i) for i,q in enumerate(np.floor(P/cell).astype(int))]
    for q,ids in keys.items():
        t=[i for x in range(-r,r+1) for y in range(-r,r+1) for z in range(-r,r+1) for i in box.get((q[0]+x,q[1]+y,q[2]+z),())]
        if not t: continue
        t=np.array(t); ids=np.array(ids); e1,e2=b[t]-a[t],c[t]-a[t]; d=D[ids][:,None]; h=np.cross(d,e2[None]); det=(e1[None]*h).sum(-1); f=1/np.where(np.abs(det)<1e-14,np.inf,det); s=P[ids][:,None]-a[t][None]; u=f*(s*h).sum(-1); m=np.cross(s,e1[None]); v=f*(d*m).sum(-1); l=f*(e2[None]*m).sum(-1); ok=(u>=-.001)&(v>=-.001)&(u+v<=1.001)&(l>0)&(l<far)&(f!=0); l=np.where(ok,l,np.inf); i=l.argmin(1); q=l[np.arange(len(ids)),i]; out[ids]=np.where((fn[t][i]*D[ids]).sum(1)>0,q,np.inf) if leaves else q
    return out
