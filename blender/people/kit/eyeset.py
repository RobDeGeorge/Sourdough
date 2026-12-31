"""python3 eyeset.py <islander stem> <page head glb> [back mm=.7] [radius mm]: the game sets the character page's own eyeballs into a head by "sees", the middle of each. Puts "sees" where the ball turns about the
eye's own bone, that much further back, and how wide it is in metres ("eye_wide"; the game measures the page's own, which it has made larger), so that a shut lid slides over it and no iris comes through. Changes the json only."""
import sys,json,struct,numpy as np
stem,page=sys.argv[1:3]; back=float(sys.argv[3]) if len(sys.argv)>3 else .7; D=json.load(open(stem+'.json')); d=open(page,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=d[28+n:]; E=[]
for m in g['meshes']:
    if m['name'].startswith('eyes'):
        a=g['accessors'][m['primitives'][0]['attributes']['POSITION']]; v=g['bufferViews'][a['bufferView']]; assert a['componentType']==5126; E.append(np.ndarray((a['count'],3),'<f4',b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',12),4)).astype(float))
mid=lambda x:(x.min(0)+x.max(0))/2; E.sort(key=lambda x:mid(x)[0]); turn=np.array([D['made'][D['bones'].index('eye_'+s)] for s in 'lr']); assert turn[0][0]<0
def ball(x):          # a sphere through the white; the cornea, which stands out, is left aside
    k=np.ones(len(x),bool)
    for _ in range(6): A=np.c_[2*x[k],np.ones(k.sum())]; q=np.linalg.lstsq(A,(x[k]**2).sum(1),rcond=None)[0]; c=q[:3]; r=np.sqrt(q[3]+c@c); k=np.abs(np.linalg.norm(x-c,axis=1)-r)<.00025
    return c,r
c=[ball(x) for x in E]; size=float(sys.argv[4])*1e-3/c[0][1] if len(sys.argv)>4 else np.linalg.norm(turn[0]-turn[1])/np.linalg.norm(mid(E[0])-mid(E[1])); D.pop('ball',0); D['eye_wide']=round(float(np.ptp(E[0][:,0])*size),5); new=np.array([t+(mid(x)-q[0])*size for t,x,q in zip(turn,E,c)]); new[:,2]+=back*1e-3; print('ball radius mm',[round(q[1]*size*1e3,2) for q in c],'moved mm',((new-np.array(D['sees']))*1e3).round(2).tolist()); D['sees']=[[round(float(v),5) for v in p] for p in new]; open(stem+'.json','w').write(json.dumps(D,separators=(',',':')))
