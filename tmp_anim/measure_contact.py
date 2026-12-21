import sys
sys.path.insert(0,'tmp_anim')
from check_run import node_world
p=sys.argv[1]
speeds=[]
prev={}
t=0.0; dt=0.05
while t < 2.3:
    for fn in ('Foot_L','Foot_R'):
        pos=node_world(p,fn,t)
        if fn in prev:
            pp=prev[fn]
            if pos[1]<0.15 and pp[1]<0.15:
                speeds.append((pos[2]-pp[2])/dt)
        prev[fn]=pos
    t+=dt
if speeds:
    speeds.sort(); n=len(speeds)
    print(f"{p}: n={n} median={speeds[n//2]:.2f} mean={sum(speeds)/n:.2f}")
