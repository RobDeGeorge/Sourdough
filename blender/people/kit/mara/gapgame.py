"""python3 gapgame.py <islander json+glb stem> <page head glb> [back mm ...]: do the eyeballs the game draws, the page's own, come through the lids? Set in as bones.rs does: by the middle of each and the distance between them."""
import sys,json,struct,numpy as np
def load(f): d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; return json.loads(d[20:20+n]),d[28+n:]
T={5126:'<f4',5123:'<u2',5121:'u1',5125:'<u4'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
def A(g,b,i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; x=np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize)).astype(float); return x/np.iinfo(t).max if a.get('normalized') else x
stem,page=sys.argv[1:3]; backs=[float(q) for q in sys.argv[3:]] or [0]; D=json.load(open(stem+'.json')); sees=np.array(D['sees']); g,b=load(stem+'.glb'); p=next(p for p in g['meshes'][0]['primitives'] if g['materials'][p['material']]['name']=='Skin'); at=p['attributes']; P=A(g,b,at['POSITION']); F=A(g,b,p['indices']).astype(int).reshape(-1,3); J=A(g,b,at['JOINTS_0']).astype(int); W=A(g,b,at['WEIGHTS_0']); W/=W.sum(1)[:,None]; names=D['bones']; joint=lambda n:names.index(n)
h,c=load(page); E=[]
for m in h['meshes']:
    for q in m['primitives']:
        if m['name'].startswith('eyes'): E.append((A(h,c,q['attributes']['POSITION']),A(h,c,q['indices']).astype(int).reshape(-1,3)))
mid=lambda x:(x.min(0)+x.max(0))/2
if (mid(E[0][0])[0]<0)!=(sees[0][0]<0): E=E[::-1]
l,r=mid(E[0][0]),mid(E[1][0]); size=np.linalg.norm(sees[0]-sees[1])/np.linalg.norm(l-r); size=D.get('ball',size); print('eyes larger by',round(size,4))
def ray(o,D_,V,F):
    t=V[F]; e1,e2=t[:,1]-t[:,0],t[:,2]-t[:,0]; best=np.zeros(len(D_)); h=np.cross(D_[:,None],e2[None]); det=(e1*h).sum(-1); q=1/np.where(abs(det)<1e-15,np.inf,det); s=o-t[:,0]; a=q*(s*h).sum(-1); w=np.cross(s,e1); v=q*(D_@w.T); z=q*(e2*w).sum(-1); ok=(a>=-1e-4)&(v>=-1e-4)&(a+v<=1.0002)&(z>0); return np.where(ok,z,0).max(1)
ys=np.radians(np.arange(-30,36,2)); xs=np.radians(np.arange(-34,35,2.5)); R=np.array([[np.sin(x)*np.cos(y),np.sin(y),-np.cos(x)*np.cos(y)] for y in ys for x in xs])
for e,s in enumerate('lr'):
    c0=np.array(D['made'][joint('eye_'+s)]); X=(E[e][0]-(l,r)[e])*size+sees[e] if 'ball' in D else (E[e][0]-(l+r)/2)*size+sees.mean(0); w=((J==joint('lid_'+s))*W).sum(1); near=F[np.linalg.norm(P[F].mean(1)-c0,axis=1)<.030]; pc=np.array(D['made'][joint('lid_'+s)])
    print(s,'page ball radius about the pivot mm',np.round(np.percentile(np.linalg.norm(X-c0,axis=1)*1e3,[0,50,100]),2))
    for back in backs:
        ball=ray(c0,R,X+[0,0,back*1e-3],E[e][1]); out=[]
        for part in (1.,.7,0.):
            a=D['face']['shut'][e]*part; co,si=np.cos(a),np.sin(a); Rm=np.array([[1,0,0],[0,co,-si],[0,si,co]]); V=P+(((P-pc)@Rm.T+pc)-P)*w[:,None]; lid=ray(c0,R,V,near); lid=np.where(lid<.0215,lid,0); k=(lid>0)&(ball>0); d=(lid-ball)[k]*1e3; out.append((part,int(k.sum()),'through',int((d<0).sum()),'deepest',round(float(d.min()),2),'open',int(((lid==0)&(ball>0)).sum())))
        print('  back',back,*out)
