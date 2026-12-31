"""python3 neck.py <who folder> <share slimmer> <nape m>: slims the neck between jaw and collar and fills the hollow under the skull; suit.npz, bent.npz and views-head.npz alike.
Always begins from the untouched copies *-before-neck.npz, so it can be run again. Jaw, ears and the seam to the body stay."""
import sys,os,shutil,numpy as np
d,share,nape=sys.argv[1],float(sys.argv[2]),float(sys.argv[3]); s=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
def move(P):
    x,y,z=P.T; mid=.030+(1.50-y)*.35      # the neck leans forward
    top=1.500+.075*s(-.03,.05,z)          # in front it ends under the jaw, behind at the skull
    w=s(1.435,1.475,y)*(1-s(top-.022,top+.012,y)); w*=1-s(.085,.125,np.abs(x))
    Q=P.copy(); Q[:,0]=x*(1-share*w); Q[:,2]=z-(z-mid)*share*.6*w*s(mid+.01,mid-.02,z)
    b=s(.035,.065,z)*np.exp(-((y-1.525)/.026)**2)*(1-s(.035,.065,np.abs(x))); Q[:,2]+=nape*b
    return Q
def normals(P,F):
    n=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); N=np.zeros_like(P); [np.add.at(N,F[:,i],n) for i in range(3)]
    _,i=np.unique(P.round(6),axis=0,return_inverse=True); i=i.ravel(); M=np.zeros((i.max()+1,3)); np.add.at(M,i,N); M=M[i]; return M/np.maximum(np.linalg.norm(M,axis=1,keepdims=True),1e-12)
for f in('suit.npz','bent.npz','shapes/views-head.npz'):
    f=f'{d}/{f}'; b=f.replace('.npz','-before-neck.npz'); os.path.exists(b) or shutil.copy2(f,b); z=dict(np.load(b)); t=z['P'].dtype; P=z['P'].astype(float); Q=move(P); z['P']=Q.astype(t)
    if 'N' in z:
        a,c=normals(P,z['F']),normals(Q,z['F']); m=np.linalg.norm(Q-P,axis=1)>1e-6; near=np.zeros(len(P),bool); near[np.unique(z['F'][m[z['F']].any(1)])]=1; N=z['N'].astype(float); N[near]+=(c-a)[near]; N/=np.maximum(np.linalg.norm(N,axis=1,keepdims=True),1e-12); z['N']=N.astype(z['N'].dtype)
    np.savez(f,**z); g=np.linalg.norm(Q-P,axis=1); print(f,'moved',(g>1e-5).sum(),'most mm',(g.max()*1000).round(1))
    for y in(1.42,1.44,1.46,1.48,1.50,1.52,1.54,1.56): k=(np.abs(P[:,1]-y)<.006)&(np.abs(P[:,0])<.12); f.endswith('suit.npz') and print(y,'half width',np.abs(P[k,0]).max().round(4),'->',np.abs(Q[k,0]).max().round(4),'back',P[k,2].max().round(4),'->',Q[k,2].max().round(4))
