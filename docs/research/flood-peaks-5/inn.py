"""Is August 2005 on the upper Inn an ordinary answer to a great storm? Runoff share and rise of the peak at gauges above 1,800 m, storms of 80 mm and more, by storm; and all storms of 70 mm and more at the gauges of the upper Inn"""
import sys; N=sys.argv[1:]; sys.argv=sys.argv[:1]
from late import *
F={n:np.load(L5+f'forms/{n}/full/S.npy') for n in N}
def st(i,lo):
    p3=np.convolve(BC[i],np.ones(3))[:ND]; m=86.4/A[i]; X=[]
    for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),lo,5):
        if d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
        X.append([D0+d,p3[d]]+[v for q in(O,*F.values()) for v in((q[i,d-2:d+4]-q[i,d-3]).sum()*m,(q[i,d-2:d+4].max()-q[i,d-3])*m)])
    return X
hi=[i for i in np.flatnonzero((Z>=1800)&(V<5))]; X=[(D[i]['hzb'],*x) for i in hi for x in st(i,80)]; g={}
for x in X:
    k=next((k for k in g if abs((k-x[1]).astype(int))<=3),x[1]); g.setdefault(k,[]).append(x)
print('storms of 80 mm and more: day, gauges, rain, runoff share (sum/sum) record',N,'| peak over record')
for k,v in sorted(g.items(),key=lambda t:-len(t[1]))[:14]:
    a=np.array([x[2:] for x in v],float).sum(0); print(k,len(v),round(a[0]/len(v)),(a[1::2]/a[0]).round(2),'|',(a[4::2]/a[2]).round(2))
print('upper Inn, storms of 70 mm and more')
for h in('201319','201459','201681','201889'):
    i=next(k for k in range(360) if D[k]['hzb']==h)
    for x in st(i,70): x=x[:2]+[float(y) for y in x[2:]]; a=np.array(x[2:]); print(h,x[0],round(x[1]),'share',(a[::2]/x[1]).round(2),'peak rise mm',a[1::2].round(1))
