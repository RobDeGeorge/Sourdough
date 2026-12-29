"""Animal voices: follow every whistle, buzz and harmonic of a call as an exact pitch-and-loudness curve,
and leave the wind, hiss and echo of the recording behind."""
from ana import *
from scipy.signal import fftconvolve
HOP=32
def follow(x,lo,hi,B,K,down=34,quiet=20,W=256):
    """x -> [(start frame, F, A, phase)] on a 32-sample grid. Finds the strongest moving tone, takes it out, looks again."""
    n=len(x); N=max(1024,2*W); w=np.hanning(W); pad=N; res=np.r_[np.zeros(pad),x,np.zeros(pad)]; h=64; out=[]; top=None
    L=int(SR/B*1.15)|1; ker=np.hanning(L+2)[1:-1]; ker/=ker.sum(); f=np.arange(N//2+1)*SR/N; q=(f>lo)&(f<hi); fq=f[q]; D=9
    for it in range(K):
        fr=np.lib.stride_tricks.sliding_window_view(res,W)[::h]*w; M=20*np.log10(abs(np.fft.rfft(fr,N))[:,q]/w.sum()*2+1e-7)
        if top is None: top=np.percentile(M.max(1),99.5); base=np.percentile(M,quiet,axis=0)
        s=np.maximum(M,top-60); c=np.zeros_like(s); bk=np.zeros(s.shape,int); pen=np.r_[np.arange(D,-1,-1),np.arange(1,D+1)]**1.4*.55; c[0]=s[0]
        for i in range(1,len(s)):
            p=np.pad(c[i-1],D,constant_values=-1e9); v=np.lib.stride_tricks.sliding_window_view(p,2*D+1)-pen; j=v.argmax(1); bk[i]=j-D; c[i]=v[np.arange(len(j)),j]+s[i]
        k=int(c[-1].argmax()); path=np.zeros(len(s),int)
        for i in range(len(s)-1,-1,-1): path[i]=k; k+=bk[i][k]
        a=M[np.arange(len(M)),path]; on=(a>top-down)&(a>base[path]+9)
        # keep runs of at least 6 ms, joined over tiny gaps
        r=np.convolve(on,np.ones(5),'same')>0; r=np.convolve(~r,np.ones(3),'same')==0; e=np.flatnonzero(np.diff(np.r_[0,r.astype(int),0])); runs=[(u,v) for u,v in zip(e[::2],e[1::2]) if (v-u)*h>.006*SR and on[u:v].sum()>=3]
        if not runs: break
        F0=fq[path]; F0=np.convolve(np.pad(F0,2,mode='edge'),np.array([1,2,3,2,1])/9,'valid')
        for u,v in runs:
            i0=u*h+W//2; i1=(v-1)*h+W//2; t=np.arange(i0-L,i1+L); t=t[(t>=0)&(t<len(res))]; g=np.interp(t,np.arange(len(F0))*h+W//2,F0); ph=2*np.pi*np.cumsum(g)/SR
            z=fftconvolve(2*res[t]*np.exp(-1j*ph),ker,'same'); e=np.clip(np.minimum(t-i0+60,i1+60-t)/120,0,1); z*=np.sin(e*np.pi/2)**2
            res[t]-=(z*np.exp(1j*ph)).real; g0=np.arange((pad-t[0])%HOP,len(t),HOP); zz=z[g0]; P=np.unwrap(np.angle(zz))+ph[g0]
            # frequency at each grid point such that straight-line pitch between points lands on the measured phase
            dF=np.diff(np.angle(zz)); dF=(dF+np.pi)%(2*np.pi)-np.pi; av=dF/(2*np.pi*HOP/SR)+np.array([g[a:b].mean() for a,b in zip(g0[:-1]+1,g0[1:]+1)]); F=np.r_[av[0],(av[1:]+av[:-1])/2,av[-1]]; A=abs(zz); nl=10**(base[path[min(len(path)-1,(u+v)//2)]]/20)*1.2; A=np.sqrt(np.maximum(A*A-nl*nl,0))
            nz=np.flatnonzero(A>0)
            if len(nz)<6: continue
            a,b=max(0,nz[0]-1,int(np.ceil((pad-t[0]-g0[0])/HOP))),min(len(A),nz[-1]+2)
            if b-a<6: continue
            G=a+int(A[a:b].argmax()); fadv=2*np.pi*((F[a:G]+F[a+1:G+1])/2).sum()*HOP/SR
            out.append([int(round((t[g0[a]]-pad)/HOP)),np.clip(F[a:b],40,17000),A[a:b],float((P[G]+np.pi/2-fadv)%(2*np.pi))])
    return [o for o in out if o[0]>=0]
def throat(x,f0,f1,hop=64):
    """the pitch of a throat over time: the note whose whole ladder of harmonics fits best, moving smoothly"""
    W=int(min(4096,max(1024,SR/f0*5)))//2*2; N=8192; w=np.hanning(W); y=np.pad(x,(W//2,W//2+hop)); fr=np.lib.stride_tricks.sliding_window_view(y,W)[::hop]*w; M=20*np.log10(abs(np.fft.rfft(fr,N))+1e-6); pw=M.max(1); M=np.maximum(M,M.max(1)[:,None]-45); c=np.exp(np.arange(np.log(f0),np.log(f1),.006)); K=max(3,min(12,int(4500/f1)+2)); S=np.zeros((len(M),len(c)))
    for k in range(1,K+1):
        b=c*k*N/SR; h=c*(k-.5)*N/SR; g=lambda z:M[:,np.clip(z.astype(int),0,N//2-1)]*(1-z%1)+M[:,np.clip(z.astype(int)+1,0,N//2-1)]*(z%1); S+=(g(b)-g(h))*k**-.35
    S*=np.clip((pw-pw.max()+45)/45,.05,1)[:,None]; D=5; pen=abs(np.arange(-D,D+1))**1.3*S.std()*.25; v=S[0]; bk=np.zeros(S.shape,int)
    for i in range(1,len(S)): z=np.lib.stride_tricks.sliding_window_view(np.pad(v,D,constant_values=-1e9),2*D+1)-pen; j=z.argmax(1); bk[i]=j-D; v=z[np.arange(len(j)),j]+S[i]
    k=int(v.argmax()); P=np.zeros(len(S),int)
    for i in range(len(S)-1,-1,-1): P[i]=k; k+=bk[i][k]
    return np.convolve(np.pad(c[P],4,mode='edge'),np.hanning(11)[1:-1]/np.hanning(11).sum(),'valid')
def harmonics(x,f0,f1,hi,HP=64,down=52):
    """x -> every harmonic of the throat's pitch as [start, F, A, phase] on an HP-sample grid"""
    n=len(x); G=throat(x,f0,f1); t=np.arange(n)
    for _ in range(2): # settle the pitch on the strongest harmonics
        g=np.interp(t,np.arange(len(G))*64,G); ph=2*np.pi*np.cumsum(g)/SR; L=int(1.7*SR/np.median(g))|1; ker=np.hanning(L+2)[1:-1]; ker/=ker.sum(); num=den=0
        for k in range(1,min(12,int(hi/g.max()))+1):
            z=fftconvolve(2*x*np.exp(-1j*k*ph),ker,'same')[::64]; d=np.angle(z[1:]*np.conj(z[:-1]))*SR/64/2/np.pi/k; a=abs(z[1:]*z[:-1])*k; num=num+d*a; den=den+a
        q=np.hanning(15); d=np.convolve(num,q,'same')/(np.convolve(den,q,'same')+1e-12); m=min(len(d),len(G)); G[:m]+=np.clip(d[:m],-.12*G[:m],.12*G[:m])
    g=np.interp(t,np.arange(len(G))*64,G); ph=2*np.pi*np.cumsum(g)/SR; L=int(1.7*SR/np.median(g))|1; ker=np.hanning(L+2)[1:-1]; ker/=ker.sum(); K=int(hi/np.median(g)); Z=[]; res=x.copy()
    for it in range(2): # a second look catches what the neighbours hid
        for k in range(1,K+1):
            z=fftconvolve(2*res*np.exp(-1j*k*ph),ker,'same')*(k*g<hi*1.2)
            if it: Z[k-1]=Z[k-1]+z
            else: Z.append(z)
        res=x-sum((z*np.exp(1j*(k+1)*ph)).real for k,z in enumerate(Z))
    top=max(abs(z).max() for z in Z); out=[]; gi=np.arange(0,n,HP)
    for k,z in enumerate(Z,1):
        zz=z[gi]; A=abs(zz); on=np.flatnonzero(A>top*10**(-down/20))
        if len(on)<4: continue
        a,b=max(0,on[0]-1),min(len(A),on[-1]+2); dF=np.angle(zz[1:]*np.conj(zz[:-1]))/(2*np.pi*HP/SR); cs=np.r_[0,np.cumsum(k*g)]; av=dF+(cs[gi[1:]+1]-cs[gi[:-1]+1])/HP; F=np.clip(np.r_[av[0],(av[1:]+av[:-1])/2,av[-1]],40,17000); Pz=np.angle(zz)+k*ph[gi]
        m=a+int(A[a:b].argmax()); out.append([a,F[a:b],A[a:b],float((Pz[m]+np.pi/2-2*np.pi*((F[a:m]+F[a+1:m+1])/2).sum()*HP/SR)%(2*np.pi))])
    return out,res
def synth(T,n,HOP=HOP):
    y=np.zeros(n)
    for s,F,A,p in T:
        i=np.arange(0,(len(F)-1)*HOP); f=np.interp(i/HOP,np.arange(len(F)),F); a=np.interp(i/HOP,np.arange(len(F)),A); v=a*np.sin(p+2*np.pi*(np.cumsum(f)-f)/SR); k=s*HOP; m=min(len(v),n-k)
        if m>0: y[k:k+m]+=v[:m]
    return y
def band(x,lo,hi): return sosfiltfilt(butter(4,[lo,min(hi,20000)],'bp',fs=SR,output='sos'),x)
def find(x,lo,hi,gap,mind,maxd,thr=12,drop=30):
    """calls: stretches that stand clear of the background -> [(a,b,clearance dB)] in seconds"""
    y=band(x,lo,hi); h=220; e=np.convolve(y*y,np.ones(3*h)/3/h,'same')[::h]; d=10*np.log10(e+1e-12); base=np.percentile(d,25); on=d>max(base+thr,d.max()-drop); g=int(gap*SR/h); k=np.flatnonzero(on); L=[]
    for i in k:
        if L and i-L[-1][1]<=g: L[-1][1]=i
        else: L.append([i,i])
    return [(max(0,a*h/SR-.012),b*h/SR+.03,d[a:b+1].max()-base) for a,b in L if mind<(b-a)*h/SR<maxd]
