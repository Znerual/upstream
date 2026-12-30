"""Does the response of the high gauges depend on the water of the 30 days before? Storms of 40 mm or more in 3 days, June to September"""
from reg import *
MN=np.load(L4+'S_main.npy')
for lo,hi in((600,1200),(1200,1800),(1800,3000)):
    X=[]
    for i in np.flatnonzero((Z>=lo)&(Z<hi)&(V<5)):
        p=b['corr'][i].astype(float); p3=np.convolve(p,np.ones(3))[:ND]; w=b['rain'][i]+b['melt'][i]; m=86.4/A[i]
        for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),40,5):
            if d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
            r=lambda x:((x[d-2:d+4]-x[d-3]).sum()*m/p3[d],(x[d-2:d+4].max()-x[d-3])*m/p3[d]); X.append((*r(O[i]),*r(S[i]),*r(MN[i]),w[d-32:d-2].sum(),p3[d],p[d-2:d+1].max()/p3[d],(b['t'][i,d-2:d+1]*p[d-2:d+1]).sum()/p3[d],i,d))
    X=np.array(X); q=np.quantile(X[:,6],[0,.2,.4,.6,.8,1]); print(lo,hi,len(X)); 
    for a,c in zip(q,q[1:]):
        k=(X[:,6]>=a)&(X[:,6]<=c); print(f'   water of 30 days before {a:.0f}-{c:.0f} mm: rc obs {X[k,0].mean():.3f} form {X[k,2].mean():.3f} main {X[k,4].mean():.3f} | peak rise per rain obs {X[k,1].mean():.3f} form {X[k,3].mean():.3f} main {X[k,5].mean():.3f}')
    g=lambda y:np.linalg.lstsq(np.c_[np.ones(len(X)),X[:,6]/100,X[:,7]/50,X[:,8],X[:,9]/10],y,rcond=None)[0].round(3)
    print('   rc = a + wet/100 mm + rain/50 mm + share of the largest day + T/10: obs',g(X[:,0]),'form',g(X[:,2]),'main',g(X[:,4]))
