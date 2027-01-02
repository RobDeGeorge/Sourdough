import numpy as np
def pieces(P,F):
    """which connected piece each point belongs to (seams welded)"""
    _,inv=np.unique(P.round(5),axis=0,return_inverse=True); inv=inv.ravel(); T=inv[F]; l=np.arange(inv.max()+1)
    while True:
        m=l[T].min(1); n=l.copy(); [np.minimum.at(n,T[:,j],m) for j in range(3)]; n=n[n]
        if (n==l).all(): return l[inv]
        l=n
