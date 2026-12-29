"""Finds the bubbles, drips and pops in a sound: short tones that start at once, ring, slide in pitch and die away.
Each round takes out the strongest ones left, so what remains in the end is only the rush of the water."""
import numpy as np
SR=44100
SHAPES=((.0007,.0015),(.0007,.004),(.0007,.010),(.004,.010),(.012,.022)) # attack and decay, seconds
SLIDES=(-14,-7,-3,0,3,7,14,22) # change of pitch per second, as a share of it
def shape(a,d,n):
    t=np.arange(n)/SR; return np.sin(np.pi/2*np.minimum(t/a,1))**2*np.exp(-np.maximum(t-a,0)/d)
def tone(f,s,n):
    t=np.arange(n)/SR; k=np.clip(s*t,-.6,1.5); return 2*np.pi*np.cumsum(f*(1+k))/SR
def fit(x,at,f,a,d,s):
    n=min(int((a+d*4.5)*SR),len(x)-at)
    if n<60: return 0,None
    w=shape(a,d,n); c=np.exp(-1j*tone(f,s,n))*w; z=(x[at:at+n]*c).sum()/(w*w).sum()*2; return abs(z)**2*(w*w).sum()/2,(at,f,a,d,s,abs(z),np.angle(z))
def draw(b,n):
    at,f,a,d,s,g,ph=b; m=min(int((a+d*4.5)*SR),n-at); return at,g*shape(a,d,m)*np.cos(tone(f,s,m)+ph)
def bubbles(x,most=260,least=1.5e-4,lo=160,hi=10000):
    y=np.r_[x,np.zeros(4096)].astype(float); E=(x*x).sum(); out=[]; N=2048; H=32; F=np.fft.rfftfreq(N,1/SR); k=(F>=lo)&(F<=hi)
    W=[shape(a,d,N) for a,d in SHAPES]
    for _ in range(60):
        fr=np.lib.stride_tricks.sliding_window_view(y,N)[:len(x):H]; S=[]
        for w in W: S.append(abs(np.fft.rfft(fr*w,axis=1)[:,k]).astype(np.float32)**2*2/(w*w).sum())
        S=np.array(S); T=S.max(0); got=0; top=T.max()
        if top<E*least: break
        while got<14 and len(out)<most:
            i,j=np.unravel_index(T.argmax(),T.shape); v=T[i,j]
            if v<max(top*.12,E*least): break
            q=int(S[:,i,j].argmax()); at=i*H; f=F[k][j]; best=(0,None)
            for s in SLIDES:
                for df in (-.03,-.015,0,.015,.03):
                    r=fit(y,at,f*(1+df),*SHAPES[q],s); best=max(best,r,key=lambda r:r[0])
            for h in (24,12,6,3):
                _,b=best; at0,f0,a,d,s=b[:5]
                for c in ((at0-h,f0,a,d,s),(at0+h,f0,a,d,s),(at0,f0*(1+h/1500),a,d,s),(at0,f0*(1-h/1500),a,d,s),(at0,f0,a,d*(1+h/48),s),(at0,f0,a,d/(1+h/48),s),(at0,f0,a,d,s+h/8),(at0,f0,a,d,s-h/8)):
                    if c[0]<0: continue
                    r=fit(y,*c); best=max(best,r,key=lambda r:r[0])
            b=best[1]; at,z=draw(b,len(y)); y[at:at+len(z)]-=z; out.append(b); got+=1
            m=int((b[2]+b[3]*3)*SR/H)+2; T[max(0,i-m):i+m,max(0,j-9):j+10]=0
        if not got or len(out)>=most: break
    return out,y[:len(x)]
