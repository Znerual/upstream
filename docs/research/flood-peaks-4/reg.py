"""Storm response above 1,200 m and false alarms, split by reservoir volume above the gauge; and by air temperature"""
from base import *
S=np.load(L4+'S_base.npy'); b={k:np.load(L4+f'b_{k}.npy').T for k in('rain','melt','t','corr')}
vol=np.zeros(NU)
for r in rd(f'{W}/data/processed/austria/waterbodies/candidates.csv'):
    if r['kind']=='reservoir' and r.get('unit','') not in('','-1'):
        try: vol[int(r['unit'])]+=float(r['volume_m3'])
        except ValueError: pass
for r in rd(f'{W}/data/processed/austria/supply/diversions.csv'): vol[int(r['from_unit'])]+=1e9   # water led away
V=np.array([vol[ups(g['unit'])].sum()/1e3/A[i] for i,g in enumerate(D)]); np.save(L4+'V.npy',V)
def resp(q,t,per=None,cv=S):
    for a,b_ in((30,50),(50,80),(80,400)):
        X=[]
        for i in np.flatnonzero(q):
            p=b['corr'][i].astype(float); p3=np.convolve(p,np.ones(3))[:ND]; m=86.4/A[i]
            for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),a,5):
                if p3[d]>=b_ or d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
                o0,s0=O[i,d-3],cv[i,d-3]; X.append(((O[i,d-2:d+4]-o0).sum()*m/p3[d],(cv[i,d-2:d+4]-s0).sum()*m/p3[d],(O[i,d-2:d+4].max()-o0)*m,(cv[i,d-2:d+4].max()-s0)*m,(b['t'][i,d-2:d+1]*p[d-2:d+1]).sum()/p[d-2:d+1].sum(),b['rain'][i,d-2:d+1].sum()/p3[d]))
        X=np.array(X)
        if len(X)<30: continue
        s=f'{t} rain {a}-{b_} n={len(X)} rc {X[:,0].mean():.3f}/{X[:,1].mean():.3f} rise {np.median(X[:,2]):.1f}/{np.median(X[:,3]):.1f} | by T:'
        for lo,hi in((-5,4),(4,6),(6,8),(8,10),(10,13),(13,25)):
            c=(X[:,4]>=lo)&(X[:,4]<hi)
            if c.sum()>=25: s+=f' {lo}..{hi}: n{c.sum()} {X[c,0].mean():.2f}/{X[c,1].mean():.2f} (rain {np.median(X[c,5]):.2f})'
        print(s)
if __name__=='__main__':
    for lo,hi in((1200,1800),(1800,3000)):
        h=(Z>=lo)&(Z<hi)
        for t,q in((f'{lo}-{hi} no reservoir (<5 mm)',V<5),(f'{lo}-{hi} 5-50 mm',(V>=5)&(V<50)),(f'{lo}-{hi} >50 mm',V>=50)): print((h&q).sum(),'gauges'); resp(h&q,t)
    import pickle; R=pickle.load(open(L4+'RR.pkl','rb'))['final fit']; i=R[:,0].astype(int); mo=MONTH[R[:,1].astype(int)]
    for lo,hi in((600,1200),(1200,1800),(1800,3000)):
        for t,q in(('<5 mm',V[i]<5),('5-50',(V[i]>=5)&(V[i]<50)),('>50',V[i]>=50)):
            c=q&(Z[i]>=lo)&(Z[i]<hi); s=R[:,2]>0; f=lambda c:f"{(R[c&s,3]<10).mean():.2f}/{(R[c&~s,4]>=10).mean():.2f} n {(c&s).sum()}/{(c&~s).sum()}"; print(lo,hi,t,'false/hit',f(c),'May-Jun',f(c&(mo>=5)&(mo<=6)),'Jul-Aug',f(c&(mo>=7)&(mo<=8)),'Sep-Nov',f(c&(mo>=9)&(mo<=11)))
