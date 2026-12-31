"""python3 people.py <wardrobe.glb> <shaped folder> <postures,…|all> [step]: the count of see.py on people of many shapes, as the test the_clothes_as_worn wrote them"""
import sys,json,time; import check; from see import *; import count,hide
D=sys.argv[2]; people=json.load(open(D+'/people.json')); names=[x['name'] for x in o]; pick=list(POSES) if sys.argv[3]=='all' else sys.argv[3].split(','); step=int(sys.argv[4]) if len(sys.argv)>4 else 1; und='Feet_Laced_Under' in M; tot={}; by={}
raw={n:np.fromfile(f'{D}/{i}.bin','u1') for i,n in enumerate(names)}; t0=time.time(); worst=[]
for n in names: k=len(M[n]['POSITION']); M[n]['JOINTS_0']=raw[n][:8*k].view('<u2').reshape(k,4).astype(int); M[n]['WEIGHTS_0']=raw[n][8*k:24*k].view('<f4').reshape(k,4)
for w,who_ in enumerate(people):
    if w%step or ('PART' in __import__('os').environ and w%4!=int(__import__('os').environ['PART'])): continue
    for n in names: k=len(M[n]['POSITION']); M[n]['POSITION']=raw[n][24*k+12*k*w:24*k+12*k*(w+1)].view('<f4').reshape(k,3)
    for b in J: A[b]=np.array(who_['joints'][b])
    high=A['head'][1]; sums=[0,0]
    for l in LEGS:
        for t in TOPS:
            for ft in FEET:
                bt=l[0]; oil=bt=='Bottom_Oilskin'; u='_Under' if und else ''; nn=[t]+(['Top_Shirt_Under'] if t=='Top_Waistcoat' else [])+[bt+u]+(['Bottom_Work_Cuffs'] if not oil and ft=='Feet_Laced' else [])+[ft+(u if oil or ft=='Feet_Laced' else '')]
                for n in pick:
                    T=pose(**POSES[n]); head=(T[J.index('chest')]@np.array([0,high+.08,-.13,1]))[:3]
                    for e,(eye,to,f) in enumerate(((head,np.array([0,.55,-.42]),.62),(np.array([.9,1.25,-1.5]),np.array([0,.72,-.1]),1.6))):
                        q,_=draw(nn,T,eye,to,f); b,sp=islands(q,nn); sums[e]+=b
                        for i,a_ in enumerate(nn): by[(('eye','outside')[e],a_.replace('_Under','*'))]=by.get((('eye','outside')[e],a_.replace('_Under','*')),0)+int((sp&(q==i)).sum())
                        if b>3: worst.append((b,who_['name'],n,bt[7:],t[4:],ft[5:],('eye','outside')[e]))
    print(f"{who_['name']:22} eye {sums[0]:4} outside {sums[1]:4}   {time.time()-t0:.0f} s",flush=True); tot[w]=sums
print('ALL: eye',sum(s[0] for s in tot.values()),'outside',sum(s[1] for s in tot.values()),'of',len(tot),'people'); print({k:v for k,v in sorted(by.items()) if v}); [print(x) for x in sorted(worst,reverse=True)[:25]]
