"""Piles of split stone that carry the lanterns along the path."""

import math
import random

import numpy as np

from sculpt import Clay, melt

TOP=0.53
def cairn(name, seed):
    """Split stones off the shore, piled by hand to hold a lantern: each lies
    a little askew on the one below, and no two piles are alike."""
    rng=random.Random(seed)
    s=Clay((-.36,-.36,-.62),(.36,.36,.60),.011)
    rock=np.full(s.x.shape,9.0); z=-.58; r=rng.uniform(.235,.27); cx=cy=0.0
    while z<TOP-.02:
        rise=max(0,z)/TOP
        h=rng.uniform(.05,.125) if z>-.05 else .27
        if TOP-(z+h)<.055: h=TOP-z
        last=z+h>=TOP-1e-6
        R=(r*(1-.36*rise)*rng.uniform(.88,1.12)) if not last else .178
        # What is underground stays under the stones above it: on a slope a corner of it showed.
        if z<-.05: R*=.78
        cx,cy=(rng.uniform(-.028,.028),rng.uniform(-.028,.028)) if not last else (0,0)
        tx,ty=(rng.uniform(-.10,.10),rng.uniform(-.10,.10)) if not last else (0,0)
        x,y=s.x-cx,s.y-cy
        up=s.z-z-x*tx-y*ty
        a0=rng.uniform(0,6.28); n=rng.randint(5,7); side=np.full(s.x.shape,-9.0)
        for k in range(n):
            a=a0+k*6.283/n+rng.uniform(-.28,.28); lean=rng.uniform(-.35,.35)
            side=np.maximum(side,x*math.cos(a)+y*math.sin(a)-R*rng.uniform(.80,1.03)+(up-h/2)*lean)
        flat=np.maximum(-up+.005,up-h+.007*(not last))
        q=rng.randint(0,9999)
        stone=-melt(-side,-flat,.011)
        rough=s.noise(.16,q)*.011+s.noise(.05,q+1)*.006
        stone=stone+rough*(np.clip((TOP-.012-s.z)/.03,0,1) if last else 1)
        rock=np.minimum(rock,stone); z+=h
    heart=np.maximum(np.hypot(s.x,s.y)-.115,np.maximum(-.58-s.z,s.z-(TOP-.03)))
    rock=np.minimum(rock,heart)
    return s.mesh(name,rock,lambda p,n:np.full((len(p),3),.5),"Rock",faces=1700)
