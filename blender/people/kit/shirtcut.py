# shirtcut.py in.glb out.glb : the shirt worn under the waistcoat loses what the waistcoat hides, by the same rule as `hidden` in
# src/ui/desktop/layers.rs. The character page draws the model as it is, and there the hidden cloth came through as light dots.
import json,struct,sys,numpy as np
from collections import Counter,defaultdict
import heapq
b=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]); at=28+n
def view(i):
    a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t={5126:'<f4',5125:'<u4',5123:'<u2'}[a['componentType']]; c={'SCALAR':1,'VEC3':3}[a['type']]
    return np.frombuffer(b,t,a['count']*c,at+v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,c)
def piece(name):
    d=[x for x in j['nodes'] if x.get('name')==name and 'mesh' in x][0]; p=j['meshes'][d['mesh']]['primitives'][0]; A=p['attributes']
    return view(A['POSITION']).astype(float),view(A['NORMAL']).astype(float),view(p['indices']).reshape(-1,3).astype(int)
P,N,T=piece('Top_Shirt_Under'); Q,_,U=piece('Top_Waistcoat')
ids={}; one=np.array([ids.setdefault(tuple(np.round(p*1e4).astype(int)),i) for i,p in enumerate(P)])
a=Q[U[:,0]]; e1=Q[U[:,1]]-a; e2=Q[U[:,2]]-a
def hit(o,d,most):
    h=np.cross(d,e2); det=(e1*h).sum(1); ok=abs(det)>1e-12; f=np.where(ok,1/np.where(ok,det,1),0); s=o-a; u=f*(s*h).sum(1); q=np.cross(s,e1); v=f*(q@d); w=f*(e2*q).sum(1)
    m=ok&(u>=-1e-4)&(v>=-1e-4)&(u+v<=1.0001)&(w>0)&(w<most); return w[m].min() if m.any() else None
cov=np.zeros(len(P),bool); gap=np.full(len(P),np.nan)
for i in set(one):
    w=hit(P[i]-N[i]*.015,N[i],.07+.015)
    if w is not None: cov[i]=True; gap[i]=w-.015
cov=cov[one]; gap=gap[one]
nb=defaultdict(set); E=Counter()
for t in T:
    w=one[t]
    for x,y in((0,1),(1,2),(2,0)):
        nb[w[x]].add(w[y]); nb[w[y]].add(w[x]); E[tuple(sorted((w[x],w[y])))]+=1
ends={k for e,c in E.items() if c==1 for k in e}; seen=set()
for s in set(one):
    if cov[s] or s in seen: continue
    al=[s]; seen.add(s)
    for i in al:
        for k in nb[i]:
            if not cov[k] and k not in seen: seen.add(k); al.append(k)
    X=P[al]; d=np.linalg.norm(X.max(0)-X.min(0)); closes=d<.05 and not(set(al)&ends)
    if X.mean(0)[2]<0 and .9<X.mean(0)[1]<1.2: print('island',len(al),'points, mm',round(d*1e3),'at',X.mean(0).round(3),'closed' if closes else 'STAYS','touches an end' if set(al)&ends else '')
    if closes: cov[al]=True
cov=cov[one]; far=np.full(len(P),9.); H=[(0.,i) for i in set(one) if not cov[i]]; 
for _,i in H: far[i]=0
heapq.heapify(H)
while H:
    d,i=heapq.heappop(H)
    if d>far[i]: continue
    for k in nb[i]:
        e=d+np.linalg.norm(P[i]-P[k])
        if e<far[k]: far[k]=e; heapq.heappush(H,(e,k))
far=far[one]; most=np.where(P[:,1]>.98,.014,.045); gone=(cov[T]&(far[T]>most[T])).all(1); C=P[T].mean(1)
# The hem is turned in. What looks inward there is seen by nobody, and the program, which sinks covered cloth against its normal, pushed it
# up to 29 mm out through the waistcoat instead. It goes too, and the points that stay look outward.
n_=np.cross(P[T[:,1]]-P[T[:,0]],P[T[:,2]]-P[T[:,0]]); n_/=np.maximum(np.linalg.norm(n_,axis=1),1e-12)[:,None]; ring=P[(P[:,1]<.96)]; mid=(ring[:,2].min()+ring[:,2].max())/2
def outward(p): d=np.stack([p[:,0]/.17,0*p[:,0],(p[:,2]-mid)/.14],1); return d/np.maximum(np.linalg.norm(d,axis=1),1e-9)[:,None]
inner=(C[:,1]<.95)&(abs(C[:,0])<.19)&((n_*outward(C)).sum(1)<.15); print('turned in',int((inner&~gone).sum())); gone|=inner
NN=view(j['meshes'][[x for x in j['nodes'] if x.get('name')=='Top_Shirt_Under' and 'mesh' in x][0]['mesh']]['primitives'][0]['attributes']['NORMAL']).copy(); o_=outward(P); turn=(P[:,1]<.95)&(abs(P[:,0])<.19)&((NN*o_).sum(1)<.6); NN[turn]=o_[turn]
p=j['meshes'][[x for x in j['nodes'] if x.get('name')=='Top_Shirt_Under' and 'mesh' in x][0]['mesh']]['primitives'][0]; a=j['accessors'][p['indices']]; v=j['bufferViews'][a['bufferView']]
assert sum(x.get('indices')==p['indices'] for m in j['meshes'] for x in m['primitives'])==1
keep=T[~gone]; print('triangles',len(T),'kept',len(keep)); t={5125:'<u4',5123:'<u2'}[a['componentType']]
body=bytearray(b[at:]); q=j['accessors'][p['attributes']['NORMAL']]; w=j['bufferViews'][q['bufferView']]; o=w.get('byteOffset',0)+q.get('byteOffset',0); body[o:o+NN.size*4]=NN.astype('<f4').tobytes(); o=v.get('byteOffset',0)+a.get('byteOffset',0); new=keep.astype(t).tobytes(); body[o:o+len(new)]=new; a['count']=keep.size
if 'min' in a: a['min'],a['max']=[int(keep.min())],[int(keep.max())]
J=json.dumps(j,separators=(',',':')).encode(); J+=b' '*(-len(J)%4)
open(sys.argv[2],'wb').write(struct.pack('<4sIIII',b'glTF',2,28+len(J)+len(body),len(J),0x4E4F534A)+J+struct.pack('<I4s',len(body),b'BIN\0')+body)
