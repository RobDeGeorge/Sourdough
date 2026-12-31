from hide import *
TOPS=['Top_Gansey','Top_Oilskin','Top_Shirt','Top_Waistcoat']; LEGS=[('Bottom_Oilskin',),('Bottom_Work','Bottom_Work_Cuffs')]; FEET=['Feet_SeaBoot','Feet_Laced']
def through(i,outer,drop=None,poses=POSES):
    """Points of i that lie under outer at rest and come out of it in a posture: how many, per posture."""
    x=M[i]; F=x['F'] if drop is None else x['F'][~drop]; use=np.zeros(len(x['POSITION']),bool); use[F]=True; c=cover(i,outer)&use; ys=[]; res={}
    for n,p in poses.items():
        T=pose(**p); Q,N=bent(x,T); k=np.where(c)[0]; bad=np.zeros(len(k),bool); ok=np.zeros(len(k),bool)
        for q in outer: y=M[q]; V,_=bent(y,T); ok|=np.isfinite(hit(Q[k]+N[k]*.0005,N[k],V,y['F'],.12)); bad|=np.isfinite(hit(Q[k]-N[k]*.0005,-N[k],V,y['F'],.035))
        res[n]=int((bad&~ok).sum())
    return c.sum(),res
if __name__=='__main__':
    for inner,outers in [(f,[l]) for l in LEGS for f in FEET]+[(l,[(t,)]) for l in ('Bottom_Oilskin','Bottom_Work') for t in TOPS]+[('Bottom_Work',[('Feet_SeaBoot',)]),('Top_Shirt_Under',[('Top_Waistcoat',)])]:
        for out in outers: n,r=through(inner,out); print(inner,'under',out,'covered',n,'through',r,flush=True)
