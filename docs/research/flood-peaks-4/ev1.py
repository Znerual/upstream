"""Per event: false floods (T sim > 30, T obs < 30) and hits, input and response"""
from base import *
S=np.load(L4+'S_base.npy'); B={k:np.load(L4+f'b_{k}.npy').T for k in('rain','melt','runoff','corr','grid','t')}
I=[i for i in range(360) if len(YV[i])>=25]; fo,_=fitsof(O,I); fs,_=fitsof(S,I)
roll=lambda x,n:(lambda c:np.r_[np.zeros(n-1),c[n:]-c[:-n]])(np.cumsum(np.r_[0,x.astype(float)]))
IN={(k,n):{i:roll(B[k][i],n) for i in I} for k in('corr','grid') for n in(1,2,3)}; IN|={('in',n):{i:roll(B['rain'][i]+B['melt'][i],n) for i in I} for n in(1,2,3)}
F={k:fitsof(v,I)[0] for k,v in IN.items()}; med=lambda x:np.nanmedian(x) if len(x) else np.nan
import pickle; tab={}
for y,(a,b) in EV.items():
    a,b=day(a),day(b)+1; J=[i for i in I if y in YV[i]]; rows=[]
    for i in J:
        ks=a+int(np.argmax(S[i,a:b])); ko=a+int(np.nanargmax(np.nan_to_num(O[i,a:b]))); to=rper(fo[i],np.nanmax(O[i,a:b])); ts=rper(fs[i],S[i,ks]); w=slice(ks-3,ks+1); mm=86.4/A[i]
        T=lambda k,n:rper(F[k,n][i],IN[k,n][i][ks-2:ks+1].max()); tr=max(T('corr',n) for n in(1,2,3)); tg=max(T('grid',n) for n in(1,2,3)); ti=max(T('in',n) for n in(1,2,3))
        r=B['rain'][i,w].sum(); m=B['melt'][i,w].sum(); bs=S[i,ks-4]; bo=O[i,ks-4]
        vs=(S[i,ks-2:ks+3]-bs).sum()*mm; vo=np.nansum(O[i,ko-2:ko+3]-bo)*mm
        rows.append((i,to,ts,tr,tg,ti,r,B['corr'][i,w].sum(),B['grid'][i,w].sum(),m,m/(r+m+1e-9),bs*mm,bo*mm,bs/np.mean(S[i]),bo/np.nanmean(O[i]),vs/(r+m+1),vo/(r+m+1),S[i,ks]/np.nanmax(O[i,a:b]),ks-ko,B['t'][i,ks-1:ks+1].mean(),S[i,ks]*mm,np.nanmax(O[i,a:b])*mm,B['corr'][i,ks-30:ks-3].sum(),ks))
    x=np.array(rows); tab[y]=x; h=['i','Tobs','Tsim','Tcorr','Tgrid','Tin','rain','corr','grid','melt','mshare','b_sim','b_obs','bn_sim','bn_obs','rc_sim','rc_obs','pk','lag','temp','q_sim','q_obs','rain27']
    for n,q in(('false',(x[:,2]>30)&(x[:,1]<=30)),('hit',(x[:,2]>30)&(x[:,1]>30)),('miss',(x[:,2]<=30)&(x[:,1]>30))): print(y,f'{n:5s}',f'{q.sum():3d}',' '.join(f'{c}={med(x[q,j]):.3g}' for j,c in enumerate(h) if j))
pickle.dump(tab,open(L4+'tab.pkl','wb'))
for y in(1975,2009,2023):
    x=tab[y]; q=x[x[:,2]>30]; q=q[np.argsort([ST[int(i)] for i in q[:,0]])]
    for r in q: i=int(r[0]); print(y,STATE[ST[i]],D[i].get('river','?'),D[i]['hzb'],int(A[i]),int(Z[i]),str(DATES[int(r[23])]),' '.join(f'{c}={v:.3g}' for c,v in zip(h[1:],r[1:23])))
