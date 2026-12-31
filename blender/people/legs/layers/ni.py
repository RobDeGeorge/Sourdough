import numpy as np
def binary_dilation(m,_=None):
    p=np.pad(m,1); return np.any([np.roll(np.roll(p,a,0),b,1) for a in(-1,0,1) for b in(-1,0,1)],0)[1:-1,1:-1]
def label(m,_=None):
    lab=np.where(m,np.arange(1,m.size+1).reshape(m.shape),0)
    while 1:
        p=np.pad(lab,1); q=np.max([np.roll(np.roll(p,a,0),b,1) for a in(-1,0,1) for b in(-1,0,1)],0)[1:-1,1:-1]; q=np.where(m,q,0)
        if (q==lab).all(): break
        lab=q
    u,i=np.unique(lab,return_inverse=True); i=i.reshape(m.shape); return i,len(u)-1
