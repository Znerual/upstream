"""Monthly runoff and storm response by height: simulated over recorded"""
from base import *
S=np.load(L4+'S_base.npy'); b={k:np.load(L4+f'b_{k}.npy').T for k in('rain','melt','t','corr')}
H=((0,600),(600,1200),(1200,1800),(1800,2100),(2100,3000))
for lo,hi in H:
    J=np.flatnonzero((Z>=lo)&(Z<hi)); r=np.full((len(J),12),np.nan); 
    for a,i in enumerate(J):
        ok=np.isfinite(O[i])&(YEAR>=1961)
        for m in range(12):
            q=ok&(MONTH==m+1); r[a,m]=S[i][q].mean()/O[i][q].mean() if q.sum()>300 else np.nan
    print(lo,hi,len(J),'median monthly sim/obs',np.nanmedian(r,0).round(2))
# storms: every basin rain of 3 days >= 40 mm (corrected rain), June-September, event volume and peak above the flow before
print('storm response Jun-Sep, 3-day rain (corrected) by class: rc obs, rc sim (volume above the flow before over 6 days / corrected rain), model rain / corrected rain, peak rise ratio')
for lo,hi in H:
    for a,b_ in((30,50),(50,80),(80,120),(120,400)):
        ro=[];rs=[];fr=[];pk=[];yr=[];bo=[];bs=[]
        for i in np.flatnonzero((Z>=lo)&(Z<hi)):
            p=b['corr'][i].astype(float); p3=np.convolve(p,np.ones(3))[:ND]; m=86.4/A[i]
            for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),a,5):
                if p3[d]>=b_ or d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
                o0,s0=O[i,d-3],S[i,d-3]; ro.append((O[i,d-2:d+4]-o0).sum()*m/p3[d]); rs.append((S[i,d-2:d+4]-s0).sum()*m/p3[d]); fr.append(b['rain'][i,d-2:d+1].sum()/p3[d]); pk.append((S[i,d-2:d+4].max()-s0)/max(O[i,d-2:d+4].max()-o0,1e-3)); bo.append(o0*m);bs.append(s0*m)
        if len(ro)>20: print(f'  height {lo}-{hi} rain {a}-{b_} n={len(ro)} rc obs {np.mean(ro):.3f} sim {np.mean(rs):.3f} | model rain/rain {np.median(fr):.2f} | peak rise sim/obs {np.median(pk):.2f} | flow before obs {np.median(bo):.1f} sim {np.median(bs):.1f}')
f=[float(r['factor']) for r in rd(f'{W}/regions/austria/params/regional/precipitation-peaks-austria.csv')]; Wt=np.load(L4+'Wt.npy'); F=Wt@np.array(f)
rc={}
for r in rd(f'{W}/data/processed/austria/donors.csv'):
    p={k.strip():float(v) for k,_,v in (l.partition('=') for l in open(f"{W}/{r['params']}")) if v.strip()}; rc[r['name']]=(p.get('rain_correction',1),p['snow_correction'],p['degree_day_factor'],p['t_melt'],p['t_snow'],p['t_rain'])
do=[r['donor'] for r in rd(f'{W}/data/processed/austria/units-50/unit_donors.csv')]; C=np.array([rc[d] for d in do]); CC=Wt@C
for lo,hi in H: q=(Z>=lo)&(Z<hi); print(lo,hi,'precipitation factor',np.quantile(F[q],[.1,.5,.9]).round(2),'rain, snow correction, ddf, t_melt, t_snow, t_rain',np.median(CC[q],0).round(2))
