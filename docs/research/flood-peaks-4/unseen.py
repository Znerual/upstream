"""The unseen set: gauges of eHYD (discharge or water level) that no round has read against the model. Static data and records only, no model output."""
import sys; sys.path[:0]=['/home/ruzickal/Code/Privat/upstream-transport/data/logs/flood-peaks-2']
from cand import *
import cand
L3=f'{W}/data/logs/flood-peaks-3/'; L4=f'{W}/data/logs/flood-peaks-4/'
Dv=json.load(open(L3+'dev.json')); At=json.load(open(L3+'at.json')); used={g['hzb'] for g in Dv+At}; CA={g['hzb']:g for g in json.load(open(L3+'cand.json'))}; CD={g['hzb']:g for g in CA.values() if g['hzb'] in used}
dem=np.fromfile(f'{W}/data/processed/austria/grid/dem.bin','<f4').reshape(-1); zu=np.array([float(r['mean_elevation_m']) for r in rd(f'{W}/data/processed/austria/units-50/units.csv')])
LAKE=re.compile('Seepegel|See\\)|see$|-See|Seeklause|Seeausfluß|Bauleitung|Limnolog',re.I); up_=up.reshape(-1); lb=lab.reshape(-1)
def cone_cells_height(p):
    """Mean height of the catchment: whole units above, the gauge's own unit with its share at the unit's mean"""
    s=set()
    for k in p['inn']: s|=set(cone(int(k)))
    a=[ar_[k] for k in s]; z=[zu[k] for k in s]; w=max(p['grid']-p['ain'],0); return float((np.dot(a,z)+w*zu[p['unit']])/(sum(a)+w))
ar_=own
path_={}
def pth(c):
    if c not in path_: path_[c]=path(c)
    return path_[c]
out=[]
for r in st:
    h=r['hzbnr01'].strip()
    if h in used: continue
    k='Q' if os.path.exists(f'{EH}/Q-Tagesmittel/Q-Tagesmittel-{h}.csv') else 'W' if os.path.exists(f'{EH}/W-Tagesmittel/W-Tagesmittel-{h}.csv') else None
    a=AR.get(h,num(r['egarea05'])); why=[]
    if k is None or not a>=40: continue
    nm=r['mstnam02'].strip()
    if LAKE.search(nm) or 'see' in r['gew03'].lower() and k=='W': continue
    p=place(num(r['xrkko08']),num(r['yhkko09']),a)
    if p is None: continue
    if abs(np.log(p['grid']/a))>np.log(1.1): why.append('area')
    q=series(k+'-Tagesmittel',h,0); ok=np.isfinite(q); ys=[y for y in range(1961,2024) if ok[YEAR==y].mean()>=.9]
    if len(ys)<15: why.append('years')
    near=0
    for g in CD.values():
        if g['cell'] in pth(p['cell']) or p['cell'] in pth(g['cell']): near=max(near,min(g['area'],a)/max(g['area'],a))
    if near>.8: why.append('nested')
    if not p['inn'] and (p['grid']-p['ain'])/own[p['unit']]<.15: why.append('head')
    z=cone_cells_height(p); out.append(dict(hzb=h,kind=k,name=nm,river=r['gew03'].strip(),area=a,years=len(ys),near=near,z=z,why=why,**p))
# of gauges that share more than 80 % keep the longer record (discharge first)
good=sorted([g for g in out if not g['why']],key=lambda g:(g['kind']=='W',-g['years'])); keep=[]
for g in good:
    if any((k['cell'] in pth(g['cell']) or g['cell'] in pth(k['cell'])) and min(k['area'],g['area'])/max(k['area'],g['area'])>.8 for k in keep): g['why'].append('nested among them'); continue
    keep.append(g)
json.dump(keep,open(L4+'unseen.json','w')); print('placed',len(out),'kept',len(keep),'with discharge',sum(g['kind']=='Q' for g in keep))
for g in sorted(out,key=lambda g:-g['z']):
    if g['z']>=1500 or not g['why']: print(g['hzb'],g['kind'],g['name'][:26],g['river'][:18],g['area'],'z',round(g['z']),'years',g['years'],'near %.2f'%g['near'],'reservoir' if False else '',g['why'])
