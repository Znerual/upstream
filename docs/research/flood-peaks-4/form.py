"""form.py NAME [--H m] [--u mm] [--sat x] [--k0 x] [--ddf mm] [--dt K] [--folds] [--factors]: runs a form of the version `high` and prints its scores at the known gauges.
Full fit first (screening); --folds: the five fits of round 3 that left river systems out, each with the same rule."""
from base import *
import argparse,subprocess,shutil,re,os
FIT=L3+'refit/H_2/'
def tables(case,a,out):
    os.makedirs(out+'/par',exist_ok=True); do=rd(FIT+'donors.csv'); ud=rd(f'{FIT}{case}/unit_donors.csv'); by={r['name']:r for r in do}; new={}
    for r in ud:
        n=r['donor']
        if float(r['elevation_m'])<a.H or n=='oetztaler-ache-tumpen': continue
        if n not in new:
            base=n.split('#')[0]; v=open(by[n]['params']).read().rstrip().split('\n'); P={l.split('=')[0].strip():float(l.split('=')[1]) for l in v if '=' in l}
            P['upper_threshold']=a.u if a.u>=0 else P['upper_threshold']; P['saturation_runoff_share']=a.sat; P['k0']*=a.k0/2.6
            if a.ddf>0: P['degree_day_factor']=a.ddf
            P['t_snow']+=a.dt; P['t_rain']+=a.dt
            f=f"{out}/par/{n.replace('#','_')}+high.txt"; open(f,'w').write('\n'.join(f'{k} = {x!r}' for k,x in P.items())+'\n'); q=dict(by[n]); q['name']=n+'+high'; q['params']=f; q['row']=q['col']=''; q['kind']='set'; q['minus']=''; 
            if not q.get('velocity_reference_km2') and 'velocity_reference_km2' not in P: q['velocity_reference_km2']=by[n]['area_km2']
            new[n]=q
        r['donor']=n+'+high'
    for p,R in((f'{out}/donors.csv',do+list(new.values())),(f'{out}/ud.csv',ud)):
        with open(p,'w',newline='') as h: w=csv.DictWriter(h,R[0].keys()); w.writeheader(); w.writerows(R)
    return sum(r['donor'].endswith('+high') for r in ud)
def start(name,case,out,F): return subprocess.Popen([L4+'crun.sh',name],env=os.environ|{'DON':out+'/donors.csv','UD':out+'/ud.csv','F':F},stdout=subprocess.DEVNULL)
def read(name):
    d=L4+f'runs/{name}/days/'; q=load(d+'outflow.f32'); return q
def run(name,a):
    cs=['full']+(['0','1','2','3','4'] if a.folds else []); sy=[g['system'] for g in D]; us_=sorted(set(sy),key=lambda s:(-sy.count(s),s)); fold=np.array([us_.index(s)%5 for s in sy])
    todo=[c for c in cs if not os.path.exists(L4+f'forms/{name}/{c}/S.npy')]
    for i in range(0,len(todo),2):
        ps=[]
        for c in todo[i:i+2]:
            o=L4+f'forms/{name}/{c}'; os.makedirs(o,exist_ok=True); n=tables(c,a,o); F=o+'/factors.csv' if os.path.exists(o+'/factors.csv') else f'{FIT}{c}/factors.csv'; ps.append((c,o,start(f'_{name}_{c}',c,o,F)))
        for c,o,p in ps:
            p.wait(); q=read(f'_{name}_{c}')
            np.save(o+'/S.npy',np.array([gflow(g,q) for g in D],'f4'))
            if c=='full': np.save(o+'/Q.npy',q)
            del q; shutil.rmtree(L4+f'runs/_{name}_{c}')
    S=np.load(L4+f'forms/{name}/full/S.npy'); CV=None
    if a.folds:
        CV=np.zeros_like(S)
        for c in range(5): x=np.load(L4+f'forms/{name}/{c}/S.npy'); CV[fold==c]=x[fold==c]
        np.save(L4+f'forms/{name}/cv.npy',CV)
    return S,CV
I=[i for i in range(360) if len(YV[i])>=25]; big=np.flatnonzero(A>=100); fo,_=fitsof(O,I); BC=np.load(L4+'b_corr.npy').T.astype(float); V=np.load(L4+'V.npy')
def score(S):
    fs,_=fitsof(S,I); T=np.zeros((len(D),4)); mj=np.zeros(4)
    for i in I:
        ok=np.isin(YEAR,YV[i])&np.isfinite(O[i]); o=np.where(ok,O[i],np.nan); s=np.where(ok,S[i],np.nan); so,ss=quant(fo[i],10),quant(fs[i],10); eo,es=events(o,so),events(s,ss)
        T[i]=(sum(np.nanmax(s[max(0,d-3):d+4])>ss for d in eo),len(eo),sum(not(np.nanmax(o[max(0,d-3):d+4])>so) for d in es),len(es))
        if Z[i]>=1800: mj+=(sum(MONTH[d] in(5,6) for d in eo),len(eo),sum(MONTH[d] in(5,6) for d in es),len(es))
    h=lambda q:(lambda t:f'{t[0]/t[1]:.3f}/{t[2]/t[3]:.3f}')(T[q].sum(0)); out=f"hit/false all {h(Z>0)} >=100 {h(big)} high {h(Z>=1800)} 1200-1800 {h((Z>=1200)&(Z<1800))} MJ high {mj[2]/mj[3]:.2f} (rec {mj[0]/mj[1]:.2f})"
    c=[];k=[]
    for y in(1975,2009,2023,2002,2005,2013,2021,1987):
        a,b=(day(EV[y][0]),day(EV[y][1])+1) if y in EV else (day('1987-08-20'),day('1987-08-31')); J=[i for i in I if y in YV[i]]; to=np.array([rper(fo[i],np.nanmax(O[i,a:b])) for i in J]); ts=np.array([rper(fs[i],S[i,a:b].max()) for i in J]); c.append(f'{y} {(to>30).sum()}/{(ts>30).sum()}'); k.append(f'{y} {((to>10)&(ts>10)).sum()}')
    return out+' | T30 '+' '.join(c)+' | both10 '+' '.join(k[3:])
def kge(s,o): r=np.corrcoef(s,o)[0,1]; return 1-np.sqrt((r-1)**2+(s.std()/o.std()-1)**2+(s.mean()/o.mean()-1)**2)
def storms(S):
    q=(Z>=1800)&(V<5); X=[]
    for i in np.flatnonzero(q):
        p3=np.convolve(BC[i],np.ones(3))[:ND]; m=86.4/A[i]
        for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),30,5):
            if p3[d]>=80 or d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
            X.append(((O[i,d-2:d+4]-O[i,d-3]).sum()*m/p3[d],(S[i,d-2:d+4]-S[i,d-3]).sum()*m/p3[d]))
    return np.mean(X,0)
def more(S):
    m=[];hi=np.flatnonzero(Z>=1800)
    for i in hi:
        ok=np.isfinite(O[i])&(YEAR>=1961); m.append([S[i][ok&(MONTH==k)].mean()/O[i][ok&(MONTH==k)].mean() for k in range(4,10)])
    k=np.array([kge(S[i][q].astype(float),O[i][q].astype(float)) for i in hi for q in[np.isfinite(O[i])&(YEAR>=1963)]]); r=storms(S)
    return f"rc 30-80 mm rec {r[0]:.3f} model {r[1]:.3f} | Apr..Sep {np.nanmedian(m,0).round(2)} | KGE high median {np.median(k):.3f} mean {k.mean():.3f}"
if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('name'); p.add_argument('--H',type=float,default=1800); p.add_argument('--u',type=float,default=10); p.add_argument('--sat',type=float,default=.25); p.add_argument('--k0',type=float,default=2.6); p.add_argument('--ddf',type=float,default=0); p.add_argument('--dt',type=float,default=0); p.add_argument('--folds',action='store_true'); a=p.parse_args()
    S,CV=run(a.name,a); print('##',a.name,vars(a)); print('full',score(S)); print('    ',more(S))
    if CV is not None: print('left out',score(CV)); print('    ',more(CV))
