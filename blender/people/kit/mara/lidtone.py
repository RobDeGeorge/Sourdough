"""python3 lidtone.py <in.png> <out.png> [how much=.75]: the lids were painted darker and redder than the skin around, like make-up. Their broad tone goes to that of the brow bone and the cheek; pores and fine lines stay."""
import sys,numpy as np
from PIL import Image
a=np.asarray(Image.open(sys.argv[1]).convert('RGB')).astype(float)/255; H,W=a.shape[:2]; much=float(sys.argv[3]) if len(sys.argv)>3 else .75; lin=a**2.2
y,x=np.mgrid[:H,:W]; x=x/W*1400; y=y/H*700; out=lin.copy()
def soft(v,s):
    r=int(3*s); k=np.exp(-np.arange(-r,r+1)**2/(2*s*s)); k/=k.sum(); f=lambda q:np.convolve(np.pad(q,r,'edge'),k,'valid'); return np.apply_along_axis(f,0,np.apply_along_axis(f,1,v))
for cx in(592,808):
    d=np.sqrt(((x-cx)/98)**2+((y-277)/50)**2); m=np.clip((1.05-d)/.45,0,1); m=m*m*(3-2*m); brow=np.clip((y-238)/14,0,1); m=m*brow
    low=np.stack([soft(lin[...,i],5*W/1400) for i in range(3)],-1); ring=(np.abs(d-1.3)<.18)&(y>255); goal=np.median(lin[ring],0)*[.93,.92,.92]; print('lid',(np.median(lin[(d<.6)],0)**(1/2.2)*255).round(),'around',(np.median(lin[ring],0)**(1/2.2)*255).round())
    times=np.clip(goal/np.maximum(low,1e-3),.8,1.9); out=out*(1+(times-1)*(m*much)[...,None])
Image.fromarray((np.clip(out,0,1)**(1/2.2)*255).round().astype('u1')).save(sys.argv[2])
