# Prepares the water and mud steps for build.py: the same loudness for all, and only the step itself
import numpy as np,wave,glob
for f in sorted(glob.glob('mw/w/*.wav')+glob.glob('mw/mud/*.wav')):
    w=wave.open(f); x=np.frombuffer(w.readframes(10**9),'<i2')/32768; n=1323
    e=np.sqrt(np.convolve(x*x,np.ones(n)/n,'same')); x=x*(.16/e.max()); e*=.16/e.max()
    on=np.flatnonzero(e>.16*10**(-30/20)); a=max(0,on[0]-300); x=x[a:]; e=e[a:]
    if 'river' in f: # the river itself runs on behind the steps: let it go as the step fades
        fl=np.percentile(e,8); g=np.clip((e-fl)/(e+1e-9),0,1)**.7; g=np.convolve(g,np.hanning(2205)/np.hanning(2205).sum(),'same'); x=x*g
    x=x*min(1,.98/abs(x).max()); o=wave.open('mw/n/'+f.split('/')[-1],'w'); o.setparams((1,2,44100,0,'NONE','')); o.writeframes((x*32767).astype('<i2').tobytes())
