# shirthem.py in.glb out.glb : the hem of the shirt worn under the waistcoat had normals that looked inward. The program sinks covered
# cloth against its normal and so pushed it up to 29 mm OUT through the waistcoat, as a ragged white lump. Now they look outward.
# No triangle may be taken out here: the pull of the bones is shared out along them (`soften` in whole.rs).
import json,struct,sys,numpy as np
b=open(sys.argv[1],'rb').read(); n=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+n]); at=28+n; body=bytearray(b)
p=j['meshes'][[x for x in j['nodes'] if x.get('name')=='Top_Shirt_Under' and 'mesh' in x][0]['mesh']]['primitives'][0]['attributes']
def view(name):
    a=j['accessors'][p[name]]; v=j['bufferViews'][a['bufferView']]; assert v.get('byteStride',12)==12
    return np.frombuffer(body,'<f4',a['count']*3,at+v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,3)
P,N=view('POSITION'),view('NORMAL'); ring=P[P[:,1]<.96]; mid=(ring[:,2].min()+ring[:,2].max())/2
o=np.stack([P[:,0]/.17,0*P[:,0],(P[:,2]-mid)/.14],1); o/=np.maximum(np.linalg.norm(o,axis=1),1e-9)[:,None]
turn=(P[:,1]<.95)&(abs(P[:,0])<.19)&((N*o).sum(1)<.6); N[turn]=o[turn]; print('normals turned outward',int(turn.sum()))
open(sys.argv[2],'wb').write(body)
