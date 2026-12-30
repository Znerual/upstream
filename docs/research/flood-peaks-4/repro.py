"""Counts above the 30-year flood by event with one statistic for both series (same years, same fit)"""
from base import *
S=flows(L4+'runs/base/days/outflow.f32'); np.save(L4+'S_base.npy',S); F3=flows(L3+'refit/H_2/full/outflow.f32'); CV=np.load(L3+'refit/H_2/cv.npy'); MN=flows(f'{W}/data/logs/flood-peaks-1/runs/diag/days/outflow.f32')
print('base against frozen: largest relative difference of annual maxima',max(abs(amax(S[i],YV[i])/amax(F3[i],YV[i])-1).max() for i in range(len(D)) if YV[i]))
for n,I in(('all with 25 years',[i for i in range(360) if len(YV[i])>=25]),('100 km2 or more',[i for i in range(360) if len(YV[i])>=25 and A[i]>=100])):
    fo,k=fitsof(O,I); X={m:(s,)+fitsof(s,I) for m,s in(('form',S),('left out',CV),('main',MN))}; print(n,len(I),'shape obs %.3f'%k,{m:round(x[2],3) for m,x in X.items()})
    for y,(a,b) in EV.items():
        a,b=day(a),day(b)+1; J=[i for i in I if y in YV[i]]; to=np.array([rper(fo[i],np.nanmax(O[i,a:b])) for i in J]); t=f'{y} n={len(J)} T>10/30/100 obs {(to>10).sum()} {(to>30).sum()} {(to>100).sum()}'
        for m,(s,f,_) in X.items():
            ts=np.array([rper(f[i],s[i,a:b].max()) for i in J]); t+=f' | {m} {(ts>10).sum()} {(ts>30).sum()} {(ts>100).sum()} both30 {((to>30)&(ts>30)).sum()}'
            if m=='form': st={STATE[q]:(int((to[ST[J]==q]>30).sum()),int((ts[ST[J]==q]>30).sum())) for q in range(9) if ((to[ST[J]==q]>30)|(ts[ST[J]==q]>30)).any()}
        print(t,st)
