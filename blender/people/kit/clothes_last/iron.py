"""python3 iron.py <out.glb>: the front of the shirt as one smooth surface: its creases lay just where a chest is, and drew one. Only front to back; the shirt under a waistcoat stays as it was."""
import sys; from drape import *
f0=lambda V:np.stack([np.bincount(w[F].ravel(),np.repeat(np.cross(V[F[:,1]]-V[F[:,0]],V[F[:,2]]-V[F[:,0]])[:,i],3),len(U)) for i in range(3)],1); un=lambda v:v/(np.linalg.norm(v,axis=1,keepdims=True)+1e-20)
dn=(un(f0(PI))-un(f0(P)))[w]; g=bytearray(w_); head=20+m_; js=json.loads(g[20:head]); p=next(x for x in js['meshes'] if x['name']=='Top_Shirt')['primitives'][0]['attributes']
def arr(i): a=js['accessors'][i]; v=js['bufferViews'][a['bufferView']]; assert a['componentType']==5126; return np.ndarray((a['count'],3),'<f4',g,head+8+v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',12),4))
assert [x['name'] for x in js['meshes'] if x['primitives'][0]['attributes']['POSITION']==p['POSITION']]==['Top_Shirt']
q=arr(p['POSITION']); n=un(arr(p['NORMAL'])+dn).astype('<f4'); q[:]=PI; a=js['accessors'][p['POSITION']]; lo,hi=q.min(0),q.max(0); print('bounds moved',lo-a['min'],hi-a['max']); a['min'],a['max']=[[float(x) for x in v] for v in(lo,hi)]
# its normals were shared with the shirt under a waistcoat: now it has its own, at the end of the file
v=js['bufferViews'][js['accessors'][p['NORMAL']]['bufferView']]; body=bytes(g[head+8:]); body+=b'\0'*(-len(body)%4); js['bufferViews'].append(dict(buffer=0,byteOffset=len(body),byteLength=n.nbytes,**({'target':v['target']} if 'target' in v else {}))); js['accessors'].append(dict(bufferView=len(js['bufferViews'])-1,componentType=5126,count=len(n),type='VEC3')); p['NORMAL']=len(js['accessors'])-1; body+=n.tobytes(); js['buffers'][0]['byteLength']=len(body)
j=json.dumps(js,separators=(',',':')).encode(); j+=b' '*(-len(j)%4); open(sys.argv[1],'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(body))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(body),0x4E4942)+body)
