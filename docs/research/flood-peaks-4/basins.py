"""Basin means of rain (gridded, corrected), melt, runoff, temperature for the 360 gauges -> b_*.npy"""
from base import *
Wt=np.array([weights(g) for g in D],'f4'); np.save(L4+'Wt.npy',Wt)
for k in('rain','melt','runoff'): np.save(L4+f'b_{k}.npy',load(L4+f'runs/base/days/{k}.f32')@Wt.T)
U=f'{W}/data/processed/austria/units-50/'; 
for n,p in(('corr',U+'forcing'),('grid','/home/ruzickal/Code/Privat/upstream/data/processed/austria/units-50/forcing-grid')):
    f=np.memmap(p+'/forcing.bin','<f4','r').reshape(ND,NU,6); np.save(L4+f'b_{n}.npy',np.array(f[:,:,0])@Wt.T)
    if n=='corr': np.save(L4+'b_t.npy',(np.array(f[:,:,1])+np.array(f[:,:,2]))/2@Wt.T)
