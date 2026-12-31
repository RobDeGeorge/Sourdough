"""Seen from the player's own eye and from outside: patches of one piece in the middle of another. python3 see.py <wardrobe.glb> <out.png> [under]   under: with the shapes that leave out what's hidden"""
from count import *; from PIL import Image,ImageDraw; import ni
COL=dict(Top=(200,30,30),Bot=(225,165,20),Fee=(60,60,200),Han=(120,80,60)); R_=300
def draw(names,T,eye,to,f=.9):
    z=np.full((R_,R_),np.inf); who=np.full((R_,R_),-1); sh=np.zeros((R_,R_)); d=to-eye; d/=np.linalg.norm(d); r=np.cross(d,(0,1,0) if abs(d[1])<.98 else (0,0,-1)); r/=np.linalg.norm(r); u=np.cross(r,d)
    for n,name in enumerate(names):
        P,_=bent(M[name],T); F=M[name]['F']; v=P-eye; q=np.c_[v@r,v@u,v@d]; x=q[:,0]/np.maximum(q[:,2],1e-6)*f*R_/2+R_/2; y=R_/2-q[:,1]/np.maximum(q[:,2],1e-6)*f*R_/2; g=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); lit=np.abs((g/(np.linalg.norm(g,axis=1)[:,None]+1e-15))@np.array((.3,.8,-.5)))
        ok=(q[F][:,:,2]>.05).all(1)&(x[F].max(1)>=0)&(x[F].min(1)<R_)&(y[F].max(1)>=0)&(y[F].min(1)<R_)
        ids=np.where(ok)[0]; tx,ty,tz=x[F],y[F],q[F][:,:,2]; x0=np.floor(tx.min(1)).astype(int); y0=np.floor(ty.min(1)).astype(int); big=np.maximum(np.ceil(tx.max(1)).astype(int)-x0,np.ceil(ty.max(1)).astype(int)-y0)+1; done=1
        while len(ids):
            done*=2; now=ids[big[ids]<=done]; ids=ids[big[ids]>done]
            for c in np.array_split(now,max(1,len(now)*done*done//400000)):
                if not len(c): continue
                k=np.arange(done); X=(x0[c][:,None,None]+k[None,None])+.5+np.zeros((len(c),done,done)); Y=(y0[c][:,None,None]+k[None,:,None])+.5+np.zeros((len(c),done,done)); a,b,e=[(tx[c,m][:,None,None],ty[c,m][:,None,None],tz[c,m][:,None,None]) for m in range(3)]
                D=(b[0]-a[0])*(e[1]-a[1])-(e[0]-a[0])*(b[1]-a[1]); D=np.where(np.abs(D)<1e-9,np.nan,D); s_=((X-a[0])*(e[1]-a[1])-(e[0]-a[0])*(Y-a[1]))/D; t=((b[0]-a[0])*(Y-a[1])-(X-a[0])*(b[1]-a[1]))/D; m=(s_>=0)&(t>=0)&(s_+t<=1)&(X>=0)&(X<R_)&(Y>=0)&(Y<R_)
                if not m.any(): continue
                w=(1/((1-s_-t)/a[2]+s_/b[2]+t/e[2]))[m]; yy,xx=Y[m].astype(int),X[m].astype(int); l=np.broadcast_to(lit[c][:,None,None],m.shape)[m]; o_=np.argsort(-w); yy,xx,w,l=yy[o_],xx[o_],w[o_],l[o_]; near=w<z[yy,xx]; yy,xx,w,l=yy[near],xx[near],w[near],l[near]; z[yy,xx]=w; who[yy,xx]=n; sh[yy,xx]=l   # the nearest is written last
    draw.z=z; return who,sh
def open_front():
    """A waistcoat stands open 20 mm in front, and there one sees the shirt: that strip of the shirt counts with the waistcoat."""
    x,w=M['Top_Shirt_Under'],M['Top_Waistcoat']; c=REST_[x['F']].mean(1); s=(np.abs(c[:,0])<.05)&(c[:,2]<-.02)&(c[:,1]>.88); n=len(w['POSITION']); j=dict(w); [j.__setitem__(k,np.r_[w[k],x[k]]) for k in ('POSITION','NORMAL','JOINTS_0','WEIGHTS_0')]; j['F']=np.r_[w['F'],x['F'][s]+n]; k=dict(x); k['F']=x['F'][~s]; M['Top_Waistcoat+'],M['Top_Shirt_Under+']=j,k
REST_=M['Top_Shirt_Under']['POSITION'].copy()
def faults(who,names,T,eye,to,f):
    """Of these patches the pixels where another piece lies less than 30 mm behind: there it has come through. In an opening nothing lies behind."""
    z0=draw.z.copy(); n0,sp=islands(who,names); sp=sp&(who!=0); n0=sp.any()   # the first is the outermost: it comes through nothing
    out=np.zeros_like(sp)
    for n in np.unique(who[sp]) if n0 else []:
        draw([a for i,a in enumerate(names) if i!=n],T,eye,to,f); m=sp&(who==n); out|=m&(draw.z-z0<.03)
    return int(out.sum()),out
def islands(who,names):
    """Pixels of patches of a piece that touch only another piece (no sky, no main part of its own)."""
    bad=0; spots=np.zeros(who.shape,bool)
    for n,a in enumerate(names):
        if a.startswith('Hand'): continue
        lab,k=ni.label(who==n,np.ones((3,3)))
        if not k: continue
        size=np.bincount(lab.ravel())[1:]
        for i in range(1,k+1):
            if size[i-1]==size.max() or size[i-1]>.25*size.max(): continue
            m=lab==i
            if m[0].any() or m[-1].any() or m[:,0].any() or m[:,-1].any(): continue   # cut off by the frame, not a patch
            e=ni.binary_dilation(m,np.ones((3,3)))&~m; v=who[e]
            if len(v) and (v>=0).mean()>.97: bad+=int(size[i-1]); spots|=m
    return bad,spots
if __name__=='__main__':
    und='under' in sys.argv; TILES=[]; total=[0,0]
    only=['Top_Gansey','Top_Shirt'] if 'few' in sys.argv else TOPS
    for l in LEGS:
        for t in only:
            for ft in FEET:
                bt=l[0]; oil=bt=='Bottom_Oilskin'; names=[t]+(['Top_Shirt_Under'] if t=='Top_Waistcoat' else [])+([bt+('_Under' if und else '')])+(['Bottom_Work_Cuffs'] if not oil and ft=='Feet_Laced' else [])+[ft+('_Under' if und and (oil or ft=='Feet_Laced') else '')]; row=[]
                for n,p in POSES.items():
                    T=pose(**p); head=(T[J.index('chest')]@np.array([0,1.60,-.13,1]))[:3]
                    for e,(eye,to,f) in enumerate(((head,np.array([0,.55,-.42]),.62),(np.array([.9,1.25,-1.5]),np.array([0,.72,-.1]),1.6))):
                        who,sh=draw(names,T,eye,to,f); b,sp=islands(who,names); row.append(b); total[e]+=b
                        if t==only[0] and ft=='Feet_SeaBoot' and oil and n in('stride','run','squat','crouch','sit','climb'):
                            im=np.zeros((R_,R_,3))+110
                            for i,a in enumerate(names): im[who==i]=np.array(COL[a[:3]])
                            im*=(.45+.6*sh)[...,None]; im[sp]=(0,255,0); TILES.append(im.clip(0,255).astype('u1'))
                print(l[0][7:],t[4:],ft[5:],'eye',row[::2],'outside',row[1::2],flush=True)
    print('ALL pixels in patches: from the eye',total[0],'from outside',total[1]); W=np.concatenate([np.concatenate(TILES[0::2],1),np.concatenate(TILES[1::2],1)],0); Image.fromarray(W).save(sys.argv[2])
