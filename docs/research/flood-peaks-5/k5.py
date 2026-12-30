"""k5.py NAME...: all criteria K of round 5 from the flows left out by river system: K1 with the script of round 3 (final.py, unchanged), K2 to K8. Known gauges only."""
import sys,subprocess,os
N=sys.argv[1:]; sys.argv=sys.argv[:1]
from late import *
sys.path.insert(0,L3); import ev
P=np.load(L4+'forms/f0/cv.npy')
def counts(S):
    fs,_=fitsof(S,I); T={}; B={}
    for y in(1975,2009,2023,2002,2005,2013,2021):
        a,b=day(EV[y][0]),day(EV[y][1])+1; J=[i for i in I if y in YV[i]]; to=np.array([rper(fo[i],np.nanmax(O[i,a:b])) for i in J]); ts=np.array([rper(fs[i],S[i,a:b].max()) for i in J]); T[y]=((to>30).sum(),(ts>30).sum()); B[y]=((to>10)&(ts>10)).sum()
    return T,B
def high(S):
    t=np.zeros(4); m=np.zeros(2)
    fs,_=fitsof(S,I)
    for i in I:
        if Z[i]<1800: continue
        ok=np.isin(YEAR,YV[i])&np.isfinite(O[i]); o=np.where(ok,O[i],np.nan); s=np.where(ok,S[i],np.nan); so,ss=quant(fo[i],10),quant(fs[i],10); eo,es=events(o,so),events(s,ss)
        t+=(sum(np.nanmax(s[max(0,d-3):d+4])>ss for d in eo),len(eo),sum(not(np.nanmax(o[max(0,d-3):d+4])>so) for d in es),len(es)); m+=(sum(MONTH[d] in(5,6) for d in es),len(es))
    k=np.mean([kge(S[i][q].astype(float),O[i][q].astype(float)) for i in np.flatnonzero(Z>=1800) for q in[np.isfinite(O[i])&(YEAR>=1963)]])
    return t[0]/t[1],t[2]/t[3],m[0]/m[1],k
h0,f0,_,k0=high(P)
for n in N:
    print('##',n); S=np.load(L5+f'forms/{n}/cv.npy'); d=L3+f'refit/r5_{n}'; os.makedirs(d,exist_ok=True); np.save(d+'/cv.npy',S); np.save(d+'/meas.npy',ev.meas(S,O,A)); f=d+'/outflow.f32'; np.asarray(np.load(L5+f'forms/{n}/full/Q.npy'),'<f4').tofile(f)
    out=subprocess.run([sys.executable,'-I','-c','import sys,runpy; sys.path.insert(0,sys.argv[1]); a=sys.argv[1:]; sys.argv=[a[0]+"final.py",*a[1:]]; runpy.run_path(a[0]+"final.py",run_name="__main__")',L3,f'r5_{n}',f],capture_output=True,text=True); print('\n'.join(out.stdout.split('\n')[:16]) or out.stderr[-1500:])
    T,B=counts(S); s=share(S,30,50),share(S,30,80),share(S,80,999); h,fa,mj,k=high(S); r2=sum(T[y][1] for y in(1975,2009,2023))/sum(T[y][0] for y in(1975,2009,2023))
    def row(c,v,ok): print(f'{c:4s} {v:60s}','holds' if ok else 'MISSED')
    row('K2a',f'{r2:.2f}',.75<=r2<=1.35); row('K2b',str({y:tuple(map(int,T[y])) for y in(1975,2009,2023)}),T[1975][1]<=25 and T[2009][1]<=22 and T[2023][1]<=24 and all(T[y][1]>=.75*T[y][0] for y in(1975,2009,2023)))
    row('K3',f'2005 {B[2005]}',B[2005]>=48); row('K3b',f'2002 {B[2002]} 2013 {B[2013]} 2021 {B[2021]}',B[2002]>=139 and B[2013]>=87 and B[2021]>=9); row('K4',f'{s[1][2]:.3f}',s[1][2]<=.152); row('K5a',f'{s[2][2]:.3f}',.168<=s[2][2]<=.294); row('K5b',f'{s[2][2]/s[0][2]:.2f}',s[2][2]/s[0][2]>=2.5)
    row('K6',f'{mj:.2f}',.19<=mj<=.43); row('K7',f'{h:.3f} / {fa:.3f} (now {h0:.3f} / {f0:.3f})',h>=h0 and fa<=f0); row('K8',f'{k:.3f} (now {k0:.3f})',k>=k0-.01)
