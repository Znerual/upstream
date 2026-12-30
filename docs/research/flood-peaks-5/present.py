"""Present form, river systems left out: the numbers the limits of round 5 rest on"""
from form import *
import form
def share(S,lo,hi,zlo=1800):
    q=(Z>=zlo)&(V<5); X=[]
    for i in np.flatnonzero(q):
        p3=np.convolve(BC[i],np.ones(3))[:ND]; m=86.4/A[i]
        for d in events(np.where((MONTH>=6)&(MONTH<=9)&(YEAR>=1961),p3,0),lo,5):
            if p3[d]>=hi or d+6>=ND or not np.isfinite(O[i,d-3:d+6]).all(): continue
            X.append(((O[i,d-2:d+4]-O[i,d-3]).sum()*m/p3[d],(S[i,d-2:d+4]-S[i,d-3]).sum()*m/p3[d]))
    X=np.array(X); return len(X),*X.mean(0).round(3)
if __name__=='__main__':
    S=np.load(L4+'forms/f0/cv.npy'); print(score(S)); print(more(S))
    for lo,hi in((30,50),(50,80),(30,80),(80,999),(100,999)): print(lo,hi,share(S,lo,hi))
    for t in('Inn',):
        pass
    H=json.load(open(L4+'unseen.json')); h=[g for g in H if g['z']>=1800]; print(len(H),len(h),sum(g['kind']=='Q' for g in h),H[0].keys())
