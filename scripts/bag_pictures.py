"""The little pictures on the page of the bag, drawn from our own models: `python3 scripts/bag_pictures.py` from the folder of the game.
No graphics card and no Blender. A new thing: a line in THINGS here, and one in src/ui/desktop/bag.rs."""
import json,struct,io,sys
import numpy as np
from PIL import Image
A='assets/things/';O='assets/bag/'
CT={5126:'f4',5123:'u2',5125:'u4',5121:'u1',5122:'i2',5120:'i1'};KN={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}
def load(p):
    f=open(A+p,'rb').read();n=struct.unpack('<I',f[12:16])[0];return json.loads(f[20:20+n]),f[28+n:]
def acc(g,b,i):
    a=g['accessors'][i];v=g['bufferViews'][a['bufferView']];t=np.dtype(CT[a['componentType']]);k=KN[a['type']];o=v.get('byteOffset',0)+a.get('byteOffset',0);st=v.get('byteStride') or t.itemsize*k
    raw=np.frombuffer(b,'u1',st*(a['count']-1)+t.itemsize*k,o)
    r=np.lib.stride_tricks.as_strided(raw,(a['count'],t.itemsize*k),(st,1)).copy().view(t).reshape(-1,k)
    return r.astype(float)/np.iinfo(t).max if a.get('normalized') else r.astype(float) if t.kind=='f' else r
def tex(g,b,m):
    p=m.get('pbrMetallicRoughness',{});c=np.array(p.get('baseColorFactor',[1,1,1,1])[:3],float);t=p.get('baseColorTexture')
    e=np.array(m.get('emissiveFactor',[0,0,0]),float)*m.get('extensions',{}).get('KHR_materials_emissive_strength',{}).get('emissiveStrength',1)
    im=None
    if t:
        tt=g['textures'][t['index']];s=tt.get('source',tt.get('extensions',{}).get('EXT_texture_webp',{}).get('source'))
        v=g['bufferViews'][g['images'][s]['bufferView']];im=np.asarray(Image.open(io.BytesIO(b[v.get('byteOffset',0):v.get('byteOffset',0)+v['byteLength']])).convert('RGB')).astype(float)/255;im=im**2.2
    return c,im,min(1,1)*np.clip(e,0,3),p.get('metallicFactor',1.0),p.get('roughnessFactor',1.0)
def render(p,names,yaw,pitch,roll,size):
    S=size*2;g,b=load(p);T=[]
    for nd in g['nodes']:
        if 'mesh' not in nd or nd['name'] not in names: continue
        q=np.array(nd.get('rotation',[0,0,0,1]),float);x,y,z,w=q;R=np.array([[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]])*np.array(nd.get('scale',[1,1,1]),float)
        for pr in g['meshes'][nd['mesh']]['primitives']:
            at=pr['attributes'];P=acc(g,b,at['POSITION'])@R.T+np.array(nd.get('translation',[0,0,0]));N=acc(g,b,at['NORMAL'])@R.T
            U=acc(g,b,at['TEXCOORD_0']) if 'TEXCOORD_0' in at else np.zeros((len(P),2));C=acc(g,b,at['COLOR_0'])[:,:3] if 'COLOR_0' in at else np.ones((len(P),3))
            I=acc(g,b,pr['indices']).reshape(-1,3).astype(int) if 'indices' in pr else np.arange(len(P)).reshape(-1,3)
            m=g['materials'][pr['material']]
            if m['name'] in('Gun_Glass','Lantern_Glass'): continue
            T.append((P,N,U,C,I,tex(g,b,m),m['name']))
    a,c,r=np.radians([yaw,pitch,roll]);Ry=np.array([[np.cos(a),0,np.sin(a)],[0,1,0],[-np.sin(a),0,np.cos(a)]]);Rx=np.array([[1,0,0],[0,np.cos(c),-np.sin(c)],[0,np.sin(c),np.cos(c)]]);Rz=np.array([[np.cos(r),-np.sin(r),0],[np.sin(r),np.cos(r),0],[0,0,1]]);M=Rz@Rx@Ry
    al=np.concatenate([t[0]@M.T for t in T]);lo,hi=al.min(0),al.max(0);k=S*.86/max((hi-lo)[:2]);mid=(lo+hi)/2
    Z=np.full((S,S),-1e9);img=np.zeros((S,S,3));mask=np.zeros((S,S),bool)
    L1=np.array([-.5,.75,.55]);L1/=np.linalg.norm(L1);L2=np.array([.8,.1,.35]);L2/=np.linalg.norm(L2);H=L1+np.array([0,0,1]);H/=np.linalg.norm(H)
    for P,N,U,C,I,(base,im,em,met,ro),name in T:
        V=(P@M.T-mid)*k;V[:,0]+=S/2;V[:,1]=S/2-V[:,1];n=N@M.T;n/=np.linalg.norm(n,axis=1,keepdims=True)+1e-9
        for t in I:
            v=V[t];x0,y0=np.floor(v[:,:2].min(0)).astype(int);x1,y1=np.ceil(v[:,:2].max(0)).astype(int);x0,y0=max(x0,0),max(y0,0);x1,y1=min(x1,S-1),min(y1,S-1)
            if x1<x0 or y1<y0: continue
            d=(v[1,0]-v[0,0])*(v[2,1]-v[0,1])-(v[2,0]-v[0,0])*(v[1,1]-v[0,1])
            if abs(d)<1e-9: continue
            X,Y=np.meshgrid(np.arange(x0,x1+1)+.5,np.arange(y0,y1+1)+.5)
            u=((X-v[0,0])*(v[2,1]-v[0,1])-(v[2,0]-v[0,0])*(Y-v[0,1]))/d;w=((v[1,0]-v[0,0])*(Y-v[0,1])-(X-v[0,0])*(v[1,1]-v[0,1]))/d
            ins=(u>=-1e-6)&(w>=-1e-6)&(u+w<=1+1e-6)
            if not ins.any(): continue
            z=v[0,2]+u*(v[1,2]-v[0,2])+w*(v[2,2]-v[0,2]);sub=Z[y0:y1+1,x0:x1+1];ok=ins&(z>sub)
            if not ok.any(): continue
            sub[ok]=z[ok];uu,ww=u[ok][:,None],w[ok][:,None];mix=lambda Q:Q[t[0]]*(1-uu-ww)+Q[t[1]]*uu+Q[t[2]]*ww
            nn=mix(n);nn/=np.linalg.norm(nn,axis=1,keepdims=True)+1e-9;nn[nn[:,2]<0]*=-1
            col=base*np.ones((len(nn),3))
            if im is not None:
                q=mix(U)%1.0;col=col*im[(q[:,1]*im.shape[0]).astype(int)%im.shape[0],(q[:,0]*im.shape[1]).astype(int)%im.shape[1]]
            col=col*np.clip(mix(C),.25,1)
            li=.22+.95*np.clip(nn@L1,0,1)+.35*np.clip(nn@L2,0,1);sp=np.clip(nn@H,0,1)**(12 if met>.4 else 24)*(.55 if met>.4 else .10)
            out=col*li[:,None]*np.array([1.06,1,.92])+sp[:,None]*(col*.6+.25 if met>.4 else .5)+em*.9
            img[y0:y1+1,x0:x1+1][ok]=out;mask[y0:y1+1,x0:x1+1][ok]=True
    img=1-np.exp(-img*1.9);rgba=np.dstack([np.clip(img,0,1)**(1/2.2),mask]);return Image.fromarray((rgba*255).astype('u1'),'RGBA').resize((size,size),Image.LANCZOS)
# file, the nodes that belong to it, and how it is turned: yaw, pitch, roll
THINGS={'Sword':('sword.glb',['Sword'],25,0,-45),'Axe':('axe.glb',['Axe'],25,0,-45),'Hammer':('hammer.glb',['Hammer'],25,0,-45),
    'Portal_Gun':('portal-gun.glb',['Portal_Gun','Portal_Moon_A','Portal_Moon_B'],62,14,0),'Laser_Rifle':('laser-rifle.glb',['Laser_Rifle'],82,8,-38),
    'Hop_Glass':('hop-glass.glb',['Hop_Glass','Hop_Glass_Swirl'],25,28,18)}
if __name__=='__main__':
    for name,(file,nodes,*turned) in THINGS.items():
        if len(sys.argv)<2 or name in sys.argv[1:]: render(file,nodes,*turned,256).save(O+name+'.png',optimize=True); print(name)
