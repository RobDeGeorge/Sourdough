"""python3 relief.py <skin folder> <out normal.png> [mm per step=.004] [folds=.5]: height.png as a relief for the game: how far each dot leans, in the picture's own directions (right, up), like the hands'.
Pores as they are; lines .5 to 4 mm wide (crow's feet, under the eyes, the forehead) are read from the color, dark is deep: <folds> mm for each step of the logarithm, no deeper than .35. A dot's true size comes from where.npz. Fades out at the edges of what was seen."""
import sys,numpy as np
from PIL import Image
def G(a,s):          # a soft mean, by rows and by columns
    n=int(3*s+1); k=np.exp(-np.arange(-n,n+1)**2/(2*s*s)); k=(k/k.sum()).astype('f4'); a=np.pad(a.astype('f4'),n,mode='edge')
    for x in 0,1: a=sum(q*np.roll(a,i-n,x) for i,q in enumerate(k))
    return a[n:-n,n:-n]
d,out=sys.argv[1:3]; mm=float(sys.argv[3]) if len(sys.argv)>3 else .004; more=float(sys.argv[4]) if len(sys.argv)>4 else .5
z=np.load(d+'/where.npz',allow_pickle=False); on=z['on']; X=z['X']; h=np.asarray(Image.open(d+'/height.png')).astype('f4')-128; assert h.shape==on.shape,(h.shape,on.shape)
w=lambda s:G(on.astype('f4'),s)+1e-6; g=lambda a,s:G(a*on,s)/w(s)
dx=np.linalg.norm(np.roll(X,-1,1)-np.roll(X,1,1),axis=2)*500; dy=np.linalg.norm(np.roll(X,-1,0)-np.roll(X,1,0),axis=2)*500; good=on&np.roll(on,1,1)&np.roll(on,-1,1)&np.roll(on,1,0)&np.roll(on,-1,0)&(dx<2)&(dy<2)&(dx>.02)&(dy>.02)
dot=float(np.median(np.r_[dx[good],dy[good]])); print('a dot is mm',round(dot,3),'| across, up at 5 50 95 %',np.percentile(dx[good],[5,50,95]).round(3),np.percentile(dy[good],[5,50,95]).round(3))
fine=h-g(h,1/dot); L=np.log(np.asarray(Image.open(d+'/skin.png').convert('L')).astype('f4')/255+.02)*2.2; fold=g(L,.35/dot)-g(L,2.5/dot); fold=.35*np.tanh(np.minimum(fold,.25*fold)*more/.35); H=fine*mm+fold      # mm; what is light stands out only a little
inner=np.clip((G(on.astype('f4'),6)-.6)/.35,0,1); H*=inner
sx=(np.roll(H,1,1)-np.roll(H,-1,1))/(2*np.where(good,dx,dot)); sy=(np.roll(H,-1,0)-np.roll(H,1,0))/(2*np.where(good,dy,dot)); sx[~good]=sy[~good]=0; sx,sy=np.clip(sx,-.8,.8),np.clip(sy,-.8,.8)
print('lean, mean and 99 %:',np.abs(np.hypot(sx,sy)[good]).mean().round(3),np.percentile(np.hypot(sx,sy)[good],99).round(3),'| depth mm 1..99 %',np.percentile(H[good],[1,99]).round(3))
n=np.stack([sx,sy,np.ones_like(sx)],2); n=n.reshape(n.shape[0]//2,2,-1,2,3).mean((1,3)); n/=np.linalg.norm(n,axis=2,keepdims=True); Image.fromarray(((n*.5+.5)*255).round().astype('u1')).save(out,optimize=True)
