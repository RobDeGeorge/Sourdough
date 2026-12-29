#!/usr/bin/env python3
"""Heather from its recipe, a whole drift drawn plainly, without the game:
python3 scripts/look/heather.py out.jpg [--game]

A bush sprawls and runs out flat at its foot: a dark core, and sprigs in tufts, some stray, some
dead wood. The same sums as src/world/heather.rs, with other luck: change both. y is up.
From the top: a small drift and a large one close by, the large one from far; or with --game the
first drift as the game grows it, close by, some way off and far."""
import json, math, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(__file__))
from hawthorn import look

R = json.load(open("assets/recipes/heather.json"))
C = {k: np.array(R[k]) for k in ("green_dark", "green", "flower_dark", "flower", "flower_pale", "brown")}
N = R

mix=lambda a,b,t:a+(b-a)*t; TAU=6.28318; sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
unit=lambda v:v/np.maximum(np.linalg.norm(v,axis=-1,keepdims=True),1e-9)
class Bush:
    def __init__(s,seed,size):
        r=np.random.default_rng(seed); g,sp=r.random(2); s.size=size; s.tall=(R["tall"][0]+R["tall"][1]*g)*size*(1.2-.55*sp); s.wide=(R["wide"][0]+R["wide"][1]*(.5*g+.5*sp))*.5*size*1.18; s.l=r.uniform(0,TAU,7); s.full=r.uniform(.25,.5) if r.random()<R["barren"] else r.uniform(.65,1); s.r=r
    def out(s,a): l=s.l; return s.wide*(1+.24*np.sin(2*a+l[0])+.17*np.sin(3*a+l[1])+.10*np.sin(5*a+l[2]))
    def skin(s,a,low,share):   # flat outwards at the foot: no rim, nothing tucked in
        a,low=np.broadcast_arrays(np.asarray(a,float),np.asarray(low,float)); r=s.out(a)*low*share; l=s.l; x,z=np.cos(a)*r,np.sin(a)*r
        lump=1+.20*np.sin(x*13/s.size**.5+l[3])*np.sin(z*12/s.size**.5+l[4])+.12*np.sin(x*27+l[5]+z*9)+.16*low*np.sin(a+l[6]); y=s.tall*share*np.clip(1-low**2.0,0,1)**1.05*lump; return np.stack([x,y,z],-1)
    def nor(s,a,low): 
        e=.02; lo=np.maximum(low,.05); d=s.skin(a,lo+e,1)-s.skin(a,lo-e,1); q=s.skin(a+e,lo,1)-s.skin(a-e,lo,1); n=unit(np.cross(q,d)); return np.where(n[...,1:2]<0,-n,n)
def draw(b,simple):
    r=np.random.default_rng(int(b.r.integers(1<<30))+simple); T,NN,CC=[],[],[]; lit=lambda y:.25+.75*y/b.tall
    S,Q=int(R["sides"][simple]),int(R["rings"][simple])-1
    a=np.array([[(k+.5*(q%2))*TAU/S for k in range(S)] for q in range(Q+1)]); low=np.linspace(0,1,Q+1)[:,None]*np.ones((1,S)); P=b.skin(a,low*.90,N["core"]*r.uniform(.94,1.06,a.shape)); P[-1,:,1]=-.03; M=b.nor(a,low); L=np.clip(lit(P[...,1]),0,1)[...,None]
    bl=np.minimum(R["bloom"][simple]*r.uniform(.2,1.2,a.shape+(1,))*b.full*L,1); K=mix(mix(C["green_dark"],C["green"],L),mix(C["flower_dark"],C["flower"],L),bl)*r.uniform(.35,.75,a.shape+(1,))
    for q in range(Q):
        for k in range(S):
            k2=(k+1)%S; f=[((q,k),(q+1,k),(q+1,k2)),((q,k),(q+1,k2),(q,k2))] if q%2 else [((q,k),(q+1,k),(q,k2)),((q,k2),(q+1,k),(q+1,k2))]
            for t in f[1:] if q==0 and q%2 else f:
                T.append([P[i] for i in t]);NN.append([M[i] for i in t]);CC.append([K[i] for i in t])
    m=int(N["sprigs"][simple]*min((b.wide/.42)**1.5,1.5)); i=np.arange(m); c=i//int(N["tuft"]); mc=c.max()+1
    cl=np.minimum(np.sqrt((np.arange(mc)+r.random(mc))/mc*1.22),1.0); ca=np.arange(mc)*2.39996+r.normal(0,.25,mc); cway=r.normal(0,.26,(mc,3)); ch=r.uniform(.72,1.22,mc); cx=r.random(mc); cf=r.random(mc)
    lo=np.clip(cl[c]+r.normal(0,.055,m),0,1.04); an=ca[c]+r.normal(0,.10,m)/np.maximum(lo,.2); n=b.nor(an,lo); root=b.skin(an,np.minimum(lo,1),N["core"]*.93); 
    stray=r.random(m)<N["stray"]; dead=(r.random(m)<N["dead"]*(.35+1.6*lo**3))
    o=np.stack([np.cos(an),0*an,np.sin(an)],-1); way=unit(o*(.10+.95*lo**1.6)[:,None]+np.array([0,1.,0])*(1.05-.62*lo**2)[:,None]+cway[c]*1.0+r.normal(0,.13,(m,3)))
    lg=N["long"][simple]*b.size**.5*ch[c]*r.uniform(.6,1.2,m)*np.where(stray,1.55,1)*np.where(dead,1.1,1)*(1-.25*lo**3); w=N["thick"][simple]*r.uniform(.75,1.25,m)*np.where(stray,.8,1)*np.where(dead,.55,1)
    tip=root+way*lg[:,None]; tip[:,1]=np.maximum(tip[:,1],.012); side=unit(np.cross(way,n+r.normal(0,.7,(m,3)))); L=np.clip(lit(tip[:,1])+r.normal(0,.13,m),0,1.15)[:,None]; leaf=mix(C["green_dark"],C["green"],L)*r.uniform(.8,1.2,(m,1))
    fl=(cf[c]*.45+r.random(m)*.55<R["flowering"]*b.full*np.clip(.5+.7*tip[:,1]/b.tall,0,1))&~dead; fr=mix(C["flower_dark"],C["flower"],L); kind=cx[c]*.6+r.random(m)*.4
    pet=np.where((kind<R["spent"])[:,None],mix(fr,C["brown"],.65),np.where((kind>.72)[:,None],mix(fr,C["flower_pale"],.5*L),fr)); bel=root+(tip-root)*r.uniform(.35,.62,(m,1))+side*(w*2)[:,None]; up=unit(n+r.normal(0,.25,(m,3)))
    k0=np.where(fl[:,None],leaf*.7,leaf*.6);k1=np.where(fl[:,None],pet*r.uniform(.8,1.05,(m,1)),leaf);k2=np.where(fl[:,None],pet*r.uniform(.95,1.2,(m,1)),leaf*1.25); wood=C["brown"]*.55*r.uniform(.5,1.2,(m,1))
    k0,k1,k2=[np.where(dead[:,None],wood*f,k) for f,k in((.6,k0),(1,k1),(1.2,k2))]
    T=np.concatenate([np.array(T),np.stack([root,bel,tip],1)]);NN=np.concatenate([np.array(NN),np.stack([up]*3,1)]);CC=np.concatenate([np.array(CC),np.stack([k0,k1,k2],1)]); return T,NN,CC
def drift(seed,reach):
    r=np.random.default_rng(seed); al=r.uniform(0,TAU); l=r.uniform(0,TAU,4); us=(R["wide"][0]+R["wide"][1]*.5)*.5; asked=math.ceil((reach/us)**2*9); F=[]
    for i in range(asked):
        sh=math.sqrt((i+r.random())/asked); a=i*2.39996+r.normal(0,.3); edge=.80+.20*math.sin(2*a+l[0])*.7+.16*math.sin(3*a+l[1])+.10*math.sin(5*a+l[2]); q=np.array([math.cos(a),.68*math.sin(a)])*sh*reach*min(edge,1.); p=np.array([q[0]*math.cos(al)-q[1]*math.sin(al),q[0]*math.sin(al)+q[1]*math.cos(al)])
        if math.sin(p[0]*2.3+l[3])*math.sin(p[1]*2.0+l[1])>.62: continue   # a gap
        size=float(np.clip((1.12-.62*sh)*r.uniform(.62,1.25),R["smallest"]*.8,1.35)); 
        if r.random()<(sh-.6)*1.2: continue
        nr=r.uniform(.45,1.25)
        if all(np.hypot(*(p-o))>(s+size)*us*N["crowded"]*1.6*nr for o,s in F): F.append((p,size))
    return F
def whole(seed,reach,simple):
    A=[]
    for i,(p,s) in enumerate(drift(seed,reach)): T,M,K=draw(Bush(seed*100+i,s),simple); A.append((T+np.array([p[0],0,p[1]]),M,K))
    return [np.concatenate(x) for x in zip(*A)],len(A)
def cut(v): return np.concatenate([np.stack([v[:,a],(v[:,a]+v[:,b])/2,(v[:,a]+v[:,d])/2],1) for a,b,d in((0,1,2),(1,2,0),(2,0,1))]+[np.stack([(v[:,0]+v[:,1])/2,(v[:,1]+v[:,2])/2,(v[:,2]+v[:,0])/2],1)])


def from_game(path="target/heather.json"):
    """The first drift as the game grows it, near, further and far: `drawn_to_a_file` in heather.rs writes it."""
    out = []
    for at, nor, col, idx in json.load(open(path)):
        at, nor, col, idx = np.array(at), np.array(nor), np.array(col)[:, :3], np.array(idx).reshape(-1, 3)
        # Halved twice, since `look` paints a triangle in one colour.
        p, n, c = at[idx], nor[idx], col[idx]
        for _ in range(2):
            cut = lambda v: np.concatenate([np.stack([v[:, a], (v[:, a] + v[:, b]) / 2, (v[:, a] + v[:, d]) / 2], 1) for a, b, d in ((0, 1, 2), (1, 2, 0), (2, 0, 1))] + [np.stack([(v[:, 0] + v[:, 1]) / 2, (v[:, 1] + v[:, 2]) / 2, (v[:, 2] + v[:, 0]) / 2], 1)])
            p, n, c = cut(p), cut(n), cut(c)
        n = n.mean(1)
        out.append((p, n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None], c.mean(1), len(idx)))
    return out


def show(im, k, tris, nor, col, wide):
    """Seen from eye height, a few steps off."""
    q = math.radians(24)
    turn = lambda v: np.stack([v[..., 0], v[..., 1] * math.cos(q) - v[..., 2] * math.sin(q), v[..., 1] * math.sin(q) + v[..., 2] * math.cos(q)], -1)
    look(im, (0, k * 932, 3280, (k + 1) * 932), (turn(tris) + [0, 0.55, 0], turn(nor), np.clip(col, 0, 1), 0), 0.0, wide)


if __name__ == "__main__":
    im = Image.new("RGB", (3280, 2796), (70, 84, 48))
    if "--game" in sys.argv:
        for k, (tris, nor, col, many) in enumerate(from_game()):
            print("triangles", many)
            show(im, k, tris, nor, col, 1.9)
    else:
        for k, (seed, reach, simple, wide) in enumerate(((102, 1.4, 0, 1.35), (101, 2.4, 0, 1.9), (101, 2.4, 2, 1.9))):
            (t, n, c), many = whole(seed, reach, simple)
            print("bushes", many, "triangles", len(t))
            t, n, c = cut(t), cut(n), cut(c)
            show(im, k, t, unit(n.mean(1)), c.mean(1), wide)
    im.resize((1640, 1398), Image.LANCZOS).save(sys.argv[1], quality=90)
