import sys, math
sys.path.insert(0,'tmp_anim')
exec(open('tmp_anim/eval_sword.py').read().split("base=r'")[0])

base=r'assets/3d/player/animations/converted/'
samples=[]
for anim,ts in [('idle.glb',[i*0.5 for i in range(1,15)]),('walk.glb',[0.2,0.5,0.8]),('guard.glb',[0.5]),('cast.glb',[0.4]),('jump.glb',[0.4])]:
    for t in ts:
        Rh,_=hand_rot(base+anim,t)
        samples.append(Rh)
desired=norm([0,-0.35,-0.9])

def score(q):
    bv=qrot(q,[0,0,-1]); s=0
    for Rh in samples:
        sv=[sum(Rh[r][c]*bv[c] for c in range(3)) for r in range(3)]
        w=qrot(V,sv)
        s+=sum(w[i]*desired[i] for i in range(3))
    return s/len(samples)

# start from grid best, refine with random perturbation hill-climb
import random
random.seed(1)
best_q=[0.1294,0.8365,-0.483,0.2241]
best_s=score(best_q)
step=0.15
for it in range(4000):
    q=[best_q[i]+random.uniform(-step,step) for i in range(4)]
    q=norm(q)
    s=score(q)
    if s>best_s: best_s, best_q = s, q
    if it%1000==999: step*=0.5
print('refined score',round(best_s,4),'quat',[round(x,6) for x in best_q])
# blade dirs
bv=qrot(best_q,[0,0,-1])
for name,Rh in zip([f"s{i}" for i in range(len(samples))],samples): pass
q=best_q
for anim,ts in [('idle.glb',[0.5,1.5,3.0,5.0,7.0]),('walk.glb',[0.3,0.9]),('guard.glb',[0.5]),('cast.glb',[0.4]),('jump.glb',[0.4])]:
    for t in ts:
        Rh,_=hand_rot(base+anim,t)
        sv=[sum(Rh[r][c]*bv[c] for c in range(3)) for r in range(3)]
        w=qrot(V,sv)
        print(f"  {anim[:-4]} t={t}: blade={[round(x,2) for x in w]}")
