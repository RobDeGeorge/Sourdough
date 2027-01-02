# python3 collarcolor.py wardrobe.glb : the inside of the oilskin's stand collar is oilskin too, darker, and takes the chosen color
import sys,json,struct,numpy as np
p=sys.argv[1]; b=bytearray(open(p,'rb').read()); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]); o=28+n
a=next(m for m in j['meshes'] if m['name']=='Top_Oilskin')['primitives'][0]['attributes']
def view(k,t,c):
    x=j['accessors'][a[k]]; v=j['bufferViews'][x['bufferView']]; w=np.dtype(t).itemsize*c; st=v.get('byteStride',w); return np.ndarray((x['count'],c),t,b,o+v.get('byteOffset',0)+x.get('byteOffset',0),(st,np.dtype(t).itemsize))
P,C,D=view('POSITION','<f4',3),view('COLOR_0','<u2',4),view('TEXCOORD_0','<f4',2)
near=(P[:,1]>1.405)&(np.hypot(P[:,0],P[:,2])<.15); gray=near&(C[:,2]>C[:,0]*.45)&(C[:,0]>5000); gold=near&(C[:,2]<C[:,0]*.2)&(C[:,3]<30000)
print('gray',gray.sum(),'gold',gold.sum(),'y from',P[gray,1].min()); G=np.where(gold)[0]
for i in np.where(gray)[0]:
    k=G[np.argsort(((P[G]-P[i])**2).sum(1))[:8]]; C[i,:3]=(C[k,:3].mean(0)*.5).astype('<u2'); C[i,3]=45000; D[i]=D[k].mean(0)
open(p,'wb').write(b)
