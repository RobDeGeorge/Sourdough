"""python3 nosefix.py <skin folder>: Mara only. Closes a few points left at the side of her nose and takes a painted shine off its tip. Begins from skin-before-nose.png."""
import sys,os,shutil,numpy as np; from PIL import Image
f=sys.argv[1]+'/skin.png'; b=sys.argv[1]+'/skin-before-nose.png'; os.path.exists(b) or shutil.copy2(f,b); a=np.asarray(Image.open(b).convert('RGB')).astype(float); Y,X=np.mgrid[:a.shape[0],:a.shape[1]]
def fill(a,cx,cy,rx,ry,much):
    r=np.hypot((X-cx)/rx,(Y-cy)/ry); y0,y1,x0,x1=int(cy-3*ry),int(cy+3*ry)+1,int(cx-3*rx),int(cx+3*rx)+1; w=a[y0:y1,x0:x1].copy(); q=r[y0:y1,x0:x1]; hole=q<1; s=w.copy(); s[hole]=w[(q>=1)&(q<1.5)].mean(0)
    for _ in range(400): m=(np.roll(s,1,0)+np.roll(s,-1,0)+np.roll(s,1,1)+np.roll(s,-1,1))/4; s[hole]=m[hole]
    ring=w[(q>=1.2)&(q<2.2)]; grain=np.full(3,1.2); s+=np.random.default_rng(1).normal(0,1,s.shape[:2])[...,None]*grain*hole[...,None]; k=(much*np.clip((1-q)/.35,0,1))[...,None]; a[y0:y1,x0:x1]=w*(1-k)+s*k
fill(a,944,541.5,7,7,1.); fill(a,1043,533.5,15,13,.85)
Image.fromarray(a.clip(0,255).round().astype('u1')).save(f); print('done')
