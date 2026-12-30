"""Why equal peaks get a longer return period: growth of the flood curve and the kind of the floods that make it"""
from base import *
S=np.load(L4+'S_base.npy'); b={k:np.load(L4+f'b_{k}.npy').T for k in('rain','melt','corr')}; I=[i for i in range(360) if len(YV[i])>=25]; fo,ko=fitsof(O,I); fs,ks=fitsof(S,I)
for lo,hi in((0,600),(600,1200),(1200,1800),(1800,3000)):
    J=[i for i in I if lo<=Z[i]<hi]; mo=np.array([amax(O[i],YV[i]).mean() for i in J]); ms=np.array([amax(S[i],YV[i]).mean() for i in J])
    g=lambda f,m,T:np.median([quant(f[i],T)/x for i,x in zip(J,m)]); r=lambda T:np.median([quant(fs[i],T)/quant(fo[i],T) for i in J])
    print(lo,hi,len(J),'HQ30 over the mean flood: record %.2f model %.2f'%(g(fo,mo,30),g(fs,ms,30)),'| model over record: mean flood %.2f HQ10 %.2f HQ30 %.2f'%(np.median(ms/mo),r(10),r(30)))
    # share of floods above HQ10 that come from short storms, long rain, melt; and by month
    for n,X,f in(('record',O,fo),('model',S,fs)):
        c=dict(short=0,long=0,melt=0); m5=0;N=0
        for i in J:
            x=np.where(np.isin(YEAR,YV[i])&np.isfinite(O[i]),X[i],np.nan)
            for d in events(x,quant(f[i],10)):
                q=slice(max(0,d-5),d+1); R=b['rain'][i,q].sum(); M=b['melt'][i,q].sum(); c['melt' if M>.35*(R+M) else 'short' if b['rain'][i,q].max()>.62*R else 'long']+=1; N+=1; m5+=MONTH[d] in(5,6)
        print('   ',n,{k:round(v/N,2) for k,v in c.items()},'May-June %.2f'%(m5/N),N)
# events with the record's threshold curve: excess that is left when the model's peaks are read on the record's curve after its bias of the mean flood is taken out
for y in(1975,2009,2023):
    a,e=day(EV[y][0]),day(EV[y][1])+1
    for t,q in(('all',lambda i:True),('below 1800',lambda i:Z[i]<1800),('above',lambda i:Z[i]>=1800)):
        J=[i for i in I if y in YV[i] and q(i)]; to=np.array([rper(fo[i],np.nanmax(O[i,a:e])) for i in J]); ts=np.array([rper(fs[i],S[i,a:e].max()) for i in J]); tr=np.array([rper(fo[i],S[i,a:e].max()/amax(S[i],YV[i]).mean()*amax(O[i],YV[i]).mean()) for i in J]); print(y,t,'record',(to>30).sum(),'model curve',(ts>30).sum(),"record's growth curve",(tr>30).sum())
