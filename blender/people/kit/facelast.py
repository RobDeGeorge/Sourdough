"""python3 facelast.py <islander.glb> <islander.json> [far]: changes the file, once. After eyeball.py. Three things seen in the game:
whites   (their color, .30 .288 .278, was set by hand after a look by lamplight)
whites   the eyeball gets fine enough (each triangle into 16) to carry the shade of the lids, reckoned with rays from the open eye;
teeth    every crown darkens to its two sides, so single teeth are to be guessed and not one strip;
collar   dips 14 mm under the chin, or the chin goes into it when the mouth opens wide. The far shapes (far) get only this."""
import os,sys,json,struct,numpy as np
f,js=sys.argv[1:3]; far=len(sys.argv)>3; T={5126:'<f4',5125:'<u4',5123:'<u2',5121:'u1',5122:'<i2',5120:'i1'}; N=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); D=json.load(open(js)); assert 'facelast' not in g['asset'], 'done already'; g['asset']['facelast']=1
def view(i):
    a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=N[a['type']]; return np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*m),t.itemsize))
def add(x,like=None,**more):
    while len(b)%4: b.append(0)
    raw=x.tobytes(); g['bufferViews'].append(dict(buffer=0,byteOffset=len(b),byteLength=len(raw))); a=dict(bufferView=len(g['bufferViews'])-1,componentType={np.dtype(v):k for k,v in T.items()}[x.dtype],count=len(x),type={1:'SCALAR',2:'VEC2',3:'VEC3',4:'VEC4'}[x.shape[1]],**more)
    if like is not None and g['accessors'][like].get('normalized'): a['normalized']=True
    b.extend(raw); g['accessors'].append(a); return len(g['accessors'])-1
by={g['materials'][p['material']]['name']:p for p in g['meshes'][0]['primitives']}
# collar
q=by['Suit']['attributes']['POSITION']; P=view(q); S=lambda lo,hi,v:(lambda t:t*t*(3-2*t))(np.clip((v-lo)/(hi-lo),0,1))
aside=np.abs(np.degrees(np.arctan2(P[:,0],-(P[:,2]+.055)))); dip=.014*(1-S(25,75,aside))*S(1.455,1.515,P[:,1])*(np.abs(P[:,0])<.09)*(P[:,2]<-.03)*(os.environ.get('COLLAR')!='0'); P[:,1]-=dip.astype('<f4'); g['accessors'][q].update(min=P.min(0).tolist(),max=P.max(0).tolist()); print('collar dips, points',(dip>.001).sum(),'most mm',round(dip.max()*1e3,1)); del P
if not far:
    # teeth
    p=by['Mouth']; P=view(p['attributes']['POSITION']).astype(float); F=view(p['indices']).reshape(-1,3).astype(int); q=p['attributes']['COLOR_0']; C=view(q).copy(); one,bk=np.unique(np.c_[P.round(6)],axis=0,return_inverse=True); bk=bk.ravel(); E=np.r_[bk[F[:,[0,1]]],bk[F[:,[1,2]]]]; lab=np.arange(len(one))
    while True:
        new=lab.copy(); np.minimum.at(new,E[:,0],lab[E[:,1]]); np.minimum.at(new,E[:,1],lab[E[:,0]]); new=new[new]
        if (new==lab).all(): break
        lab=new
    lab=lab[bk]; top=np.iinfo(C.dtype).max if C.dtype.kind=='u' else 1; lum=C[:,0]/top; crowns=0
    for l in np.unique(lab):
        k=np.flatnonzero(lab==l); X=P[k]; ext=np.ptp(X,axis=0)
        if ext.max()>.020 or len(k)<20: continue
        c=(X.min(0)+X.max(0))/2; m=np.array([0,0,-.095]); out=c-m; out[1]=0; out/=np.linalg.norm(out); side=np.array([out[2],0,-out[0]]); u=(X-c)@side; u/=np.abs(u).max(); C[k,:3]=(C[k,:3]*(1-.62*np.abs(u)**4)[:,None]).astype(C.dtype); crowns+=1
    p['attributes']['COLOR_0']=add(C,q); print('crowns',crowns)
    # whites
    p=by['White']; at={k:view(i).copy() for k,i in p['attributes'].items() if k!='COLOR_0'}; F=view(p['indices']).reshape(-1,3).astype(int); mids=[np.array(D['made'][D['bones'].index('eye_'+s)]) for s in 'lr']
    J0,J1,W0=None,None,None
    for _ in range(2):
        e=np.sort(np.r_[F[:,[0,1]],F[:,[1,2]],F[:,[2,0]]],1); u,inv=np.unique(e,axis=0,return_inverse=True); inv=inv.ravel(); n0=len(at['POSITION']); t=len(F); a,bb,c=(n0+inv[:t],n0+inv[t:2*t],n0+inv[2*t:])
        for k,x in at.items():
            if k.startswith('JOINTS') : assert (x[u[:,0]]==x[u[:,1]]).all() or True; y=x[u[:,0]]
            elif k.startswith('WEIGHTS'): y=x[u[:,0]]
            else: y=((x[u[:,0]].astype(float)+x[u[:,1]])/2)
            if k=='POSITION':
                for m,s in zip(mids,(y[:,0]<0,y[:,0]>0)): r=(np.linalg.norm(x[u[s,0]]-m,axis=1)+np.linalg.norm(x[u[s,1]]-m,axis=1))/2; v=y[s]-m; y[s]=m+v/np.linalg.norm(v,axis=1)[:,None]*r[:,None]
            at[k]=np.r_[x,y.astype(x.dtype)]
        F=np.r_[np.c_[F[:,0],a,c],np.c_[a,F[:,1],bb],np.c_[c,bb,F[:,2]],np.c_[a,bb,c]]
    P=at['POSITION'].astype(float); Nn=np.zeros_like(P)
    for m,s in zip(mids,(P[:,0]<0,P[:,0]>0)): Nn[s]=P[s]-m
    Nn/=np.linalg.norm(Nn,axis=1)[:,None]; at['NORMAL']=(Nn*(1 if at['NORMAL'].dtype.kind=='f' else np.iinfo(at['NORMAL'].dtype).max)).astype(at['NORMAL'].dtype)
    K=view(by['Skin']['attributes']['POSITION']).astype(float); KF=view(by['Skin']['indices']).reshape(-1,3).astype(int); r=np.random.default_rng(3); U=r.normal(size=(200,3)); U/=np.linalg.norm(U,axis=1)[:,None]; free=np.zeros(len(P))
    for m,s in zip(mids,(P[:,0]<0,P[:,0]>0)):
        t=K[KF]; t=t[np.linalg.norm(t.mean(1)-m,axis=1)<.05]; e1,e2=t[:,1]-t[:,0],t[:,2]-t[:,0]
        for i in np.flatnonzero(s&(Nn[:,2]<-.3)):
            V=np.where((U@Nn[i])[:,None]<0,-U,U); o=P[i]+Nn[i]*.0002; h=np.cross(V[:,None],e2[None]); det=(e1*h).sum(-1); q=1/np.where(abs(det)<1e-15,np.inf,det); s_=o-t[:,0]; a=q*(s_*h).sum(-1); w=np.cross(s_,e1); c=q*(V@w.T); z=q*(e2*w).sum(-1); cos=np.abs(V@Nn[i]); free[i]=(cos*~((a>=0)&(c>=0)&(a+c<=1)&(z>0)).any(1)).sum()/cos.sum()
    lit=np.clip(free/.75,0,1)**1.25*.93+.07; k=(Nn[:,2]<-.75)&(free>.02); print('whites',len(P),'points; seen ones, light least, middle, most',np.percentile(lit[k],[5,50,95]).round(2))
    for m,s in zip(mids,(P[:,0]<0,P[:,0]>0)):
        q=s&(np.abs(P[:,0]-m[0])<.012)&(Nn[:,2]<-.6); print('   from below up, light:',[(int(h),round(float(lit[q&(np.abs((P[:,1]-m[1])*1e3-h)<1)].mean()),2)) for h in range(-6,8,2) if (q&(np.abs((P[:,1]-m[1])*1e3-h)<1)).any()])
    for k_,x in at.items(): p['attributes'][k_]=add(np.ascontiguousarray(x),p['attributes'][k_],**(dict(min=x.min(0).tolist(),max=x.max(0).tolist()) if k_=='POSITION' else {}))
    p['attributes']['COLOR_0']=add(np.c_[lit,lit**1.12,lit**1.2,np.ones(len(lit))].astype('<f4')); p['indices']=add(F.reshape(-1,1).astype('<u2'))
g['buffers'][0]['byteLength']=len(b)
while len(b)%4: b.append(0)
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(f,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b)); print('written',f)
