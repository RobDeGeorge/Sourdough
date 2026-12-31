"""The fitting of src/ui/desktop/kit.rs in numpy: body moves for a look, shirt points tied to them."""
import json,struct,numpy as np
import os; R=os.getcwd()+'/'; raw=open(R+'assets/things/people/kit.folk','rb').read(); n0=struct.unpack('<I',raw[:4])[0]; I=json.loads(raw[4:4+n0]); B=raw[4+n0:]; N=I['points']
ours=lambda v:np.stack([v[...,0],v[...,2],-v[...,1]],-1)
pts=lambda at:ours(np.frombuffer(B,'<f4',N*3,at).reshape(-1,3).astype(float))
def mv(a):
    if not a: return np.zeros(0,int),np.zeros((0,3))
    k=a['many']; return np.frombuffer(B,'<u2',k,a['at']).astype(int),ours(np.frombuffer(B,'<i2',k*3,a['at']+2*k).reshape(-1,3)*(I['unit']*a.get('times',0)))
base=pts(I['base']); Q=np.frombuffer(B,'<u2',I['quads']['many']*4,I['quads']['at']).reshape(-1,4).astype(int); corners={c['name']:mv(c) for c in I['corners']}; sl={s['name']:(s['group'],mv(s.get('more')),mv(s.get('less'))) for s in I['sliders']}
g=I['groups']['body']; bodyg=np.frombuffer(B,'<u2',g['many'],g['at']).astype(int); dressed=pts(I['dressed']['points']); stance=pts(I['dressed']['stance']); piece=np.frombuffer(B,'u1',N,I['dressed']['piece']).astype(int)
back=lambda v:np.array([v[0],-v[2],v[1]]); turns=np.array([np.stack([ours(np.array(t).reshape(3,3)@back(e)) for e in np.eye(3)],1) for t in I['dressed']['turns']])
E_=np.concatenate([Q[:,[k,(k+1)%4]] for k in range(4)]); E_=E_[E_[:,0]!=E_[:,1]]; E_=np.r_[E_,E_[:,::-1]]; deg=np.bincount(E_[:,0],minlength=N)
def calm(d,times,much=None):
    for _ in range(times):
        s=np.stack([np.bincount(E_[:,0],d[E_[:,1],k],N) for k in range(d.shape[1])],1)/np.maximum(deg,1)[:,None]; e=np.where(deg[:,None]>0,d*.4+s*.6,d); d=e if much is None else d+(e-d)*much[:,None]
    return d
def weighed(woman=.5,age=30.,muscle=.5,weight=.5):
    a=base.copy(); old=np.clip((age-25)/65,0,1)
    def add(n,m):
        if m and n in corners: i,b=corners[n]; np.add.at(a,i,b*m)
    th=lambda x:[('min',max(1-2*x,0)),('average',1-abs(2*x-1)),('max',max(2*x-1,0))]
    for sx,p in(('male',1-woman),('female',woman)):
        for ag,c in(('young',1-old),('old',old)):
            for r in('african','asian','caucasian'): add(f'{r}-{sx}-{ag}',p*c/3)
            for m,x in th(muscle):
                for w,y in th(weight): add(f'{sx}-{ag}-{m}-{w}',p*c*x*y)
    lo,hi=a[bodyg,1].min(),a[bodyg,1].max(); return (a-[0,lo,0])*(TALL/max(hi-lo,.1))
import re; src=open(R+'src/ui/desktop/kit.rs').read(); TALL=float(re.search(r'const TALL: f32 = ([\d.]+)',src)[1])
def moves(b,age=0.):
    f,bu,mu=b.get('figure',0),b.get('build',0),b.get('muscle',0); w=.5+f*.5; d=weighed(w,30+max(age,0)*30,.5+mu*.45,.5+bu*(.42 if bu>0 else .36))-weighed()
    for n,m in(('male',1-w),('female',w),('heavy-male',max(bu,0)*(1-w)),('heavy-female',max(bu,0)*w),('thin-male',max(-bu,0)*(1-w)),('thin-female',max(-bu,0)*w),('old',max(age,0)),('strong',mu)):
        if 'more-'+n in corners: i,v=corners['more-'+n]; np.add.at(d,i,v*m)
    for k,v in b.items():
        if k in sl: i,q=sl[k][1 if v>0 else 2]; np.add.at(d,i,q*abs(v))
    d=np.einsum('nij,nj->ni',turns[piece],d); c=calm(d,6); return c+calm(d-c,6)      # without the stance
ARMS=[int(x) for x in re.findall(r'\d+',re.search(r'const ARMS: .*? = (.*?);',src)[1])]; arm=calm(np.isin(piece,ARMS).astype(float)[:,None],8)[:,0]
w_=open(R+'assets/things/people/page/wardrobe.glb','rb').read(); m_=struct.unpack('<I',w_[12:16])[0]; G=json.loads(w_[20:20+m_]); W=w_[28+m_:]
def acc(i):
    a=G['accessors'][i]; v=G['bufferViews'][a['bufferView']]; t=np.dtype({5126:'<f4',5123:'<u2',5121:'u1',5125:'<u4'}[a['componentType']]); k=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)[a['type']]; return np.ndarray((a['count'],k),t,W,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize))
def cloth(name): p=next(x for x in G['meshes'] if x['name']==name)['primitives'][0]; return acc(p['attributes']['POSITION']).astype(float),acc(p['indices']).reshape(-1,3).astype(int)
T=np.concatenate([Q[:,[0,1,2]],Q[:,[0,2,3]]]); T=T[(T[:,0]!=T[:,2])&(T[:,1]!=T[:,2])]; mid=dressed[T].mean(1)
def tie(P):
    at=[];of=[]
    for s in range(0,len(P),400):
        p=P[s:s+400]; k=np.argpartition(((p[:,None]-mid[None])**2).sum(2),40,1)[:,:40]; t=dressed[T[k]]; a,b,c=t[:,:,0],t[:,:,1],t[:,:,2]; u,v,q=b-a,c-a,p[:,None]-a; uu,uv,vv,qu,qv=(u*u).sum(2),(u*v).sum(2),(v*v).sum(2),(q*u).sum(2),(q*v).sum(2); D=np.maximum(uu*vv-uv*uv,1e-20); y=(vv*qu-uv*qv)/D; z=(uu*qv-uv*qu)/D; o=np.clip(np.stack([1-y-z,y,z],2),0,None); o/=o.sum(2,keepdims=True); far=((np.einsum('nki,nkij->nkj',o,t)-p[:,None])**2).sum(2); j=far.argmin(1); r=np.arange(len(p)); at.append(T[k[r,j]]); of.append(o[r,j])
    return np.concatenate(at),np.concatenate(of)
def draw(P,F,yaw,box=(-.26,.26,.86,1.50),px=440):
    c,s=np.cos(yaw),np.sin(yaw); V=np.stack([P[:,0]*c+P[:,2]*s,P[:,1],-P[:,0]*s+P[:,2]*c],1); k=px/(box[1]-box[0]); h=int((box[3]-box[2])*k); _,w=np.unique(P.round(5),axis=0,return_inverse=True); w=w.ravel(); fn=np.cross(V[F[:,1]]-V[F[:,0]],V[F[:,2]]-V[F[:,0]]); n=np.stack([np.bincount(w[F].ravel(),np.repeat(fn[:,i],3)) for i in range(3)],1); n/=np.linalg.norm(n,axis=1,keepdims=True)+1e-12; n=n[w]; im=np.full((h,px),.42); zb=np.full((h,px),9.); X=(-V[:,0]-box[0])*k; Y=(box[3]-V[:,1])*k; L=np.array([.55,.55,-.63])
    for t in F:
        x,y=X[t],Y[t]; x0,x1,y0,y1=max(int(x.min()),0),min(int(x.max())+2,px),max(int(y.min()),0),min(int(y.max())+2,h)
        if x0>=x1 or y0>=y1: continue
        a=(x[1]-x[0])*(y[2]-y[0])-(x[2]-x[0])*(y[1]-y[0])
        if abs(a)<1e-9: continue
        gx,gy=np.meshgrid(np.arange(x0,x1)+.5,np.arange(y0,y1)+.5); u=((gx-x[0])*(y[2]-y[0])-(x[2]-x[0])*(gy-y[0]))/a; v=((x[1]-x[0])*(gy-y[0])-(gx-x[0])*(y[1]-y[0]))/a; z=V[t,2]@np.stack([1-u-v,u,v]).reshape(3,-1); z=z.reshape(u.shape); on=(u>=0)&(v>=0)&(u+v<=1)&(z<zb[y0:y1,x0:x1])
        if on.any(): q=np.stack([1-u-v,u,v],-1)@n[t]; q/=np.linalg.norm(q,axis=-1,keepdims=True)+1e-9; q=np.where(q[...,2:]>0,-q,q); zb[y0:y1,x0:x1][on]=z[on]; im[y0:y1,x0:x1][on]=(.16+.8*np.clip(q@L,0,1))[on]
    return im
