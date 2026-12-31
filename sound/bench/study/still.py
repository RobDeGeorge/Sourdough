#!/usr/bin/env python3
"""Tone balance when nobody sings: the quietest quarter of all moments, record against remake.
  still.py <work folder> <name:from:to> ...      sections in bars, for example hook:26:42"""
import sys
from listen import *

if len(sys.argv) < 3:
    sys.exit(__doc__)
w=Work(sys.argv[1]);sr,m=wavfile.read(w.dir/'mine.wav');m=m.astype('f8').mean(1);m=m/32768 if abs(m).max()>4 else m
E=[40,63,100,160,250,400,630,1000,1600,2500,4000,6300,10000,15000]
print('ours over the record, dB, quiet quarter / middle   '+' '.join(f'{int(e):5d}' for e in E[:-1]))
for nm,a,b in((n, int(a), int(b)) for n, a, b in (v.split(':') for v in sys.argv[2:])):
    q=[];h=[]
    for lo,hi in zip(E,E[1:]):
        sos=ss.butter(3,[lo,hi],'band',fs=sr,output='sos');r=ss.sosfilt(sos,w.x[w.at(a):w.at(b)])*.63;o=ss.sosfilt(sos,m[int(a*16*w.step*sr):int(b*16*w.step*sr)])
        n=int(w.step*sr/2);f=lambda y:10*np.log10((y[:len(y)//n*n].reshape(-1,n)**2).mean(1)+1e-10)
        q.append(np.percentile(f(o),25)-np.percentile(f(r),25));h.append(np.median(f(o))-np.median(f(r)))
    print(nm.ljust(50),' '.join(f'{v:5.0f}' for v in q));print(' '*50,' '.join(f'{v:5.0f}' for v in h))
