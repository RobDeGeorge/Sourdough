"""python3 capglb.py <who> <people folder> <out folder> <folder with real/ and final/>: the cap in the finished islander-<who>*.glb drawn down onto the skull (capfit.py says how), hair above its rim left out. Everything else in the files stays."""
import sys,io,json,struct,contextlib,numpy as np
who,src,out,light=sys.argv[1:5]; sys.argv=['capfit.py',who,light]
with contextlib.redirect_stdout(io.StringIO()): exec(open('capfit.py').read())
order=np.argsort(az); AZ,E0,E1,LOW=az[order],e0[order],e1[order],low[order]; per=lambda a,v:np.interp(a,AZ,v); w=who
def move(Pt,Nn=None):
    v=Pt-mid; r=np.linalg.norm(v,axis=1); D=v/r[:,None]; a=np.arctan2(v[:,0],-v[:,2]); el_=np.arcsin(D[:,1]); l=r-skull(D); o,n=per(a,E0),per(a,E1); u_=np.clip((el_-o)/(np.pi/2-o),0,1); e_=n+(np.pi/2-n)*u_; d_=np.stack([np.cos(e_)*np.sin(a),np.sin(e_),-np.cos(e_)*np.cos(a)],1); return mid+d_*(skull(d_)+np.maximum(l-CLOSER,.0036))[:,None]
j=json.load(open(f'{src}/islander-{who}.json')); shift=np.array(j['head']); size=j['size']; lift_=np.array([0,j['lift'],0]); kit=lambda p:p/size-lift_+shift; game=lambda p:(p-shift+lift_)*size
for n in ('',3,9,25):
    raw=bytearray(open(f'{src}/islander-{who}{n}.glb','rb').read()); k=struct.unpack('<I',raw[12:16])[0]; g=json.loads(raw[20:20+k]); b=bytearray(raw[28+k:])
    def at(i,t,m): q=g['accessors'][i]; v=g['bufferViews'][q['bufferView']]; return np.frombuffer(b,t,q['count']*(1 if q['type']=='SCALAR' else m),v.get('byteOffset',0)+q.get('byteOffset',0)).reshape(-1,m)
    names=[p['name'] for p in (g['materials'][q['material']] for q in g['meshes'][0]['primitives'])]; pr=dict(zip(names,g['meshes'][0]['primitives'])); q=pr['Suit']; ip=q['attributes']['POSITION']; Pg=at(ip,'<f4',3); F=at(q['indices'],'<u4',3).astype(int); K=kit(Pg.astype(float))
    # the cap: what hangs together and reaches the crown
    one,bk=np.unique(K.round(5),axis=0,return_inverse=True); bk=bk.ravel(); lab=np.arange(len(one)); 
    while 1:
        t=lab[bk[F]].min(1); new=lab.copy(); [np.minimum.at(new,bk[F[:,i]],t) for i in range(3)]
        if (new==lab).all(): break
        lab=new
    lp=lab[bk]; cap=np.zeros(len(K),bool)
    for x in np.unique(lp):
        m=lp==x
        if K[m][:,1].min()>1.55: cap|=m
    joints=at(q['attributes']['JOINTS_0'],'<u2',4)[cap]; W=at(q['attributes']['WEIGHTS_0'],'<f4',4)[cap]; hb=[i for i,x in enumerate(j['bones']) if x=='head'][0]; print(who,n or 'near','cap points',cap.sum(),'of',len(K),'on the head bone at least',((joints==hb)*W).sum(1).min().round(3) if cap.any() else '')
    Y=K.copy(); Y[cap]=move(K[cap]); G=game(Y).astype('<f4'); G[~cap]=Pg[~cap]; f=F[cap[F].all(1)]; c_=np.cross(Y[f[:,1]]-Y[f[:,0]],Y[f[:,2]]-Y[f[:,0]]); NN=np.zeros((len(one),3)); [np.add.at(NN,bk[f[:,i]],c_) for i in range(3)]; NN=NN[bk]; NN/=np.linalg.norm(NN,axis=1)[:,None]+1e-15; old=at(q['attributes']['NORMAL'],'<f4',3); H=old.copy(); 
    s_=np.sign((NN[cap]*old[cap]).sum(1)); print('   normals still the same way',(s_>0).mean().round(3)); H[cap]=np.where(s_[:,None]>=0,NN[cap],old[cap])
    def put(i,a): q_=g['accessors'][i]; v=g['bufferViews'][q_['bufferView']]; o_=v.get('byteOffset',0)+q_.get('byteOffset',0); z=a.tobytes(); b[o_:o_+len(z)]=z
    put(ip,G); g['accessors'][ip]['min'],g['accessors'][ip]['max']=G.min(0).tolist(),G.max(0).tolist(); put(q['attributes']['NORMAL'],H.astype('<f4'))
    for nm in ('Strands','Hair'):
        if nm not in pr: continue
        q=pr[nm]; Hp=kit(at(q['attributes']['POSITION'],'<f4',3).astype(float)); F=at(q['indices'],'<u4',3).copy(); a=np.arctan2(Hp[:,0]-mid[0],-(Hp[:,2]-mid[2])); up=Hp[:,1]>per(a,LOW)+.003; keep=~up[F].any(1)
        if who=='mara':   # long hair goes in under the rim: pressed to the skull there, not cut off beside it
            keep=~(Hp[:,1]>per(a,LOW)+.006)[F].all(1); v=Hp-mid; r=np.linalg.norm(v,axis=1); D=v/r[:,None]; sk=skull(D); t=S(-.022,-.001,Hp[:,1]-per(a,LOW)); t*=(sk>.03); r2=np.where((r>sk+.0022)&(r<sk+float(__import__('os').environ.get('PRESS','9'))),r+(sk+.0022-r)*t,r); Z=Hp+D*(r2-r)[:,None]; g_=at(q['attributes']['POSITION'],'<f4',3).copy(); m=np.abs(r2-r)>1e-6; g_[m]=game(Z)[m].astype('<f4'); put(q['attributes']['POSITION'],g_); i_=q['attributes']['POSITION']; g['accessors'][i_]['min'],g['accessors'][i_]['max']=g_.min(0).tolist(),g_.max(0).tolist(); print('    pressed',m.sum(),'points, most mm',((r-r2).max()*1e3).round(1))
        put(q['indices'],F[keep].astype('<u4')); g['accessors'][q['indices']]['count']=int(keep.sum())*3; print('   ',nm,len(F),'->',keep.sum())
    J=json.dumps(g,separators=(',',':')).encode(); J+=b' '*(-len(J)%4); open(f'{out}/islander-{who}{n}.glb','wb').write(struct.pack('<III',0x46546C67,2,28+len(J)+len(b))+struct.pack('<II',len(J),0x4E4F534A)+J+struct.pack('<II',len(b),0x004E4942)+bytes(b))
