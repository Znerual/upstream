"""False alarm ratio by region, season, height, size, melt share, temperature (ten-year floods, evalp's definition), left-out flows and final fit"""
from base import *
S=np.load(L4+'S_base.npy'); CV=np.load(L3+'refit/H_2/cv.npy'); B={k:np.load(L4+f'b_{k}.npy').T for k in('rain','melt','corr','grid','t')}
I=[i for i in range(360) if len(YV[i])>=25]; fo,_=fitsof(O,I); roll=lambda x,n:np.convolve(x.astype(float),np.ones(n))[:len(x)]
FI={}
def inp(i):
    if i not in FI:
        FI[i]=[(roll(x,n),) for x in(B['corr'][i],B['rain'][i]+B['melt'][i]) for n in(1,2,3)]
    return FI[i]
FF=[fitsof({i:inp(i)[k][0] for i in I},I)[0] for k in range(6)]
def rows(X):
    fs,_=fitsof(X,I); R=[]
    for i in I:
        ok=np.isin(YEAR,YV[i])&np.isfinite(O[i]); o=np.where(ok,O[i],np.nan); s=np.where(ok,X[i],np.nan); so,ss=quant(fo[i],10),quant(fs[i],10)
        for kind,x,t in(('s',s,ss),('o',o,so)):
            for d in events(x,t):
                w=slice(max(0,d-3),d+4); to=rper(fo[i],np.nanmax(np.r_[o[w],0])); ts=rper(fs[i],np.nanmax(np.r_[s[w],0])); p=slice(max(0,d-3),d+1); r,m=B['rain'][i,p].sum(),B['melt'][i,p].sum()
                T=[max(rper(FF[k+j][i],inp(i)[k+j][0][max(0,d-2):d+2].max()) for j in range(3)) for k in(0,3)]
                pp=B['corr'][i,p]; tw=(B['t'][i,p]*pp).sum()/max(pp.sum(),1e-6)
                R.append((i,d,kind=='s',to,ts,m/(r+m+1e-9),tw,np.nanmax(np.r_[s[w],0])/max(np.nanmax(np.r_[o[w],0]),1e-9),T[0],T[1],X[i,max(0,d-4)]/X[i].mean(),O[i,max(0,d-4)]/np.nanmean(O[i])))
    return np.array(R)
import pickle
RR={}
for n,X in(('final fit',S),('left out',CV)):
    R=RR[n]=rows(X); i=R[:,0].astype(int); mo=MONTH[R[:,1].astype(int)]; y=YEAR[R[:,1].astype(int)]; s=R[:,2]>0; big=A[i]>=100
    def show(t,q):
        a=q&s; b=q&~s; fa=(R[a,3]<10); hit=(R[b,4]>=10)
        if a.sum()>=20: print(f"  {t:26s} sim {a.sum():5d} false {fa.mean():.3f} | obs {b.sum():5d} hit {hit.mean():.3f} | false: T_obs>=5 {(R[a,3][fa]>=5).mean():.2f} <2 {(R[a,3][fa]<2).mean():.2f} q_sim/q_obs {np.median(R[a,7][fa]):.2f} T rain {np.median(R[a,8][fa]):.0f} rain+melt {np.median(R[a,9][fa]):.0f} | hits q ratio {np.median(R[a,7][~fa]):.2f} T rain {np.median(R[a,8][~fa]):.0f} in {np.median(R[a,9][~fa]):.0f}")
    print(n); show('all 360',s|True); show('100 km2 or more',big); show('50-100',~big)
    for k in range(9): show(STATE[k],ST[i]==k)
    for a,b,t in((12,2,'Dec-Feb'),(3,4,'Mar-Apr'),(5,6,'May-Jun'),(7,8,'Jul-Aug'),(9,11,'Sep-Nov')): show(t,(mo>=a)|(mo<=b) if a>b else (mo>=a)&(mo<=b))
    for a,b in((0,600),(600,1200),(1200,1800),(1800,4000)): show(f'height {a}-{b}',(Z[i]>=a)&(Z[i]<b))
    for a,b in((50,100),(100,200),(200,500),(500,1000),(1000,1e6)): show(f'area {a}-{b:.0f}',(A[i]>=a)&(A[i]<b))
    for a,b in((0,.02),(.02,.1),(.1,.35),(.35,1.1)): show(f'melt share {a}-{b}',(R[:,5]>=a)&(R[:,5]<b))
    for a,b in((1961,1975),(1976,1990),(1991,2005),(2006,2023)): show(f'years {a}-{b}',(y>=a)&(y<=b))
    h=Z[i]>=1800
    for a,b,t in((5,6,'May-Jun'),(7,8,'Jul-Aug'),(9,11,'Sep-Nov')): show(f'above 1800 {t}',h&(mo>=a)&(mo<=b))
    if n=='final fit':
        yy,c=np.unique(y[s&(R[:,3]<10)],return_counts=True); q=np.argsort(-c)[:12]; print('  false alarms by year',[(int(yy[k]),int(c[k]),int((y[s]==yy[k]).sum()),int((y[~s]==yy[k]).sum())) for k in q],'(year, false, simulated, recorded)')
pickle.dump(RR,open(L4+'RR.pkl','wb'))
