from reg import *
MN=flows(f'{W}/data/logs/flood-peaks-1/runs/diag/days/outflow.f32'); np.save(L4+'S_main.npy',MN)
for n,cv in(('main before the third round',MN),('number 94',S)):
    print(n); resp((Z>=1800)&(V<5),'  above 1800',cv=cv); resp((Z>=600)&(Z<1200)&(V<5),'  600-1200',cv=cv)
for n in sorted(set(r['donor'] for r in rd(f'{W}/data/processed/austria/units-50/unit_donors.csv') if float(r['elevation_m'])>1800)):
    us_=[r for r in rd(f'{W}/data/processed/austria/units-50/unit_donors.csv') if r['donor']==n and float(r['elevation_m'])>1800]; p=next(r for r in rd(f'{W}/data/processed/austria/donors.csv') if r['name']==n)['params']
    print(n,len(us_),{k.strip():round(float(v),3) for k,_,v in (l.partition('=') for l in open(f'{W}/{p}')) if v.strip()})
