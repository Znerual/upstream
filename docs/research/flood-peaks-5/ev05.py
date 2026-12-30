"""August 2005 at the five gauges of the upper Inn: daily flow (mm) recorded, present, forms"""
import sys; N=sys.argv[1:]; sys.argv=sys.argv[:1]
from late import *
a=day('2005-08-19')
for h in('201319','201459','201681','201889'):
    i=next(k for k in range(360) if D[k]['hzb']==h); m=86.4/A[i]; print(h,'rain',BC[i,a-3:a+8].round(0)); print('  rec    ',(O[i,a-3:a+8]*m).round(1))
    for n in N: print(f'  {n:7s}',(np.load(L5+f'forms/{n}/full/S.npy')[i,a-3:a+8]*m).round(1))
