#!/usr/bin/env python3
"""Where chickweed grows, as maps of 40 m: the bare grid above, `Bed::straggling` in src/world/herbs.rs below.
python3 scripts/look/weed.py out.png"""
import sys
import numpy as np
from PIL import Image,ImageDraw
U=np.uint32
def pr(s):
    s=s.astype(U);x=s*U(747796405)+U(2891336453);x=((x>>((x>>U(28))+U(4)))^x)*U(277803737);x=(x>>U(22))^x;return x/4294967295.0
def patchy(x,z,seed):
    fx,fz=np.floor(x),np.floor(z);e=lambda t:t*t*(3-2*t);u,v=e(x-fx),e(z-fz)
    at=lambda i,j:pr((i.astype(np.int64)*73856093&0xffffffff)^(j.astype(np.int64)*19349663&0xffffffff)^seed)
    a=at(fx,fz)*(1-u)+at(fx+1,fz)*u;b=at(fx,fz+1)*(1-u)+at(fx+1,fz+1)*u;return a*(1-v)+b*v
rise=lambda a,b,x:np.clip((x-a)/(b-a),0,1)
old=lambda x,z:rise(.73,.82,patchy(x/2.2+40,z/2.2,23))
def new(x,z,A=.55,B=.06,C=.035,lo=.68,hi=.92):
    wx=x+A*np.sin(z*1.15+1.3*np.sin(x*.31));wz=z+A*np.sin(x*1.27+1.3*np.sin(z*.37)+2)
    fine=B*np.sin(x*.83+z*.41+1)*np.sin(z*.77-x*.36)+C*np.sin(wx*3.1+wz*1.7+2.6*np.sin(z*1.9+x*.6))
    gaps=np.sin(x*2.1+1.7*np.sin(z*1.3))*np.sin(z*2.3+1.5*np.sin(x*1.1+.8))
    return rise(lo,hi,patchy(wx/2.2+40,wz/2.2,23)+fine)*(1-.75*rise(.05,.55,gaps))
def stat(f,box):
    n=.1;x,z=np.meshgrid(np.arange(box[0],box[1],n),np.arange(box[2],box[3],n),indexing='ij');m=f(x,z);gx,gz=np.gradient(m,n);g=np.hypot(gx,gz);r=(m>.05)&(m<.95)&(g>0)
    a=np.degrees(np.arctan2(gz[r],gx[r]))%90;w=g[r];ax=w[(a<10)|(a>80)].sum()/w.sum()
    print('covered %.3f mean %.3f; rim along the grid %.2f (22/90 = 0.22 if none); rim %.2f m wide'%((m>.3).mean(),m.mean(),ax,1/np.median(g[r])))
if __name__=='__main__':
    for f in (old,new): stat(f,(-200,200,0,300))
    S=Image.new('L',(1240,820))
    for r,f in enumerate((old,new)):
        for c,(x0,z0) in enumerate([(43,60),(-5,50),(-45,-15)]):
            x,z=np.meshgrid(np.linspace(x0,x0+40,400),np.linspace(z0,z0+40,400),indexing='ij');S.paste(Image.fromarray((f(x,z)*255).astype('u1')),(c*415,r*415))
    S.save(sys.argv[1])
