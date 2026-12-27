import sys, numpy as np
sys.path.insert(0,'/home/kora/mindtide-work/claude-7-shift/docs/island')
from varied import *; from PIL import Image, ImageDraw
D='target/island2/'
def paint(q):
    rng=np.random.default_rng(1); z=q['z']; P=q['P']; st=q['xs'][1]-q['xs'][0]
    gy,gx=np.gradient(z,st); sl=np.hypot(gx,gy); n=np.stack([-gx,-gy,np.ones_like(z)],-1); n/=np.linalg.norm(n,axis=-1,keepdims=True)
    sun=np.array([-.62,.40,.55]); sun/=np.linalg.norm(sun); q['lit']=np.clip(n@sun,0,1)
    m=q['mat']; col=lambda *c:np.array(c); f=lambda a:a[...,None]; l=q['land']
    a,b=l.noise(9,3,91),l.noise(2.5,2,92); grass=f(.5+a*.5)*col(.10,.06,.03)+col(.34,.43,.19)
    c=grass
    def lay(k,colr): 
        nonlocal c; c=c*(1-f(k))+colr*f(k)
    lay(P['wood']*.85,col(.27,.27,.15)); lay(P['glade']*.6,col(.40,.52,.20))
    hz=np.clip(.5+a*.9+b*.5,0,1); lay(P['heath']*.92,f(hz)*col(.47,.27,.40)+f(1-hz)*col(.36,.36,.20))
    lay(P['cape']*.6,col(.46,.47,.27)); lay(P['marsh']*.9,f(hz)*col(.55,.50,.27)+f(1-hz)*col(.33,.42,.22)); lay(P['dunes']*.9,f(np.clip(hz*1.3-.2,0,1))*col(.86,.78,.60)+f(1-np.clip(hz*1.3-.2,0,1))*col(.58,.61,.36))
    sand=m[...,0]*(P['marsh']<.4); lay(sand*(1-P['cape']),col(.87,.77,.60))
    rk=np.maximum(np.clip((sl-.75)/.35,0,1),((P['cape']+0>.0)*0)); lay(rk,f(.5+.5*np.clip(a+b,-1,1))*col(.17,.16,.14)+col(.40,.37,.34))
    s=q['s']; shelf=np.maximum(q['shelf'],q['fin']); lay(shelf*.9,f(.5+b*.5)*col(.12,.13,.06)+col(.30,.29,.22))
    wt=q['wet']; lay(wt,f(sl>.55)*col(1.5,1.55,1.6)+f(sl<=.55)*col(.30,.45,.48))
    q['c']=np.clip(c*(1+rng.normal(0,.05,z.shape)[...,None]*(1-f(wt))),0,1); q['sl']=sl
SEA=lambda z:np.array([.09,.26,.34])+np.clip(np.exp(z/3.0),0,1)[...,None]*np.array([.18,.34,.29])
KIND=dict(pine=(9,13),birch=(7,10),gorse=(1.1,2.0),heather=(.4,.8),reed=(1.7,2.6),marram=(.6,1.1),grass=(.4,.75),fern=(.6,1.0),rock=(.5,1.6))
def plants(q,near=None,seed=5):
    """What grows where: list of (x, y, z, kind, height, number)."""
    rng=np.random.default_rng(seed); out=[]; P=q['P']; st=q['xs'][1]-q['xs'][0]; ny,nx=q['z'].shape
    def sow(kind,dens,within=None):
        cnt=int(dens.size*st*st*dens.max()) if dens.max()>0 else 0
        i=rng.integers(0,nx,cnt); j=rng.integers(0,ny,cnt); ok=rng.random(cnt)<dens[j,i]/max(dens.max(),1e-9); ok&=(q['shelf'][j,i]<.05)&(q['fin'][j,i]<.5)&(q['z'][j,i]>.35)&(q['wet'][j,i]<.1)&(q['sl'][j,i]<.95)
        if within is not None: ok&=np.hypot(q['xs'][i]-within[0],q['ys'][j]-within[1])<within[2]
        for a,b in zip(i[ok],j[ok]):
            lo,hi=KIND[kind]; out.append((q['xs'][a]+rng.random()*st,q['ys'][b]+rng.random()*st,q['z'][b,a],kind,rng.uniform(lo,hi),int(rng.integers(0,6))))
    dry=(q['w']<.5)*(q['d']>14); mead=np.clip(1-sum(P.values()),0,1)*dry
    sow('pine',P['wood']*.030+P['glade']*.0015+mead*.0006+(q['w']>.6)*(q['d']>25)*.004); sow('birch',P['glade']*.014+P['marsh']*.0005); sow('gorse',(P['heath']*.010*(q['d']>24)+P['cape']*.003)*(q['land'].noise(14,2,95)>.0))
    if near is not None:
        N=(*near,75); sow('heather',P['heath']*1.1,N); sow('reed',P['marsh']*1.5*(q['land'].noise(9,2,96)>-.15),(*near,95)); sow('marram',P['dunes']*.8*(q['land'].noise(7,2,97)>-.1),N); sow('grass',(mead+P['glade']*.8+P['cape']*.6)*1.6,N); sow('fern',P['wood']*.35+P['glade']*.25,N); sow('rock',P['cape']*.03+P['glade']*.02+P['heath']*.004,N)
    return out
def sprite(kind,k):
    rng=np.random.default_rng(hash((len(kind),k,ord(kind[0])))%9999); S=256; im=Image.new('RGBA',(S,S),(0,0,0,0)); d=ImageDraw.Draw(im); t=lambda c,v:tuple(int(np.clip(x*v,0,255)) for x in c)+(255,)
    if kind in('pine','birch'):
        tr=(112,74,56) if kind=='pine' else (214,208,196); x=S/2; lean=rng.uniform(-18,18); d.polygon([(x-6,S),(x+6,S),(x+lean+2,40),(x+lean-2,40)],fill=t(tr,1))
        n=int(rng.integers(9,13)); lo=.62 if kind=='pine' else .80
        blobs=[]
        for i in range(n):
            u=i/(n-1); y=S*(lo-u*(lo-.10)); wd=S*(.34*(1-u)**.6*rng.uniform(.6,1.05)+.09); side=rng.uniform(-.55,.55); blobs.append((x+lean*u+side*wd,y,wd))
            if kind=='pine': d.line([(x+lean*u,y+14),(x+lean*u+side*wd*1.4,y)],fill=t(tr,.8),width=3)
        for (bx,by,wd) in blobs:
            for _ in range(330 if kind=='pine' else 260):
                a=rng.uniform(0,6.28); r=rng.random()**.6; px=bx+np.cos(a)*r*wd*.62; py=by+np.sin(a)*r*wd*(.20 if kind=='pine' else .42); up=(by-py)/(wd*.3)*.5+(bx-px)/wd*.35
                c=(62,84,48) if kind=='pine' else (128,150,62); e=rng.uniform(2,5); d.ellipse([px-e,py-e*.6,px+e,py+e*.6],fill=t(c,.80+up*.55+rng.uniform(-.13,.13)))
    elif kind in('gorse','heather','fern'):
        c=dict(gorse=(78,94,42),heather=(134,80,112),fern=(96,122,48))[kind]
        for _ in range(900):
            a=rng.uniform(0,3.14); r=rng.random()**.5; px=S/2+np.cos(a)*r*S*.46; py=S-np.sin(a)*r*S*.9*(.8+.2*np.sin(px*.09+k)); f=rng.random(); cc=(222,180,40) if kind=='gorse' and f<.22 else ((88,92,52) if kind=='heather' and f<.4 else c); e=rng.uniform(3,7); d.ellipse([px-e,py-e,px+e,py+e],fill=t(cc,.5+.7*(S-py)/S+rng.uniform(-.1,.1)))
    elif kind=='rock':
        p=[(S*.05,S),(S*.12,S*.55),(S*.3,S*.25+k*6),(S*.6,S*.2),(S*.85,S*.5),(S*.96,S)]; d.polygon(p,fill=(128,122,114,255)); d.polygon([p[3],p[4],p[5],(S*.55,S)],fill=(92,88,86,255))
    else:
        c=dict(reed=(172,150,92),marram=(150,158,94),grass=(116,136,62))[kind]
        for _ in range(dict(reed=34,marram=60,grass=46)[kind]):
            b=S/2+rng.normal(0,S*.13); h=S*rng.uniform(.55,.98); tip=b+rng.normal(0,S*(.05 if kind=='reed' else .20)); v=rng.uniform(.65,1.12); d.line([(b,S),((b+tip)/2+(b-tip)*.12,S-h*.55),(tip,S-h)],fill=t(c,v),width=4 if kind=='reed' else 3)
            if kind=='reed' and rng.random()<.22: d.ellipse([tip-3,S-h-2,tip+3,S-h+18],fill=t((112,80,62),v))
    return np.asarray(im).astype('f4')/255
CACHE={}
HAZE=np.array([.83,.78,.74])
def view(q,eye,to,fov,W=960,Hh=540,near=None,foot=True):
    Z=q['z']; x0,y0=q['xs'][0],q['ys'][0]; st=q['xs'][1]-x0; ny,nx=Z.shape
    def cell(x,y):
        i=np.clip((x-x0)/st,0,nx-1.001); j=np.clip((y-y0)/st,0,ny-1.001); a=i.astype(int); b=j.astype(int); return a,b,i-a,j-b
    def h(x,y):
        a,b,s,t=cell(x,y); v=(Z[b,a]*(1-s)+Z[b,a+1]*s)*(1-t)+(Z[b+1,a]*(1-s)+Z[b+1,a+1]*s)*t
        return np.where((x>x0)&(y>y0)&(x<q['xs'][-1])&(y<q['ys'][-1]),v,-12)
    eye=np.array(eye,float); 
    if foot: eye[2]=max(float(h(eye[0:1],eye[1:2])[0]),0)+eye[2]
    f=np.array(to,float)-eye; f/=np.linalg.norm(f); r=np.cross(f,[0,0,1]); r/=np.linalg.norm(r); u=np.cross(r,f); k=np.tan(np.radians(fov/2))
    px=(np.arange(W)+.5-W/2)/(W/2)*k; py=-(np.arange(Hh)+.5-Hh/2)/(W/2)*k; d=f+px[None,:,None]*r+py[:,None,None]*u; L=np.linalg.norm(d,axis=-1,keepdims=True); d/=L
    ax,ay=q['W'](ARCH)
    def solid(x,y,zz):
        g=h(x,y); hole=(((x-ax)/6.2)**2+(zz/6.0)**2<1)&(np.abs(y-ay)<9)
        return (zz<np.maximum(g,0))&~(hole&(zz>0))
    D3=d.reshape(-1,3).astype('f4'); hit=np.full(len(D3),np.inf); go=np.arange(len(D3)); t=.6; prev=t; zmax=max(float(Z.max()),0)+.5
    while t<1500 and len(go):
        dd=D3[go]; p=eye+dd*t; new=(p[:,2]<zmax); new[new]=solid(p[new,0],p[new,1],p[new,2])
        if new.any():
            dn=dd[new]; lo=np.full(len(dn),prev); hi=np.full(len(dn),t)
            for _ in range(8):
                m=(lo+hi)/2; pp=eye+dn*m[:,None]; un=solid(pp[:,0],pp[:,1],pp[:,2]); hi=np.where(un,m,hi); lo=np.where(un,lo,m)
            hit[go[new]]=hi
        # Done: those that struck something, and those above all land and rising.
        go=go[~new&~((p[:,2]>zmax)&(dd[:,2]>=0))]; prev=t; t+=max(.12,t*.007)
    hit=hit.reshape(Hh,W)
    far=np.where(np.isfinite(hit),hit,0); p=eye+d*far[...,None]; zz=h(p[...,0],p[...,1]); a,b,s,t_=cell(p[...,0],p[...,1]); s=s[...,None]; t_=t_[...,None]
    C=q['c']*(.40+.80*q['lit'][...,None]); lc=(C[b,a]*(1-s)+C[b,a+1]*s)*(1-t_)+(C[b+1,a]*(1-s)+C[b+1,a+1]*s)*t_
    inner=(np.abs(p[...,0]-ax)<7)&(np.abs(p[...,1]-ay)<6)&(p[...,2]<zz-.6); lc=np.where(inner[...,None],np.array([.27,.25,.24]),lc)
    e=np.clip(d[...,2],0,1)[...,None]; sky=HAZE*(1-e**.5)+np.array([.38,.52,.72])*e**.5
    w=np.clip(1-np.abs(d[...,2]),0,1)[...,None]**5; sea=SEA(zz)*(1-.62*w)+np.array([.70,.74,.78])*.62*w; sea=sea*(1+.06*np.sin(p[...,0:1]*2.1+p[...,1:2]*3.3+np.sin(p[...,1:2]*.9)*2)*np.exp(-far[...,None]/60))
    isea=(zz<=0)|((p[...,2]<.02)&(zz>.5)); c=np.where(isea[...,None],sea,lc); hz=1-np.exp(-far[...,None]/1100); c=c*(1-hz)+HAZE*hz; c=np.where(np.isfinite(hit)[...,None],c,sky)
    depth=np.where(np.isfinite(hit),hit/L[...,0],1e9)
    objs=[]
    for (X,Y,zg,kind,ht,n) in plants(q,near):
        v=np.array([X,Y,zg])-eye; dep=v@f
        if dep<.9: continue
        sx=W/2+(v@r)/dep/k*W/2; sy=Hh/2-(v@u)/dep/k*W/2; size=ht/dep/k*W/2
        if size<1.2 or sx<-size or sx>W+size or sy<0 or sy-size>Hh: continue
        objs.append((dep,sx,sy,size,kind,n))
    for dep,sx,sy,size,kind,n in sorted(objs,reverse=True):
        S=int(min(size,900))+1; wide={'pine':.95,'birch':.8,'gorse':1.5,'heather':1.7,'fern':1.6,'rock':1.6}.get(kind,.75); Wd=max(1,int(S*wide)); key=(kind,n)
        if key not in CACHE: CACHE[key]=Image.fromarray((sprite(kind,n)*255).astype('u1'))
        sp=np.asarray(CACHE[key].resize((Wd,S),Image.BILINEAR)).astype('f4')/255
        X0=int(sx-Wd/2); Y0=int(sy-S)+max(1,int(S*.02)); xa,xb=max(0,X0),min(W,X0+Wd); ya,yb=max(0,Y0),min(Hh,Y0+S)
        if xa>=xb or ya>=yb: continue
        sp=sp[ya-Y0:yb-Y0,xa-X0:xb-X0]; al=sp[...,3:]*(dep<depth[ya:yb,xa:xb]+max(.35,dep*.012))[...,None]; H_=1-np.exp(-dep/1100); c[ya:yb,xa:xb]=c[ya:yb,xa:xb]*(1-al)+(sp[...,:3]*(1-H_)+HAZE*H_)*al
    im=Image.fromarray((np.clip(c,0,1)**.92*255).astype('u1')); dr=ImageDraw.Draw(im)
    def pr(P):
        v=np.array(P,float)-eye; return (W/2+(v@r)/(v@f)/k*W/2,Hh/2-(v@u)/(v@f)/k*W/2) if v@f>1 else None
    # The lighthouse, where nothing stands before it.
    T=(17.07,-15.88); dl=(np.array([*T,20])-eye)@f
    if dl>5:
        def lat(o,rad): m=pr((*T,o)); w_=rad/((np.array([*T,o])-eye)@f)/k*W/2; return [(m[0]-w_,m[1]),(m[0]+w_,m[1])]
        lay=Image.new('RGBA',im.size,(0,0,0,0)); dr=ImageDraw.Draw(lay); A,B=lat(6,3.4),lat(28,2.2); dr.polygon([A[0],A[1],B[1],B[0]],fill=(232,227,218,255)); dr.polygon([A[1],B[1],((B[0][0]+B[1][0])/2,B[0][1]),((A[0][0]+A[1][0])/2,A[0][1])],fill=(196,192,190,255)); C_,E=lat(28.3,2.),lat(32,2.); dr.rectangle([E[0],C_[1]],fill=(66,70,76,255)); dr.polygon([(E[0][0]-1,E[0][1]),(E[1][0]+1,E[1][1]),pr((*T,34.5))],fill=(40,110,92,255))
        L_=np.asarray(lay).copy(); L_[...,3]=np.where(depth>dl-6,L_[...,3],0); im.paste(Image.fromarray(L_[...,:3]),(0,0),Image.fromarray(L_[...,3]))
    return im
def top(q,ppm):
    z=q['z']; col=np.where((z>0)[...,None],q['c']*(.45+.72*q['lit'][...,None]),SEA(z)); im=Image.fromarray((np.clip(col,0,1)*255).astype('u1')).transpose(Image.FLIP_TOP_BOTTOM)
    st=q['xs'][1]-q['xs'][0]; w,h_=int(z.shape[1]*st*ppm),int(z.shape[0]*st*ppm); im=im.resize((w,h_),Image.LANCZOS); dr=ImageDraw.Draw(im,'RGBA'); M=lambda x,y:((x-q['xs'][0])*ppm,h_-(y-q['ys'][0])*ppm)
    rng=np.random.default_rng(3); C=dict(pine=(38,54,32),birch=(120,142,58),gorse=(96,100,44))
    for (X,Y,zg,kind,ht,n) in sorted(plants(q),key=lambda t:-t[1]):
        x,y=M(X,Y); r=max(.8,dict(pine=2.4,birch=2.0,gorse=.9)[kind]*ppm*rng.uniform(.8,1.2)); c=C[kind]; dr.ellipse([x-r+r*.5,y-r+r*.5,x+r+r*.5,y+r+r*.5],fill=(10,16,10,90)); dr.ellipse([x-r,y-r,x+r,y+r],fill=c+(255,)); dr.ellipse([x-r*.7,y-r*.8,x+r*.2,y+r*.1],fill=tuple(int(v*1.35) for v in c)+(255,))
    return im,M
if __name__=='__main__':
    what=sys.argv[1:] or ['top','foot']
    if 'top' in what:
        for k in SIZES:
            q=make(k,.5 if k=='B' else 1.0); paint(q); im,M=top(q,2.4 if k=='B' else .8); im.save(D+f'top-{k}.png')
            if k=='B': small,_=top(q,.8); small.save(D+'top-B-small.png')
            print(k,im.size,flush=True)
    q=make('B',.5); paint(q); hh=np.where(q['w']<.4,q['z'],0)*(np.hypot(q['X']-HILL[0],q['Y']-HILL[1])<60); j_,i_=np.unravel_index(hh.argmax(),hh.shape); hx,hy=q['xs'][i_],q['ys'][j_]; hz=lambda x,y:float(q['z'][int((y-q['ys'][0])*2),int((x-q['xs'][0])*2)])
    V=dict(pool=((33,-133,1.7),(3,-148,8),66),lagoon=((104,-142,3.0),(190,-128,0),70),hill=((hx,hy,2.4),(30,-60,2),80),arch=((-172,-8,3.4),(-194,30,1.6),72),bay=((-28,-216,2.6),(45,-236,1.0),70),heath=((-120,-60,1.8),(-190,10,6),70))
    for n,(e,t,fv) in V.items():
        if 'foot' in what or n in what: view(q,e,t,fv,near=e[:2]).save(D+n+'.png'); print(n,flush=True)
    if 'foot' in what or 'ship' in what: view(q,(-300,190,95),(10,-120,0),58,foot=False).save(D+'ship.png')
