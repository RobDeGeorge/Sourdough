import sys,json,struct,numpy as np
for w in('mara','sailor','fisher'):
    f=f'assets/things/people/islander-{w}-b'; d=open(f+'.glb','rb').read(); n=struct.unpack('<I',d[12:16])[0]; g=json.loads(d[20:20+n]); b=d[28+n:]; D=json.load(open(f+'.json')); T={5126:'<f4',5123:'<u2',5125:'<u4'}
    def rd(i): a=g['accessors'][i]; v=g['bufferViews'][a['bufferView']]; k={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']]; t=np.dtype(T[a['componentType']]); return np.ndarray((a['count'],k),t,b,v.get('byteOffset',0)+a.get('byteOffset',0),(v.get('byteStride',t.itemsize*k),t.itemsize))
    pr={g['materials'][p['material']]['name']:p for p in g['meshes'][0]['primitives']}; print(w,list(pr)); W=rd(pr['White']['attributes']['POSITION']).astype(float); J=D['bones']; S=pr['Skin']['attributes']; P=rd(S['POSITION']).astype(float); jt=rd(S['JOINTS_0']); wt=rd(S['WEIGHTS_0'])
    for s,x in zip('lr',(-1,1)):
        q=W[W[:,0]*x>0]; k=np.ones(len(q),bool)
        for _ in range(6): A=np.c_[2*q[k],np.ones(k.sum())]; c=np.linalg.lstsq(A,(q[k]**2).sum(1),rcond=None)[0]; r=np.sqrt(c[3]+c[:3]@c[:3]); k=np.abs(np.linalg.norm(q-c[:3],axis=1)-r)<.0004
        lid=((jt==J.index('lid_'+s))*wt).sum(1)>.8; i=0 if s=='l' else 1
        print('  ',s,'white of the file: middle',c[:3].round(4),'r mm',(r*1e3).round(2),'| eye bone',np.round(D['made'][J.index('eye_'+s)],4),'| lid bone',np.round(D['made'][J.index('lid_'+s)],4),'| sees',D['sees'][i],'| lid skin from the eye bone mm',(np.percentile(np.linalg.norm(P[lid]-D['made'][J.index('eye_'+s)],axis=1),[2,25,50,75,98])*1e3).round(1),int(lid.sum()))
