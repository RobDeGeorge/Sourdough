"""The werewolf's lope and gallop, written into werewolf.glb. The feet come first: each stands still on the ground for its share of the
stride; then back, hips and shoulders; then the legs are bent so that they reach.
Strides a second: Heglund & Taylor 1988, J. exp. Biol. 138, 301-318, for 100 kg (2.10 where trot becomes gallop, 4.2 m/s; 2.23 at 8.3 m/s).
Order of the feet in the rotary gallop, and two moments with no foot on the ground, the gathered one three quarters of the stretched one:
Hildebrand 1959, as told by Bertram & Gutmann 2009, J. R. Soc. Interface 6, 549-559. How long each foot stands and how far the back
bends is judged by eye: no measurement was at hand."""
import sys; import os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from rig import *
FRAMES=36
# speed, strides a second, then (from, share) in which each foot stands, how much the back bends (degrees), how the body tips, rise
GAITS={'lope':dict(v=5.0,f=2.12,HL=(0,.37),HR=(.14,.37),FR=(.45,.31),FL=(.60,.30),bend=.62,tip=6,rise=.045),
       'gallop':dict(v=9.0,f=2.25,HL=(0,.235),HR=(.105,.235),FR=(.52,.18),FL=(.645,.18),bend=1.0,tip=8,rise=.05)}
def up(a): a=np.radians(a); return np.array([0,np.sin(a),-np.cos(a)])
def frame(y,x=(1.,0,0)):
    y=y/np.linalg.norm(y); x=np.array(x,float); x=x-y*(x@y); x/=np.linalg.norm(x); return np.c_[x,y,np.cross(x,y)]
def quat(m):
    t=np.trace(m)
    if t>0: s=np.sqrt(t+1)*2; q=[(m[2,1]-m[1,2])/s,(m[0,2]-m[2,0])/s,(m[1,0]-m[0,1])/s,s/4]
    else:
        i=int(np.argmax(np.diag(m))); j,k=(i+1)%3,(i+2)%3; s=np.sqrt(max(1+m[i,i]-m[j,j]-m[k,k],1e-12))*2; q=[0]*4; q[i]=s/4; q[j]=(m[j,i]+m[i,j])/s; q[k]=(m[k,i]+m[i,k])/s; q[3]=(m[k,j]-m[j,k])/s
    q=np.array(q); return q/np.linalg.norm(q)
def wave(p,at,sharp=1.0):
    "1 at `at`, -1 half a stride off"
    c=np.cos(2*np.pi*(p-at)); return np.sign(c)*abs(c)**sharp
def two(a,c,l1,l2,pole):
    "middle joint between a and c; how far c is out of reach"
    d=c-a; n=np.linalg.norm(d); far=max(n-(l1+l2)*.995,0); e=d/n; n=min(n,(l1+l2)*.995); n=max(n,abs(l1-l2)*1.02)
    k=(l1*l1-l2*l2+n*n)/(2*n); h=np.sqrt(max(l1*l1-k*k,0)); s=pole-e*(pole@e); s/=np.linalg.norm(s)
    return a+e*k+s*h, a+e*n, far
def foot(p,stands,stride,front,lift,skew=.45):
    "along and height of a foot, whether it bears, and how far through its stance or its swing it is"
    a,d=stands; u=(p-a)%1.0; L=stride*d
    if u<d: return front+stride*u,0.0,True,u/d
    w=(u-d)/(1-d); T=stride*(1-d)*.8; z0,z1=front+L,front
    h=w*w*(3-2*w); z=z0+(z1-z0)*h+T*(w*(1-w)**2)-T*(w*w*(w-1))*-1*1.0
    s=w**(np.log(.5)/np.log(skew)); return z,lift*np.sin(np.pi*s)**1.3,False,w
def make(r,name,put=None):
    g=GAITS[name]; S=g['v']/g['f']; I=r.id; base=r.local('four',.45) if 'four' in r.clips else r.local('lope',0); low=r.world(r.local('crouch_l',0)); four=r.world(base)
    ln=lambda b:float(np.linalg.norm(r.rest[I[b]][0]))
    out=[]; miss=[]
    for k in range(FRAMES+1):
        p=(k%FRAMES)/FRAMES
        # Bent when the hind feet reach forward for the ground, stretched when they leave it.
        hind_down=(g['HL'][0]+g['HR'][0])/2; hind_off=(sum(g['HL'])+sum(g['HR']))/2; mid=(hind_down+hind_off)/2
        F=wave(p,hind_off-.5+.02)*g['bend']           # 1 bent, -1 stretched
        P=-g['tip']*wave(p,(sum(g['FL'])+g['FR'][0])/2)  # nose down over the hands
        rise=g['rise']*wave(p,mid+.5)
        W=[None]*len(r.N); L=[list(x) for x in base]
        def rot(b,R):
            i=I[b]; L[i][1]=quat(np.linalg.inv(r.world(L)[r.par[i]][:3,:3]/np.linalg.norm(r.world(L)[r.par[i]][:3,:3],axis=0))@R)
        def at(b): return r.world(L)[I[b]][:3,3]
        hips=np.array([0,.685+rise-.055*F,.22-.08*F]); i=I['Hips']; q=r.par.get(i)
        m=np.linalg.inv(r.world(L)[q]) if q is not None else np.eye(4); L[i][0]=(m@np.r_[hips,1])[:3]
        rot('Hips',frame(up(22+P+26*F))); rot('Spine',frame(up(9+P+7*F))); rot('Chest',frame(up(-1+P-22*F)))
        # The head stays where it is: the neck takes up what the shoulders do.
        n=at('Neck'); s=np.clip((.86+.25*rise-n[1])/ln('Head'),-.75,.9); rot('Neck',frame(np.array([0,s,-np.sqrt(1-s*s)]))); rot('Head',frame(up(-4)))
        for t,a in (('Tail1',8),('Tail2',0),('Tail3',-6)):
            w=wave(p,mid+.35+.08*int(t[-1])); rot(t,frame(-up(-a-14*w*g['bend'])*np.array([1,1,1])))
        for side,sx in (('L',-1),('R',1)):
            z,y,down,u=foot(p,g['H'+side],S,.22-.38 if name=='gallop' else .22-.36,.24 if name=='gallop' else .17)
            toe=np.array([sx*.105,.044+y,z])
            lean=(-24+52*u+6*u**4) if down else 34-58*u+48*np.sin(np.pi*u)      # of the foot from heel to toe, degrees back from straight down
            a=np.radians(lean); h=np.array([0,-np.cos(a),np.sin(a)]); ankle=toe-h*ln('Toes_'+side)
            hip=at('Thigh_'+side); knee,got,far=two(hip,ankle,ln('Shin_'+side),ln('Hock_'+side),np.array([sx*.12,.1,-1.]))
            miss.append((far if down else 0,name,'H'+side,round(p,2)))
            rot('Thigh_'+side,frame(knee-hip)); rot('Shin_'+side,frame(got-knee)); rot('Hock_'+side,frame(h))
            flat=low[I['Toes_'+side]][:3,:3]; flat=flat/np.linalg.norm(flat,axis=0)
            c=np.radians((0 if down else -34+34*min(u*1.6,1)-0) ); X=np.array([[1,0,0],[0,np.cos(c),-np.sin(c)],[0,np.sin(c),np.cos(c)]]); rot('Toes_'+side,X@flat)
            z,y,down,u=foot(p,g['F'+side],S,-.30-S*g['F'+side][1]*.5-.05,.22 if name=='gallop' else .15,.4)
            f=np.array([sx*.13,.090+y,z]); lean=(-24+52*u) if down else 28-52*u+58*np.sin(np.pi*min(u*1.15,1))
            a=np.radians(lean); h=np.array([0,-np.cos(a),np.sin(a)]); wrist=f-h*ln('Fingers_'+side)
            sh=at('Upper_'+side); el,got,far=two(sh,wrist,ln('Fore_'+side),ln('Hand_'+side),np.array([sx*.25,-.15,1.]))
            miss.append((far if down else 0,name,'F'+side,round(p,2)))
            rot('Upper_'+side,frame(el-sh)); rot('Fore_'+side,frame(got-el)); rot('Hand_'+side,frame(h))
            flat=low[I['Fingers_'+side]][:3,:3]; flat=flat/np.linalg.norm(flat,axis=0)
            c=np.radians(0 if down else -28+28*min(u*1.4,1)-40*np.sin(np.pi*u)); X=np.array([[1,0,0],[0,np.cos(c),-np.sin(c)],[0,np.sin(c),np.cos(c)]]); rot('Fingers_'+side,X@flat)
        out.append([list(x) for x in L])
    return out,1/g['f'],S,miss
if __name__=='__main__':
    r=Rig()
    for n in GAITS:
        out,T,S,miss=make(r,n); print(n,'stride %.2f m, %.3f s'%(S,T),'worst reach',sorted(miss,reverse=True)[:6])
        print('  p   '+'  '.join(f'{e:>13}' for e in('HL','HR','FR','FL','hips','chest','head')))
        for k in range(0,FRAMES,2):
            W=r.world(out[k]); f=lambda b:'%6.2f %6.2f'%tuple(W[r.id[b]][1:3,3]); print('%.2f'%(k/FRAMES),*[f(b) for b in('Toes_L','Toes_R','Fingers_R','Fingers_L','Hips','Chest','Head')],sep='  ')
