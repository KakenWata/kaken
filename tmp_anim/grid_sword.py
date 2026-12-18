import sys, math
sys.path.insert(0,'tmp_anim')
exec(open('tmp_anim/eval_sword.py').read().split("base=r'")[0])

base=r'assets/3d/player/animations/converted/'
samples=[]
for anim,ts in [('idle.glb',[i*0.5 for i in range(1,15)]),('walk.glb',[0.2,0.5,0.8]),('guard.glb',[0.5]),('cast.glb',[0.4]),('jump.glb',[0.4])]:
    for t in ts:
        try:
            Rh,_=hand_rot(base+anim,t)
            samples.append((anim[:-4]+'@'+str(t),Rh))
        except Exception as e: print('skip',anim,t,e)
print('samples',len(samples))

desired=norm([0,-0.35,-0.9])
best=None
for ay in [i*10-180 for i in range(37)]:
    for ax in [i*10-90 for i in range(19)]:
        q=qmul(qfrom_axis_angle([0,1,0],math.radians(ay)), qfrom_axis_angle([1,0,0],math.radians(ax)))
        bv=qrot(q,[0,0,-1])
        score=0; n=0
        for name,Rh in samples:
            sv=[sum(Rh[r][c]*bv[c] for c in range(3)) for r in range(3)]
            w=qrot(V,sv)
            score+=sum(w[i]*desired[i] for i in range(3)); n+=1
        score/=n
        if best is None or score>best[0]:
            best=(score,q,ay,ax)
print('best score',round(best[0],3),'ay',best[2],'ax',best[3],'quat',[round(x,4) for x in best[1]])
q=best[1]
for name,Rh in samples:
    bv=qrot(q,[0,0,-1])
    sv=[sum(Rh[r][c]*bv[c] for c in range(3)) for r in range(3)]
    w=qrot(V,sv)
    print(f"  {name}: blade={[round(x,2) for x in w]}")
