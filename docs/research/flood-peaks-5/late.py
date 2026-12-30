"""late.py NAME [--H m] [--U mm] [--n x] [--k days, 0: k1 of the set] [--ddf mm/K, 0: of the set] [--folds] [--none]: runs a form with late ground and prints
its scores at the known gauges (round 5, docs/research/flood-peaks.md, sections 29 to 31). The rule, sets and factors of round 3 stay."""
from form import *
from present import share
L5=f'{W}/data/logs/flood-peaks-5/'
_dem=np.fromfile(f'{W}/data/processed/austria/grid/dem.bin','<f4'); _lab=np.fromfile(f'{W}/data/processed/austria/units-50/labels.bin','<u4'); _ok=(_lab<NU)&np.isfinite(_dem); _dem=_dem[_ok]; _lab=_lab[_ok]
def above(H): return np.bincount(_lab,weights=_dem>=H,minlength=NU)/np.bincount(_lab,minlength=NU)
def table(case,a,f):
    do={r['name']:r for r in rd(FIT+'donors.csv')}; ud=rd(f'{FIT}{case}/unit_donors.csv'); s=above(a.H); k1={}
    with open(f,'w') as h:
        h.write('unit,share,capacity_mm,shape,drainage_days,degree_day_factor\n')
        for r in ud:
            u,n=int(r['unit']),r['donor']
            if n not in k1: k1[n]=next(float(l.split('=')[1]) for l in open(do[n]['params']) if l.split('=')[0].strip()=='k1')
            if s[u]>0: h.write(f"{u},{s[u]*(not a.zero):.5f},{a.U:g},{a.n:g},{a.k or k1[n]:g},{a.ddf or ''}\n")
def run5(name,a):
    cs=['full']+(['0','1','2','3','4'] if a.folds else []); sy=[g['system'] for g in D]; us_=sorted(set(sy),key=lambda s:(-sy.count(s),s)); fold=np.array([us_.index(s)%5 for s in sy])
    todo=[c for c in cs if not os.path.exists(L5+f'forms/{name}/{c}/S.npy')]
    for i in range(0,len(todo),2):
        ps=[]
        for c in todo[i:i+2]:
            o=L5+f'forms/{name}/{c}'; os.makedirs(o,exist_ok=True); e=dict(DON=FIT+'donors.csv',UD=f'{FIT}{c}/unit_donors.csv',F=f'{FIT}{c}/factors.csv')
            if not a.none: table(c,a,o+'/late.csv'); e['LATE']=o+'/late.csv'
            ps.append((c,o,subprocess.Popen([L5+'crun.sh',f'_{name}_{c}'],env=os.environ|e,stdout=subprocess.DEVNULL)))
        for c,o,p in ps:
            p.wait(); q=load(L5+f'runs/_{name}_{c}/days/outflow.f32'); np.save(o+'/S.npy',np.array([gflow(g,q) for g in D],'f4'))
            if c=='full': np.save(o+'/Q.npy',q)
            del q; shutil.rmtree(L5+f'runs/_{name}_{c}')
    S=np.load(L5+f'forms/{name}/full/S.npy'); CV=None
    if a.folds:
        CV=np.zeros_like(S)
        for c in range(5): x=np.load(L5+f'forms/{name}/{c}/S.npy'); CV[fold==c]=x[fold==c]
        np.save(L5+f'forms/{name}/cv.npy',CV)
    return S,CV
def late_scores(S):
    s=share(S,30,50),share(S,30,80),share(S,80,999); return f"K4 {s[1][2]:.3f} | K5 {s[2][2]:.3f}, late {s[2][2]/s[0][2]:.2f} (record {s[1][1]:.3f} {s[2][1]:.3f} {s[2][1]/s[0][1]:.2f})"
if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('name')
    for k,d in(('H',2000),('U',200),('n',1),('k',45),('ddf',0)): p.add_argument('--'+k,type=float,default=d)
    for k in('folds','none','zero'): p.add_argument('--'+k,action='store_true')
    a=p.parse_args(); S,CV=run5(a.name,a); print('##',a.name,vars(a))
    for t,x in(('full',S),('left out',CV)):
        if x is not None: print(t,score(x)); print('    ',more(x)); print('    ',late_scores(x),flush=True)
