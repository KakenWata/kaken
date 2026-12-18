import sys, math
sys.path.insert(0,'/tmp')
from hand_anim import hand_world

def norm(v):
    l=math.sqrt(sum(x*x for x in v)) or 1
    return [x/l for x in v]
def qmul(a,b):
    ax,ay,az,aw=a; bx,by,bz,bw=b
    return [aw*bx+ax*bw+ay*bz-az*by, aw*by-ax*bz+ay*bw+az*bx,
            aw*bz+ax*by-ay*bx+az*bw, aw*bw-ax*bx-ay*by-az*bz]
def qrot(q,v):
    x,y,z,w=q
    cx=[y*v[2]-z*v[1], z*v[0]-x*v[2], x*v[1]-y*v[0]]
    cx2=[y*cx[2]-z*cx[1], z*cx[0]-x*cx[2], x*cx[1]-y*cx[0]]
    return [v[i]+2*(w*cx[i]+cx2[i]) for i in range(3)]
def qconj(q): return [-q[0],-q[1],-q[2],q[3]]
def qfrom_axis_angle(ax,ang):
    s=math.sin(ang/2); return norm([ax[0]*s,ax[1]*s,ax[2]*s,math.cos(ang/2)])
def qfrom_vec_pair(a,b):
    a=norm(a); b=norm(b)
    d=sum(a[i]*b[i] for i in range(3))
    if d>0.9999: return [0,0,0,1]
    if d<-0.9999:
        ax=[1,0,0] if abs(a[0])<0.9 else [0,1,0]
        c=[a[1]*ax[2]-a[2]*ax[1], a[2]*ax[0]-a[0]*ax[2], a[0]*ax[1]-a[1]*ax[0]]
        l=math.sqrt(sum(x*x for x in c)); ax=[x/l for x in c]
        return qfrom_axis_angle(ax,math.pi)
    c=[a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
    q=[c[0],c[1],c[2],1+d]
    return norm(q)

ARM_T=[0.0016083,-0.02752477,-0.24230832]
ARM_R=[0.16216345,-0.11740413,-0.019830104,0.979554]
armature_up=qrot(ARM_R,[0,1,0])
facing=qfrom_axis_angle([0,1,0],math.pi)
alignment=qfrom_vec_pair(armature_up,[0,1,0])
V=qmul(facing,alignment)

def hand_rot(anim,t):
    M,dur=hand_world(anim,t)
    cols=[]
    for c in range(3):
        v=[M[r][c] for r in range(3)]
        l=math.sqrt(sum(x*x for x in v)) or 1
        cols.append([x/l for x in v])
    Rh=[[cols[c][r] for c in range(3)] for r in range(3)]
    return Rh,[round(M[r][3],2) for r in range(3)]

def blade_world(anim,t,q):
    Rh,ht=hand_rot(anim,t)
    bv=qrot(q,[0,0,-1])
    sv=[sum(Rh[r][c]*bv[c] for c in range(3)) for r in range(3)]
    return qrot(V,sv),ht

def solve_for(anim,t,target_world):
    Rh,_=hand_rot(anim,t)
    fS=qrot(qconj(V),norm(target_world))
    target=[sum(Rh[c][r]*fS[c] for c in range(3)) for r in range(3)]
    target=norm(target)
    a=[0,0,-1]
    dot=max(-1,min(1,sum(a[i]*target[i] for i in range(3))))
    c=[a[1]*target[2]-a[2]*target[1], a[2]*target[0]-a[0]*target[2], a[0]*target[1]-a[1]*target[0]]
    cl=math.sqrt(sum(x*x for x in c))
    if cl<1e-6: return [0,0,0,1]
    ax=[x/cl for x in c]
    return qfrom_axis_angle(ax,math.acos(dot))

base=r'C:/Rust/kaken/assets/3d/player/animations/converted/'
tests=[('idle.glb',[0.5,1.5,3.0,5.0,7.0]),('walk.glb',[0.3,0.9]),('guard.glb',[0.5,1.0]),('cast.glb',[0.4]),('jump.glb',[0.3,0.6]),('roll.glb',[0.3])]

for tname,tw in [('fwd',(0,-0.1,-0.99)),('fwd_down',(0,-0.45,-0.89)),('down_fwd',(0,-0.75,-0.66)),('up',(0,0.3,-0.95))]:
    q=solve_for(base+'idle.glb',2.0,tw)
    print('=== target',tname,'quat=',[round(x,4) for x in q])
    for anim,ts in tests:
        for t in ts:
            try:
                w,ht=blade_world(base+anim,t,q)
                print(f"  {anim[:-4]} t={t}: blade={[round(x,2) for x in w]} handY={ht[1]}")
            except Exception as e: print('  ',anim,t,'ERR',e)

print('=== CURRENT identity rotation ===')
for anim,ts in tests:
    for t in ts:
        try:
            w,ht=blade_world(base+anim,t,[0,0,0,1])
            print(f"  {anim[:-4]} t={t}: blade={[round(x,2) for x in w]} handT={ht}")
        except Exception as e: print('  ',anim,t,'ERR',e)

# average required quat across idle samples for target fwd_down
qs=[]
for t in [0.5,1.0,1.5,2.0,3.0,4.0,5.0,6.0,7.0]:
    q=solve_for(base+'idle.glb',t,(0,-0.35,-0.9))
    if sum(x*y for x,y in zip(q,qs[0] if qs else q))<0 and qs: q=[-x for x in q]
    qs.append(q)
# align hemispheres to first
ref=qs[0]
qs=[[x if sum(a*b for a,b in zip(q,ref))>=0 else -x for x in q] for q in qs]
avg=norm([sum(q[i] for q in qs)/len(qs) for i in range(4)])
print('avg quat fwd_down=',[round(x,4) for x in avg])
for anim,ts in tests:
    for t in ts:
        w,ht=blade_world(base+anim,t,avg)
        print(f"  {anim[:-4]} t={t}: blade={[round(x,2) for x in w]}")
