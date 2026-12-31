"""python3 tuckpit.py <in.glb> <out.glb>: the shirt under a waistcoat (Top_Shirt_Under) gets points of its own: below the armholes it lies 6 mm inside the waistcoat."""
import sys,json,struct; from hem import *
S=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1)); IN=.006
raw=open(sys.argv[1],'rb').read(); n0=struct.unpack('<I',raw[12:16])[0]; G=json.loads(raw[20:20+n0]); body=bytearray(raw[28+n0:])[:G['buffers'][0]['byteLength']]
x=M['Top_Shirt_Under']; P=x['POSITION'].astype(float); v=M['Top_Waistcoat']; V=v['POSITION'].astype(float); W=np.zeros((len(P),len(J))); np.add.at(W,(np.arange(len(P))[:,None],x['JOINTS_0'].astype(int)),x['WEIGHTS_0']); W/=W.sum(1)[:,None]
low=[i for i,b in enumerate(J) if b.startswith(('fore','hand'))]; ups=[i for i,b in enumerate(J) if b.startswith('upper')]; arm=W[:,ups+low].sum(1)
one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); a1=np.zeros(len(one)); a1[bk]=arm; mid=np.c_[np.clip(one[:,0],-.05,.05),one[:,1],np.zeros(len(one))]; way=one-mid; r=np.linalg.norm(way,axis=1); way/=r[:,None]+1e-9
k=np.flatnonzero((one[:,1]<1.33)&(one[:,1]>.98)&(np.abs(one[:,0])>.07)&(r<.26)); far=np.full(len(one),np.inf)
far[k]=hit(mid[k],way[k],V,v['F'],.24,0)   # the waistcoat, seen from the middle of the trunk
out=r-(far-IN); own=1-S(.45,.75,a1); push=np.where(np.isfinite(far)&(out>0)&(out<.060),out*own,0); print('points outside the waistcoat',(np.isfinite(far)&(out>IN)&(out<.06)&(own>.5)).sum(),'pulled in, most mm',(push.max()*1e3).round(1))
T=bk[x['F']]; E=np.unique(np.sort(np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]],1),axis=0); E=E[E[:,0]!=E[:,1]]; deg=np.maximum(np.bincount(E.ravel(),minlength=len(one)),1); keep=push.copy()
for _ in range(5): s=np.bincount(E[:,0],push[E[:,1]],len(one))+np.bincount(E[:,1],push[E[:,0]],len(one)); push=np.maximum((push+s/deg)/2*own,keep)
Q=(one-way*push[:,None])[bk].astype('<f4'); i=next(i for i,m in enumerate(G['meshes']) if m['name']=='Top_Shirt_Under'); p=G['meshes'][i]['primitives'][0]
q=dict(G['accessors'][p['attributes']['POSITION']]); body.extend(b'\0'*(-len(body)%4)); at=len(body); body.extend(Q.tobytes()); G['bufferViews'].append(dict(buffer=0,byteLength=Q.nbytes,byteOffset=at,target=34962)); q.update(bufferView=len(G['bufferViews'])-1,min=Q.min(0).tolist(),max=Q.max(0).tolist()); q.pop('byteOffset',0); G['accessors'].append(q); p['attributes']=dict(p['attributes'],POSITION=len(G['accessors'])-1)
G['buffers'][0]['byteLength']=len(body); js=json.dumps(G,separators=(',',':')).encode(); js+=b' '*(-len(js)%4); body.extend(b'\0'*(-len(body)%4)); open(sys.argv[2],'wb').write(struct.pack('<4sII',b'glTF',2,28+len(js)+len(body))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(body),b'BIN\0')+bytes(body))
