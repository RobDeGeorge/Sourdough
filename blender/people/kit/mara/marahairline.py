"""python3 marahairline.py <masks folder>: Mara's hair begins some 8 mm lower at forehead and temples, and unevenly; mara-c.png -> mara-h-c.png (and -d)"""
import sys,shutil,numpy as np; from PIL import Image,ImageFilter
d=sys.argv[1]; im=Image.open(d+'/mara-c.png'); a=np.asarray(im).copy(); H,W=a.shape[:2]; blur=lambda x,s:np.fft.irfft2(np.fft.rfft2(np.pad(x,64,mode='edge'))*np.exp(-2*(np.pi*s)**2*(np.fft.fftfreq(H+128)[:,None]**2+np.fft.rfftfreq(W+128)[None]**2)),(H+128,W+128))[64:-64,64:-64]; S=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
r=np.random.default_rng(9); n=sum(k*(lambda q:q/q.std())(blur(r.normal(0,1,(H,W)),s)) for s,k in((18,.5),(6,.5),(2.2,.35))); v=np.arange(H)[:,None]/H; u=np.abs(np.arange(W)[None]/W-.5)
where=S(.42,.36,v)*S(.30,.25,u); h=a[...,1]/255.; soft=blur(h,16); more=S(.09,.30,soft+.045*n)*where
new=np.maximum(h,more*.95); print('hair on share of picture',(h>.3).mean().round(4),'->',(new>.3).mean().round(4)); mid=W//2; print('hairline row at the middle',[int(np.argmax(x[:,mid]<.3)) for x in(h,new)],'at u .35',[int(np.argmax(x[:,int(W*.35)]<.3)) for x in(h,new)],'one row is about',round(300/H,2),'mm')
a[...,1]=(new*255).round(); Image.fromarray(a,im.mode).save(d+'/mara-h-c.png'); shutil.copy2(d+'/mara-d.png',d+'/mara-h-d.png')
