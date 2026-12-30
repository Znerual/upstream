"""k1.py NAME...: the fourteen criteria of round 3 (its script final.py, unchanged) for forms with left-out fits; also K2 to K4 from the left-out flows. Known gauges only."""
import sys,subprocess,os
N=sys.argv[1:]; sys.argv=sys.argv[:1]
from form import *
import importlib.util
sys.path.insert(0,L3); import ev
for n in N:
    d=L3+f'refit/r4_{n}'; os.makedirs(d,exist_ok=True); S=np.load(L4+f'forms/{n}/cv.npy'); np.save(d+'/cv.npy',S); np.save(d+'/meas.npy',ev.meas(S,O,A)); q=np.load(L4+f'forms/{n}/full/Q.npy'); f=d+'/outflow.f32'; np.asarray(q,'<f4').tofile(f) if q.shape[0]==ND else np.asarray(q.T,'<f4').tofile(f)
