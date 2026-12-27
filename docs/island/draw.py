import numpy as np
from PIL import Image, ImageDraw, ImageFont
import glob
D='target/island/'; font=lambda s: ImageFont.truetype(sorted(glob.glob('/usr/share/fonts/**/*Sans-Regular.ttf',recursive=True)+glob.glob('/usr/share/fonts/**/*.ttf',recursive=True))[0],s)
sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
def load(s):
    f=np.load(D+s+'.npz'); q={k:f[k] for k in f.files}; z=q['z']; H=q['meta'][1]; cr=q['meta'][2]; cx,cy=q['meta'][3:]
    X,Y=np.meshgrid(q['xs'],q['ys']); r=np.hypot(X-cx,Y-cy)
    gy,gx=np.gradient(z,1.0); sl=np.hypot(gx,gy); n=np.stack([-gx,-gy,np.ones_like(z)],-1); n/=np.linalg.norm(n,axis=-1,keepdims=True)
    sun=np.array([-.62,.35,.62]); sun/=np.linalg.norm(sun); lit=np.clip(n@sun,0,1)
    m=q['mat']; sand,grass,rock=[m[...,i:i+1] for i in range(3)]
    rng=np.random.default_rng(1); spk=rng.normal(0,.045,z.shape)[...,None]
    c=sand*np.array([.83,.69,.52])+grass*np.array([.36,.45,.21])+rock*np.array([.52,.49,.46])
    bare=(sm(.46,.72,z/H+spk[...,0]*1.5)*(r<q['meta'][0]))[...,None]
    c=c*(1-bare)+bare*(np.array([.25,.215,.205])*(1-.0)+.10*sm(.8,1.0,z/H)[...,None]*np.array([1.,.35,.15]))
    pit=((r<cr*.55)*1.0)[...,None]; c=c*(1-pit)+pit*np.array([.16,.13,.13])
    wood=(sm(6,14,z)*sm(.52,.36,z/H)*sm(.85,.55,sl))*(rng.random(z.shape)<.22); c=np.where((wood>.5)[...,None],np.array([.17,.25,.13]),c)
    c=c*(1+spk)
    q.update(X=X,Y=Y,c=c,lit=lit,H=H,n=n); return q
SEA=lambda z:np.array([.10,.27,.36])+np.clip(np.exp(z/3.2),0,1)[...,None]*np.array([.16,.33,.27])
def top(q,ppm,wide,high,mid):
    x=mid[0]+(np.arange(wide)-wide/2)/ppm; y=mid[1]+(np.arange(high)-high/2)/ppm
    i=np.clip(np.round(x-q['xs'][0]).astype(int),0,len(q['xs'])-1); j=np.clip(np.round(y-q['ys'][0]).astype(int),0,len(q['ys'])-1)
    z=q['z'][np.ix_(j,i)]; col=q['c'][np.ix_(j,i)]*(.42+.75*q['lit'][np.ix_(j,i)][...,None])
    off=(x<q['xs'][0])|(x>q['xs'][-1]); z=np.where(off[None]|((y<q['ys'][0])|(y>q['ys'][-1]))[:,None],-12,z)
    out=np.where((z>0)[...,None],col,SEA(z)); return out
def view(q,eye,to,fov,W=1100,Hh=560,tower=True):
    eye=np.array(eye,float); f=np.array(to,float)-eye; f/=np.linalg.norm(f); r=np.cross(f,[0,0,1]); r/=np.linalg.norm(r); u=np.cross(r,f)
    k=np.tan(np.radians(fov/2)); px=(np.arange(W)+.5-W/2)/(W/2)*k; py=-(np.arange(Hh)+.5-Hh/2)/(W/2)*k
    d=f+px[None,:,None]*r+py[:,None,None]*u; d/=np.linalg.norm(d,axis=-1,keepdims=True)
    hit=np.full((Hh,W),np.inf); alive=np.ones((Hh,W),bool); x0,y0=q['xs'][0],q['ys'][0]; z=q['z']; ny,nx=z.shape
    def h(x,y):
        i=x-x0; j=y-y0; ok=(i>=0)&(j>=0)&(i<nx-1)&(j<ny-1); i=np.clip(i,0,nx-1.001); j=np.clip(j,0,ny-1.001); a=i.astype(int); b=j.astype(int); s=i-a; t=j-b
        return np.where(ok,(z[b,a]*(1-s)+z[b,a+1]*s)*(1-t)+(z[b+1,a]*(1-s)+z[b+1,a+1]*s)*t,-12)
    t=1.0; prev=t
    while t<1500:
        p=eye+d*t; g=np.maximum(h(p[...,0],p[...,1]),0); new=alive&(p[...,2]<g)
        if new.any():
            lo=np.full(new.sum(),prev); hi=np.full(new.sum(),t); dd=d[new]
            for _ in range(7):
                m=(lo+hi)/2; pp=eye+dd*m[:,None]; under=pp[:,2]<np.maximum(h(pp[:,0],pp[:,1]),0); hi=np.where(under,m,hi); lo=np.where(under,lo,m)
            hit[new]=hi; alive&=~new
        prev=t; t+=max(.5,t*.007)
    far=np.where(np.isfinite(hit),hit,0); p=eye+d*far[...,None]; zz=h(p[...,0],p[...,1])
    a=np.clip(np.round(p[...,0]-x0).astype(int),0,nx-1); b=np.clip(np.round(p[...,1]-y0).astype(int),0,ny-1)
    fx=np.clip(p[...,0]-x0,0,nx-1.001); fy=np.clip(p[...,1]-y0,0,ny-1.001); a=fx.astype(int); b=fy.astype(int); s_=(fx-a)[...,None]; t_=(fy-b)[...,None]
    C=q['c']*(.36+.82*q['lit'][...,None]); lc=(C[b,a]*(1-s_)+C[b,a+1]*s_)*(1-t_)+(C[b+1,a]*(1-s_)+C[b+1,a+1]*s_)*t_
    e=np.clip(d[...,2],0,1)[...,None]; sky=np.array([.80,.71,.67])*(1-e**.45)+np.array([.36,.45,.66])*e**.45
    w=np.clip(1-np.abs(d[...,2]),0,1)[...,None]**5; sea=SEA(zz)*(1-.65*w)+np.array([.80,.70,.65])*.65*w
    sea*=1+.05*np.sin(p[...,0:1]*1.1+p[...,1:2]*2.3)*np.exp(-far[...,None]/90)
    c=np.where((zz>0)[...,None],lc,sea); hz=1-np.exp(-far[...,None]/950); c=c*(1-hz)+np.array([.80,.71,.67])*hz
    c=np.where(np.isfinite(hit)[...,None],c,sky)
    im=Image.fromarray((np.clip(c,0,1)**.95*255).astype('u1'))
    def pr(P):
        v=np.array(P,float)-eye; return (W/2+(v@r)/(v@f)/k*W/2,Hh/2-(v@u)/(v@f)/k*W/2) if v@f>1 else None
    if tower:
        dr=ImageDraw.Draw(im); X0,Y0=17.07,-15.88
        def lat(o,rad): c=pr((X0,Y0,o)); s=rad/((np.array([X0,Y0,o])-eye)@f)/k*W/2; return [(c[0]-s,c[1]),(c[0]+s,c[1])]
        A,B=lat(6,3.4),lat(28,2.2); dr.polygon([A[0],A[1],B[1],B[0]],fill=(226,221,212)); mid=lambda i:((A[1][0]*2+A[0][0])/3,(B[1][0]*2+B[0][0])/3)
        dr.polygon([A[1],B[1],((B[0][0]+B[1][0])/2,B[0][1]),((A[0][0]+A[1][0])/2,A[0][1])],fill=(190,186,184))
        C,E=lat(28.5,2.0),lat(32,2.0); dr.rectangle([E[0],C[1]],fill=(66,70,76)); T=pr((X0,Y0,34.5)); dr.polygon([(E[0][0]-1,E[0][1]),(E[1][0]+1,E[1][1]),T],fill=(40,110,92))
        hs=[pr((14,-39.5,6.5)),pr((23,-39.5,6.5)),pr((23,-28,6.5)),pr((23,-28,10)),pr((18.5,-28,12.5)),pr((14,-28,10)),pr((14,-39.5,10))]
        if False: pass
    return im
if __name__=='__main__':
    Q={s:load(s) for s in('small','middle','large')}
    ppm=.62; W=[430,500,680]; Hh=720; sheet=Image.new('RGB',(sum(W),Hh)); x=0
    for (s,q),w in zip(Q.items(),W):
        R=q['meta'][0]; im=Image.fromarray((np.clip(top(q,ppm,w,Hh,(0,100-Hh/ppm/2+20)),0,1)*255).astype('u1')).transpose(Image.FLIP_TOP_BOTTOM)
        dr=ImageDraw.Draw(im); P=lambda X,Y:(w/2+X*ppm,Hh/2-(Y-(120-Hh/ppm/2))*ppm)
        a,b=P(-60,60),P(60,-60); dr.rectangle([a,b],outline=(255,255,255)); t=P(17,-16); dr.ellipse([t[0]-4,t[1]-4,t[0]+4,t[1]+4],fill=(255,255,255),outline=(20,60,50))
        dr.line([P(-50,-1010),P(50,-1010)],fill=(255,255,255),width=3); dr.text(P(-50,-1015),'100 m',fill='white',font=font(15))
        n=dict(small='A',middle='B',large='C')[s]; dr.text((14,8),n,fill='white',font=font(34)); dr.text((46,20),dict(small='400 m',middle='600 m',large='900 m')[s],fill='white',font=font(18))
        sheet.paste(im,(x,0)); x+=w
    sheet.save(D+'top.png')
    for s,q in Q.items():
        R,H,cr,cx,cy=q['meta']
        view(q,(17,-19,31),(cx,cy,H*.42),78,tower=False).save(D+f'tower-{s}.png')
        view(q,(-150,225,52),(0,cy*.62,H*.30),62).save(D+f'ship-{s}.png')
