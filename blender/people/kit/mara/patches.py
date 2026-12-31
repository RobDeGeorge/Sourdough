"""python3 patches.py <who folder> [how much=.55]: broad patches of color around the eyes and the nose (blue, violet, orange) go back by that share toward the color of the skin round about. Brightness, freckles and folds stay.
Begins from skin-before-patches.png, so it can be run again."""
import sys,os,shutil,numpy as np; from PIL import Image
d=sys.argv[1]; much=float(sys.argv[2]) if len(sys.argv)>2 else .55; f=d+'/skin/skin.png'; o=d+'/skin/skin-before-patches.png'; os.path.exists(o) or shutil.copy2(f,o)
z=np.load(d+'/skin/where.npz'); X,on=z['X'],z['on']>0; x,y,q=np.abs(X[...,0]),X[...,1],X[...,2]; s=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1)); a=np.asarray(Image.open(o).convert('RGB')).astype(float)/255; l=np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)+1e-4
fy,fx=np.meshgrid(np.fft.fftfreq(a.shape[0]),np.fft.rfftfreq(a.shape[1]),indexing='ij'); g=lambda v,r:np.fft.irfft2(np.fft.rfft2(v)*np.exp(-2*(np.pi*r)**2*(fx**2+fy**2)),s=v.shape)
where=on*s(.062,.046,x)*s(1.546,1.552,y)*s(1.640,1.626,y)*s(-.035,-.055,q); lum=(l*[.2126,.7152,.0722]).sum(-1); face=on*(x<.065)*(y>1.548)*(y<1.66)*(q<-.03)*1.
out=l.copy()
for c in range(3):
    r=np.log(l[...,c]/lum); near=g(r*face,7)/np.maximum(g(face,7),.02); wide=(g(r*face,60)/np.maximum(g(face,60),.02)); out[...,c]=l[...,c]*np.exp(-much*(near-wide)*where)
out*=(lum/np.maximum((out*[.2126,.7152,.0722]).sum(-1),1e-4))[...,None]; e=np.where(out<=.0031308,out*12.92,1.055*np.clip(out,1e-9,None)**(1/2.4)-.055); Image.fromarray((e.clip(0,1)*255).round().astype('u1')).save(f); print('changed dots',int((np.abs(e-a).max(-1)>.01).sum()),'most',round(float(np.abs(e-a).max()),3))
