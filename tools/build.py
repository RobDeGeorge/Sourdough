from ana import *
from voice import follow,harmonics,synth,band,HOP
from bubbles import bubbles
import os
P=[] # (key, file, kind, mode, args)
def A(key,f,kind,mode,**k): P.append((key,f,kind,mode,k))
for f in ['5-188655','5-181766','4-180380','5-193339']: A('rain',f'cc0/{f}*','n','tex')
for f in ['1-50060','3-157149','4-166661']: A('downpour',f'cc0/{f}*','n','tex')
for f in ('night1','night2','night3'): A('jungle',f'jun/c/{f}.wav','n','tex') # rainforest nights in Guatemala and the Cook Islands, and a river in flood (CC0, AustralWaves)
for f in ('falls1','falls2','falls3'): A('falls',f'jun/c/{f}.wav','water','tex')
for f in ('082526_cicadasounds2_0','082526_cicadasounds_0'): A('cicada',f'jun/w/{f}.wav','n','tex')
for f in ['2-117625','2-82367','2-73260']: A('roof',f'cc0/{f}*','n','tex')
for f in ['5-202898','2-72970','2-101676']: A('puddle',f'cc0/{f}*','water','tex')
for f in ['4-182613-A','4-182613-B','5-208810-A']: A('sea',f'cc0/{f}*','n','tex')
A('wave','cc0/2-125966*','n','cut',at=[(1.15,2.8),(2.7,4.3)],fi=.35,fo=.6); A('wave','cc0/2-133863*','n','cut',at=[(1.9,4.9)],fi=.5,fo=1); A('wave','cc0/5-208810-B*','n','cut',at=[(0,3)],fi=.4,fo=1); A('wave','cc0/5-208810-A*','n','cut',at=[(.1,3.9),(3.7,5)],fi=.4,fo=.6)
A('wind','raw/b_wind.ogg.wav','n','tex',at=[(.6,14.2)]); A('wind','cc0/3-117504-A*','n','tex'); A('howl','cc0/5-179496-A*','tone','tex'); A('howl','cc0/5-179496-B*','tone','tex')
A('stream','raw/b_stream.ogg.wav','water','tex',at=[(4,40)])
for f in ['3-145774','3-158476','4-182368','1-17808-A']: A('fire',f'cc0/{f}*','n','tex',eq=.5,dn=1.6)
A('hearth','raw/b_fireplace.ogg.wav','n','tex',at=[(1,15)])
A('pop','cc0/1-17808-B*','n','cut',at=[(1.02,1.35)],dn=1.5); A('pop','cc0/5-189212*','n','cut',at=[(.62,.95),(1.0,1.25)],dn=1.5); A('pop','cc0/4-182368*','n','cut',at=[(1.12,1.4)],dn=1.5); A('pop','cc0/3-158476*','n','cut',at=[(3.33,3.55),(3.62,3.8)],dn=1.5)
for f,a in [('3-144891-B',(.75,5)),('4-156993',(.4,3.6)),('5-156999-A',(1.05,5)),('5-156999-E',(0,5)),('5-156999-C',(.15,5))]: A('thunder',f'cc0/{f}*','n','cut',at=[a],fi=.01,fo=1.6)
for f,a in [('1-101296-B',(.8,5)),('4-161519',(0,5)),('3-144891-A',(.4,4.6))]: A('rumble',f'cc0/{f}*','n','cut',at=[a],fi=.4,fo=1.6,lp=2500,dn=1)
for n,L,kind in [('page',['book_flip_1','book_flip_2','book_flip_3'],'n'),('coins',['handle_coins','handle_coins_2'],'ring'),('pot',['metal_pot_1','metal_pot_2','metal_pot_3'],'ring'),('cloth',['cloth_1','cloth_2','cloth_3','cloth_4'],'n'),('jacket',['cloth_belt','cloth_belt_2'],'n'),('gear',['belt_handle_1','belt_handle_2','handle_small_leather','handle_small_leather_2'],'n'),('creak',['creak_1','creak_2','creak_3'],'bird')]:
    for f in L: A(n,f'raw/k_{f}.wav',kind,'whole')
A('hinge','raw/p_1-51805-A*','bird','cut',at=[(.6,1.95),(2.7,4.9)],dn=1.5); A('hinge','raw/p_1-51805-E*','bird','cut',at=[(3.6,4.75)],dn=1.5)
for f in ['2-141563','2-173559','2-173607','3-203371','3-203374']: A('glass',f'raw/p_{f}*','ring','whole')
A('pour','raw/p_3-108451*','n','cut',at=[(1.02,4.95)],dn=1,fo=.3); A('pour','raw/p_3-145719*','n','cut',at=[(1.3,4.95)],dn=1,fo=.3)
for f in ['2-144031','3-147343','2-81112']: A('can',f'raw/p_{f}*','n','whole')
N=dict(h=64,ref=1,dn=3)
for i in range(10): A('shoe',f'raw/k_footstep_{i}.wav','n','whole',h=32,md=2)
for k,f in (('sconc','concrete'),('swood','wood'),('sgrass','grass'),('ssnow','snow')):
    for i in range(5): A(k,f'an/f_footstep_{f}_00{i}.wav','n','whole',h=32,**(dict(md=12,mg=.007,mh=.12) if k in('ssnow','sgrass') else dict(md=1)))
for k,L in (('gravel',['4-117627']),('leaves',['4-218304-A','4-218304-B'])):
    for f in L: A(k,f'cc0/{f}*','n','steps',dn=1.6,h=32)
# Whole steps, heel to toe, from CC0 recordings on OpenGameArt: Corsica_S (snow over gravel), Fantozzi (stone, sand), TinyWorlds (wood, leaves, gravel), sand walk
FT='feet/w/'; CS=FT+'corsica_s-walking_in_snow_Corsica_S-Walking_in_Snow_Corsica_S-Walking_on_snow_covered_gravel_'
for i in (4,5,7,8,9,10,12,14): A('snow',CS+f'{i:02d}.wav','n','whole',h=32,dn=1.2,fo=.12)
for i in (2,3,4,5,6,8,9,10,11,13,17,19,21,24): A('snow',CS+f'and_ice_{i:02d}.wav','n','whole',h=32,dn=1.2,fo=.12)
for q in ('L1','L2','L3','R1','R2','R3'):
    A('stone',FT+f'Fantozzi-footsteps_Fantozzi-footsteps_flac_Fantozzi-Stone{q}.wav','n','whole',h=32,fo=.08); A('sand',FT+f'Fantozzi-footsteps_Fantozzi-footsteps_flac_Fantozzi-Sand{q}.wav','n','whole',h=32,fo=.08)
A('leaves','jun/c/forestwalk.wav','n','steps',dn=1.6,h=32); A('sand','jun/c/sandwalk.wav','n','steps',dn=1.4,h=32)
A('sand',FT+'sand_footsteps_0.wav','n','steps',dn=1.4,h=32)
A('gravel',FT+'_kdd_DifferentSteps_0_gravel.wav','n','whole',h=32,fo=.1)
for i in (1,2): A('leaves',FT+f'_kdd_DifferentSteps_0_leaves0{i}.wav','n','whole',h=32,fo=.08)
for i in (1,2,3): A('plank',FT+f'_kdd_DifferentSteps_0_wood0{i}.wav','n','whole',h=32,md=1)
# Steps in shallow water, stamping in water, thin puddles and mud, one CC0 recording each so that all steps of a walk belong together; squelches from real mud. Sources in README.md, cut by cut_steps.py. Every bubble is followed by itself
for k_,n_ in (('wade',14),('stomp',10),('splash',16),('mud',16)):
    for i in range(n_):
        if os.path.exists(f'fs/n/{k_}_{i:02d}.wav'): A(k_,f'fs/n/{k_}_{i:02d}.wav','n','whole',h=32,fo=.06,bub=1)
for i in range(1,26): A('suck',f'mw/n/mud_{i:02d}.wav','n','whole',h=32,fo=.05,bub=1)
for f in ['1-81001-A','1-103999-A']: A('knock',f'raw/p_{f}*','n','auto',gap=.15,h=32,md=1)
for i in (1,2,3,4): A('door',f'raw/k_door_close_{i}.wav','n','whole',h=32,md=2)
for f in ('book_close','book_place_1','book_place_2','book_place_3'): A('book',f'raw/k_{f}.wav','n','whole',h=32,md=1)
for f in ('3-155570','2-118817'): A('key',f'raw/p_{f}*','n','auto',gap=.09,dn=2.5,h=32)
# Animals: whole calls, followed note by note (tools/voice.py). US National Park Service recordings, public domain.
VO=[] # (key, file, band, ridge width, how many ridges, loudness range, cut into notes?, stretches)
def V(key,f,lo,hi,B,K,down,notes,at):
    for a,b in at: VO.append((key,f,lo,hi,B,K,down,notes,a,b))
W_='wild/w/'
V('robin',W_+'romo-AMROROMO518*',1500,8500,350,6,38,0,[(61,61.38),(80.1,80.44),(7.79,8.15),(91.78,92.12),(70.11,70.47),(46.02,46.38),(44.08,44.36),(81.37,81.7),(88.26,88.62),(49.21,49.57)])
V('robin2',W_+'romo-AMROROMO622*',1600,8500,320,5,36,0,[(19.39,19.79),(22.87,23.14),(18.1,18.38),(32.02,32.3),(27.81,28.07),(31.4,31.76),(32.57,32.9),(57.73,57.98)])
V('song',W_+'romo-SOSP4*',1900,11500,450,7,42,1,[(3.8,5.66),(29.5,32.0),(49.76,52.7)]); V('song2',W_+'romo-SOSPROMO6*',1900,11500,450,7,42,1,[(82.07,84.6),(68.96,71.5),(42.88,45.3)])
V('wren',W_+'romo-HOWRROMO622*',1600,11500,450,7,44,1,[(11.53,14.42),(3.28,6.44),(17.58,20.82)])
V('thrush',W_+'gal_nri-Hermit*',1500,9000,300,9,44,0,[(1.2,2.6),(4.95,6.6)]); V('thrush',W_+'romo-HETHROMO525*',1500,8500,320,8,38,0,[(109.28,110.5),(132.9,134.15),(101.98,103.3),(118.2,119.6)])
V('chick',W_+'romo-MOCHROMO624*',2300,11500,450,12,44,1,[(1.53,3.06),(4.74,6.25),(27.73,29.13),(31.14,32.1),(8.78,10.35)])
V('gros',W_+'romo-BHGR3*',1300,9500,350,5,36,1,[(3.0,6.0),(68.3,71.15),(30.85,33.9),(56.35,59.2)])
V('white',W_+'gal_nri-SparrowG*',1800,10000,450,6,42,1,[(.15,2.92),(11.02,13.47)])
V('gull',W_+'gal_588*',500,7800,260,14,36,0,[(.42,.67),(.7,.96),(1.0,1.26),(1.29,1.55),(2.18,2.43),(2.48,2.73),(3.08,3.33),(3.38,3.63),(3.98,4.22)])
V('owl',W_+'gal_nri-Spotted*',420,2200,120,5,34,0,[(.42,.8),(1.88,2.2),(2.2,2.66),(3.83,4.4)])
V('cricket',W_+'gal_nri-Cricket.wav',3800,5400,350,1,16,0,[(10.75,11.13),(20.38,20.68),(19.89,20.17),(19.21,19.5),(17.18,17.48),(16.8,17.11),(12.48,12.83)])
V('cricket6','cc0/3-162786*',2300,9000,380,4,38,0,[(3.6,3.88),(1.84,2.18),(2.72,3.04),(4.0,4.33),(.61,.88),(1.01,1.32),(3.16,3.48)])
V('creek',W_+'yell-ChorusF*',700,7000,480,8,34,0,[(25.06,25.42),(39.98,40.34),(6.68,7.05),(29.85,30.22),(2.01,2.38),(8.72,9.16)]); V('ribbit',W_+'yell-2015*',650,6500,480,14,42,0,[(115.54,115.93),(114.3,114.8),(118.92,119.53),(103.75,104.25),(101.68,102.11),(116.15,116.72)])
V('quonk',W_+'gal_nri-Green*',700,7000,300,18,36,0,[(3.39,3.57),(.6,.78),(8.58,8.76),(8.04,8.24),(1.66,1.84),(5.42,5.59),(2.88,3.06)]); V('grunt',W_+'gal_nri-Pig*',120,4500,220,12,36,0,[(.69,.95),(.95,1.25)])
# Hawaiian rainforest at dawn (Kipuka Ki, Dr. Jacob Job, US National Park Service). apa: honeycreeper trills, slur: rising slurs, iiwi: high falling songs
KP='jun/w/kipuka.wav'
V('apa',KP,1800,7000,420,7,30,1,[(56.35,57.6),(91.45,94.2),(70.95,73.05),(64.76,66.95),(98.35,101.2),(105.75,107.75),(440.75,443.4),(414.0,416.35)])
V('slur',KP,1700,6500,420,5,28,1,[(158.05,159.7),(188.06,189.2),(138.78,140.0),(571.33,572.7),(191.33,193.7),(162.3,165.1),(180.35,181.2)])
V('iiwi',KP,2700,9000,450,4,26,1,[(1992.1,1993.65),(2014.3,2018.4),(1988.37,1990.5),(2109.85,2112.4),(1745.54,1749.85),(1831.57,1834.7)])
V('omao',KP,1500,5200,300,4,28,0,[(9.7,10.5),(10.75,11.9),(15.55,16.3),(16.35,17.4),(1553.68,1554.4),(1561.6,1562.6)])
def notes(y): # where one note ends and the next begins, and which notes in a row are the same one repeated
    h=44; e=np.convolve(y*y,np.hanning(5*h)/(2.5*h),'same')[::h]**.5; pk,_=find_peaks(e,height=e.max()*.05,distance=22); c=[0]
    for a,b in zip(pk[:-1],pk[1:]):
        m=a+int(e[a:b+1].argmin())
        if e[m]<min(e[a],e[b])*.14 and m-c[-1]>=28: c.append(m)
    c.append(len(e)); c=[0]+[u for u in c[1:-1] if c[-1]-u>=28]+[c[-1]]; S=[]
    for a,b in zip(c[:-1],c[1:]):
        F,t,Z=stft(np.pad(y[a*h:b*h],(0,2048)),SR,nperseg=512,noverlap=384); S.append(abs(Z)**.6)
    g=[0]
    for p,q in zip(S[:-1],S[1:]):
        m=min(p.shape[1],q.shape[1]); r=max(np.corrcoef(p[:,s:m].ravel(),q[:,:m-s].ravel())[0,1] if s>=0 else np.corrcoef(p[:,:m+s].ravel(),q[:,-s:m].ravel())[0,1] for s in range(-6,7)); g.append(g[-1] if r>.72 and max(p.shape[1],q.shape[1])<1.35*m else g[-1]+1)
    return [[round(a*h/SR,4),round(b*h/SR,4),k] for a,b,k in zip(c[:-1],c[1:],g)]
def jobv(q):
    key,f,lo,hi,B,K,down,nt,a,b=q; x=read(f); p=.06; o=max(0,a-p); x=band(x[int(o*SR):int((b+p)*SR)],lo*.8,hi*1.15); T=follow(x,lo,hi,B,K,down,2 if key in ('gull','creek','ribbit','quonk','grunt') else 20); i0=int(round((a-o)*SR/HOP)); n=int((b-a)*SR/HOP); C=[]; w=np.ones(n+1); k=min(80,n//4); w[:10]=np.sin(np.linspace(0,np.pi/2,10))**2; w[-k:]=np.cos(np.linspace(0,np.pi/2,k))**2
    for s,F,A,ph in T:
        i=max(s,i0); j=min(s+len(F),i0+n)
        if j-i>=6: C.append((i-i0,F[i-s:j-s],A[i-s:j-s]*w[i-i0:j-i0],float((ph+2*np.pi*((F[:i-s]+F[1:i-s+1])/2).sum()*HOP/SR)%(2*np.pi))))
    y=synth(C,n*HOP); r=np.convolve(y*y,np.ones(882)/882,'same')**.5; return key,dict(F=[],E=None,n=n,T=C,sp=0,L=float(np.percentile(r,95)),h=HOP,md=[],cut=notes(y) if nt else [])
# Farm animals: voices with breath and rasp in them. Every harmonic is followed as above, and what is left over is kept as noise bands. All CC0, by way of ESC-50.
MX=[] # (key, file, pitch range of the throat, highest tone, stretch)
def X(key,f,f0,f1,hi,at):
    for a,b in at: MX.append((key,f'farm/e/{f}.wav',f0,f1,hi,a,b))
X('roost','3-149189-A',330,760,8000,[(1.71,3.38)]); X('roost','3-154957-A',330,760,8000,[(0,2.66)]); X('roost','5-200334-B',330,760,8000,[(.57,2.4)]); X('roost','5-200339-A',330,760,8000,[(1.34,3.2)]); X('roost','5-233160-A',330,760,8000,[(.29,1.92)]); X('roost','2-71162-A',330,760,8000,[(1.17,3.17)])
X('cluck','3-187549-B',280,700,6500,[(.43,.59),(.65,.81),(.88,1.04),(4.12,4.27)]); X('cluck','3-187549-A',280,700,6500,[(.72,.85),(.97,1.08),(1.22,1.34)]); X('cluck','4-232495-A',280,700,6500,[(.32,.64)])
X('bawk','3-187549-B',280,700,7000,[(1.46,2.14),(4.32,4.96)]); X('bawk','4-197103-A',280,700,7000,[(.93,1.52),(1.75,2.17),(2.3,2.89),(4.27,4.98)]); X('bawk','4-232495-A',280,700,7000,[(1.05,1.47),(2.95,3.34)])
X('moo','3-163727-A',65,260,4200,[(.01,2.01)]); X('moo','5-194899-B',65,260,4200,[(.13,2.5)]); X('moo','5-194899-C',65,260,4200,[(.74,2.52)]); X('moo','5-194899-D',65,260,4200,[(.04,2.25),(3.69,4.42)]); X('moo','5-194899-A',65,260,4200,[(.3,1.28)]); X('moo','1-202111-A',65,260,4200,[(.57,2.02)])
X('baa','1-121951-A',110,420,6500,[(.75,1.73)]); X('baa','3-140199-C',110,420,6500,[(.2,1.5)]); X('baa','3-197408-B',110,420,6500,[(1.9,3.17)]); X('baa','5-200329-A',110,420,6500,[(0,.8),(1.13,1.78),(1.96,3.18)]); X('baa','5-200329-B',110,420,6500,[(2.14,3.02)]); X('baa','5-200329-C',110,420,6500,[(.84,2.18)])
X('oink','3-257858-A',60,260,5000,[(.23,.48),(.74,1.04),(2.76,3.08),(3.39,3.76),(4.46,4.77)]); X('oink','4-147240-A',60,260,5000,[(.49,.66),(2.66,2.87),(4.17,4.54)]); X('oink','4-147240-B',60,260,5000,[(1.5,1.73),(2.07,2.27)])
X('squeal','1-260640-A',250,1000,8000,[(0,1.94)]); X('squeal','3-233151-A',250,1000,8000,[(0,1.64)]); X('squeal','2-158746-B',250,1000,8000,[(1.94,2.73)])
X('bark','3-155312-A',220,750,7000,[(.02,.28),(.35,.69),(.69,1.03),(1.05,1.43),(2.41,2.69),(2.92,3.22),(3.65,3.94),(4.37,4.68)]); X('bark2','4-191687-A',220,750,7000,[(.28,.59),(.77,1.03),(1.77,2.04),(2.87,3.12),(3.63,3.85),(4.32,4.56)])
X('meow','4-133047-C',330,950,9000,[(.03,.71),(1.28,2.38),(2.87,3.54),(4.06,4.8)]); X('meow','4-149940-A',330,950,9000,[(.85,1.85),(2.45,3.31)]); X('meow','5-214759-B',330,950,9000,[(.12,.83),(2.42,3.17)])
X('caw','4-188287-A',280,700,7000,[(.04,.31),(.64,.9),(1.16,1.43),(1.81,2.08),(2.52,2.78)]); X('caw','1-75162-A',280,700,7000,[(.07,.91),(1.15,1.83),(1.92,2.45),(2.76,3.32)])
X('buzz','5-195518-A',95,280,4500,[(.05,1.7),(1.7,3.4)]); X('buzz','1-46938-A',95,280,4500,[(.1,1.6)]); X('buzz','3-104761-B',95,280,4500,[(.4,2.1)])
A('swarm','farm/e/5-198278-A.wav','tone','tex'); A('swarm','farm/e/5-198278-C.wav','tone','tex')
A('motor','farm/e/4-186936-A.wav','tone','tex',at=[(.05,4.95)]); A('motor','farm/e/3-128160-A.wav','tone','tex',at=[(.05,4.95)])
def jobm(q):
    key,f,f0,f1,hi,a,b=q; HP=64; x0=hp(read(f),60); p=.08; o=max(0,a-p); i0=int(round((a-o)*SR/HP)); x=x0[int(o*SR):int((b+p)*SR)]; x=np.r_[x,np.zeros(max(0,int((b+p-o)*SR)-len(x)))]; n=int((b-a)*SR/HP); es=4
    T,r=harmonics(x,f0,f1,hi); nf=np.percentile(envs(x0,128),4,axis=0)*1.3; E=np.sqrt(np.maximum(envs(r,128)**2-nf**2,0)); g=np.arange(n)*HP/128+i0*HP/128
    E=np.stack([np.interp(g,np.arange(len(E)),E[:,k]) for k in range(E.shape[1])],1); w=np.ones(n); m=max(2,min(n//4,int(.010*SR/HP))); w[:m]=np.sin(np.linspace(0,np.pi/2,m))**2; m=min(n//3,int(.035*SR/HP)); w[-m:]=np.cos(np.linspace(0,np.pi/2,m))**2; C=[]
    for s,F,A,ph in T:
        i=max(s,i0); j=min(s+len(F),i0+n)
        if j-i>=6: C.append((i-i0,F[i-s:j-s],A[i-s:j-s]*w[i-i0:j-i0],float((ph+2*np.pi*((F[:i-s]+F[1:i-s+1])/2).sum()*HP/SR)%(2*np.pi))))
    z=x[i0*HP:(i0+n)*HP]; fi=fine(r,128); k=i0*HP; F=[fi[0][k//32:(k+n*HP)//32],fi[1][k//16:(k+n*HP)//16]]
    return key,dict(F=F,E=E*w[:,None],n=n,T=C,sp=0,L=float(np.percentile(np.convolve(z*z,np.ones(882)/882,'same')**.5,95)),h=HP,md=[],es=es)
T_.update(note=(512,11,5,.05),hoot=(2048,12,10,.02),croak=(1024,10,6,.03))
def job(q):
    key,f,kind,mode,k=q; h=k.get('h',128); FT=h/SR; R=128//h; fr=lambda t:int(round(t/FT)); f1=lambda t:int(round(t*SR/128)); x=hp(read(f),k.get('hp',28))
    if mode=='tex' and 'at' in k: a,b=k['at'][0]; x=x[int(a*SR):int(b*SR)]
    nz=np.flatnonzero(abs(x)>1e-3); x=x[nz[0] if mode=='whole' else 0:nz[-1]+1]; x=np.r_[np.zeros(64) if k.get('md') else [],x,np.zeros(512)]
    W,thr,mn,df=T_[kind]; tr,y=tones(x,W,thr,mn,df); y=y[:len(x)]
    if k.get('bub'):
        B,y=bubbles(x); tr=[]
        for at,f,a,d,sl,g,ph in B:
            s=at//h; m=max(5,min(int((a+d*4.5)*SR)//h+2,(len(x)-s*h)//h)); t=(np.arange(m)*h+s*h-at)/SR; u=np.maximum(t,0)
            tr.append((s,f*(1+np.clip(sl*u,-.6,1.5)),g*np.where(t<=0,0,np.sin(np.pi/2*np.minimum(u/a,1))**2*np.exp(-np.maximum(u-a,0)/d)),(ph+np.pi/2-2*np.pi*f*(at-s*h)/SR)%(2*np.pi)))
        tr.sort(key=lambda t:t[0])
    elif k.get('ref'):
        tr,y=refine(x,tr,h); t2,_=tones(y,W,thr,mn,df); t2,y=refine(y,t2,h); top=max([t[2].max() for t in tr+t2] or [0]); tr=sorted([t for t in tr+t2 if t[2].max()>top*.0025],key=lambda t:t[0])
    else: tr=[(s,F,A_,-1) for s,F,A_ in tr]
    E0=envs(y,128)
    lv0=np.convolve(np.sqrt((E0[:,CE>erb(150)]**2).sum(1)),np.hanning(11)/5,'same')
    for s,F,A_,_ in tr: a_=A_[::R]; s0=s//R; m=min(len(a_),len(lv0)-s0); lv0[s0:s0+m]+=a_[:m]
    MD=[]
    if k.get('md'):
        e=np.convolve(abs(x),np.ones(88)/88,'same'); pk,_=find_peaks(np.r_[0,e,0],height=e.max()*k.get('mh',.3),distance=int(k.get('mg',.045)*SR)); pk=pk[:k['md']]
        for p in pk:
            a=p
            while a>1 and e[a]>e[p]*.25: a-=1
            nxt=min([z for z in pk if z>p] or [p+int(.16*SR)]); best=min(((lambda r:((r[1][max(0,p-900):p+2200]**2).sum(),z,r))(modes(y,max(0,a/SR-z),min(.16,max(.05 if k.get('mg',1)>.02 else .012,(nxt-a)/SR)),1400)) for z in (.0015,.0009,.0004,.0001)),key=lambda q:q[0]); M,y=best[2]; MD+=[[max(0,a/SR-best[1])]+m for m in M]
    E=envs(y,h); fi_=fine(y,128) # ticks keep one shared grid: 32 and 16 samples
    if k.get('dn'): fl=np.percentile(E,12,axis=0)*k['dn']; E=np.sqrt(np.maximum(E**2-fl**2,0))
    if k.get('ref') and mode!='tex': E*=.5
    if k.get('lp'): E*=1/np.sqrt(1+(inv(CE)/k['lp'])**4)
    n=len(E); n0=len(lv0); db=20*np.log10(lv0+1e-7); cuts=[]
    if mode=='tex': cuts=[(0,n0,0)]
    elif mode=='whole': on=np.flatnonzero(db>db.max()-46); cuts=[(max(0,on[0]-1),min(n0,on[-1]+8),0)]
    elif mode=='cut': cuts=[(f1(a),min(n0,f1(b)),0) for a,b in k['at']]
    elif mode=='auto':
        g=f1(k['gap']); pk,_=find_peaks(db,distance=g,prominence=12,height=db.max()-26)
        for i,p in enumerate(pk):
            a=p
            while a>max(0,p-g) and db[a]>db[p]-28: a-=1
            e=pk[i+1]-3 if i+1<len(pk) else n0-1; b=p
            while b<e and db[b]>db[p]-40: b+=1
            if b-a>4: cuts.append((max(0,a-1),b,0))
    else:
        sm=np.convolve(lv0,np.ones(17)/17,'same'); d=20*np.log10(sm+1e-7); pk,_=find_peaks(d,distance=f1(.36),prominence=7,height=d.max()-20)
        for i,p in enumerate(pk):
            a=p
            while a>max(0,p-f1(.16)) and db[a]>db[p]-22: a-=1
            e=min(p+f1(.5),n0-1,(pk[i+1]-f1(.14)) if i+1<len(pk) else n0-1); b=p
            while b<e and d[b]>d[p]-32: b+=1
            if b-p>=f1(.05) and a>=2: cuts.append((a-1,b,0))
    out=[]
    for a0,b0,_ in cuts:
        a,b=a0*R,min(n,b0*R); m=b-a; w=np.ones(m); fi=max(1,fr(k.get('fi',.003))); fo=max(2,min(m//2,fr(k.get('fo',.09 if mode=='steps' else .05))))
        if mode!='tex': w[:fi]*=np.sin(np.linspace(0,np.pi/2,fi+1)[:-1])**2 if fi>1 else .5; w[-fo:]*=np.cos(np.linspace(0,np.pi/2,fo))**2
        T=[]
        for s,F,A_,ph in tr:
            i=max(s,a); j=min(s+len(F),b)
            if j-i>=4: T.append((i-a,F[i-s:j-s],A_[i-s:j-s]*w[i-a:j-a],(ph+2*np.pi*F[:i-s].sum()*FT)%(2*np.pi) if ph>=0 else -1))
        l=lv0[a0:b0]; md=[[t-a*FT]+m for t,*m in MD if a*FT-.002<=t<b*FT]; pk=l.max(); on=int(np.argmax(l>pk*.5))*R
        if md: pk=max(pk,.6*sum(sorted(m[3] for m in md)[-4:])); on=int(md[0][0]/FT)
        out.append(dict(F=[fi_[0][a*h//32:b*h//32],fi_[1][a*h//16:b*h//16]],E=E[a:b]*w[:,None],T=T,sp=on,L=1 if mode=='tex' else float(np.sqrt(np.convolve(x[a*h:b*h+441]**2,np.ones(441)/441,'same').max())) if k.get('md') else np.percentile(l,98),h=h,md=md))
    return key,mode,k.get('eq',.7),out
def distinct(L): # keep steps that stand well clear of the ground noise around them
    def c(e): l=20*np.log10(np.sqrt((e**2).sum(1))+1e-7); w=np.convolve(l,np.ones(40)/40,'same')[10:-10]; return w.max()-np.percentile(w,25)
    return [q for q in L if c(q['E'])>=17]
def split(key,o): # the lull between heel and toe, so a step can be made of two different feet
    for c in o if key in ('snow','sand','stone','gravel','leaves') else []:
        l=np.sqrt((c['E']**2).sum(1)); h=c['h']/SR; q=np.convolve(l,np.hanning(int(.03/h)),'same'); n=len(q); u,v=int(max(.09/h,n*.25)),int(n*.62); z=(u+int(q[u:v].argmin())) if v>u+3 else n//2; t=np.sort(l)[::-1]; c['L']=float(np.sqrt((t[:max(4,int(.09/h))]**2).mean())*2.2); c['cut']=[[0,round(z*h,4),0],[round(z*h,4),round(n*h,4),1]]
    return o
def jobc(q):
    import hashlib,pickle,os,inspect
    os.makedirs('cache',exist_ok=True); f='cache/'+hashlib.md5((repr(q)+open('ana.py').read()+inspect.getsource(job)+repr(T_)+(hashlib.md5(open(q[1],'rb').read()).hexdigest() if q[4].get('bub') else '')).encode()).hexdigest()
    if os.path.exists(f): return q[0],*(lambda r:(r[1],r[2],split(q[0],r[3])))(pickle.load(open(f,'rb')))
    o=job(q); pickle.dump(o,open(f,'wb')); return o[0],o[1],o[2],split(q[0],o[3])
if __name__=='__main__':
    M={}; how={}
    with Pool(4) as p:
        for key,mode,eq,o in p.imap(jobc,P): o=distinct(o) if mode=='steps' else o; M.setdefault(key,[]).extend(o); how[key]=(mode,eq)
    with Pool(4) as p:
        for key,o in p.imap(jobv,VO,1): M.setdefault(key,[]).append(o); how[key]=('voice',0)
        for key,o in p.imap(jobm,MX,1): M.setdefault(key,[]).append(o); how[key]=('voice',0)
    hd={}; blob=[]; off=0; tot=0
    def put(a):
        global off; b=np.ascontiguousarray(a).astype(np.uint8).tobytes(); blob.append(b); off+=len(b)
    q8=lambda v,g:np.clip(np.round(20*np.log10(v/g+1e-9)*1+91),0,91).astype(int)
    for key,C in M.items():
        mode,eq=how[key]
        if mode=='tex' and len(C)>1: # bring takes from different places to one shared tone colour
            R=[20*np.log10(np.sqrt((c['E']**2).mean(0))+1e-6) for c in C]; mu=np.mean(R,0)
            for c,r in zip(C,R): c['E']=c['E']*10**(np.clip((mu-r)*eq,-15,15)/20)
        lev=np.array([np.sqrt((c['E']**2).sum(1).mean()+sum((a**2).sum()/2 for _,_,a,_ in c['T'])/len(c['E'])) for c in C]) if mode=='tex' else np.array([c['L'] for c in C])
        L=[]
        for c,l in zip(C,lev):
            u=(.08/l) if mode=='tex' else .35/np.median(lev)*(np.median(lev)/l)**.7
            E=c['E']*u if c['E'] is not None else np.zeros((c['n'],0)); g=max(E.max() if E.size else 0,max([a.max()*u for _,_,a,_ in c['T']] or [0]),1e-5); n=len(E)
            o=off if E.size else -off-1; T=[]
            if E.size: Q=q8(E,g) if not c.get('es') else (lambda z:np.where(z<36,0,np.round(z/2).astype(int)*2))(q8(E[::c['es']],g)); put((np.diff(Q,axis=0,prepend=0)&255).T)
            for s,F,a,ph in c['T']:
                fq=np.round(np.log2(np.maximum(F,30)/20)*6000).astype(int); d=np.diff(fq,prepend=0)&65535; T.append([int(s),len(F),round(float(ph),2)]); put(d>>8); put(d&255); put(np.diff(q8(a*u,g),prepend=0)&255)
            
            for q in c['F']: put(q)
            L.append([n,o,round(float(g),5),int(c['sp']),T,[len(q) for q in c['F']],c['h'],[[round(float(m[0]),5),round(float(m[1]),1),round(float(m[2]),1),round(float(m[3]*u),5),round(float(m[4]),2)] for m in c['md']]]+([c.get('cut') or 0]+([c['es']] if c.get('es') else []) if c.get('cut') or c.get('es') else [])); tot+=n*c['h']/SR
        hd[key]=L; print(f"{key:9s} {len(L):3d} x {np.mean([l[0]*l[6]/SR for l in L]):5.2f}s tones {sum(len(l[4]) for l in L)}"+f' modes {sum(len(l[7]) for l in L)}')
    h=json.dumps(hd,separators=(',',':')).encode(); raw=struct.pack('<I',len(h))+h+b''.join(blob); z=base64.b64encode(gzip.compress(raw,9)).decode()
    open('../models.js','w').write("// Sound models learned from free (CC0 / public domain) reference recordings: 40 noise-band shapes and\n// pure-tone paths every 0.7 to 2.9 ms, the ringing tones of knocks and steps, plus fine ticks every 0.4 ms. This is measurement data, not audio. Made by the analyser, read by engine.js.\n(function(r,m){if(typeof module!=='undefined'&&module.exports)module.exports=m;else r.SOUND_MODELS=m;})(typeof self!=='undefined'?self:this,'"+z+"');\n")
    print('seconds',round(tot),'raw MB',len(raw)/1e6,'file MB',len(z)/1e6)
