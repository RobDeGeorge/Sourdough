import json,struct,numpy as np
def load(f):
    d=open(f,'rb').read(); k=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+k]); b=d[28+k:]; T={5126:'<f4',5125:'<u4',5123:'<u2',5121:'u1'}; W=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4,MAT4=16); o=[]
    def A(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; t=np.dtype(T[a['componentType']]); m=W[a['type']]; s=v.get('byteStride',t.itemsize*m); return np.ndarray((a['count'],m),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(s,t.itemsize)).copy()
    for i,m in enumerate(g['meshes']):
        p=m['primitives'][0]; nd=[n for n in g['nodes'] if n.get('mesh')==i][0]; o.append(dict(name=nd.get('name'),prims=len(m['primitives']),at=nd.get('translation'),scale=nd.get('scale'),rot=nd.get('rotation'),F=A(p['indices']).reshape(-1,3).astype(int),**{k:A(x) for k,x in p['attributes'].items()}))
    return o,g
