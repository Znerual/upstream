"""Shared: gauges, records, flows, basin means and return periods. Reads the folders of the rounds 1 to 3."""
import sys,json,csv,os,math
sys.path[:0]=['/home/ruzickal/Code/Privat/upstream-transport/data/logs/'+d for d in('flood-peaks-4/s','flood-peaks-1','flood-peaks-3')]
import numpy as np
from lib import *; import fstat
from fstat import fit,lm,shape,quant,rper,valid,amax,events
L3=f'{W}/data/logs/flood-peaks-3/'; L4=f'{W}/data/logs/flood-peaks-4/'
D=json.load(open(L3+'dev.json')); O=np.load(L3+'obs_dev.npy'); A=np.array([g['area'] for g in D]); Z=np.array([g['height'] for g in D]); NU=1216
un=rd(f'{W}/data/processed/austria/units-50/units.csv'); dn=np.array([int(r['downstream']) if r['downstream'] not in('','-1') else -1 for r in un]); ar=np.array([float(r['area_km2']) for r in un])
kids=[[] for _ in range(NU)]
for u,d in enumerate(dn):
    if d>=0: kids[d].append(u)
def ups(u):
    s=[u]
    for x in s: s+=kids[x]
    return s
def weights(g):
    """Share of every unit in the catchment of a gauge"""
    w=np.zeros(NU)
    if g['inn'] is None: w[ups(g['unit'])]=ar[ups(g['unit'])]
    else:
        for k in g['inn']: w[ups(int(k))]=ar[ups(int(k))]
        w[g['unit']]=min(max(g['grid']-g['ain'],0),ar[g['unit']])
    return w/w.sum()
def gflow(g,Q):
    if g['inn'] is None: return Q[:,g['unit']].astype(float)
    u,inn=g['unit'],[int(k) for k in g['inn']]; k=kids[u]; add=Q[:,u].astype(float)-(Q[:,k].astype(float).sum(1) if k else 0)
    return np.maximum((Q[:,inn].astype(float).sum(1) if inn else 0)+add*max(g['grid']-g['ain'],0)/ar[u],0)
def load(p): return np.asarray(np.memmap(p,'<f4',mode='r',shape=(ND,NU)))
def flows(p): q=load(p); return np.array([gflow(g,q) for g in D],'f4')
YV=[valid(q) for q in O]; day=lambda s:int((np.datetime64(s)-D0).astype(int))
STATE=['Bgl','Ktn','NOe','OOe','Sbg','Stmk','Tir','Vbg','Wien']
us=np.full(NU,-1)
for r in rd(f'{W}/data/export/austria/economy/unit_states.csv'): us[int(r['unit'])]=int(r['state'])-1
ST=np.array([us[g['unit']] for g in D])
# events: windows on daily flows
EV={1965:('1965-06-20','1965-09-10'),1966:('1966-08-14','1966-11-12'),1975:('1975-06-27','1975-07-10'),1991:('1991-07-26','1991-08-10'),1997:('1997-07-03','1997-07-14'),1999:('1999-05-10','1999-05-31'),2002:('2002-08-05','2002-08-20'),2005:('2005-08-18','2005-08-30'),2006:('2006-03-26','2006-04-10'),2009:('2009-06-20','2009-07-05'),2013:('2013-05-31','2013-06-14'),2014:('2014-05-12','2014-05-22'),2018:('2018-10-26','2018-11-03'),2021:('2021-07-15','2021-07-24'),2023:('2023-08-01','2023-08-31')}
def fitsof(S,I,Y=YV,k=None):
    L={i:lm(amax(S[i],Y[i])) for i in I}
    if k is None: k=shape(np.mean([l[2] for l in L.values()]))
    return {i:fit(l[0],l[1],k) for i,l in L.items()},k
