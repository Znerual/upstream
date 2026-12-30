"""The floods of 2005 a form loses or gains against the present form (full fit): peak or flood curve, and which years make its curve"""
import sys; N=sys.argv[1:]; sys.argv=sys.argv[:1]
from late import *
B=np.load(L5+'forms/id0/full/S.npy'); fb,_=fitsof(B,I); a,b=day(EV[2005][0]),day(EV[2005][1])+1
for n in N:
    S=np.load(L5+f'forms/{n}/full/S.npy'); fs,ks=fitsof(S,I); print('##',n,'shape',round(ks,3))
    for i in I:
        if 2005 not in YV[i]: continue
        to=rper(fo[i],np.nanmax(O[i,a:b])); t0=rper(fb[i],B[i,a:b].max()); t1=rper(fs[i],S[i,a:b].max())
        if to>10 and (t0>10)!=(t1>10):
            top=lambda X:' '.join(f'{y}:{v:.0f}/{m}' for v,y,m in sorted([(X[i][YEAR==y].max(),y,int(MONTH[np.flatnonzero(YEAR==y)[X[i][YEAR==y].argmax()]])) for y in YV[i]],reverse=True)[:7])
            print('  ',D[i]['hzb'],D[i]['system'][:12],f'z {Z[i]:.0f} A {A[i]:.0f} T rec {to:.0f} now {t0:.1f} form {t1:.1f} | peak {S[i,a:b].max()/B[i,a:b].max():.2f} HQ10 {quant(fs[i],10)/quant(fb[i],10):.2f}, over record now peak {B[i,a:b].max()/np.nanmax(O[i,a:b]):.2f} HQ10 {quant(fb[i],10)/quant(fo[i],10):.2f}'); print('      rec',top(np.nan_to_num(O)),'\n      form',top(S))
