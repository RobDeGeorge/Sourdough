"""The small diverse island: its shape and its places, in metres. y falls inland, the cove is at 0,0."""
import sys, numpy as np
sys.path.insert(0,'/home/kora/mindtide-work/claude-7-shift/docs/island')
from shape import Land, smooth, cove
# How far everything beyond the cove's own square is stretched, and the hill's height.
SIZES={'A':(.52,27),'B':(1.0,42),'C':(1.5,58)}
COAST=[(-60,36),(-95,40),(-130,52),(-165,47),(-188,24),(-172,-5),(-180,-40),(-192,-90),(-182,-140),(-160,-190),(-120,-235),(-75,-262),(-45,-250),(-20,-220),(15,-208),(50,-222),(70,-250),(95,-268),(140,-252),(190,-215),(225,-165),(232,-115),(205,-75),(160,-57),(110,-53),(60,-50),(33,-26),(27,0),(13,7),(6,4.6),(-3,4.2),(-13,8),(-24,19),(-40,29)]
CAPE=[(-70,30),(-100,34),(-132,45),(-163,40),(-180,23),(-164,-6),(-168,-42),(-140,-55),(-95,-40),(-65,-10)]
LAGOON=[(128,-112),(150,-98),(176,-108),(200,-112),(206,-136),(186,-150),(192,-176),(170,-196),(150,-182),(140,-160),(112,-152),(108,-132)]
ISLET=(160,-136)
OUTLET=[(186,-176,0),(204,-190,0),(216,-206,0),(232,-222,0)]
LEDGE=[(-150,-175),(-110,-228),(-60,-225),(-12,-190),(4,-160),(-4,-128),(-40,-108),(-95,-98),(-140,-120)]
STREAM=[(-62,-158),(-38,-150),(-16,-151),(3,-148),(16,-143),(40,-128),(72,-134),(98,-130),(124,-142)]
POOL=(12,-144); HILL=(-82,-165); ARCH=(-197,30)
def warper(s):
    def one(v): return v if abs(v)<=60 else np.sign(v)*(60+(abs(v)-60)*s)
    return lambda p:(one(p[0]),one(p[1]) if p[1]<0 else p[1])
def make(size,step=1.0,box=None):
    s,H=SIZES[size]; W=warper(s); ws=lambda L:[W(p) for p in L]
    if box is None:
        c=np.array(ws(COAST)); box=(c[:,0].min()-60,c[:,0].max()+60,c[:,1].min()-60,110)
    xs=np.arange(box[0],box[1],step); ys=np.arange(box[2],box[3],step); X,Y=np.meshgrid(xs,ys)
    a=Land(X.copy(),Y.copy(),seed=21); a.water=0.; zc=cove(a)
    l=Land(X.copy(),Y.copy(),seed=21); l.water=0.; k=s**.5
    d=l.inside(ws(COAST),wobble=2.5,size=16)
    l.shore(d,[(-400,-16),(-80,-10),(-16,-3.6),(-5,-1.2),(0,0),(4,.95),(9,1.45),(15,2.1),(28,3.4),(70,5.5),(400,8)])
    l.add(smooth(14,40,d)*l.noise(30,4,1)*1.6)
    hx,hy=W(HILL); r=np.hypot((X-hx)/1.25,Y-hy)/(80*s)
    ledge=l.inside(ws(LEDGE),wobble=2,size=12); up=9*k
    l.z=l.z+smooth(0,14*k,d)*up*smooth(-1.0,2.6,ledge+l.noise(5,2,8)*.6)
    l.add((H-up-7)*np.exp(-(r*1.35)**2)*smooth(8,45*k,d)*(1+.12*l.noise(26,4,3)))
    cape=l.inside(ws(CAPE),wobble=1.6,size=8); l.bluff(cape,9+l.noise(16,3,4)*1.1,lip=3.4,ledges=3)
    # A fin of rock off the cape, with a hole the sea has made.
    ax,ay=W(ARCH); fin=np.hypot((X-ax-4)/19,(Y-ay+l.noise(14,2,61)*3.0)/(4.4+l.noise(8,2,64)*1.4))+l.noise(5,2,65)*.10
    l.z=np.maximum(l.z,(8.6+l.noise(6,3,62)*1.2)*smooth(1.12,.78,fin)-3.0*smooth(.9,1.3,fin)-20*(fin>1.3))
    # Flat rock at the cape's foot, full of pools at low tide.
    west=smooth(-60-12*s,-60-50*s,X+l.noise(16,2,66)*10)*smooth(-60-8*s,-60+38*s,Y+l.noise(16,2,67)*10)
    shelf=west*smooth(-26,-16,d)*(cape<-1.5)*(fin>1.1); pools=l.noise(5,3,71)
    l.z=l.z*(1-shelf)+shelf*(.22+pools*1.5)
    lag=l.inside(ws(LAGOON),wobble=4.5,size=13); lag=np.minimum(lag,np.hypot(X-W(ISLET)[0],Y-W(ISLET)[1])-7*k+l.noise(6,2,68)*2); l.z=np.minimum(l.z,np.interp(lag,[-14,-3,0,4,20],[9,.7,.05,-.5,-1.3])+60*(lag<-14))
    low=smooth(-46,-8,lag); l.z=np.where(lag<0,l.z*(1-low*.72)+low*.72*np.minimum(l.z,.55),l.z)
    dune=smooth(60+20*s,60+70*s,X)*smooth(7,16,d)*smooth(48,28,d)*smooth(-2,-16,lag)
    l.add(dune*(1.2+3.4*np.clip(.55+l.noise(20,3,51,ridged=True),0,1.5)))
    from land import curve; od,_,_=l.along(curve(np.array([(*W(p[:2]),0.) for p in OUTLET]),10)); l.z=np.where(d<60,np.minimum(l.z,-.5+np.clip(od+l.noise(6,2,69)*1.2-2.2,0,99)*.75),l.z)
    st=np.array([(*W(p),0.) for p in STREAM])
    sd,_,_=l.along(curve(st,14)); fall=np.hypot(X-W((3,-148))[0],Y-W((3,-148))[1])
    base=l.z.copy(); l.z=l.z-1.3*smooth(4.5,1.2,sd)*(lag<2)
    px,py=W(POOL); pd=np.hypot(X-px,Y-py)+l.noise(5,2,15)*1.2; l.z=np.where(pd<11,np.minimum(l.z,np.interp(pd,[0,6,8.5,11],[2.6,3.2,4.4,6.5])),l.z)
    wet=np.maximum(smooth(1.9,1.2,sd)*(lag<1),smooth(7.6,6.8,pd)); level=3.9
    l.z=np.where(pd<7.4,level,l.z)
    w=1-smooth(0,34,np.hypot(np.maximum(np.abs(X)-60,0),np.maximum(np.abs(Y)-60,0))*(1+.5*l.noise(45,3,41)))
    w=np.where((np.abs(X)<=60)&(np.abs(Y)<=60),1,w); l.z=l.z*(1-w)+zc*w; wet=wet*(w<.5)
    # --- the places, each 0..1, with uneven edges
    n=l.noise(22,3,81)*9; land=(l.z>.4)
    P={}
    P['marsh']=smooth(-24,-7,lag+n*.4)*(lag<0); P['dunes']=np.clip(dune*1.6,0,1)
    P['cape']=smooth(-3,5,cape+n*.3)
    P['heath']=np.maximum(smooth(.80,.50,r+n*.012),smooth(60+15*s,60+45*s,-X+n)*smooth(-60-110*s,-60-80*s,Y+n))*(1-P['cape']*.6)
    P['glade']=smooth(24,13,sd+n*.5)*(X>W((-14,0))[0])*(1-P['marsh'])
    P['wood']=np.clip(smooth(.62,.80,r+n*.012)*smooth(1.75,1.5,r+n*.012)+0,0,1)*smooth(20,30,d+n*.3)*(1-P['heath'])*(1-P['glade'])*(1-P['marsh'])*(1-P['dunes'])*(1-P['cape'])
    for k_ in P: P[k_]=P[k_]*(w<.6)
    q_shelf=shelf*(w<.4); q_fin=(fin<1.4)*1.
    return dict(shelf=q_shelf,fin=q_fin,xs=xs,ys=ys,z=l.z,wet=wet,P=P,mat=l.materials(),d=d,w=w,s=s,H=H,W=W,X=X,Y=Y,land=l)
if __name__=='__main__':
    for k in SIZES:
        q=make(k); on=q['z']>0
        x=q['X'][on]; y=q['Y'][on]; print(k,q['z'].shape,'top %.0f'%q['z'][q['w']<.5].max(),'land %.1f ha'%(on.sum()/1e4),'across %.0f x %.0f'%(np.ptp(x),np.ptp(y)),{n:'%.1f'%((p*on).sum()/1e4) for n,p in q['P'].items()})
