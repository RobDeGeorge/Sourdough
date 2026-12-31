"""python3 beardarea.py <who folder> <who>: where a full beard grows, measured on the head itself, written into the third number of masks/<who>-f-c.png (and -d.png, copied). Mouth free, thin and uneven on the cheeks."""
import sys,numpy as np; from PIL import Image,ImageFilter
d,who=sys.argv[1:3]; z=np.load(f'{d}/skin/where.npz'); X=z['X']; on=z['on']>0; x,y,q=np.abs(X[...,0]),X[...,1],X[...,2]; s=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1)); rng=np.random.default_rng(5)
def cloud(size): n=np.asarray(Image.fromarray((rng.random((1024//size,2048//size))*255).astype('u1')).resize((2048,1024),Image.BICUBIC)).astype(float)/255; return n-.5
e=cloud(48)*.010+cloud(16)*.006                      # an edge that wanders
top=np.interp(x,[0,.030,.045,.060,.072],[1.552,1.552,1.551,1.562,1.592])+e; low=np.interp(x,[0,.03,.06],[1.476,1.480,1.500])+e
b=s(top+.004,top-.010,y)*s(low-.006,low+.008,y)*s(.012,-.002,q)
b*=1-.55*s(1.530,1.556,y)*s(.030,.044,x)              # cheeks thinner
c=1.5315-.0014*s(.012,.024,x); mouth=((x/.0285)**2+((y-c)/.0078)**2); b*=np.where(q<-.06,s(.85,1.35,mouth),1)
b*=1-.75*s(.030,.020,x)*s(1.546,1.550,y)*(q<-.06)      # nostrils
b=np.where((q<-.06)&(x<.022)&(y<1.524)&(y>1.50)&on,np.maximum(b,.9),b); b*=1-.35*np.exp(-((x-.019)/.007)**2-((y-1.519)/.005)**2)*(q<-.06)   # beside the tuft under the lip
b=np.where(on,b,0)*(1+.5*cloud(24)); im=Image.open(f'{d}/masks/{who}-c.png'); ch=list(im.split()); size=ch[2].size
ch[2]=Image.fromarray((b.clip(0,1)*255).astype('u1')).filter(ImageFilter.MaxFilter(5)).resize(size,Image.BICUBIC); Image.merge(im.mode,ch).save(f'{d}/masks/{who}-f-c.png'); Image.open(f'{d}/masks/{who}-d.png').save(f'{d}/masks/{who}-f-d.png')
v,u=np.where(on&(X[...,1]>1.46)&(X[...,1]<1.62)&(q<.03)); bx=(int(u.min()),int(v.min()),int(u.max()),int(v.max())); sk=Image.open(f'{d}/skin/skin.png').convert('RGB'); a=np.asarray(sk).astype(float); w=(np.asarray(ch[2].resize((2048,1024))).astype(float)/255)[...,None]*.8; Image.fromarray((a*(1-w)+225*w).astype('u1')).crop(bx).save(sys.argv[3])
