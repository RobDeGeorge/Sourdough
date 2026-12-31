"""python3 aged.py <who folder>: forty years more for a head, after neck.py: heavier brow, hollow temples and cheeks, larger ears with longer lobes, a nose a little less far out, slack under the jaw.
Lids and the inside of the mouth stay where they are, so the face's movements stay true. Always begins from the untouched copies *-before-age.npz."""
import sys,os,shutil,numpy as np
d=sys.argv[1]; s=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1)); mm=.001
def hill(P,c,r):          # soft round hill on both sides of the face, 1 in the middle
    q=np.c_[np.abs(P[:,0]),P[:,1],P[:,2]]; e=(((q-np.array(c))/np.array(r))**2).sum(1); return np.exp(-e)
def move(P):
    x,y,z=P.T; a=np.abs(x); sg=np.sign(x); D=np.zeros_like(P); eye=np.sqrt(((a-.0303)/.021)**2+((y-1.604)/.0125)**2+((z+.066)/.03)**2); lids=s(.95,1.35,eye); lips=1-s(1.549,1.541,y)*s(.036,.028,a)*s(-.055,-.065,z)
    b=hill(P,(.028,1.6255,-.078),(.019,.0075,.02))*lids; D[:,2]-=2.8*mm*b; D[:,1]-=1.6*mm*b                               # brow, forward and down
    b=hill(P,(.043,1.6165,-.066),(.010,.0065,.02))*lids; D[:,2]-=1.4*mm*b; D[:,1]-=1.8*mm*b                                # its outer end hangs
    b=hill(P,(.062,1.632,-.040),(.03,.017,.020)); D[:,0]-=sg*3.0*mm*b                                                    # temples
    b=hill(P,(.052,1.552,-.040),(.03,.014,.020))*lips; D[:,0]-=sg*3.4*mm*b; D[:,2]+=1.4*mm*b                             # cheeks
    b=hill(P,(.050,1.580,-.058),(.016,.007,.02))*lids; D[:,0]+=sg*1.0*mm*b; D[:,2]-=1.2*mm*b                               # cheekbones
    b=hill(P,(.040,1.520,-.050),(.012,.010,.022))*lips; D[:,1]-=2.2*mm*b; D[:,0]+=sg*1.0*mm*b                             # jowls
    b=hill(P,(.030,1.5868,-.077),(.013,.0042,.02))*lids; D[:,2]-=1.5*mm*b; D[:,1]-=.5*mm*b                                 # bags under the eyes
    b=hill(P,(.031,1.5800,-.076),(.014,.0030,.02)); D[:,2]+=.7*mm*b                                                      # and the furrow below them
    b=hill(P,(.0245,1.5315,-.080),(.0085,.0070,.025)); D[:,1]-=1.4*mm*b                                                  # corners of the mouth, both lips alike
    n=s(-.084,-.104,z)*s(1.541,1.549,y)*s(1.606,1.585,y); D[:,2]+=n*(-z-.084).clip(0)*.17                                  # nose
    e=s(.064,.071,a)*s(1.528,1.540,y)*s(1.612,1.600,y)*s(-.012,-.002,z)*s(.060,.050,z); o=np.c_[sg*.068,np.full(len(P),1.572),np.full(len(P),.018)]
    D+=e[:,None]*(P-o)*np.array([.06,.13,.10]); D[:,1]-=e*1.8*mm*s(1.560,1.546,y)                                        # ears, lobes
    b=np.exp(-(x/.022)**2)*s(1.515,1.500,y)*s(1.455,1.480,y)*s(-.03,-.06,z); D[:,2]-=2.0*mm*b                              # under the chin
    return P+D
def normals(P,F):
    n=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); _,i=np.unique(P.round(6),axis=0,return_inverse=True); i=i.ravel(); M=np.zeros((i.max()+1,3)); [np.add.at(M,i[F[:,k]],n) for k in range(3)]; M=M[i]; return M/np.maximum(np.linalg.norm(M,axis=1,keepdims=True),1e-12)
if __name__=='__main__':
    for f in('suit.npz','bent.npz','shapes/views-head.npz'):
        f=f'{d}/{f}'; b=f.replace('.npz','-before-age.npz'); os.path.exists(b) or shutil.copy2(f,b); z=dict(np.load(b)); P=z['P'].astype(float); Q=move(P); z['P']=Q.astype(z['P'].dtype); F=z['F']; A,C=normals(P,F),normals(Q,F)
        if 'N' in z: N=z['N'].astype(float); N[:len(A)]+=C-A; z['N']=(N/np.maximum(np.linalg.norm(N,axis=1,keepdims=True),1e-12)).astype(z['N'].dtype)
        g=np.linalg.norm(Q-P,axis=1); fn=lambda V:np.cross(V[F[:,1]]-V[F[:,0]],V[F[:,2]]-V[F[:,0]]); a,c=fn(P),fn(Q); over=((a*c).sum(1)<0)&(np.linalg.norm(a,axis=1)>1e-9); np.savez(f,**z); print(f,'moved',(g>1e-5).sum(),'most mm',(g.max()*1e3).round(1),'turned over',over.sum())
