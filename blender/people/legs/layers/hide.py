"""Which triangles of a piece nobody sees under the others: hidden(inner, outers), true per triangle. Covered: outwards from 15 mm inside it, a piece over it lies across within 70 mm; and a hand's width from every place that is not covered."""
from check import *
def geodesic(P,F,start,far):
    """Metres along the cloth from the marked corners (welded)."""
    import heapq; one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); T=bk[F]; nb=defaultdict(dict)
    for a,b in np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]]: d=np.linalg.norm(one[a]-one[b]); nb[a][b]=d; nb[b][a]=d
    D=np.full(len(one),np.inf); h=[(0.,int(i)) for i in np.unique(bk[start])]; [D.__setitem__(i,0.) for _,i in h]; heapq.heapify(h)
    while h:
        d,i=heapq.heappop(h)
        if d>D[i] or d>far: continue
        for j,l in nb[i].items():
            if d+l<D[j]: D[j]=d+l; heapq.heappush(h,(d+l,j))
    return D[bk]
REST=np.repeat(np.eye(4)[None],len(J),0)
def cover(i,outer,far=.085,round_=False):
    x=M[i]; P,N=bent(x,REST); c=np.zeros(len(P),bool)
    if round_:   # seen from the middle of leg or hips, so that a lining counts as what lies on it
        a=np.c_[np.where(P[:,1]<.84,np.sign(P[:,0])*.107,0),P[:,1],np.full(len(P),.0)]; N=P-a; N/=np.linalg.norm(N,axis=1)[:,None]+1e-9
    for q in outer: y=M[q]; c|=np.isfinite(hit(P-N*.015,N,y['POSITION'].astype(float),y['F'],far))
    return c
def hidden(i,outer,stay):
    x=M[i]; c=cover(i,outer,round_=True); d=geodesic(x['POSITION'].astype(float),x['F'],np.where(~c)[0],stay+.05) if (~c).any() else np.full(len(c),9.); return (c&(d>stay))[x['F']].all(1)
