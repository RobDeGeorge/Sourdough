# python3 glbdiff.py a.glb b.glb : which meshes differ and how far points moved
import sys,json,struct,numpy as np
def rd(p):
    b=open(p,'rb').read(); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]); o=20+n+8; d=b[o:]
    T={5126:('f4',4),5123:('u2',2),5125:('u4',4),5121:('u1',1),5122:('i2',2),5120:('i1',1)}; C={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}
    def acc(i):
        a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t,s=T[a['componentType']]; c=C[a['type']]; st=v.get('byteStride',s*c); off=v.get('byteOffset',0)+a.get('byteOffset',0)
        return np.stack([np.frombuffer(d,t,c,off+k*st) for k in range(a['count'])]) if st!=s*c else np.frombuffer(d,t,a['count']*c,off).reshape(-1,c)
    return {m['name']:{k:acc(i) for k,i in {**m['primitives'][0]['attributes'],'index':m['primitives'][0]['indices']}.items()} for m in j['meshes']}
if __name__=='__main__':
    a,b=rd(sys.argv[1]),rd(sys.argv[2])
    for n in sorted(set(a)|set(b)):
        if n not in a or n not in b: print(n,'only in one'); continue
        d=[k for k in a[n] if k not in b[n] or a[n][k].shape!=b[n][k].shape or not np.array_equal(a[n][k],b[n][k])]
        if d: print(n,d, 'moved mm %.1f'%(1000*np.abs(a[n]['POSITION']-b[n]['POSITION']).max()) if a[n]['POSITION'].shape==b[n]['POSITION'].shape else (len(a[n]['POSITION']),len(b[n]['POSITION'])))
