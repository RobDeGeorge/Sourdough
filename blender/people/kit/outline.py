"""python3 -B bodies.py <out.png> [top]: the new shape tried on the clothes as they were cut, before it goes into kit.rs (Goes::dress)."""
import sys,numpy as np; out=sys.argv[1]; top=sys.argv[2] if len(sys.argv)>2 else 'Top_Gansey'; sys.argv=sys.argv[:1]; sys.path.insert(0,'.'); import layersof
from PIL import Image
src=open('page/lay.py').read(); i=src.index('def raster'); exec(src[i:src.index('def soft(')])
sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1)); bell=lambda y,c,lo,hi:np.exp(-((y-c)/np.where(y<c,lo,hi))**2)
def warp(P,arm,broad=0,level=0,waist=0,legs=0,trim=0):
    x,y,z=P.T; T=1-arm; s=np.sign(x)
    # the hem: what stands off further than the trousers comes nearer to them, in its order
    hx,hz=np.interp(y,(.84,.90,1.0),(.172,.168,.160)),np.interp(y,(.84,.90,1.0),(.120,.120,.112)); q=np.hypot(x/hx,z/hz)+1e-9; on=min(trim,1)*T*sm(.80,.87,y)*sm(1.08,.98,y); near=np.where(q>1,(1+(q-1)*.35)/q,1); near=1+(near-1)*on; x,z=x*near,z*near
    k=sm(.78,.89,y)*T+arm; ax=np.interp(y,(.09,.5,.885),(.110,.105,.088))*s; az=np.interp(y,(.09,.5,.885),(-.01,.01,-.005))
    w=waist*bell(y,1.09,.13,.14); h=trim*bell(y,.89,.09,.10); fx=1-T*(w*.18+h*.10); fz=1-T*(w*.10+h*np.where(z>0,.20,.10))
    leg=1-trim*np.interp(y,(.10,.22,.36,.45,.53,.64,.80),(0,.10,.17,.15,.20,.15,.11)); X=k*(x*fx)+(1-k)*(ax+(x-ax)*leg); Z=k*(z*fz)+(1-k)*(az+(z-az)*leg)
    bx=np.interp(y,(.883,1.103,1.345),(.421,.306,.165))*s; bz=np.interp(y,(.883,1.103,1.345),(.003,-.022,-.016)); thin=trim*.14*arm*sm(.93,1.0,y)*sm(1.36,1.26,y); X-=thin*(x-bx); Z-=thin*(z-bz)
    X+=s*broad*.034*(arm+T*sm(.04,.165,abs(x))*sm(1.06,1.32,y)); Y=y+level*.024*(arm+T*sm(.075,.165,abs(x))*sm(1.24,1.35,y))
    up=lambda y:legs*(.055*np.clip((y-.10)/.785,0,1)-.015*np.clip((y-.93)/.41,0,1)); Y+=T*up(y)+arm*up(1.345); return np.c_[X,Y,Z]
g,A=layersof.load('page/wardrobe-next54.glb'); M={m['name']:m['primitives'][0] for m in g['meshes']}; nm=[g['nodes'][j]['name'] for j in g['skins'][0]['joints']]; isarm=np.array([n.startswith(('upper','fore','hand')) for n in nm])
def who(**k):
    o=[]
    for n,c in (('Bottom_Work_Under',(.62,.45,.14)),('Bottom_Work_Cuffs',(.62,.45,.14)),('Feet_Laced_Under',(.3,.2,.14)),(top,(.55,.12,.12)),('Hand_Bare_L',(.7,.5,.4)),('Hand_Bare_R',(.7,.5,.4))):
        a=M[n]['attributes']; P=A(a['POSITION']).astype(float); W=A(a['WEIGHTS_0']).astype(float); arm=(W*isarm[A(a['JOINTS_0'])]).sum(1); o.append((warp(P,arm,**k),A(M[n]['indices']).reshape(-1,3).astype(int),c))
    u=np.linspace(0,2*np.pi,25); v=np.linspace(0,np.pi,13); U,V=np.meshgrid(u,v); H=np.c_[(.079*np.sin(V)*np.cos(U)).ravel(),1.615+(.122*np.cos(V)).ravel(),(.1*np.sin(V)*np.sin(U)).ravel()]; f=np.array([(i*25+j,i*25+j+1,i*25+25+j) for i in range(12) for j in range(24)]+[(i*25+j+1,i*25+26+j,i*25+25+j) for i in range(12) for j in range(24)]); H[:,1]+=warp(np.array([[0,1.47,0]]),np.zeros(1),**k)[0,1]-1.47; o.append((H,f,(.7,.5,.4))); return o
KIND=[('today',{}),('lean',dict(broad=.35,level=.7,waist=.5,legs=1,trim=1.1)),('athletic',dict(broad=.9,level=1,waist=.8,legs=.9,trim=.9)),('strong',dict(broad=1.4,level=1,waist=.9,legs=.8,trim=.7)),('broad',dict(broad=1.7,level=.9,waist=.35,legs=.5,trim=.5)),('curvy',dict(broad=.5,level=1,waist=1.3,legs=1,trim=.6))]
if __name__=='__main__':
    rows=[]
    for yaw in (0,np.pi/2,np.pi):
        row=[]
        for n,k in KIND:
            G=who(**k); P=np.concatenate([q[0] for q in G]); off=np.cumsum([0]+[len(q[0]) for q in G]); F=np.concatenate([q[1]+o for q,o in zip(G,off)]); C=np.concatenate([np.tile(q[2],(len(q[0]),1)) for q in G]); fn=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); _,s=np.unique(P.round(4),axis=0,return_inverse=True); s=s.ravel(); N=np.zeros((s.max()+1,3)); [np.add.at(N,s[F[:,i]],fn) for i in range(3)]; N=N[s]; N/=np.linalg.norm(N,axis=1)[:,None]+1e-12
            c,sn=np.cos(yaw),np.sin(yaw); H,Wd=620,330; x,z=P[:,0]*c+P[:,2]*sn,-P[:,0]*sn+P[:,2]*c; px=np.c_[Wd/2-x/1.85*H,H-12-P[:,1]/1.85*H]; idx,b,*_=raster(px[F],H,Wd,z[F]); on=idx>=0; t=F[idx[on]]; bb=b[on][...,None]; n_=(N[t]*bb).sum(1); n_/=np.linalg.norm(n_,axis=1)[:,None]+1e-9; l=np.array([.5*c+.4*sn,.6,.5*sn-.4*c]); I=np.full((H,Wd,3),.5); I[on]=(C[t]*bb).sum(1)*(.4+.75*np.clip(n_@l,0,1))[:,None]; row.append(np.clip(I,0,1))
        rows.append(np.hstack(row))
    Image.fromarray((np.vstack(rows)*255).astype('u1')).save(out)
