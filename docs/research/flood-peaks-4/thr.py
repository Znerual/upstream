"""What the count of round 2 of the damage owes to its statistics: same 190 gauges, one change at a time"""
import re
from base import *
from math import gamma
Pk=f'{W}/data/logs/flood-damage-2/peaks/'; mo=np.array([(int(r['year']),int(r['month'])) for r in rd(Pk+'months.csv')]); dl=np.fromfile(Pk+'daily.f32','<f4').reshape(-1,NU).astype(float); uu=rd(Pk+'units.csv'); par=np.array([[float(r[c]) for c in('gev_loc','gev_scale','gev_shape')] for r in uu]); own=np.array([r['own']=='1' for r in uu])
Q=load(L4+'runs/base/days/outflow.f32'); gd={g['hzb']:i for i,g in enumerate(D)}
V=[r for r in rd(f'{W}/data/processed/austria/validation-r8-final/validation.csv') if own[int(r['unit'])]]; R=[]
for r in V:
    o=series('Q-Tagesmittel',r['hzb'],0)
    if len(valid(o))>=25: R.append((r['hzb'],int(r['unit']),o,valid(o)))
print('gauges',len(R),'in the known 360:',sum(h in gd for h,*_ in R)); n=len(R)
o=[x[2] for x in R]; y=[x[3] for x in R]; u=[x[1] for x in R]; s=[Q[:,k].astype(float) for k in u]; g=[flowat if False else (gflow(D[gd[h]],Q) if h in gd else s[i]) for i,(h,*_) in enumerate(R)]
I=range(n); fo,k=fitsof(o,I,y); f1,k1=fitsof(s,I,y); f2,k2=fitsof(g,I,y); allY=[list(range(1950,2024))]*n; f3,k3=fitsof(s,I,allY); print('shapes obs',round(k,3),'sim',round(k1,3),round(k2,3),round(k3,3),'game median',np.median(par[u,2]).round(3),np.quantile(par[u,2],[.1,.9]).round(3))
c=lambda d,m:np.isin(MONTH,m)&(YEAR==d)
for e,m in((1975,(6,7)),(2009,(6,7)),(2023,(8,)),(1997,(7,)),(2002,(8,)),(2005,(8,)),(2013,(6,)),(2021,(7,)),(1966,(8,11)),(1991,(8,)),(1999,(5,))):
    w=c(e,m); J=[i for i in I if e in y[i]]; to=np.array([rper(fo[i],np.nanmax(o[i][w])) for i in J]); T=lambda F,x:np.array([rper(F[i],x[i][w].max()) for i in J])
    tg=np.array([rper(tuple(par[u[i]]),dl[(mo[:,0]==e)&np.isin(mo[:,1],m),u[i]].max()) for i in J])
    fk={i:fit(*lm(amax(s[i],y[i]))[:2],k) for i in I}; r=[tg,T(f3,s),T(f1,s),T(fk,s),T(f2,g)]
    print(e,len(J),'obs',(to>30).sum(),'| game GEV',(tg>30).sum(),'| all years, one shape',(r[1]>30).sum(),'| record years',(r[2]>30).sum(),'| shape of the record',(r[3]>30).sum(),'| flow at the gauge',(r[4]>30).sum(),'|| T>20: obs',(to>20).sum(),'sim',(r[4]>20).sum(),'| median T of the game floods in the last statistic',np.median(r[4][tg>30]).round(0) if (tg>30).any() else '')
