"""python3 lidgame.py <who> <width of the ball mm> <back mm> [back when shut mm]: lid against eyeball as the game has them: the page's eyeball made that wide, resting face, eyes turned up, down and aside, lids 0 to 100 % shut.
For every place of iris and cornea (7.5 mm about the front): does the skin over it lie further out?"""
import sys,json,numpy as np; sys.argv,arg=['x','assets/things/people/islander-%s-b'%sys.argv[1],'assets/things/people/page/%s.glb'%sys.argv[1]],sys.argv[1:]
import io,contextlib
src=open('../gapgame.py').read(); src=src[:src.index('ys=np.radians')]
with contextlib.redirect_stdout(io.StringIO()): exec(src)
who,wide,back=arg[0],float(arg[1])*1e-3,float(arg[2])*1e-3; more=float(arg[3])*1e-3 if len(arg)>3 else 0; O={'mara':0,'sailor':1,'fisher':2}[who]; R=json.load(open('assets/things/people/faces.json'))['resting'][who]
def rx(a): c,s=np.cos(a),np.sin(a); return np.array([[1,0,0],[0,c,-s],[0,s,c]])
def ry(a): c,s=np.cos(a),np.sin(a); return np.array([[c,0,s],[0,1,0],[-s,0,c]])
rest=lambda b:np.array(R[b]['shift']+R[b]['turn'],float) if b in R else np.zeros(6)
sm=lambda t:np.clip(t,0,1)**2*(3-2*np.clip(t,0,1)); worst={}
for e,s in enumerate('lr'):
    c=np.array(D['made'][joint('eye_'+s)]); x=E[e][0]; size=wide/np.ptp(x[:,0]); m=mid(x); k=np.linalg.norm(x-m-(0,0,0),axis=1)>0; cz=x[:,2].min()+np.ptp(x[:,0])/2+.0008; X=(x-[m[0],m[1],cz])*size; X[:,2]+=back      # about the ball's own middle, near enough
    front=X[np.hypot(X[:,0],X[:,1])<.006]; near=F[np.linalg.norm(P[F].mean(1)-c,axis=1)<.030]; wl=((J==joint('lid_'+s))*W).sum(1); pl=np.array(D['made'][joint('lid_'+s)]); lows=[n for n in names if n.startswith('low') and n.endswith(s)]; ww=((J==joint(lows[0]))*W).sum(1) if lows else 0*wl; pw=np.array(D['made'][joint(lows[0])]) if lows else pl; q,qw=rest('lid_'+s),rest(lows[0]) if lows else np.zeros(6)
    for shut in(0,.5,.8,1.):
        for look in((0,0),):
            up=look[1]; op=min(q[3]+D['face'].get('heavy',0)+up*(.70 if up<0 else .55),.11); a=max(op+(D['face']['shut'][e]-op)*shut,D['face']['shut'][e]); al=(qw[3]+np.clip(up*(.28 if up<0 else .10),-.157,.052))*(1-shut)
            V=P+((P-pl)@rx(a).T+pl+q[:3]-P)*wl[:,None]+((P-pw)@rx(al).T+pw+qw[:3]-P)*ww[:,None]; Y=front@(ry(look[0])@rx(up)).T+[0,0,more*sm((shut-.7)/.3)]; r=np.linalg.norm(Y,axis=1); lid=ray(c,Y/r[:,None],V,near); lid=np.where((lid>r-.005)&(lid<.024),lid,0); on=lid>0; g=(lid-r)[on]*1e3
            t=worst.setdefault((s,shut),[9,0,0]); t[0]=min(t[0],round(float(g.min()),2) if on.any() else 9); t[1]=max(t[1],int((g<0).sum())); t[2]=max(t[2],int((~on).sum()))
print(who,'wide',arg[1],'back',arg[2],'shut back',more*1e3,'| least room mm, places through, places bare:',{k[0]+str(k[1]):v for k,v in worst.items()})
