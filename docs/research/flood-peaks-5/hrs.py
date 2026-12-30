"""How many hours held the rain of the great storms of the upper Inn? Largest 6, 12 and 24 hours over the largest 72 hours, five mountain stations of western Austria"""
import pickle
from base import *
x=pickle.load(open(L4+'hourly.pkl','rb')); h0=np.datetime64('1993-01-01T00')
for d,a in(('2005','2005-08-20'),('2020','2020-08-27'),('2023','2023-08-25'),('2017','2017-08-31'),('2000','2000-09-19')):
    for s,n in((28,'Galtuer'),(66,'Obergurgl'),(184,'Pitztaler Gl.'),(196,'Patscherkofel'),(122,'Kanzelhoehe')):
        if s==122 or s not in x: continue
        R=x[s][1].reshape(-1); k=int((np.datetime64(a+'T00')-h0).astype(int)); r=R[k:k+168]
        if np.isfinite(r).mean()<.95: print(d,n,'gaps'); continue
        r=np.nan_to_num(r); w=lambda m:np.convolve(r,np.ones(m),'valid'); print(d,f'{n:14s} 72 h {w(72).max():.0f} mm; share of 24 h {w(24).max()/w(72).max():.2f}, 12 h {w(12).max()/w(72).max():.2f}, 6 h {w(6).max()/w(72).max():.2f}')
