"""python3 capfit.py <who> <folder with real/ and final/>: the knitted cap drawn down onto the skull. Seen from the middle of the head every point keeps its way round and its row; the rim comes down, and all of it lies CLOSER to the skin (ears left out). -> clothes/<who>-Hat_Beanie.npz, hair/give- and far-<who>.npz"""
import sys,numpy as np
w=sys.argv[1]; L=sys.argv[2].rstrip('/')+'/'; s=np.load(L+f'real/lids/suit-{w}.npz'); c=dict(np.load(L+f'final/clothes/{w}-Hat_Beanie.npz')); X=c['P'].astype(float); F=c['F']
S=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1)); FRONT,SIDE,BACK=1.6315,1.6185,1.5880; CLOSER=.0078 if w=='fisher' else .0055
P=s['P']; P=P[(P[:,1]>1.57)&~((np.abs(P[:,0])>.0772)&(P[:,1]<1.628))&~((P[:,2]<-.02)&(P[:,1]<1.612))]; top=P[P[:,1]>1.65]; mid=np.array((0,1.61,(top[:,2].min()+top[:,2].max())/2)); Q=P-mid; far=np.linalg.norm(Q,axis=1); U=Q/far[:,None]
def skull(D,a=.988): return np.concatenate([(lambda k:(k*far[None]).sum(1)/np.maximum(k.sum(1),1e-9))(np.clip(d@U.T-a,0,None)**2) for d in np.array_split(D,40)])
V=X-mid; r=np.linalg.norm(V,axis=1); D=V/r[:,None]; az=np.arctan2(V[:,0],-V[:,2]); el=np.arcsin(D[:,1]); lift=r-skull(D); print(w,'off the skull now mm',np.percentile(lift*1e3,[0,5,50,95,100]).round(1))
rim=np.array([el[np.abs((az-a+np.pi)%(2*np.pi)-np.pi)<.05].min() for a in np.linspace(-np.pi,np.pi,181)]); e0=np.interp(az,np.linspace(-np.pi,np.pi,181),rim); u=np.clip((el-e0)/(np.pi/2-e0),0,1)
ah=np.cos(az); low=np.where(ah>0,SIDE+(FRONT-SIDE)*np.abs(ah)**2,SIDE+(BACK-SIDE)*np.abs(ah)**1.5)
e1=np.arctan2(low-mid[1],.088)
for _ in range(6): d=np.stack([np.cos(e1)*np.sin(az),np.sin(e1),-np.cos(e1)*np.cos(az)],1); rr=skull(d)+.004; e1=np.arcsin(np.clip((low-mid[1])/rr,-.9,.9))
e=e1+(np.pi/2-e1)*u; d=np.stack([np.cos(e)*np.sin(az),np.sin(e),-np.cos(e)*np.cos(az)],1); new=np.maximum(lift-CLOSER,.0036); Y=mid+d*(skull(d)+new)[:,None]
g=np.cross(Y[F[:,1]]-Y[F[:,0]],Y[F[:,2]]-Y[F[:,0]]); one,bk=np.unique(X.round(6),axis=0,return_inverse=True); bk=bk.ravel(); N=np.zeros((len(one),3)); [np.add.at(N,bk[F[:,i]],g) for i in range(3)]; N=N[bk]; N/=np.linalg.norm(N,axis=1)[:,None]+1e-15
if (N*c['N']).sum()<0: N=-N
c['P'],c['N']=Y.astype(c['P'].dtype),N.astype(c['N'].dtype); np.savez(f'clothes/{w}-Hat_Beanie.npz',**c); print('off the skull after mm',np.percentile(new*1e3,[0,5,50,95,100]).round(1),'top',X[:,1].max().round(3),'->',Y[:,1].max().round(3),'width',np.ptp(X[:,0]).round(3),'->',np.ptp(Y[:,0]).round(3))
for n,m in (('front',(np.abs(Y[:,0])<.02)&(Y[:,2]<-.03)),('side',(np.abs(Y[:,2]-.02)<.02)&(np.abs(Y[:,0])>.05)),('back',(np.abs(Y[:,0])<.02)&(Y[:,2]>.05))): print(' rim',n,X[m][:,1].min().round(4),'->',Y[m][:,1].min().round(4))
# skin that would look through: farther from the middle than the cap there, above the rim
K=s['P'][(s['P'][:,1]>1.60)]; v=K-mid; rk=np.linalg.norm(v,axis=1); dk=v/rk[:,None]; ak=np.arctan2(v[:,0],-v[:,2]); lk=np.interp(ak,np.linspace(-np.pi,np.pi,181),np.array([np.interp(a,az[np.argsort(az)],e1[np.argsort(az)]) for a in np.linspace(-np.pi,np.pi,181)])); up=np.arcsin(dk[:,1])>lk+.03; yv=Y-mid; yr=np.linalg.norm(yv,axis=1); yd=yv/yr[:,None]; near=(dk[up]@yd.T); hat=np.where(near>.9985,yr[None],0).max(1); print(' skin points under the cap',up.sum(),'looking through',int(((rk[up]>hat-.001)&(hat>0)).sum()))
# hair: what is under the cap goes, cut at the rim
def inside(P,more=.003):
    v=P-mid; a=np.arctan2(v[:,0],-v[:,2]); o=np.argsort(az); return P[:,1]>np.interp(a,az[o],low[o])+more
def trim(z,p,names):
    F=z[p+'F']; keep=~inside(z[p+'P'])[F].any(1); use,k=np.unique(F[keep],return_inverse=True); out={q:z[q][use] for q in names if q in z}; out[p+'F']=k.reshape(-1,3); print(' hair',p or 'strips',len(F),'->',keep.sum()); return out
h=dict(np.load(L+f'final/hair/give-{w}.npz')); o=dict(names=h['names']); o|=trim(h,'',[k for k in h if not k.startswith('shadow_') and k not in('F','names')]); o|=trim(h,'shadow_',[k for k in h if k.startswith('shadow_') and k!='shadow_F']); np.savez_compressed(f'hair/give-{w}.npz',**o)
f=dict(np.load(L+f'final/hair/far-{w}.npz')); np.savez_compressed(f'hair/far-{w}.npz',**trim(f,'',[k for k in f if k!='F']))
