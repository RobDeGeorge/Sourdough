"""What comes through: python3 come.py <wardrobe.glb> <shaped folder> <postures,…|all> [part of parts] [picture person top legs feet out.png]
On the standing body as modelled is marked what of each piece lies covered by the one over it, from 15 mm inside the edge on. Seen marked cloth
in any posture, on anybody, with the covering piece less than 30 mm behind it, has come through. Pixels, of 300 x 300; from the player's eye and from outside."""
import sys,json,time; from see import *; import hide
D=sys.argv[2]; people=json.load(open(D+'/people.json')); pick=list(POSES) if sys.argv[3]=='all' else sys.argv[3].split(','); part=[int(q) for q in sys.argv[4].split('/')] if len(sys.argv)>4 and '/' in sys.argv[4] else [0,1]; names=[x['name'] for x in o]; U='_Under' if 'Feet_Laced_Under' in M else ''
def combos():
    for bt in('Bottom_Oilskin','Bottom_Work'):
        for t in TOPS:
            for ft in FEET:
                oil=bt=='Bottom_Oilskin'; low=[bt+('_Tucked' if U and not oil and ft=='Feet_SeaBoot' else U)]+(['Bottom_Work_Cuffs'] if not oil and ft=='Feet_Laced' else []); f=ft+(U if oil or ft=='Feet_Laced' else ''); mid=['Top_Shirt_Under'] if t=='Top_Waistcoat' else []
                over={low[0]:[t]+([f] if not oil and ft=='Feet_SeaBoot' else [])}; [over.__setitem__(q,[t]) for q in mid]
                if f!='Feet_SeaBoot' or oil: over[f]=low
                yield (bt[7:],t[4:],ft[5:]),[t,*mid,*low,f],over
marks={}
def mark(n,over):
    k=(n,tuple(over))
    if k not in marks:
        x=M[n]; c=hide.cover(n,over,round_=True); d=hide.geodesic(x['POSITION'].astype(float),x['F'],np.where(~c)[0],.05) if (~c).any() else np.full(len(c),9.); marks[k]=(c&(d>.015))[x['F']].all(1)
    return marks[k]
C=list(combos()); [mark(n,v) for _,_,ov in C for n,v in ov.items()]
raw={n:np.fromfile(f'{D}/{i}.bin','u1') for i,n in enumerate(names)}
for n in names: k=len(M[n]['POSITION']); M[n]['JOINTS_0']=raw[n][:8*k].view('<u2').reshape(k,4).astype(int); M[n]['WEIGHTS_0']=raw[n][8*k:24*k].view('<f4').reshape(k,4)
def person(w):
    for n in names: k=len(M[n]['POSITION']); M[n]['POSITION']=raw[n][24*k+12*k*w:24*k+12*k*(w+1)].view('<f4').reshape(k,3)
    for b in J: A[b]=np.array(people[w]['joints'][b])
def look(nn,ov,n):
    """Pixels per piece that came through, from the eye and from outside, and the pictures."""
    T=pose(**POSES[n]); head=(T[J.index('chest')]@np.array([0,A['head'][1]+.08,-.13,1]))[:3]; res=[]
    for i,a in enumerate(nn):
        if a in ov: m=mark(a,ov[a]); M[a+'!']=dict(M[a],F=M[a]['F'][m]); M[a+'~']=dict(M[a],F=M[a]['F'][~m])
    two=[a+'~' if a in ov else a for a in nn]+[a+'!' for a in nn if a in ov]
    for eye,to,f in((head,np.array([0,.55,-.42]),.62),(np.array([.9,1.25,-1.5]),np.array([0,.72,-.1]),1.6)):
        q,sh=draw(two,T,eye,to,f); z=draw.z.copy(); out={}; sp=np.zeros(q.shape,bool)
        for i in range(len(nn),len(two)):
            m=q==i
            if m.any(): a=two[i][:-1]; draw(ov[a],T,eye,to,f); m&=np.isfinite(draw.z)&(np.nan_to_num(draw.z-z,posinf=9)<.03)
            if m.any(): out[a]=int(m.sum()); sp|=m
        res.append((out,q,sh,sp,[nn.index(a[:-1]) if a[-1] in '!~' else nn.index(a) for a in two]))
    return res
if len(sys.argv)>5:
    _,who_,t,l,ft,png=sys.argv[4:10]; person([p['name'] for p in people].index(who_)); _,nn,ov=next(c for c in C if c[0]==(l,t,ft)); K=np.array([(200,30,30),(225,165,20),(60,60,200),(235,235,235),(120,80,60)]); T_=[]
    for n in pick:
        for e,(out,q,sh,sp,idx) in enumerate(look(nn,ov,n)):
            print(n,('eye','outside')[e],out); im=np.zeros((R_,R_,3))+110; [im.__setitem__(q==i,K[j]) for i,j in enumerate(idx)]; im*=(.45+.6*sh)[...,None]; im[sp]=(0,255,0); T_.append(im.clip(0,255).astype('u1'))
    Image.fromarray(np.concatenate([np.concatenate(T_[0::2],1),np.concatenate(T_[1::2],1)],0)).resize((len(T_)//2*520,1040)).save(png); sys.exit()
by={}; worst=[]; t0=time.time(); all_=[0,0]
for w in range(part[0],len(people),part[1]):
    person(w); s=[0,0]
    for c,nn,ov in C:
        for n in pick:
            for e,r in enumerate(look(nn,ov,n)):
                b=sum(r[0].values()); s[e]+=b
                for a,v in r[0].items(): k=(('eye','outside')[e],a); by[k]=by.get(k,0)+v
                if b: worst.append((b,people[w]['name'],n,*c,('eye','outside')[e],r[0]))
    all_[0]+=s[0]; all_[1]+=s[1]; print(f"{people[w]['name']:22} eye {s[0]:4} outside {s[1]:4}   {time.time()-t0:.0f} s",flush=True)
print('ALL eye',all_[0],'outside',all_[1],by); [print(x) for x in sorted(worst,key=lambda x:-x[0])[:15]]
