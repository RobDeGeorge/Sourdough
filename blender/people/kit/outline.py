"""Outlines: what kit.rs `Shape` does, and the types."""
import numpy as np; from figure import sm,SH
bell=lambda y,c,lo,hi:np.exp(-((y-c)/np.where(y<c,lo,hi))**2); ip=np.interp
class Shape:
    def __init__(s,frame=0,waist=0,legs=0,trim=0,woman=.5,muscle=0,build=0,chest=0,hips=0,belly=0):
        s.broad=(frame-1.35*woman*max(frame-.5,0))*2.15; s.big=np.clip((muscle-.5)*2.2+max(build,0)*.8,0,1) if trim>0 else 0; s.level=min(frame*2.5,1)*woman; s.trap=min(frame*2.2,1)*(1-.5*woman); s.waist=waist*1.3; s.legs=legs; s.trim=trim*1.1; s.woman=woman; s.fit=np.clip(trim*2,0,1); s.meat=max(muscle,0)*s.fit; s.fat=max(build,0); s.round=max(belly,0)*s.fit; s.bust=woman*max(chest-.35,0)*s.fit; s.hip=woman*max(hips-.1,0)*s.fit
    def lifts(s,y): return s.legs*(.055*np.clip((y-.10)/.785,0,1)-.015*np.clip((y-.93)/.41,0,1))
    def more_in(s): return .05*max(s.waist,0)+.036*max(s.broad,0)
    def arms_in(s,g): p=lambda k:max(g[k],0); return .27*(1-.5*p('build')-.25*p('figure')-.15*p('muscle'))+.05*max(s.waist,0)+.036*max(s.broad,0)
    def of(s,P,arm,g):
        x,y,z=P.T.copy(); T=1-arm; sd=np.where(x<0,-1.,1.)
        # hem
        rd=np.hypot(x/ip(y,(.84,.90,1.0),(.172,.168,.160)),z/ip(y,(.84,.90,1.0),(.120,.120,.112)))+1e-9; on=np.clip(s.trim,0,1)*T*sm(.80,.87,y)*sm(1.08,.98,y); nr=np.where(rd>1,1+((1+(rd-1)*.35)/rd-1)*on,1); x,z=x*nr,z*nr
        # a ribcage in front, a light S behind: cloth goes most of the way toward that line
        t=(1-s.woman)*ip(y,(.90,.96,1.04,1.12,1.20,1.26,1.32,1.36,1.40),(.130,.130,.134,.145,.157,.161,.155,.143,.120))+s.woman*ip(y,(.90,.96,1.04,1.12,1.20,1.26,1.32,1.36,1.40),(.130,.128,.126,.138,.160,.164,.150,.136,.114))+.008*s.meat+.045*s.fat*sm(1.38,1.10,y)+.060*s.round*bell(y,1.03,.12,.15)+.0875*s.bust*bell(y,1.245,.085,.07)
        t=t*np.sqrt(np.maximum(1-(x/.20)**2,.15)); go=.72*s.fit*T*sm(.92,1.0,y)*sm(1.43,1.38,y)*sm(.16,.09,abs(x))*sm(.03,.07,-z); z=np.where(z<0,-(-z+(t+z)*go),z)
        k=sm(.78,.89,y)*T+arm; w=s.waist*bell(y,1.07,.13,.15); h=s.trim*bell(y,.89,.09,.10); o=s.hip*bell(y,.90,.10,.075); fx=1-T*(w*.17+h*.10-o*.16); fz=1-T*np.where(z>0,w*.17+h*.20-o*.12,w*.02+h*.08)
        # legs: straight one below the other, thigh, knee and calf
        mx=ip(y,(.09,.36,.5,.68,.885),(.110,.114,.103,.092,.088))*sd; mz=ip(y,(.09,.36,.5,.68,.885),(.01,.030,.0,-.015,.005)); leg=1-s.trim*ip(y,(.10,.22,.36,.45,.53,.64,.80),(0,.12,.17,.19,.22,.13,.08)); mt=s.meat*ip(y,(.12,.24,.36,.47,.56,.70,.82),(0,.03,.15,.02,.0,.14,.08)); leg=leg+mt+s.hip*ip(y,(.50,.66,.80),(0,.09,.16)); ins=np.where((x-mx)*sd<0,leg+(1-leg)*sm(.60,.74,y),leg)
        ox=-sd*s.fit*ip(y,(.0,.36,.52,.70,.82),(.020,.023,.013,.003,0)); oz=-s.fit*ip(y,(.10,.18,.36,.52,.70),(0,.008,.020,.008,0)); lx=mx+(x-mx)*ins+ox; lx=np.where(s.fit*(y<.80)*(lx*sd<.003)>0,.003*sd,lx)
        X=x*fx*k+lx*(1-k); Z=z*fz*k+(mz+(z-mz)*leg+oz)*(1-k)
        # sleeves: slimmer, and closed round the wrist
        ax_=g['axis']; bx=ip(y,ax_[:,1],ax_[:,0])*sd; bz=ip(y,ax_[:,1],ax_[:,2]); th=arm*(max(.24*s.trim+.043*s.broad-.10*s.meat,0)-.22*s.big)*sm(.93,1.02,y)*sm(1.40,1.27,y); ax,az=(x-bx)*.88,z-bz; r=np.hypot(ax,az)+1e-9; cf=arm*s.fit*sm(ax_[0,1]-.005,ax_[0,1]+.018,y)*sm(1.08-.05*s.big,.96-.03*s.big,y); rr=np.where(r>.034,(.034+(r-.034)*.30)/r,1); q=(1-th)*(1+(rr-1)*cf); X+=(x-bx)*(q-1); Z+=(z-bz)*(q-1)
        # shoulders: broader from the back outward, and a neck that falls to them
        X+=sd*s.broad*.034*(arm+T*sm(.03,.15,abs(x))*sm(.98,1.24,y)); up=s.level*.024*(arm+T*sm(.075,.165,abs(x))*sm(1.24,1.35,y))+s.trap*sm(1.34,1.40,y)*(T*sm(.076,.090,np.hypot(x,z))*ip(abs(x),(.07,.088,.10,.12,.15,.20),(0,.024,.022,.011,0,-.005))-arm*.005)
        return np.c_[X,y+up+T*s.lifts(y)+arm*s.lifts(SH[1]),Z]
NM=["build","muscle","shoulders","chest","belly","hips","neck_thick","frame","waist","legs","trim"]
T={'lean':[-0.35,0.25,0.1,0.05,-0.3,-0.2,0,0.22,0.4,1.0,1.0],'athletic':[-0.1,0.5,0.3,0.2,-0.3,-0.15,.1,0.5,0.5,0.9,0.9],'strong':[0.1,0.85,0.5,0.35,-0.3,-0.1,.5,0.8,0.45,0.8,0.75],'broad':[0.3,0.7,0.6,0.35,-0.1,0.05,.7,1.0,0.3,0.5,0.6],'curvy':[0,.2,0,.55,-.3,.55,0,.25,1.0,.9,.5],'slim':[-.5,.1,0,0,-.2,-.15,0,.22,.25,.7,.8],'average':[-.05,.25,.1,.05,-.1,-.05,0,.25,.3,.55,.7],'sturdy':[.4,.5,.2,.1,0,-.1,.1,.5,.1,.5,.6],'heavy':[.7,.1,0,0,.5,-.5,0,.5,0,.5,.7],'soft':[.3,.1,.05,.2,.5,.1,0,.5,0,.45,.6]}
def one(t,fig):
    d=dict(zip(NM,T[t])) if t else {}; sh=Shape(*(d.pop(k,0) for k in NM[7:]),woman=.5+fig/2,muscle=d.get('muscle',0),build=d.get('build',0),chest=d.get('chest',0),hips=d.get('hips',0),belly=d.get('belly',0)); return sh,dict(d,figure=fig)
KIND={a+' '+(t or 'today'):one(t,f) for a,f,l in (('Man',-1.,('slim','average','soft','sturdy','heavy')),('Woman',1.,('average','sturdy','heavy'))) for t in l}
