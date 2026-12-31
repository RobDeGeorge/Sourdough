import numpy as np
def binary_dilation(m,_=None):
    p=np.pad(m,1); return np.any([np.roll(np.roll(p,a,0),b,1) for a in(-1,0,1) for b in(-1,0,1)],0)[1:-1,1:-1]
def label(m,_=None):
    """Patches that hang together, corners too: runs along the rows, joined where they touch the row above."""
    up=[]; runs=[]; last=[]
    def top(i):
        while up[i]!=i: up[i]=up[up[i]]; i=up[i]
        return i
    for y in range(len(m)):
        d=np.diff(np.r_[0,m[y].astype(np.int8),0]); a,b=np.where(d==1)[0],np.where(d==-1)[0]; now=[]
        for s,e in zip(a.tolist(),b.tolist()):
            i=len(up); up.append(i); now.append((s,e,i)); runs.append((y,s,e,i))
            for s2,e2,k in last:
                if s2<=e and e2>=s: up[top(i)]=top(k)
        last=now
    out=np.zeros(m.shape,int); no={}
    for y,s,e,i in runs: out[y,s:e]=no.setdefault(top(i),len(no)+1)
    return out,len(no)
