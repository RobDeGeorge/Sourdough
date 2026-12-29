import scipy.fft as sfft
import numpy as np,glob,gzip,base64,json,struct,sys
from multiprocessing import Pool
from scipy.io import wavfile
from scipy.signal import butter,sosfiltfilt,find_peaks,stft,istft
from scipy.ndimage import median_filter
S='./'; SR=44100; H=128; NB=40
erb=lambda f:21.4*np.log10(1+.00437*f); inv=lambda e:(10**(e/21.4)-1)/.00437
CE=np.linspace(erb(45),erb(16500),NB); ST=CE[1]-CE[0]
def fine(y,H=128): # quick ticks and spikes above 1.2 kHz, relative to the slower band levels
    n=len(y)//H*H; out=[]; w=np.hanning(2*H+1)[:-1]; w/=w.sum(); y=y[:n]
    for lo,hi,s in ((1200,4000,32),(4000,16000,16)) if H>32 else ((1200,4000,32),(4000,16000,16)):
        z=sosfiltfilt(butter(4,[lo,hi],'bp',fs=SR,output='sos'),y)**2; v=np.hanning(s*2+1)[:-1]; v/=v.sum()
        a=np.convolve(z,v,'same')[s//2::s]; b=np.convolve(z,w,'same')[s//2::s]; out.append(np.clip(np.round(10*np.log10((a+1e-14)/(b+1e-14))/1.5)+20,0,31).astype(int))
    return out
def bandwin(f): # power-complementary raised cosines on the ERB scale
    e=erb(np.maximum(f,0)); return np.array([np.where(abs(e-c)<ST,np.cos(np.pi/2*np.clip((e-c)/ST,-1,1)),0) for c in CE])
def read(p):
    sr,x=wavfile.read(glob.glob(S+p)[0]); x=x.astype(float)/32768; return x if x.ndim==1 else x.mean(1)
hp=lambda x,f:sosfiltfilt(butter(2,f,'hp',fs=SR,output='sos'),x)
def envs(x,H=128):
    n=len(x); N=sfft.next_fast_len(n+2048); X=np.fft.fft(x,N); f=np.fft.fftfreq(N,1/SR); W=bandwin(f)*(f>0); w=np.hanning(2*H+1)[:-1]; w/=w.sum(); nf=n//H+1; out=np.zeros((nf,NB))
    for b in range(NB):
        p=2*abs(np.fft.ifft(X*W[b]))**2; q=np.convolve(p,w,'full')[H:H+n+H]; out[:,b]=np.sqrt(np.maximum(q[np.arange(nf)*H],0))
    return out
def tones(x,W,thr,mn,df,lo=150):
    if not W: return [],x
    nf=2*W; f,t,Z=stft(x,SR,nperseg=W,noverlap=W-H,nfft=nf,padded=True); M=20*np.log10(abs(Z)*2+1e-9); fl=median_filter(M,size=(int(nf*{512:4200,1024:1500,2048:900}[W]/SR)|1,1),mode='nearest'); top=np.percentile(M.max(0),99); live=[];done=[]
    for i in range(M.shape[1]):
        m=M[:,i]; k=np.flatnonzero((m[1:-1]>m[:-2])&(m[1:-1]>=m[2:])&(m[1:-1]>fl[1:-1,i]+thr)&(m[1:-1]>top-62))+1; k=k[(f[k]>lo)&(f[k]<15000)]; k=k[np.argsort(-m[k])][:24]; new=[]; used=set()
        d=.5*(m[k-1]-m[k+1])/(m[k-1]-2*m[k]+m[k+1]-1e-9); fr=(k+d)*SR/nf; am=m[k]-.25*(m[k-1]-m[k+1])*d
        for tr in sorted(live,key=lambda q:-q['a'][-1]):
            c=[(abs(fr[j]/tr['f'][-1]-1),j) for j in range(len(k)) if j not in used]
            if c and min(c)[0]<df: j=min(c)[1]; used.add(j); tr['f'].append(fr[j]); tr['a'].append(am[j]); tr['k'].append(k[j]); tr['p'].append(m[k[j]]-fl[k[j],i]); new.append(tr)
            else: done.append(tr)
        new+=[dict(s=i,f=[fr[j]],a=[am[j]],k=[k[j]],p=[m[k[j]]-fl[k[j],i]]) for j in range(len(k)) if j not in used]; live=new
    keep=[q for q in done+live if len(q['f'])>=mn and (np.mean(q['p'])>16.5 or len(q['f'])>=4*mn)]; lobe=5
    for q in keep:
        for n,(k,a) in enumerate(zip(q['k'],q['a'])):
            i=q['s']+n; s=slice(max(0,k-lobe),k+lobe+1); Z[s,i]*=np.minimum(1,10**((fl[s,i]-M[s,i])/20))
    _,y=istft(Z,SR,nperseg=W,noverlap=W-H,nfft=nf); y=np.pad(y,(0,max(0,len(x)-len(y))))[:len(x)]
    out=[]
    for q in keep: # soft ends, so no tone starts or stops with a click
        F=np.array(q['f']);A=10**(np.array(q['a'])/20); s0=q['s']-1
        F=np.r_[F[0],F,F[-1]];A=np.r_[0,A,0]
        if s0<0:F,A,s0=F[1:],A[1:],0
        out.append((s0,F,A))
    return out,y
T_={'water':(512,12,5,.03),'n':(0,0,0,0),'bird':(512,11,5,.04),'tone':(512,11,5,.025),'ring':(2048,11,14,.006),'wood':(1024,11,10,.015)}
def analyse(a):
    key,x,kind,meta=a; W,thr,mn,df=T_[kind]; tr,y=tones(np.pad(x,(0,512)),W,thr,mn,df); return key,envs(y[:len(x)]),tr,fine(y[:len(x)]),x
def render(E,tr,n,seed=0): # numpy twin of the engine's synthesis, for checking
    r=np.random.default_rng(seed); N=1<<17; X=np.fft.fft(r.standard_normal(N)); f=np.fft.fftfreq(N,1/SR); W=bandwin(f)*(f>0); w=np.hanning(2*H+1)[:-1]; w/=w.sum(); y=np.zeros(n); t=np.arange(n)/H
    for b in range(NB):
        a=np.fft.ifft(X*W[b]); p=2*abs(a)**2; q=np.fft.ifft(np.fft.fft(p)*np.fft.fft(np.roll(np.pad(w,(0,N-2*H)),-H))).real; c=a.real*2/np.sqrt(np.maximum(q,1e-12)*1)
        c/=1.0; o=r.integers(N); y+=np.interp(t,np.arange(len(E)),E[:,b])*np.take(c,np.arange(o,o+n),mode='wrap')
    for s,F,A in tr:
        i=np.arange(s*H,min(n,(s+len(F)-1)*H)); 
        if len(i)<2: continue
        u=i/H-s; y[i]+=np.interp(u,np.arange(len(F)),A)*np.sin(2*np.pi*np.cumsum(np.interp(u,np.arange(len(F)),F))/SR)
    return y
def clarity(z):
    f,t,Z=stft(z,SR,nperseg=1024,noverlap=768); M=20*np.log10(abs(Z)+1e-7); q=(f>1000)&(f<9000); M=M[q]; e=M.max(0); k=e>np.percentile(e,70); return (e-np.median(M,0))[k].mean()
def score(x,y):
    L=lambda z:np.maximum(20*np.log10(envs(z)+1e-7),-75+20*np.log10(abs(x).max())); a,b=L(x),L(y[:len(x)]); return np.corrcoef(a.ravel(),b.ravel())[0,1],abs(a-b).mean(),20*np.log10(y.std()/x.std()),abs(x).max()/x.std(),abs(y).max()/y.std()

from scipy.signal import hilbert,fftconvolve,decimate
def refine(x,tr,hop,B0=380):
    """Lock onto every tracked note: shift it to 0 Hz, keep a narrow band, read its exact loudness and pitch.
    Returns notes on a finer grid and what is left of x once they are taken out."""
    x=np.r_[x,np.zeros(4096)]; out=[]; order=np.argsort([-(a**2).sum() for _,_,a in tr])
    for i in order:
        s,F,A=tr[i]; a=s*H; n=(len(F)-1)*H; b=min(len(x),a+n); 
        if b-a<4*hop: continue
        pad=1200; a0=max(0,a-pad); b0=min(len(x),b+pad); t=np.arange(a0,b0); f=np.interp((t-a)/H,np.arange(len(F)),F); near=[np.abs(np.interp((t[pad//2::256]-q[0]*H)/H,np.arange(len(q[1])),q[1],left=-9e9,right=-9e9)-f[pad//2::256]).min() for j,q in enumerate(tr) if j!=i and q[0]<s+len(F) and s<q[0]+len(q[1])]
        B=np.clip(min(near or [9e9])*.5,60,min(B0,np.median(F)*.45)); ph=2*np.pi*np.cumsum(f)/SR; z=hilbert(x[a0:b0])*np.exp(-1j*ph); L=int(SR/B*.9)|1; w=np.hanning(L+2)[1:-1]; w/=w.sum(); z=fftconvolve(z,w,'same')
        e=np.ones(len(t)); k=min(int(.004*SR),(b-a)//3); e[:max(0,a-a0)]=0; e[b-a0:]=0; e[a-a0:a-a0+k]=np.sin(np.linspace(0,np.pi/2,k))**2; e[b-a0-k:b-a0]=np.cos(np.linspace(0,np.pi/2,k))**2; z*=e; x[a0:b0]-=(z*np.exp(1j*ph)).real
        m=np.abs(z); d=np.angle(z[1:]*np.conj(z[:-1])+1e-18)*SR/2/np.pi; d=np.r_[d,0]*(m>m.max()*.004); v=np.hanning(2*hop+1)[:-1]; v/=v.sum(); mm=np.convolve(m*m,v,'same'); dd=np.convolve(d*m*m,v,'same')/(mm+1e-14); g=np.arange(a-a0,b-a0,hop); out.append((int(round(a/hop)),np.clip(f[g]+np.clip(dd[g],-B,B),30,18000),np.r_[0,np.sqrt(mm[g])[1:-1],0],0.)); G=min(len(g)-1,int(np.argmax(mm[g]))); F1=out[-1][1]; adv=2*np.pi*((F1[:G]+F1[1:G+1])/2).sum()*hop/SR; out[-1]=out[-1][:3]+(float((ph[g[G]]+np.angle(z[g[G]])+np.pi/2-adv)%(2*np.pi)),)
    return out,x[:-4096]
def modes(x,at,ln=.16,fmax=1500,K=14):
    """The ringing tones of a knock: matrix pencil on the low end from `at` on. -> [f, decay 1/s, amp, phase]"""
    q=10; y=decimate(np.r_[x,np.zeros(2000)],q,ftype='fir'); fs=SR/q; i=int(at*fs); y=y[i:i+int(ln*fs)]; n=len(y); P=n//2; Y=np.lib.stride_tricks.sliding_window_view(y,P+1); U,S,V=np.linalg.svd(Y,full_matrices=False); k=min(2*K,int((S>S[0]*.012).sum())); V=V[:k].conj().T; z=np.linalg.eigvals(np.linalg.pinv(V[:-1])@V[1:]); z=z[(np.abs(z)>.6)&(np.abs(z)<.9995)]
    if not len(z): return [],x
    Z=z[None,:]**np.arange(n)[:,None]; c,*_=np.linalg.lstsq(Z,y.astype(complex),rcond=None); out=[]; t=np.arange(int(.5*SR))/SR; w=np.zeros(len(t))
    for zz,cc in zip(z,c):
        f=np.angle(zz)*fs/2/np.pi
        if f<30 or f>fmax: continue
        d=-np.log(abs(zz))*fs; a=2*abs(cc); p=np.angle(cc)
        if d<(3 if ln>.04 else 25): continue
        out.append([f,d,a,p]); w+=a*np.exp(-d*t)*np.cos(2*np.pi*f*t+p)
    w[:22]*=np.linspace(0,1,22); a=int(at*SR); m=min(len(x)-a,len(w)); r=x.copy(); r[a:a+m]-=w[:m]
    return out,r
