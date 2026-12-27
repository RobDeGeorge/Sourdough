# browser's and desktop's sounds side by side: how loud (dB), and how loud in each band against the whole.
import numpy as np, sys, glob, os
B=[(50,150),(150,400),(400,1000),(1000,2500),(2500,6000),(6000,16000)]
def look(f):
    d=np.fromfile(f,'<f4').reshape(-1,2)[48000*3:]   # the first seconds only swell up
    m=d.mean(1); n=len(m)//4096*4096
    P=(np.abs(np.fft.rfft(m[:n].reshape(-1,4096)*np.hanning(4096)))**2).mean(0); h=np.fft.rfftfreq(4096,1/48000)
    e=[P[(h>=a)&(h<b)].sum() for a,b in B]; T=sum(e)+1e-20
    return 10*np.log10((d**2).mean()+1e-12), 20*np.log10(np.abs(d).max()+1e-9), [10*np.log10(x/T+1e-6) for x in e], 10*np.log10(((d[:,1]**2).mean()+1e-12)/((d[:,0]**2).mean()+1e-12))
print('%-14s %17s %17s %15s   %s'%('','loud web desk','peak web desk','right-left','difference per band (desk - web)'))
for f in sorted(glob.glob('web/*.f32')):
    n=os.path.basename(f); a,b=look(f),look('desk/'+n)
    print('%-14s %6.1f %6.1f %+5.1f %6.1f %6.1f %7.1f %6.1f   '%(n[:-4],a[0],b[0],b[0]-a[0],a[1],b[1],a[3],b[3])+' '.join('%+6.1f'%(y-x) if max(x,y)>-30 else '     .' for x,y in zip(a[2],b[2])))
