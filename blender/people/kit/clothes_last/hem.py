from count import *
def near_weights(x,y,k=6):
    """Pull of y's cloth at the points of x."""
    P,Q=x['POSITION'].astype(float),y['POSITION'].astype(float); Wy=np.zeros((len(Q),len(J))); np.add.at(Wy,(np.arange(len(Q))[:,None],y['JOINTS_0'].astype(int)),y['WEIGHTS_0']); out=np.zeros((len(P),len(J))); d0=np.zeros(len(P))
    for s in np.array_split(np.arange(len(P)),40): d=np.linalg.norm(P[s][:,None]-Q[None],axis=-1); i=np.argpartition(d,k,1)[:,:k]; e=np.take_along_axis(d,i,1); w=1/(e+.002)**2; out[s]=(Wy[i]*w[...,None]).sum(1)/w.sum(1)[:,None]; d0[s]=e.min(1)
    return out/out.sum(1)[:,None],d0
def swallowed(t,leg):
    """Points of the top outside the trousers at rest that lie inside them in a posture."""
    x=M[t]; ys=[M[q] for q in leg]; P,N=bent(x,REST); low=P[:,1]<1.06; arm=np.abs(P[:,0])>.24; k=np.where(low&~arm)[0]; res={}
    for n,p in POSES.items():
        T=pose(**p); Q,N=bent(x,T); V=np.concatenate([bent(y,T)[0] for y in ys]); K=np.concatenate([y['F']+o_ for y,o_ in zip(ys,np.cumsum([0]+[len(y['POSITION']) for y in ys]))]); f=hit(Q[k]+N[k]*.0005,N[k],V,K,.10,1); res[n]=int(np.isfinite(f).sum())
    return len(k),res
if __name__=='__main__':
    for t in TOPS:
        x=M[t]; P=x['POSITION']; h=P[:,1]<.93; W=np.zeros(len(J)); np.add.at(W,x['JOINTS_0'][h].astype(int).ravel(),x['WEIGHTS_0'][h].ravel()); W/=W.sum(); print(t,'hem hangs on',{J[i]:round(float(W[i]),2) for i in np.argsort(-W)[:5]})
        for l in LEGS: print('   over',l[0],*swallowed(t,l),flush=True)
