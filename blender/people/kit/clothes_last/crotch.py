"""python3 crotch.py <in.glb> <out.glb> [times]: between the legs the pull of the two thighs is shared out evenly, or the cloth tears there in a deep crouch (as pit.py under the armpit)."""
import sys; a=sys.argv; sys.argv=['x',a[1]]; src=open('pit.py').read(); i=src.index("TIMES="); exec(src[:i].replace("sys.argv[4] if len(sys.argv)>4 else",""))
import collections; done={}
for t in [n for n in M if n.startswith('Bottom_') and 'Cuffs' not in n]:
    x=M[t]; P=x['POSITION'].astype(float); W=full(x); ac=G['meshes'][num[t]]['primitives'][0]['attributes']; key=(ac['JOINTS_0'],ac['WEIGHTS_0'])
    if key in done: print(t,'shares its pull with',done[key]); continue
    done[key]=t; one,bk=np.unique(P.round(5),axis=0,return_inverse=True); bk=bk.ravel(); w1=np.zeros((len(one),len(J))); w1[bk]=W
    z=((1-S(.05,.15,np.abs(one[:,0])))*S(.66,.74,one[:,1])*(1-S(.86,.93,one[:,1])))[:,None]; T=bk[x['F']]; E=np.unique(np.sort(np.r_[T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]],1),axis=0); E=E[E[:,0]!=E[:,1]]; deg=np.maximum(np.bincount(E.ravel(),minlength=len(one)),1)[:,None]
    for _ in range(int(a[3]) if len(a)>3 else 60): s=np.zeros_like(w1); np.add.at(s,E[:,0],w1[E[:,1]]); np.add.at(s,E[:,1],w1[E[:,0]]); w1=w1+(s/deg-w1)*.5*z
    print(t,'points changed',(np.abs(w1[bk]-W).sum(1)>.02).sum()); put(t,w1[bk])
js=json.dumps(G,separators=(',',':')).encode(); js+=b' '*(-len(js)%4); body.extend(b'\0'*(-len(body)%4)); open(a[2],'wb').write(struct.pack('<4sII',b'glTF',2,28+len(js)+len(body))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(body),b'BIN\0')+bytes(body))
