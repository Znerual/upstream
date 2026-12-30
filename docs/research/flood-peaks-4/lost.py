"""The recorded floods of 2005 that a form of the version `high` loses: where, how much, and why (peak or threshold)"""
from form import *
B=np.load(L4+'forms/f0/cv.npy'); fb,_=fitsof(B,I); a,b=day(EV[2005][0]),day(EV[2005][1])+1
for n in("g2","h1","h2","k1"):
    S=np.load(L4+f'forms/{n}/cv.npy'); fs,_=fitsof(S,I); print('##',n)
    for i in I:
        if 2005 not in YV[i]: continue
        to=rper(fo[i],np.nanmax(O[i,a:b])); t0=rper(fb[i],B[i,a:b].max()); t1=rper(fs[i],S[i,a:b].max())
        if to>10 and (t0>10)!=(t1>10): print('  ',D[i]['hzb'],D[i]['system'],f'z {Z[i]:.0f} A {A[i]:.0f} T rec {to:.0f} now {t0:.1f} form {t1:.1f} | peak form/now {S[i,a:b].max()/B[i,a:b].max():.2f} HQ10 form/now {quant(fs[i],10)/quant(fb[i],10):.2f} | peak/record now {B[i,a:b].max()/np.nanmax(O[i,a:b]):.2f}')
