"""Ten-year floods by rank: works for water level and discharge. The threshold lies between the k-th and the (k+1)-th largest yearly maximum, k = years/10 rounded."""
from base import *
def level(q):
    """Water level less the slow change of the bed: five-year running median of the yearly 10 % level"""
    lo=np.array([np.nanquantile(q[YEAR==y],.1) if np.isfinite(q[YEAR==y]).mean()>=.5 else np.nan for y in range(1950,2024)]); r=np.array([np.nanmedian(lo[max(0,k-2):k+3]) if np.isfinite(lo[max(0,k-2):k+3]).any() else np.nan for k in range(74)]); return q-r[YEAR-1950]
def thr(x,ys,T=10):
    m=np.sort(amax(x,ys))[::-1]; k=max(1,round(len(ys)/T)); return (m[k-1]+m[k])/2
def table(O_,S_,Y_,T=10):
    """per gauge: hits, recorded, false, simulated, recorded and simulated in May-June"""
    out=[]
    for o,s,ys in zip(O_,S_,Y_):
        ok=np.isin(YEAR,ys)&np.isfinite(o); o=np.where(ok,o,np.nan); s=np.where(ok,s,np.nan); to,ts=thr(o,ys,T),thr(s,ys,T); eo,es=events(o,to),events(s,ts)
        out.append((sum(np.nanmax(s[max(0,d-3):d+4])>ts for d in eo),len(eo),sum(not(np.nanmax(o[max(0,d-3):d+4])>to) for d in es),len(es),sum(MONTH[d] in(5,6) for d in eo),sum(MONTH[d] in(5,6) for d in es)))
    return np.array(out,float)
def score(t): s=t.sum(0); return s[0]/s[1],s[2]/s[3],s[4]/s[1],s[5]/s[3]
