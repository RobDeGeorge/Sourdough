"""python3 -B knitscarf.py <islander-mara-b.glb in> <out>: Mara's scarf gets places of its own in the coat's picture, and a knit there. No more memory: the corner was empty."""
import sys,json,struct,io,numpy as np; from PIL import Image
X0,Y0,WW,HH=644,724,368,288; MM=.96e-3     # the empty corner in dots, and how much cloth one dot is
d=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); bin_=bytearray(d[28+n:]); T={5126:'<f4',5123:'<u2',5125:'<u4',5121:'u1'}; K=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); k=K[a['type']]; return np.ndarray((a['count'],k),t,bin_,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize)).copy()
p=next(p for m in g['meshes'] for p in m['primitives'] if g['materials'][p['material']]['name']=='Suit'); D={k:A(i) for k,i in p['attributes'].items()}; F=A(p['indices']).reshape(-1,3).astype(int); P=D['POSITION'].astype(float)
def pieces(k,n):
    c=np.arange(n)
    while True:
        o=c.copy(); l=c[k].min(1)
        for i in range(3): np.minimum.at(c,k[:,i],l)
        c=c[c]
        if (c==o).all(): return c
# The scarf: the one piece of 9000 triangles.
_,same=np.unique(P.round(5),axis=0,return_inverse=True); same=same.ravel(); k=same[F]; c=pieces(k,same.max()+1); cnt=np.bincount(c[k[:,0]]); who=np.where(cnt==9000)[0]; assert len(who)==1; mine=c[k[:,0]]==who[0]; f=F[mine]; kk=k[mine]
e1,e2=P[f[:,1]]-P[f[:,0]],P[f[:,2]]-P[f[:,0]]; nn=np.cross(e1,e2); ar=np.linalg.norm(nn,axis=1)/2; nn/=2*ar[:,None]+1e-15; m=P[f].mean(1)
ring=P[np.unique(f)]; ring=ring[ring[:,1]>1.46]; zc=(ring[:,2].min()+ring[:,2].max())/2; R=np.c_[m[:,0],0*m[:,0],m[:,2]-zc]; R/=np.linalg.norm(R,axis=1)[:,None]
tail=(m[:,1]<1.427)&(m[:,2]<-.08); lab=np.where(tail,np.where(nn[:,2]<.15,0,1),np.where((nn*R).sum(1)+.6*nn[:,1]>-.1,2,3))
E={}
for i,t in enumerate(kk):
    for a,b in ((0,1),(1,2),(2,0)): E.setdefault((min(t[a],t[b]),max(t[a],t[b])),[]).append(i)
pairs=np.array([v[:2] for v in E.values() if len(v)>1]); 
for _ in range(6):
    V=np.zeros((len(f),4)); V[np.arange(len(f)),lab]=1.1; np.add.at(V,pairs[:,0],np.eye(4)[lab[pairs[:,1]]]); np.add.at(V,pairs[:,1],np.eye(4)[lab[pairs[:,0]]]); lab=V.argmax(1)
print('charts',np.bincount(lab))
along=np.where((lab<2)[:,None],[0.,-1.,0.],np.c_[-R[:,2],0*R[:,0],R[:,0]]); along-=nn*(along*nn).sum(1)[:,None]; l=np.linalg.norm(along,axis=1)[:,None]; along=np.where(l>.15,along/(l+1e-9),0); across=np.cross(nn,along)
# Every chart is laid flat so that the knit runs along the scarf and keeps its size.
cut=((lab>1)&(m[:,0]>0))[:,None]&(P[f][:,:,2]>zc); key=(same[f]*4+lab[:,None])*2+cut; uk,loc=np.unique(key,return_inverse=True); loc=loc.reshape(-1,3); nv=len(uk); pos=np.zeros((nv,3)); pos[loc]=P[f]; rough=np.zeros((nv,2)); ql=uk//2%4; cu=uk%2; ph=np.arctan2(pos[:,0],-(pos[:,2]-zc)); back=pos[:,2]>zc; ph=np.where(back&(cu==1)&(ph<0),ph+2*np.pi,np.where(back&(cu==0)&(ph>0),ph-2*np.pi,ph)); rough[:,0]=np.where(ql<2,pos[:,0],pos[:,1]); rough[:,1]=np.where(ql<2,-pos[:,1],ph*.10)
G=np.stack([np.cross(nn,P[f[:,2]]-P[f[:,1]]),np.cross(nn,P[f[:,0]]-P[f[:,2]]),np.cross(nn,P[f[:,1]]-P[f[:,0]])],1)/(2*ar[:,None,None]+1e-12)
def solve(want,ro):
    def up(x): return np.einsum('nax,na->nx',G,x[loc])
    def down(q): return np.bincount(loc.ravel(),(np.einsum('nax,nx->na',G,q)*ar[:,None]).ravel(),nv)
    e=1e-5; S=lambda x:down(up(x))+e*x; pre=np.bincount(loc.ravel(),((G**2).sum(2)*ar[:,None]).ravel(),nv)+e
    x=ro.copy(); r=down(want)+e*ro-S(x); z=r/pre; q=z.copy(); rz=r@z; r0=rz
    for it in range(6000):
        Sq=S(q); al=rz/(q@Sq); x+=al*q; r-=al*Sq; z=r/pre; rn=r@z
        if rn<1e-14*r0: break
        q=z+rn/rz*q; rz=rn
    print('solved in',it); return x
uv=np.stack([solve(v,rough[:,i]) for i,v in enumerate((across,along))],1)
gu,gv=[np.einsum('nax,na->nx',G,uv[loc][...,i]) for i in (0,1)]; print('size of the knit, 10/50/90 %% of the area-wide stretch: across %s along %s'%tuple(np.percentile(np.linalg.norm(q,axis=1),[10,50,90]).round(2) for q in (gu,gv)))
for t in (0,1): uv[ql==t]-=uv[ql==t].min(0)+.3-1e-3
def fold(x,size): x=np.mod(x/MM,2*size); return np.where(x>size,2*size-x,x)
UV=np.c_[X0+4+fold(uv[:,0]+.3,WW-8),Y0+4+fold(uv[:,1]+.3,HH-8)]/1024
# The knit: ribs of two right, two left; every stitch a V of two legs, the thread round and a little fuzzy.
rng=np.random.default_rng(7); s=4; yy,xx=np.mgrid[0:HH*s,0:WW*s]/s; sw,sh=7.0,5.2; wob=lambda a,q:np.asarray(Image.fromarray(rng.normal(size=(HH//q+2,WW//q+2)).astype('f4')).resize((WW*s,HH*s),3))*a
xx=xx+wob(.35,16); yy=yy+wob(.5,16); i=np.floor(xx/sw); u=(xx/sw-i)*2-1; side=np.abs(u); purl=(i%4)>=2; v=yy/sh+np.where(purl,.5,0)
leg=np.where(purl, .5+.5*np.cos(2*np.pi*(v-.16*np.cos(u*np.pi))), (.5+.5*np.cos(2*np.pi*(v+.62*side)))); h=np.where(purl,.50+.34*leg, .62+.38*leg*np.clip(1.25-abs(side-.52)*1.5,0,1)); h-=.34*np.exp(-(side/.13)**2)*~purl; h*=1-.45*np.exp(-((1-side)/.16)**2)*np.where(purl,.6,1)
twist=.05*np.sin(2*np.pi*(v*3+side*2.4)); img=.40+.60*np.clip(h+twist,0,1)+wob(.018,8)+wob(.035,3)*.6+rng.normal(size=h.shape)*.05
img=np.clip(img,.12,1).reshape(HH,s,WW,s).mean((1,3)); img=.93*img/np.percentile(img,99); lin=np.clip(img,0,1)**1.6; srgb=np.where(lin<.0031308,lin*12.92,1.055*lin**(1/2.4)-.055)
iv=g['bufferViews'][g['images'][0]['bufferView']]; pic=Image.open(io.BytesIO(bytes(bin_[iv['byteOffset']:iv['byteOffset']+iv['byteLength']]))).convert('RGB'); Q=np.asarray(pic).copy()
B=Q[Y0:Y0+HH,X0:X0+WW]; print('corner was', B.reshape(-1,3).std(0).round(2)); assert B.reshape(-1,3).std(0).max()<1.5,'not empty'
used=np.setdiff1d(np.arange(len(F)),np.where(mine)[0]); o=D['TEXCOORD_0'][F[used]]*1024; assert not ((o[...,0].max(1)>X0-4)&(o[...,1].max(1)>Y0-4)&(o[...,0].min(1)<1024)).any(),'somebody is there'
Q[Y0:Y0+HH,X0:X0+WW]=(srgb*255).round().astype('u1')[...,None]; buf=io.BytesIO(); Image.fromarray(Q).save(buf,'PNG',optimize=True); bright=1/lin.mean(); print('made brighter by %.2f'%bright)
# Points on a chart's edge are doubled; everything of the other pieces stays in its place.
flat=(f.ravel()*4+np.repeat(lab,3))*2+cut.ravel(); uq,inv=np.unique(flat,return_inverse=True); inv=inv.ravel(); old=uq//8; first={}; new=np.zeros(len(uq),int); extra=[]
for j,o_ in enumerate(old):
    if o_ not in first: first[o_]=j; new[j]=o_
    else: new[j]=len(P)+len(extra); extra.append(o_)
for q in D: D[q]=np.concatenate([D[q],D[q][extra]])
where=np.zeros(len(uq),int); where[inv]=loc.ravel(); D['TEXCOORD_0'][new]=UV[where]; F=F.copy(); F[mine]=new[inv].reshape(-1,3)
co=D['COLOR_0']; top=dict(f=1.,u=np.iinfo(co.dtype).max if co.dtype.kind=='u' else 1)[co.dtype.kind]; c3=co[new,:3].astype(float); red=c3[:,1]<.79*c3[:,0]; cream=np.median(c3[~red],0); lum=c3[:,1:2]/cream[1]; c3[red]=cream*.9; print('red points',red.sum()); c3*=bright; print('brightest color',(c3.max()/top).round(2)); assert c3.max()<=top; co[new,:3]=c3
# Written anew: only what changed gets a new place, and the old places go.
blobs=[bytes(bin_[v.get('byteOffset',0):v.get('byteOffset',0)+v['byteLength']]) for v in g['bufferViews']]; users={}
for i,a in enumerate(g['accessors']): users.setdefault(a['bufferView'],set()).add(i)
def put(i,arr):
    a=g['accessors'][i]; v=a['bufferView']; assert users[v]=={i} ,'shared'; blobs[v]=arr.tobytes(); g['bufferViews'][v].pop('byteStride',None); a.pop('byteOffset',None); a['count']=arr.size if a['type']=='SCALAR' else len(arr)
for q,i in p['attributes'].items(): assert D[q].dtype.itemsize*D[q].shape[1]%4==0; put(i,D[q])
it=g['accessors'][p['indices']]; typ='<u4' if it['componentType']==5125 else '<u2'; assert len(D['POSITION'])<(65536 if typ=='<u2' else 2**31); put(p['indices'],F.astype(typ).ravel()); blobs[g['images'][0]['bufferView']]=buf.getvalue()
at=0; out=bytearray()
for v,bl in zip(g['bufferViews'],blobs): v['byteOffset']=len(out); v['byteLength']=len(bl); out+=bl; out+=b'\0'*(-len(out)%4)
g['buffers'][0]['byteLength']=len(out); js=json.dumps(g,separators=(',',':')).encode(); js+=b' '*(-len(js)%4); open(sys.argv[2],'wb').write(struct.pack('<4sII',b'glTF',2,28+len(js)+len(out))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(out),b'BIN\0')+out); print('points',len(P),'->',len(D['POSITION']),'file',len(d),'->',28+len(js)+len(out))
