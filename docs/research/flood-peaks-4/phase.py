"""Temperature while it rains (hourly) less the model's daily mean (tmin+tmax)/2 of the calendar day, mountain stations 1993-2023"""
from base import *
import glob
N={28:'Galtuer 1587',66:'Obergurgl 1941',68:'Obertauern 1772',82:'Rudolfshuette 2317',85:'Schmittenhoehe 1956',122:'Kanzelhoehe 1520',176:'Hahnenkamm 1794',184:'Pitztaler Gl. 2864',196:'Patscherkofel 2251',205:'Feuerkogel 1618',213:'Sonnblick 3109'}
h0=np.datetime64('1993-01-01T00'); nh=int((np.datetime64('2024-01-01T00')-h0).astype(int)); DD=np.arange(np.datetime64('1993-01-01'),np.datetime64('2024-01-01')); mm=DD.astype('M8[M]').astype(int)%12+1; ALL=[]; out={}
for s,n in N.items():
    T=np.full(nh+48,np.nan);R=np.full(nh+48,np.nan)
    for f in sorted(glob.glob(L4+f'raw/hourly/{s}-*.csv')):
        for r in csv.reader(open(f)):
            if r[0]=='time': h=r; continue
            k=int((np.datetime64(r[0][:13])-h0).astype(int))+1   # CET
            q=dict(zip(h,r))
            if q['tl']: T[k]=float(q['tl'])
            if q['rr']: R[k]=max(float(q['rr']),0)
    T=T[:nh].reshape(-1,24);R=R[:nh].reshape(-1,24); ok=np.isfinite(T).all(1)&np.isfinite(R).all(1); P=np.where(ok,np.nansum(R,1),np.nan); out[s]=(T,R,ok)
    dm=(T.min(1)+T.max(1))/2; tw=(np.nan_to_num(R)*np.nan_to_num(T)).sum(1)/np.maximum(np.nan_to_num(R).sum(1),1e-9); f1=np.clip((T-(-1.))/3,0,1); fh=(np.nan_to_num(R)*np.nan_to_num(f1)).sum(1)/np.maximum(np.nan_to_num(R).sum(1),1e-9); fd=np.clip((dm+1)/3,0,1)
    t=f'{n:20s}'
    for a,b,l in((6,9,'Jun-Sep'),(7,8,'Jul-Aug')):
        for th in(10,30,50):
            q=ok&(P>=th)&(mm>=a)&(mm<=b); t+=f' | {l} >={th} n={q.sum()} dT {np.mean((tw-dm)[q]):+.2f} rainshare h/d {(fh*P)[q].sum()/P[q].sum():.2f}/{(fd*P)[q].sum()/P[q].sum():.2f}'
    print(t)
    for d in('2023-08-27','2023-08-28'): i=int((np.datetime64(d)-DD[0]).astype(int)); print('    ',d,'P %.0f daily %.1f while raining %.1f'%(P[i],dm[i],tw[i]))
import pickle; pickle.dump(out,open(L4+'hourly.pkl','wb'))
f=np.memmap(f'{W}/data/processed/austria/units-50/forcing/forcing.bin','<f4','r').reshape(ND,NU,6); k=day('2023-08-26'); z=[float(r['elevation_m']) for r in un]
for hz in('201392','230342','212043','201335'):
    g=next(g for g in D if g['hzb']==hz); u=ups(g['unit']); a=ar[u]/ar[u].sum(); print(g.get('river'),hz,'height',g['height'],'unit mean',round(float(np.dot(a,[z[i] for i in u])),0),'T of 26..30 Aug',((f[k:k+5,u,1]+f[k:k+5,u,2])/2@a).round(1),'rain',(f[k:k+5,u,0]@a).round(0),'model rain',np.load(L4+'b_rain.npy')[k:k+5,D.index(g)].round(0),'melt',np.load(L4+'b_melt.npy')[k-3:k+5,D.index(g)].round(0),'q sim',(np.load(L4+'S_base.npy')[D.index(g),k-3:k+7]*86.4/g['area']).round(0),'q obs',(O[D.index(g),k-3:k+7]*86.4/g['area']).round(0))
