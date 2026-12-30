"""Records of the unseen set (no model) and the resampling error of paired criteria on the known gauges"""
from rank import *
U=json.load(open(L4+'unseen.json')); OU=np.array([level(series('W-Tagesmittel',g['hzb'],0)) if g['kind']=='W' else series('Q-Tagesmittel',g['hzb'],0) for g in U],'f4'); np.save(L4+'obs_unseen.npy',OU); YU=[valid(q) for q in OU]; zu=np.array([g['z'] for g in U])
for lo,hi in((1800,4000),(1200,1800),(0,1200)):
    J=np.flatnonzero((zu>=lo)&(zu<hi)); n=0;m=0;ev={}
    for i in J:
        t=thr(OU[i],YU[i])
        for d in events(OU[i],t):
            if YEAR[d] in YU[i]: n+=1; m+=MONTH[d] in(5,6); ev[YEAR[d]]=ev.get(YEAR[d],0)+1
    print(lo,hi,'gauges',len(J),'floods',n,'May-June',m,{int(y):c for y,c in sorted(ev.items(),key=lambda x:-x[1])[:12]})
S=np.load(L4+'S_base.npy');MN=np.load(L4+'S_main.npy'); I=[i for i in range(360) if Z[i]>=1800 and len(YV[i])>=25 and A[i]>=40 and A[i]<700]; sy=[D[i]['system'] for i in I]; us=sorted(set(sy)); a=table(O[I],S[I],[YV[i] for i in I]); m=table(O[I],MN[I],[YV[i] for i in I]); print('known high gauges',len(I),'systems',len(us),'hit, false, May-June record and model: number 94',np.round(score(a),3),'main before',np.round(score(m),3))
r=np.random.default_rng(1); R=[]
for _ in range(4000):
    q=[]
    while len(q)<19: q+=[k for k in range(len(I)) if sy[k]==us[r.integers(len(us))]]
    q=q[:19]; x,y=score(a[q]),score(m[q]); R.append((x[0]-y[0],x[1]-y[1],x[0],x[1],x[3]))
R=np.array(R); print('19 gauges: sd of the difference of hit rate and false alarm ratio',R[:,:2].std(0).round(3),'of the values',R[:,2:].std(0).round(3))
