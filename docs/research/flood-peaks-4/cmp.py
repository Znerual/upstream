"""Counts by state for 2023, 2009, 1975, 2005, 2021 of main before round 3 and number 94, high gauges apart"""
from base import *
S=np.load(L4+'S_base.npy');MN=np.load(L4+'S_main.npy');I=[i for i in range(360) if len(YV[i])>=25]; fo,_=fitsof(O,I)
for y in(1975,2009,2023,2005,2021,2002,2013,1987,1999,1965,1966,2018):
    if y in EV: a,b=day(EV[y][0]),day(EV[y][1])+1
    else: a,b=day('1987-08-20'),day('1987-08-31')
    J=[i for i in I if y in YV[i]]; to=np.array([rper(fo[i],np.nanmax(O[i,a:b])) for i in J]); t=f'{y}'
    for hi in(0,1):
        k=(Z[J]>=1800)==bool(hi); t+=f" | {'>=1800 m' if hi else 'below'} n {k.sum()} obs10/30 {(to[k]>10).sum()}/{(to[k]>30).sum()}"
        for n,s in(('main',MN),('form',S)):
            fs,_=fitsof(s,I); ts=np.array([rper(fs[i],s[i,a:b].max()) for i in J]); t+=f' {n} {(ts[k]>10).sum()}/{(ts[k]>30).sum()} (both10 {((ts[k]>10)&(to[k]>10)).sum()})'
    print(t)
