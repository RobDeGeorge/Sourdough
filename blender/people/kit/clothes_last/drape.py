"""python3 blender/people/kit/clothes_last/drape.py out.png, from the top of the repository: the shirt on five builds, as `hung` in kit.rs has it. Change both."""
from fitted import *
from PIL import Image
S=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
P,F=cloth('Top_Shirt'); at,of=tie(P)
def front(p,arm): return S(1.02,1.12,p[:,1])*S(1.45,1.38,p[:,1])*S(.05,.0,p[:,2])*S(.6,.2,arm)
m=front(dressed,arm); use=np.flatnonzero((m>.02)&(deg>0)); print('points of the body',len(use))
import sys
el=np.linalg.norm(dressed[E_[:,0]]-dressed[E_[:,1]],axis=1); area=(np.bincount(E_[:,0],el,N)/np.maximum(deg,1))**2
u=use; X=dressed[u]; D2=((X[:,None]-X[None])**2).sum(2); K=np.exp(-D2/(2*.032**2))*area[u][None]; K/=K.sum(1,keepdims=True)
def drape(d):
    e=d.copy(); f=-(K@d[u,2]); dy=X[None,:,1]-X[:,None,1]; dx=np.abs(X[None,:,0]-X[:,None,0]); hang=(f[None]-np.where(dy>=0,.14*dy,-1.2*dy)-.25*dx).max(1)
    q=d[u].copy(); q[:,2]=-hang; q=K@q; e[u]+= (q-d[u])*np.minimum(m[u]*1.0,1)[:,None]; return calm(e,6,m)
# the shirt itself, ironed there
_,w=np.unique(P.round(5),axis=0,return_inverse=True); w=w.ravel(); U=np.stack([np.bincount(w,P[:,i])/np.bincount(w) for i in range(3)],1); e=np.concatenate([w[F][:,[0,1]],w[F][:,[1,2]],w[F][:,[2,0]]]); e=np.unique(np.sort(e,1),axis=0); e=np.r_[e,e[:,::-1]]; dg=np.bincount(e[:,0],minlength=len(U))
mm=S(1.08,1.16,U[:,1])*S(1.40,1.34,U[:,1])*S(-.01,-.04,U[:,2])*S(.022,.034,np.abs(U[:,0]))*S(.165,.135,np.abs(U[:,0]))
def iron(U,wide=.020):
    """The front as one smooth surface: at each place a plane laid through what lies round it."""
    r=np.flatnonzero((U[:,2]<.0)&(U[:,1]>1.06)&(U[:,1]<1.46)&(np.abs(U[:,0])>.012)&(np.abs(U[:,0])<.20)); el=np.linalg.norm(U[e[:,0]]-U[e[:,1]],axis=1); ar=(np.bincount(e[:,0],el,len(U))/np.maximum(dg,1))**2; V=U.copy()
    for i in np.flatnonzero(mm>.001):
        q=r[(U[r,0]*U[i,0]>0)]; d=U[q,:2]-U[i,:2]; k=np.exp(-(d**2).sum(1)/(2*wide**2))*ar[q]; k*=np.abs(U[q,2]-U[i,2])<.04; A=np.c_[np.ones(len(q)),d]; c=np.linalg.solve((A*k[:,None]).T@A+np.diag([0,1e-12,1e-12]),(A*k[:,None]).T@U[q,2]); V[i,2]+=mm[i]*(c[0]-U[i,2])
    return V
UI=iron(U); PI=UI[w]
if __name__=='__main__':
    print('ironed by mm',np.percentile(np.linalg.norm(UI-U,axis=1)[mm>.5]*1e3,[50,95,100]).round(1)); rows=[]
    for b in(dict(figure=1.,build=-.3),dict(figure=1.,build=.2),dict(figure=-1.,build=.15,muscle=.55),dict(figure=1.,build=1.),dict(figure=-1.,build=.35,belly=.3)):
        d=drape(moves(b)+stance); V=PI+(d[at]*of[:,:,None]).sum(1); rows.append(np.hstack([draw(V,F,a) for a in(0,.7,1.571)]))
    Image.fromarray((np.vstack(rows).clip(0,1)*255).astype('u1')).save(sys.argv[1])
