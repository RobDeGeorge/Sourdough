"""python3 mend.py <wardrobe.glb> <out.glb>: tops go with the trousers beneath them at the hem and lie 5 mm off; trousers under a top and boots under trousers get a second shape without what nobody sees (…_Under, last in the file)."""
import sys; from hem import *; import json,struct
S=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1)); OFF=.006
raw=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',raw[12:16])[0]; G=json.loads(raw[20:20+n]); body=bytearray(raw[28+n:])[:json.loads(raw[20:20+n])['buffers'][0]['byteLength']]; num={m['name']:i for i,m in enumerate(G['meshes'])}
def write(name,key,a):
    q=G['accessors'][G['meshes'][num[name]]['primitives'][0]['attributes'][key]]; v=G['bufferViews'][q['bufferView']]; w=a.shape[1]; t={5126:'<f4',5123:'<u2',5121:'u1'}[q['componentType']]; t=np.dtype(t); s=v.get('byteStride',t.itemsize*w); at=v.get('byteOffset',0)+q.get('byteOffset',0)
    np.ndarray((q['count'],w),t,body,at,(s,t.itemsize))[:]=a
    if key=='POSITION': q['min'],q['max']=a.min(0).tolist(),a.max(0).tolist()
ARMS=[i for i,b in enumerate(J) if b.startswith(('upper','fore','hand'))]
for t in TOPS:
    x=M[t]; P=x['POSITION'].astype(float); N=x['NORMAL'].astype(float); W=np.zeros((len(P),len(J))); np.add.at(W,(np.arange(len(P))[:,None],x['JOINTS_0'].astype(int)),x['WEIGHTS_0']); W/=W.sum(1)[:,None]; body_=(W[:,ARMS].sum(1)<.02)
    one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); T=bk[x['F']]; E=np.unique(np.sort(np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]],1),axis=0); deg=np.bincount(E.ravel(),minlength=len(one))
    blur=lambda a:(lambda s:(a+s/np.maximum(deg,1)[:,None])/2)(np.stack([np.bincount(E[:,0],a[E[:,1],k],len(one))+np.bincount(E[:,1],a[E[:,0],k],len(one)) for k in range(a.shape[1])],1)); first=np.zeros(len(one),int); first[bk]=np.arange(len(P)); free=body_[first]; low=free&(one[:,1]<1.08)
    # off the trousers, both kinds
    p=one.copy(); Nn=np.zeros_like(one); np.add.at(Nn,bk,N); Nn/=np.linalg.norm(Nn,axis=1)[:,None]+1e-12; k=np.where(low)[0]; push=np.zeros((len(one),1))
    for r in range(4):
        need=np.zeros(len(k)); X=p+Nn*push
        for l in LEGS:
            y=M[l[0]]; V=y['POSITION'].astype(float); a=hit(X[k]+Nn[k]*1e-4,Nn[k],V,y['F'],.030,1); b=hit(X[k]+Nn[k]*1e-4,-Nn[k],V,y['F'],OFF); need=np.maximum(need,np.where(np.isfinite(a),a+OFF,np.where(np.isfinite(b),OFF-b,0)))
        print(t,'round',r,'points to move',(need>.0005).sum(),'most mm',(need.max()*1e3).round(1)); push[k,0]+=need
        if r<3:
            keep=push.copy()
            for _ in range(6): push=np.maximum(blur(push),keep*.98); push[~free]=0
    push=np.minimum(push,.045); P2=(p+Nn*push)[bk]; write(t,'POSITION',P2.astype('f4')); x['POSITION']=P2.astype('f4')
    # the same pull as the cloth beneath
    A_=near_weights(x,M['Bottom_Oilskin'])[0]; B_=near_weights(x,M['Bottom_Work'])[0]; Y=(A_+B_)/2; s=(1-S(.965,1.075,P[:,1]))*body_; W2=W*(1-s)[:,None]+Y*s[:,None]; w1=np.zeros((len(one),len(J))); w1[bk]=W2
    for _ in range(4): q=blur(w1); w1=np.where((low)[:,None],q,w1)
    W2=w1[bk]; j=np.argsort(-W2,1)[:,:4]; w=np.take_along_axis(W2,j,1); w/=w.sum(1,keepdims=True); f=body_&(P[:,1]<1.08); jj,ww=x['JOINTS_0'].copy(),x['WEIGHTS_0'].copy(); jj[f]=j[f]; ww[f]=w[f]; write(t,'JOINTS_0',jj); write(t,'WEIGHTS_0',ww); x['JOINTS_0'],x['WEIGHTS_0']=jj,ww
    if t=='Top_Shirt': [M['Top_Shirt_Under'].__setitem__(q,x[q]) for q in ('POSITION','JOINTS_0','WEIGHTS_0')]
def under(name,new,drop):
    pr=G['meshes'][num[name]]['primitives'][0]; a=G['accessors'][pr['indices']]; stay=M[name]['F'][~drop]; body.extend(b'\0'*(-len(body)%4)); at=len(body); z=stay.astype({5123:'<u2',5125:'<u4'}[a['componentType']]).tobytes(); body.extend(z+b'\0'*(-len(z)%4)); G['bufferViews'].append(dict(buffer=0,byteLength=len(z),byteOffset=at,target=34963)); G['accessors'].append(dict(bufferView=len(G['bufferViews'])-1,componentType=a['componentType'],count=int(stay.size),type='SCALAR')); G['meshes'].append(dict(name=new,primitives=[dict(pr,indices=len(G['accessors'])-1)]))
    old=next(i for i,q in enumerate(G['nodes']) if q.get('name')==name); G['nodes'].append(dict(G['nodes'][old],name=new,mesh=len(G['meshes'])-1)); me=len(G['nodes'])-1
    for q in [*G['nodes'],*G['scenes']]:
        l=q.get('children',q.get('nodes',[]))
        if old in l: l.append(me)
    print(new,'shape',len(G['meshes'])-1,'triangles',len(drop),'->',len(stay))
# The shirt under a waistcoat ends 25 mm above the waistcoat's hem, all round: its tail hung out in tatters.
def tail():
    w=M['Top_Waistcoat']['POSITION']; x=M['Top_Shirt_Under']; P=x['POSITION']; sleeve=np.isin(x['JOINTS_0'],ARMS)*x['WEIGHTS_0']; way=lambda p:((np.arctan2(p[:,0],p[:,2]+.0)/(2*np.pi)%1)*36).astype(int)%36
    hem=np.array([w[way(w)==k][:,1].min() if (way(w)==k).any() else np.nan for k in range(36)]); hem=np.where(np.isnan(hem),np.nanmax(hem),hem); hem=np.max([np.roll(hem,k) for k in(-1,0,1)],0); low=(P[:,1]<hem[way(P)]+.025)&(sleeve.sum(1)<.02); drop=low[x['F']].any(1); print('waistcoat hem',hem.min().round(3),hem.max().round(3),'shirt tail',P[sleeve.sum(1)<.02,1].min().round(3),'triangles out',drop.sum(),'of',len(drop))
    pr=G['meshes'][num['Top_Shirt_Under']]['primitives'][0]; a=G['accessors'][pr['indices']]; v=G['bufferViews'][a['bufferView']]; t={5123:'<u2',5125:'<u4'}[a['componentType']]; z=x['F'][~drop].astype(t).tobytes(); at=v.get('byteOffset',0)+a.get('byteOffset',0); assert sum(q.get('bufferView')==a['bufferView'] for q in G['accessors'])==1; body[at:at+len(z)]=z; a['count']=int((~drop).sum()*3); v['byteLength']=len(z); a.pop('min',0); a.pop('max',0)
tail()
for l in ('Bottom_Oilskin','Bottom_Work'): under(l,l+'_Under',np.all([hidden(l,(t,),.06) for t in TOPS],0))
under('Feet_SeaBoot','Feet_SeaBoot_Under',hidden('Feet_SeaBoot',('Bottom_Oilskin',),.08)); under('Feet_Laced','Feet_Laced_Under',hidden('Feet_Laced',('Bottom_Oilskin',),.06)&hidden('Feet_Laced',('Bottom_Work','Bottom_Work_Cuffs'),.06))
# Work trousers in sea boots: a shape of their own that stays 7 mm inside the shaft, or knee and shin push them over its edge in a squat.
def tuck(new='Bottom_Work_Tucked'):
    x=M['Bottom_Work']; P=x['POSITION'].astype(float); b=M['Feet_SeaBoot']; V=b['POSITION'].astype(float); one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); top=V[:,1].max(); low=one[:,1]<top+.03; side=np.where(one[:,0]>0,1,-1); mid=np.stack([V[(V[:,0]*k>0)&(V[:,1]>top-.05)][:,[0,2]].mean(0) for k in(-1,1)])[(side+1)//2]; way=np.c_[one[:,0]-mid[:,0],np.zeros(len(one)),one[:,2]-mid[:,1]]; r=np.linalg.norm(way,axis=1); way/=r[:,None]+1e-9
    O_=np.c_[mid[:,0],np.minimum(one[:,1],top-.006),mid[:,1]]; d=hit(O_[low],way[low],V,b['F'],.2,0); inner=np.full(len(one),np.inf); inner[low]=d; want=np.minimum(r,inner-.007); s_=1-S(top+.004,top+.03,one[:,1]); r2=np.where(np.isfinite(inner)&low,r+(want-r)*s_,r); Q=one+way*(r2-r)[:,None]; print(new,'pulled in',(r-r2>5e-4).sum(),'points, most mm',((r-r2).max()*1e3).round(1)); Q=Q[bk].astype('<f4')
    pr=G['meshes'][num['Bottom_Work']]['primitives'][0]; q=dict(G['accessors'][pr['attributes']['POSITION']]); body.extend(b'\0'*(-len(body)%4)); at=len(body); body.extend(Q.tobytes()); G['bufferViews'].append(dict(buffer=0,byteLength=Q.nbytes,byteOffset=at,target=34962)); q.update(bufferView=len(G['bufferViews'])-1,min=Q.min(0).tolist(),max=Q.max(0).tolist()); q.pop('byteOffset',0); G['accessors'].append(q); here=len(G['accessors'])-1
    under('Bottom_Work',new,np.all([hidden('Bottom_Work',(t,),.06) for t in TOPS],0)); p=G['meshes'][-1]['primitives'][0]; p['attributes']=dict(p['attributes'],POSITION=here)
tuck()
G['buffers'][0]['byteLength']=len(body); js=json.dumps(G,separators=(',',':')).encode(); js+=b' '*(-len(js)%4); body.extend(b'\0'*(-len(body)%4)); open(sys.argv[2],'wb').write(struct.pack('<4sII',b'glTF',2,28+len(js)+len(body))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(body),b'BIN\0')+bytes(body))
