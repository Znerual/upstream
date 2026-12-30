"""Gauges with water level or discharge that no round has used"""
from base import *
import glob,re
used={g['hzb'] for g in D}|{g['hzb'] for g in json.load(open(L3+'at.json'))}
C={g['hzb']:g for g in json.load(open(L3+'cand.json'))}; St={r['hzbnr01']:r for r in csv.DictReader(open(EH+'/messstellen_owf.csv',encoding='latin-1'),delimiter=';')}
print('columns',list(next(iter(St.values()))),'cand',len(C),'used',len(used)); q={re.findall(r'(\d+)\.csv',f)[0] for f in glob.glob(EH+'/Q-Tagesmittel/*')}; w={re.findall(r'(\d+)\.csv',f)[0] for f in glob.glob(EH+'/W-Tagesmittel/*')}
R=[]
for h in sorted((w|q)-used):
    k='Q' if h in q else 'W'; o=series(('Q' if k=='Q' else 'W')+'-Tagesmittel',h,0); y=valid(o); s=St.get(h,{}); c=C.get(h)
    R.append((k,h,s.get('mstnam02'),s.get('gew03'),s.get('egarea05'),s.get('mpmua04'),len(y),y[0] if y else 0,y[-1] if y else 0,c and round(c['grid'],0)))
import pickle; pickle.dump(R,open(L4+'inv.pkl','wb'))
f=lambda r:float((r[4] or '0').replace(',','.'))
for k in 'QW':
    X=[r for r in R if r[0]==k]; print(k,len(X),'>=25 years',sum(r[6]>=25 for r in X),'>=15 years',sum(r[6]>=15 for r in X),'and 50 km2 or more',sum(r[6]>=15 and f(r)>=50 for r in X))
for r in R:
    if r[6]>=12 and f(r)>=40: print(*r)
