"""which piece the patches belong to, and a picture: python3 who.py <wardrobe> <shaped> <person> <posture,…> <top> <legs> <feet> <out.png>"""
import sys,json; from see import *
D,person,ps,t,bt,ft,out=sys.argv[2:9]; people=json.load(open(D+'/people.json')); w=[p['name'] for p in people].index(person); u='_Under'
for i,x in enumerate(o):
    n=x['name']; r=np.fromfile(f'{D}/{i}.bin','u1'); k=len(M[n]['POSITION']); M[n]['JOINTS_0']=r[:8*k].view('<u2').reshape(k,4).astype(int); M[n]['WEIGHTS_0']=r[8*k:24*k].view('<f4').reshape(k,4); M[n]['POSITION']=r[24*k+12*k*w:24*k+12*k*(w+1)].view('<f4').reshape(k,3)
for b in J: A[b]=np.array(people[w]['joints'][b])
oil=bt=='Bottom_Oilskin'; nn=[t]+(['Top_Shirt_Under'] if t=='Top_Waistcoat' else [])+[bt+u]+(['Bottom_Work_Cuffs'] if not oil and ft=='Feet_Laced' else [])+[ft+(u if oil or ft=='Feet_Laced' else '')]
C=np.array([(200,30,30),(235,235,235),(225,165,20),(60,60,200),(120,80,60)]) if t=='Top_Waistcoat' else np.array([(200,30,30),(225,165,20),(60,60,200),(120,80,60)]); T_=[]
for n in ps.split(','):
    T=pose(**POSES[n]); head=(T[J.index('chest')]@np.array([0,A['head'][1]+.08,-.13,1]))[:3]
    for e,(eye,to,f) in enumerate(((head,np.array([0,.55,-.42]),.62),(np.array([.9,1.25,-1.5]),np.array([0,.72,-.1]),1.6))):
        q,sh=draw(nn,T,eye,to,f); b,sp=islands(q,nn); print(n,('eye','outside')[e],b,{a:int((sp&(q==i)).sum()) for i,a in enumerate(nn) if (sp&(q==i)).any()})
        im=np.zeros((R_,R_,3))+110
        for i in range(len(nn)): im[q==i]=C[i]
        im*=(.45+.6*sh)[...,None]; im[sp]=(0,255,0); T_.append(im.clip(0,255).astype('u1'))
Image.fromarray(np.concatenate([np.concatenate(T_[0::2],1),np.concatenate(T_[1::2],1)],0)).resize((len(T_)//2*520,1040)).save(out)
