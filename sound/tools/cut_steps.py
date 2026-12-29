"""Cuts recordings of walking into single steps for build.py. Run beside the folder fs/ (recordings in fs/d, steps to fs/n)."""
import numpy as np,wave,os,glob
from scipy.signal import butter,sosfiltfilt,find_peaks,stft,istft
from scipy.ndimage import uniform_filter,percentile_filter
def read(f):
    w=wave.open(f); return np.frombuffer(w.readframes(10**9),'<i2').reshape(-1,w.getnchannels()).mean(1)/32768,w.getframerate()
def cut(f,gap=.4,pre=.22): # from the lull before the loudest moment to the lull before the next step
    x,sr=read(f); x=sosfiltfilt(butter(2,90,'high',fs=sr,output='sos'),x[:70*sr]); h=441; e=np.sqrt((x[:len(x)//h*h].reshape(-1,h)**2).mean(1)); s=np.convolve(e,np.hanning(25)/12.5,'same'); d=20*np.log10(s+1e-6)
    pk,_=find_peaks(d,distance=int(gap*100),prominence=6,height=np.percentile(d,97)-13); fl=np.percentile(d,5); out=[]
    v=[0]+[a+int(np.argmin(d[a:b])) for a,b in zip(pk,pk[1:])]+[len(d)-1]
    for p,a,b in zip(pk,v,v[1:]):
        a=max(a,p-int(pre*100)); q=np.flatnonzero(d[a:p+1]<d[p]-26); a+=q[-1] if len(q) else 0
        q=np.flatnonzero(d[p:b]<max(fl+4,d[p]-34)); b=min(p+(q[0] if len(q) else b-p),a+85)
        if b-p<8 or d[p]-fl<18: continue
        z=x[a*h:b*h].copy(); g=min(300,len(z)//8); m=min(len(z)//4,2600); z[:g]*=np.linspace(0,1,g); z[-m:]*=np.cos(np.linspace(0,np.pi/2,m))**2; out.append(z)
    return out
def same(a,b): # some recordings are loops: the very same step again
    n=8192; A,B=(np.fft.rfft(np.r_[z[:44100],np.zeros(88200-min(len(z),44100))]) for z in (a,b)); c=np.fft.irfft(A*np.conj(B)); return abs(c).max()/np.sqrt((a**2).sum()*(b**2).sum())>.6
def clean(x,sr): # takes out the wind and hiss that never stop, leaving what stands above them
    x=sosfiltfilt(butter(4,130,'high',fs=sr,output='sos'),x); _,_,Z=stft(x,sr,nperseg=1024,noverlap=768); P=uniform_filter(abs(Z)**2,(3,3)); q=P[:,::8]
    N=np.repeat(percentile_filter(q,30,size=(1,501)),8,axis=1)[:,:P.shape[1]]*1.5; G=np.clip(1-2.5*N/(P+1e-20),0,1)**.5; return istft(Z*uniform_filter(G,(3,3)),sr,nperseg=1024,noverlap=768)[1][:len(x)]
def whole(f): # steps in two parts: the boot lands, and a moment later the mud gives way. Cut in the quietest moment between steps
    x,sr=read(f); x=clean(x,sr); h=441; e=np.sqrt((x[:len(x)//h*h].reshape(-1,h)**2).mean(1)); d=20*np.log10(np.convolve(e,np.hanning(35)/17.5,'same')+1e-6); out=[]
    pk,_=find_peaks(d,distance=45,prominence=5,height=np.percentile(d,97)-16); v=[0]+[a+int(np.argmin(d[a:b])) for a,b in zip(pk,pk[1:])]+[len(d)-1]; D=20*np.log10(np.convolve(e,np.hanning(5)/2,'same')+1e-6)
    for p,a,b in zip(pk,v,v[1:]):
        a=max(a,p-34); b=min(b,p+42); t=D[a:b].max(); on=np.flatnonzero(D[a:b]>t-24)
        if d[p]-max(d[a],d[b])<9 or len(on)<8: continue # runs into its neighbours
        b=min(b,a+on[-1]+4); a=max(a,a+on[0]-1); z=x[a*h:b*h].copy(); g=min(200,len(z)//8); m=min(len(z)//4,2200); z[:g]*=np.linspace(0,1,g); z[-m:]*=np.cos(np.linspace(0,np.pi/2,m))**2; out.append(z)
    return out
if __name__=='__main__':
    os.makedirs('fs/n',exist_ok=True); [os.remove(f) for f in glob.glob('fs/n/*.wav')]
    for name,i,n in (('wade',861369,14),('stomp',861370,10),('splash',265582,16),('mud',660693,24),('suck',167927,14)):
        U=[]
        for z in (whole if name=='mud' else cut)(f'fs/d/{i}.wav'):
            if not any(same(z,u) for u in U): U.append(z)
        L=np.array([np.sqrt(np.convolve(z*z,np.ones(1323)/1323,'same').max()) for z in U]); k=np.sort(np.argsort(abs(np.log(L/np.median(L))),kind='stable')[:n]) # the most usual ones
        for j,q in enumerate(k): z=U[q]*.12/np.median(L); z=z*min(1,.95/abs(z).max()); o=wave.open(f'fs/n/{name}_{j:02d}.wav','w'); o.setparams((1,2,44100,0,'NONE','')); o.writeframes((z*32767).astype('<i2').tobytes())
        print(name,len(U),'different steps, kept',len(k),'length %.2f'%np.mean([len(U[q])/44100 for q in k]))
