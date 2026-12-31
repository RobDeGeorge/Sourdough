"""python3 eyeball.py <islander.glb> <islander.json> [size=0.96] [white=0.85] [teeth=0.8]: changes the file.
A shut lid lay on the very surface of the eyeball, and the iris came through it. The ball, white and iris, gets smaller about the point it
turns on, 0.6 mm, and lids slide over it. The whites and the mouth give back a little less light: by a lamp they shone in a dark face."""
import sys,json,struct,numpy as np
f,js=sys.argv[1:3]; size,white,teeth=[float(q) for q in (sys.argv[3:]+['.96','.85','.8'][len(sys.argv)-3:])]
d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=bytearray(d[28+n:]); D=json.load(open(js)); mids=[np.array(D['made'][D['bones'].index('eye_'+s)]) for s in 'lr']
for p in g['meshes'][0]['primitives']:
    m=g['materials'][p['material']]; nm=m['name']
    if nm in('White','Iris'):
        a=g['accessors'][p['attributes']['POSITION']]; v=g['bufferViews'][a['bufferView']]; assert a['componentType']==5126; P=np.ndarray((a['count'],3),'<f4',b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',12),4))
        for c,k in zip(mids,(P[:,0]<0,P[:,0]>0)): P[k]=(c+(P[k]-c)*size).astype('<f4')
        a['min'],a['max']=P.min(0).tolist(),P.max(0).tolist(); print(nm,len(P),'points')
    much={'White':white,'Mouth':teeth}.get(nm)
    if much: q=m.setdefault('pbrMetallicRoughness',{}); o=q.get('baseColorFactor',[1,1,1,1]); q['baseColorFactor']=[*(x*much for x in o[:3]),o[3]]; print(nm,'gives back',o[:3],'->',np.round(q['baseColorFactor'][:3],3))
j=json.dumps(g,separators=(',',':')).encode(); j+=b' '*(-len(j)%4)
while len(b)%4: b.append(0)
open(f,'wb').write(struct.pack('<III',0x46546C67,2,28+len(j)+len(b))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(b),0x004E4942)+bytes(b))
