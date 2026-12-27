import sys, numpy as np, time
sys.path.insert(0,'/home/kora/mindtide-work/claude-7-shift/blender/lib'); sys.path.insert(0,'/home/kora/mindtide-work/claude-7-shift/blender/land')
from land import Land, smooth
import far_shore as F
SIZES={'small':(200,85,20),'middle':(300,130,32),'large':(450,190,48)}   # radius, height, crater radius
def cove(land):
    c=[p for p in F.COAST if -200<=p[0]<=200]; c=[(-420,90)]+c+[(420,10)]
    d=land.inland([(-420,90),(-160,62),(-70,38),(-40,29),(-24,19),(-13,8),(-3,4.2),(6,4.6),(13,7),(20,7),(27,0),(31,-12),(33,-26),(40,-40),(60,-50),(110,-52),(220,-30),(420,10)],wobble=1.3,size=11)
    land.shore(d,[(-400,-16),(-80,-10),(-16,-3.6),(-5,-1.2),(0,0),(4,.95),(9,1.45),(15,2.1),(28,3.6),(70,7.5),(420,12)])
    land.add(smooth(16,45,d)*(land.noise(24,4,1)*2.2+.8))
    head=land.inside([(10.4,-4.2),(17,-.5),(23.5,-3),(27,-12),(28,-24),(31,-38),(22,-50),(10,-42),(7,-28),(9,-19),(9.4,-10)],wobble=.8,size=6)
    land.bluff(head,6.5+land.noise(15,3,3)*.35,lip=3.2,ledges=2)
    west=land.inside([(-160,48),(-62,27),(-34,19),(-21,9),(-17,-3),(-21,-18),(-36,-34),(-80,-46),(-160,-40)])
    land.bluff(west,8.5+land.noise(18,3,4)*.6,lip=3.6,ledges=3)
    return land.z.copy()
def make(size,step=1.0,rain=True):
    R,H,cr=SIZES[size]; cx,cy=0.0,-(R+48.0)
    m=70; xs=np.arange(-R-m,R+m+step,step); ys=np.arange(cy-R-m,130+step,step)
    X,Y=np.meshgrid(xs,ys)
    a=Land(X.copy(),Y.copy(),seed=21); a.water=0.0; zc=cove(a)
    l=Land(X.copy(),Y.copy(),seed=21); l.water=0.0
    dx,dy=X-cx,Y-cy; r=np.hypot(dx,dy); th=np.arctan2(dy,dx)
    wob=l.noise(150,3,31)*R*.055+l.noise(45,3,32)*5
    d=R+wob-r
    l.shore(d,[(-400,-16),(-80,-10),(-16,-3.6),(-5,-1.2),(0,0),(4,.95),(9,1.45),(15,2.1),(28,3.6),(70,6.0),(900,9.0)])
    # A cone that steepens upwards, with a bowl in its top.
    u=np.clip(1-r/(R-18),0,1); cone=H*1.12*u**1.55
    rim=H*(1+.10*l.noise(60,3,33)+.07*np.cos(th-2.2))
    bowl=rim-.42*H*np.clip(1-(r/cr)**2,0,1)**.8-0.0
    ribs=l.noise(38,4,34,ridged=True)*H*.075*smooth(.05,.35,u)*smooth(cr*.9,cr*1.6,r)
    top=np.where(r<cr*1.02,np.minimum(cone+ribs,bowl),np.minimum(cone+ribs,rim))
    l.add(smooth(22,60,d)*top)
    l.add(smooth(16,45,d)*(l.noise(24,4,1)*2.0))
    if rain: l.erode(int(X.size*step*step*1.2))
    # Today's cove, 120 m square, is laid in untouched; round it one land runs into the other.
    out=np.maximum(np.maximum(np.abs(X)-60,np.abs(Y)-60),0)
    w=1-smooth(0,46,np.hypot(np.maximum(np.abs(X)-60,0),np.maximum(np.abs(Y)-60,0))*(1+.55*l.noise(55,3,41)))
    w=np.where(out==0,1,w)
    # Not where the sea lies in front.
    l.z=l.z*(1-w)+zc*w
    return dict(xs=xs,ys=ys,z=l.z,R=R,H=H,cr=cr,c=(cx,cy),land=l)
if __name__=='__main__':
    for s in SIZES:
        t=time.time(); q=make(s); z=q['z']
        np.savez_compressed(f'target/island/{s}.npz',xs=q['xs'],ys=q['ys'],z=z.astype('f4'),mat=q['land'].materials().astype('f4'),meta=[q['R'],q['H'],q['cr'],*q['c']])
        print(s,z.shape,'top %.0f'%z.max(),'land %.1f ha'%((z>0).sum()/1e4),'%.0f s'%(time.time()-t))
