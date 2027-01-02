"""python3 -B fitter.py <mara|sailor> <type> : an islander's finished models on a fitter body. Head, face and hands stay as they are; arms go with their shoulders."""
import sys,json,struct,numpy as np; W_,KIND_=sys.argv[1:3]; OUTD=sys.argv[3] if len(sys.argv)>3 else 'isl'; sys.argv=sys.argv[:1]
import shapes; from pieces import pieces; sm,ip,bell=shapes.sm,shapes.ip,shapes.bell; P0='wp/assets/things/people/islander-'
ZO={'mara':-.045,'sailor':-.033}[W_]; WOMAN=1. if W_=='mara' else 0.
d=dict(zip(shapes.NM,shapes.T[KIND_])); S=shapes.Shape(d['frame'],d['waist'],d['legs']*.7,d['trim'],WOMAN,d['muscle'],d['build'])
# lower and narrower than one's own: coat and jersey have thick shoulders of their own, and hanging arms stand them up like pads
LEVEL,WIDE,CAP=(-.014,.55,.16) if W_=='mara' else (-.010,.65,.13)
# a coat hangs: its skirt narrows a little all the way down; a sweater's flared hem is drawn in
SLIM_X,SLIM_BACK,SLIM_FRONT=((.05,.06,.07,.08,.10,.12,.07,.02,0),(.03,.04,.06,.08,.08,.05,.02,0,0),(.05,.06,.08,.10,.12,.10,.04,0,0)) if W_=='mara' else ((0,.02,.06,.10,.11,.09,.04,0,0),(0,.02,.05,.10,.11,.05,.02,0,0),(0,.02,.06,.12,.14,.11,.05,0,0))
def parts(P,F):
    """how far each point hangs as a coat does (1) instead of following a leg (0), and whether the shoulders take it along (a scarf goes with the neck)"""
    l=pieces(P,F); coat=np.zeros(len(P)); loose=np.ones(len(P))
    if W_!='mara': return coat,loose
    for b in np.unique(l):
        k=l==b; lo,hi=P[k,1].min(),P[k,1].max()
        if hi<.5: continue
        if hi<1.2 and lo<.5: coat[k]=sm(.45,.60,P[k,1])      # the trousers: into the boots with the leg
        else: coat[k]=1
        if 1.1<lo and hi<1.58 and k.sum()>100 and abs(P[k,0]).max()>.1: loose[k]=0
    return coat,loose
def setup(js):
    B=js['bones']; m=dict(zip(B,np.array(js['made']))); up=js['parents']; kind=[]
    for i,b in enumerate(B):
        k=b[:-2] if b[-2:] in('_l','_r') else b
        kind.append('arm' if k in('upper','elbow_half','fore','fore_twist','hand') or k.startswith('f') and k[1:2].isdigit() else 'half' if k=='shoulder_half' else 'head' if b in js['face']['bones'] or k in('head','neck_2') else 'neck' if k=='neck_1' else 'leg' if k in('thigh','knee_half','shin','foot','toe') else 'trunk')
    return B,m,kind
def warp(P,sh,js,B,m,coat=0.,loose=1.):
    """P: points; sh: share of (arm, head) per point; sides by x"""
    size,lift=js['size'],js['lift']; arm,hd=sh.T; sd=np.where(P[:,0]<0,-1.,1.); up=np.array([0,lift,0]); c=(P-up)/size; x,y,z=c[:,0].copy(),c[:,1],c[:,2]-ZO
    # trunk, as in Shape.of
    # one smooth line from the chest over waist and hips down to the thigh: these clothes are one piece with the body
    Y=(.35,.60,.80,.90,1.00,1.09,1.18,1.28,1.36); wd=ip(y,Y,SLIM_X); dp=np.where(z>0,ip(y,Y,SLIM_BACK),ip(y,Y,SLIM_FRONT)); tx,tz=x*(1-wd),z*(1-dp)
    a0=ip(y,(1.28,1.42),(.03,.085 if W_=='mara' else .05)); tx=tx+loose*sd*S.broad*WIDE*.034*sm(0,1,(abs(x)-a0)/(.15-a0))*sm(.98,1.24,y); ty=y+loose*(LEVEL*sm(.075,.165,abs(x))*sm(1.24,1.35,y)+(0 if W_=='mara' else S.trap)*sm(1.34,1.40,y)*sm(.076,.090,np.hypot(x,z))*ip(abs(x),(.07,.088,.10,.12,.15,.20),(0,.024,.022,.011,0,-.005)))
    # legs about this one's own bones
    L=(np.array([m['foot_r'],m['shin_r'],m['thigh_r']])-up)/size; mx=ip(y,L[:,1],L[:,0])*sd; mz=ip(y,L[:,1],L[:,2])-ZO; leg=1-S.trim*ip(y,(.10,.22,.36,.45,.53,.64,.80),(0,.08,.13,.15,.18,.12,.08))+S.meat*ip(y,(.12,.24,.36,.47,.56,.70,.82),(0,.03,.12,.02,0,.12,.07)); k=np.maximum(sm(.66,.92,y),coat)
    X=tx*k+(mx+(x-mx)*leg)*(1-k); Z=tz*k+(mz+(z-mz)*leg)*(1-k); body=np.c_[X,ty+S.lifts(y),Z+ZO]*size+up
    f=js['eyes'][1]/(js['eyes'][1]+S.lifts(js['eyes'][1]/size)*size); body=body*[1,f,1]
    # arms go with the shoulder
    out=P.copy()
    for s,n in ((1.,'_r'),(-1.,'_l')):
        k=sd==s
        if not k.any(): continue
        a,b,h_=m['upper'+n],m['fore'+n],m['hand'+n]; sh0=(a-up)/size; go=np.array([s*S.broad*WIDE*.034,LEVEL+S.lifts(sh0[1]),0])*size; top=(a+go)*[1,f,1]; go=top-a
        p=P[k]; q1=np.clip(((p-a)@(b-a))/((b-a)@(b-a)),0,1); q2=np.clip(((p-b)@(h_-b))/((h_-b)@(h_-b)),0,1); on1=a+q1[:,None]*(b-a); on2=b+q2[:,None]*(h_-b); d1=np.linalg.norm(p-on1,axis=1); d2=np.linalg.norm(p-on2,axis=1); t=np.where(d1<d2,q1,1+q2); on=np.where((d1<d2)[:,None],on1,on2)
        th=max(.20*S.trim-.1*S.meat,0)*sm(.12,.35,t)*sm(1.9,1.6,t); cap=CAP*sm(.42,.05,t); p2=on+(p-on)*(1-np.maximum(th,cap))[:,None]+go; out[k]=p2
    r=body*(1-arm)[:,None]+out*arm[:,None]; return r*(1-hd)[:,None]+P*hd[:,None]
def run(f):
    js=json.load(open(P0+f'{W_}'+('-b' if '-b' in f else '')+'.json')); B,m,kind=setup(js); raw=bytearray(open(P0+f+'.glb','rb').read()); n=struct.unpack_from('<I',raw,12)[0]; g=json.loads(raw[20:20+n]); base=28+n; acc,bv=g['accessors'],g['bufferViews']; CT={5126:('<f4',4),5125:('<u4',4),5123:('<u2',2),5121:('u1',1)}; CN={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}
    def view(i):
        a=acc[i]; v=bv[a['bufferView']]; t,w=CT[a['componentType']]; c=CN[a['type']]; st=v.get('byteStride',w*c); return np.ndarray((a['count'],c),t,raw,base+v.get('byteOffset',0)+a.get('byteOffset',0),(st,w))
    jn=[g['nodes'][j]['name'] for j in g['skins'][0]['joints']]; KI={b:k for b,k in zip(B,kind)}; A_=np.array([[1. if KI.get(b)=='arm' else .5 if KI.get(b)=='half' else 0.,1. if KI.get(b)=='head' else .35 if KI.get(b)=='neck' else 0.] for b in jn]); miss=[b for b in jn if b not in KI]
    done=set()
    for me in g['meshes']:
        for p in me['primitives']:
            at=p['attributes']
            if at['POSITION'] in done: continue
            done.add(at['POSITION']); pv=view(at['POSITION']); P=pv.astype(float); coat,loose=parts(P,view(p['indices']).ravel().astype(int).reshape(-1,3)); J=view(at['JOINTS_0']).astype(int); w=view(at['WEIGHTS_0']).astype(float); w/=w.sum(1)[:,None]+1e-12; sh=(A_[J]*w[...,None]).sum(1); Q=warp(P,sh,js,B,m,coat,loose); e=1e-4; D=np.stack([(warp(P+e*np.eye(3)[i],sh,js,B,m,coat,loose)-warp(P-e*np.eye(3)[i],sh,js,B,m,coat,loose))/(2*e) for i in range(3)],2)
            N=view(at['NORMAL']); nn=np.linalg.solve(np.swapaxes(D,1,2),N.astype(float)[...,None])[...,0]; N[:]=nn/(np.linalg.norm(nn,axis=1)[:,None]+1e-12)
            if 'TANGENT' in at: T=view(at['TANGENT']); tt=(D@T[:,:3].astype(float)[...,None])[...,0]; tt-=N*(tt*N).sum(1)[:,None]; T[:,:3]=tt/(np.linalg.norm(tt,axis=1)[:,None]+1e-12)
            pv[:]=Q; a=acc[at['POSITION']]
            if 'min' in a: a['min'],a['max']=pv.min(0).tolist(),pv.max(0).tolist()
    new=[]; coat,loose=0.,1.
    for b,k in zip(B,kind):
        q=m[b][None]; new.append(warp(q,np.array([[1. if k in('arm','half') else 0.,1. if k=='head' else .35 if k=='neck' else 0.]]),js,B,m)[0].round(5).tolist())
    s=json.dumps(g,separators=(',',':')).encode(); s+=b' '*(-len(s)%4); data=bytes(raw[base:]); open(f'{OUTD}/islander-{f}.glb','wb').write(struct.pack('<4sII',b'glTF',2,28+len(s)+len(data))+struct.pack('<I4s',len(s),b'JSON')+s+struct.pack('<I4s',len(data),b'BIN\0')+data)
    js['made']=new; json.dump(js,open(f'{OUTD}/islander-{W_}'+('-b' if '-b' in f else '')+'.json','w')); print(f,'bones not named',miss[:5],{b:(np.array(new[i])-m[b]).round(3).tolist() for i,b in enumerate(B) if b in('hips','chest','neck_1','upper_r','hand_r','thigh_r','shin_r','foot_r','head')})
if __name__=='__main__':
    for f in (W_,W_+'3',W_+'9',W_+'25',W_+'-b',W_+'-b3',W_+'-b9',W_+'-b25'): run(f)
