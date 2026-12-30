"""Records only (and the present sets): runoff share of summer storms at gauges above 1,800 m by storm size; what it goes with (height, open ground, rock, glacier); the storm of August 2005"""
from base import *
b=np.load(L4+'b_corr.npy').T.astype(float); V=np.load(L4+'V.npy'); S=np.load(L4+'S_base.npy'); Wt=np.load(L4+'Wt.npy')
dem=np.fromfile(f'{W}/data/processed/austria/grid/dem.bin','<f4'); lab=np.fromfile(f'{W}/data/processed/austria/units-50/labels.bin','<u4'); ok=(lab<NU)&np.isfinite(dem); n=np.bincount(lab[ok],minlength=NU)
H={h:np.bincount(lab[ok],weights=(dem[ok]>=h),minlength=NU)/n for h in(1600,1800,2000,2200,2400)}
LC={}
for r in rd(f'{W}/data/processed/austria/landcover/units-50/shares.csv'):
    if r['year']=='1990' : LC.setdefault(r['class'],np.zeros(NU))[int(r['unit'])]=float(r['share'])
print({k:round(float(v.mean()),3) for k,v in LC.items()})
def storms(i,lo=30,hi=400):
    p=b[i]; p3=np.convolve(p,np.ones(3))[:ND]; m=86.4/A[i]; X=[]
    for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),lo,5):
        if p3[d]>=hi or d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
        X.append((p3[d],*[(q[i,d-2:d+4]-q[i,d-3]).sum()*m/p3[d] for q in(O,S)],*[(q[i,d-2:d+4].max()-q[i,d-3])*m/p3[d] for q in(O,S)]))
    return np.array(X)
for lo,hi in((600,1200),(1200,1800),(1800,3000)):
    J=np.flatnonzero((Z>=lo)&(Z<hi)&(V<5)); X=np.concatenate([storms(i) for i in J]); print(lo,hi,len(J))
    for a,c in((30,40),(40,50),(50,60),(60,70),(70,80),(80,100),(100,120),(120,150),(150,400)):
        k=(X[:,0]>=a)&(X[:,0]<c)
        if k.sum()>5: print(f'  {a}-{c} n {k.sum()} volume rec {X[k,1].mean():.3f} mod {X[k,2].mean():.3f} median {np.median(X[k,1]):.3f} {np.median(X[k,2]):.3f} | peak rise rec {X[k,3].mean():.3f} mod {X[k,4].mean():.3f}')
J=np.flatnonzero((Z>=1500)&(V<5)); r=np.array([storms(i,30,80)[:,1:3].mean(0) for i in J]); print('gauges >=1500 m',len(J))
P={'Z':Z[J]/1000,**{f'H{h}':(Wt@H[h])[J] for h in H},**{k:(Wt@v)[J] for k,v in LC.items()}}
for k,v in P.items():
    if v.std()>0: print(f'  {k:18s} mean {v.mean():.3f} corr with rec {np.corrcoef(v,r[:,0])[0,1]:+.2f} mod {np.corrcoef(v,r[:,1])[0,1]:+.2f} excess {np.corrcoef(v,r[:,1]-r[:,0])[0,1]:+.2f}')
print('2005: gauges on the Inn'); a=day('2005-08-20'); 
for i in np.flatnonzero((Z>=1500)):
    if 2005 in YV[i] and 'Inn' in D[i]['system']:
        m=86.4/A[i]; o=O[i,a-2:a+8]*m; s=S[i,a-2:a+8]*m; print(D[i]['hzb'],f'z {Z[i]:.0f} A {A[i]:.0f} rain',b[i,a-2:a+6].round(0),'rec',o.round(0),'mod',s.round(0))
