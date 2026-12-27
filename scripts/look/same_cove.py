"""same_cove.py A B: are two builds of the cove (folders with assets/areas/...) the same, and if not, how? Order is taken out first, nothing is rounded."""
import sys,json,struct,base64,collections
import numpy as np
T={5120:'i1',5121:'u1',5122:'i2',5123:'u2',5125:'u4',5126:'f4'}; N={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}
def load(d):
    b=open(f'{d}/assets/areas/twinmoon_cove/scene.glb','rb').read(); n=struct.unpack('<I',b[12:16])[0]
    g=json.loads(b[20:20+n]); raw=b[28+n:]
    def arr(i):
        a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype('<'+T[a['componentType']]); k=N[a['type']]
        at=v.get('byteOffset',0)+a.get('byteOffset',0); st=v.get('byteStride',t.itemsize*k); c=a['count']
        if st==t.itemsize*k: return np.frombuffer(raw,t,c*k,at).reshape(c,k)
        u=np.frombuffer(raw,'u1',(c-1)*st+t.itemsize*k,at); ix=np.arange(c)[:,None]*st+np.arange(t.itemsize*k)
        return u[ix].copy().view(t).reshape(c,k)
    out={}
    for x in g['nodes']:
        if 'mesh' not in x: continue
        ps=[]
        for p in g['meshes'][x['mesh']]['primitives']:
            m=g['materials'][p['material']]['name'] if 'material' in p else ''
            ps.append((m,{k:arr(i) for k,i in p['attributes'].items()},arr(p['indices']).ravel() if 'indices' in p else None))
        out[x['name']]=({k:x.get(k) for k in('translation','rotation','scale','matrix')},sorted(ps,key=lambda q:q[0]))
    return len(b),b,out,json.load(open(f'{d}/assets/areas/twinmoon_cove/layout.json'))
A,B=load(sys.argv[1]),load(sys.argv[2])
print(f'== {sys.argv[1]} {sys.argv[2]}: {A[0]} and {B[0]} bytes, files identical: {A[1]==B[1]}')
a,b=A[2],B[2]
print('only in first:',sorted(set(a)-set(b))[:20],' only in second:',sorted(set(b)-set(a))[:20])
kinds=collections.defaultdict(list)
def corners(p):  # every triangle with all its corners carry, exact; its order in the list and which corner comes first taken out, its winding kept
    m,at,ix=p; rows=np.hstack([np.ascontiguousarray(at[k]).view('u1').reshape(len(at[k]),-1) for k in sorted(at)])
    if ix is None: ix=np.arange(len(rows))
    _,rank=np.unique(rows,axis=0,return_inverse=True); t=rank.ravel()[ix].reshape(-1,3); first=t.argmin(1)[:,None]
    t=np.take_along_axis(t,(first+np.arange(3))%3,1); return np.sort(np.ascontiguousarray(rows)[np.unique(rank.ravel(),return_index=True)[1]][t].reshape(len(t),-1).view('S%d'%(rows.shape[1]*3)).ravel())
for n in sorted(set(a)&set(b)):
    (ta,pa),(tb,pb)=a[n],b[n]
    for k in ta:
        if ta[k]!=tb[k]:
            d=np.abs(np.array(ta[k] or [0])-np.array(tb[k] or [0])).max() if ta[k] and tb[k] else 9
            kinds['moved, up to %.0e'%d if d<1e-3 else 'MOVED'].append(f'{n} {k} {d:.5f}')
    if [p[0] for p in pa]!=[p[0] for p in pb]: kinds['OTHER MATERIALS'].append(n); continue
    for p,q in zip(pa,pb):
        if set(p[1])!=set(q[1]): kinds['OTHER DATA'].append(n); continue
        ni,mi=(len(x[2]) if x[2] is not None else 0 for x in(p,q))
        if ni!=mi: kinds['OTHER TRIANGLES'].append(f'{n}/{p[0]} {ni//3} {mi//3}'); continue
        if all(p[1][k].shape==q[1][k].shape and np.array_equal(p[1][k],q[1][k]) for k in p[1]) and np.array_equal(p[2],q[2]): kinds['identical'].append(n); continue
        if all(p[1][k].shape==q[1][k].shape for k in p[1]) and np.array_equal(p[2],q[2]):
            w={k:float(np.abs(p[1][k].astype('f8')-q[1][k].astype('f8')).max()) for k in p[1] if not np.array_equal(p[1][k],q[1][k])}
            kinds['same order, other values in '+','.join(w)].append(f'{n}/{p[0]} {w} of type {[str(p[1][k].dtype) for k in w]}'); continue
        x,y=corners(p),corners(q); d=len(np.setxor1d(x,y))/2 if x.shape==y.shape else -1
        kinds['only another order' if d==0 else 'another order AND other values'].append(f'{n}/{p[0]} {d:g}')
for k,v in sorted(kinds.items()): print(f'{k}: {len(v)}'+('' if k=='identical' else '  '+'; '.join(v[:8])))
la,lb=A[3],B[3]
for k in la:
    if la[k]==lb.get(k): print('layout',k,'identical'); continue
    if k=='reach':
        x,y=(np.frombuffer(base64.b64decode(s[k]),'u1') for s in(la,lb)); print('layout reach differs:',x.shape,y.shape,x.shape==y.shape and (int((x!=y).sum()))); continue
    if isinstance(la[k],dict): print('layout',k,'DIFFERS',[q for q in set(la[k])|set(lb[k]) if la[k].get(q)!=lb[k].get(q)][:12])
    else: print('layout',k,'DIFFERS',[(x,y) for x,y in zip(la[k],lb[k]) if x!=y][:4],len(la[k]),len(lb[k]))
