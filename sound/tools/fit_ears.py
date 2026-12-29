"""Fits the ear filters in rust/src/ears.rs to measurements of a dummy head.

python3 tools/fit_ears.py MIT_KEMAR_normal_pinna.sofa      (needs numpy, scipy and h5py; the file comes with libmysofa)

It looks for the best filter frequencies, then prints them and the map for the ones in use."""
import sys,h5py,numpy as np
from scipy.optimize import minimize
from scipy.special import sph_harm_y
f=h5py.File(sys.argv[1],'r'); sr=44100.
P=f['SourcePosition'][:]; ir=f['Data.IR'][:]
az,el=np.radians(P[:,0]),np.radians(P[:,1])
# ear frame of the left ear: x towards the ear, y ahead, z up. Right ear is the mirror image.
D=np.c_[np.sin(az)*np.cos(el),np.cos(az)*np.cos(el),np.sin(el)]
D=np.r_[D,D*[-1,1,1]]; H=np.r_[ir[:,0],ir[:,1]]
F=np.fft.rfftfreq(4096,1/sr); S=abs(np.fft.rfft(H,4096))**2
fc=np.geomspace(200,16000,56)
def erb(x): return 24.7*(4.37e-3*x+1)
W=np.array([np.exp(-0.5*((F-c)/(0.45*erb(c)))**2) for c in fc]); W/=W.sum(1,keepdims=True)
E=S@W.T
# weight of each direction = its share of the sphere
wd=np.cos(np.arcsin(np.clip(D[:,2],-1,1)));  ring={}
for e in np.unique(np.round(D[:,2],4)): 
    m=np.round(D[:,2],4)==e; wd[m]=max(np.sqrt(1-min(e*e,1)),.03)/m.sum()
wd/=wd.sum()
diff=(wd[:,None]*E).sum(0); T=10*np.log10(E/diff)        # dB relative to sound from everywhere
# below -40 degrees nothing was measured: ease towards the average of the lowest ring, keeping left/right
low=np.isclose(D[:,2],np.sin(np.radians(-40))); Dl=D[low]; Tl=T[low]
ex,et=[],[]
for e in (-55,-70,-90):
    u=(-e-40)/50; c=np.cos(np.radians(e))
    for a in np.arange(0,360,30 if e>-90 else 360):
        d=np.array([np.sin(np.radians(a))*c,np.cos(np.radians(a))*c,np.sin(np.radians(e))])
        w=np.exp(-((Dl[:,:2]-d[:2])**2).sum(1)/(2*.18**2)); ex.append(d); et.append((w[:,None]*Tl).sum(0)/w.sum())
DD=np.r_[D,ex]; TT=np.r_[T,et]; ww=np.r_[wd,np.full(len(ex),wd.mean()*1.5)]
def sh(d,N):
    th=np.arccos(np.clip(d[:,2],-1,1)); ph=np.arctan2(d[:,1],d[:,0]); o=[]
    for l in range(N+1):
        for m in range(-l,l+1):
            y=sph_harm_y(l,abs(m),th,ph); o.append((np.sqrt(2) if m else 1)*(y.imag if m<0 else y.real))
    return np.array(o).T
def peak(f0,q,g,fr,sr):
    A=10**(g/40); w=2*np.pi*f0/sr; al=np.sin(w)/2/q; c=np.cos(w); z=np.exp(-2j*np.pi*fr/sr)
    return 20*np.log10(abs((1+al*A-2*c*z+(1-al*A)*z*z)/(1+al/A-2*c*z+(1-al/A)*z*z)))
def err(M,n=len(D)): return np.sqrt((wd[:,None]*(M[:n]-T)**2).sum(0).mean())
def shelf(f0,g,fr,sr):
    A=10**(g/40); w=2*np.pi*f0/sr; c=np.cos(w); al=np.sin(w)/2*np.sqrt(2); z=np.exp(-2j*np.pi*fr/sr); s=2*np.sqrt(A)*al
    b=[A*((A+1)+(A-1)*c+s),-2*A*((A-1)+(A+1)*c),A*((A+1)+(A-1)*c-s)]; a=[(A+1)-(A-1)*c+s,2*((A-1)-(A+1)*c),(A+1)-(A-1)*c-s]
    return 20*np.log10(abs((b[0]+b[1]*z+b[2]*z*z)/(a[0]+a[1]*z+a[2]*z*z)))
def basis(fcs,qs): return np.c_[np.ones(len(fc)),shelf(fcs[0],6,fc,48000)/6,np.array([peak(a,b,6,fc,48000)/6 for a,b in zip(fcs[1:],qs[1:])]).T]
w=np.sqrt(ww)[:,None]; YY={N:sh(DD,N) for N in (3,4,5,6,7)}; PI={N:np.linalg.pinv(Y*w) for N,Y in YY.items()}
def solve(B,N,lam=.02):
    G=np.linalg.solve(B.T@B+lam*np.eye(B.shape[1]),B.T@TT.T).T; return PI[N]@(G*w)
if __name__=='__main__':
    nb=6; best=None
    def split(x): return np.exp(x[:nb]),np.exp(x[nb:])
    def cost(x,N=5): B=basis(*split(x)); return err(YY[N][:len(D)]@solve(B,N)@B.T)
    lo=np.r_[np.full(nb,np.log(500)),np.full(nb,np.log(.6))]; hi=np.r_[np.full(nb,np.log(15000)),np.full(nb,np.log(4))]
    rng=np.random.default_rng(nb)
    for t in range(4):
        x0=np.r_[np.log(np.geomspace(1000,12500,nb))+rng.normal(0,.1*t,nb),np.full(nb,np.log(1.4))]
        r=minimize(cost,np.clip(x0,lo,hi),method='L-BFGS-B',bounds=list(zip(lo,hi)),options=dict(maxiter=60))
        if best is None or r.fun<best.fun: best=r
    fcs,qs=split(best.x); print(nb,['%.2f'%cost(best.x,N) for N in (3,4,5,6,7)],fcs.round(),qs.round(2))
    # the ones in use, rounded
    fcs,qs=np.array([606,1126,3774,6715,8820,10321.]),np.array([1.4,.6,.6,2.58,2.13,2.56]); C=solve(basis(fcs,qs),5)
    from math import factorial,pi,sqrt
    n=[]
    for l in range(6):
        for m in range(-l,l+1): a=abs(m); n.append(sqrt((2*l+1)/4/pi*factorial(l-a)/factorial(l+a))*(sqrt(2) if m else 1))
    K=(C*np.array(n)[:,None]).T
    lines=[]
    for r in K:
        v=['%.4g'%x for x in r]; v=[x if ('.' in x or 'e' in x) else x+'.0' for x in v]
        lines.append("    ["+", ".join(v[:18])+",\n     "+", ".join(v[18:])+"],")
    print("\n".join(lines))
