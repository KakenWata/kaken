import numpy as np, struct, json
exec(open('tmp_anim/sheath/calc.py').read().split("for name in ['Hips'")[0])

def qmul(a,b):
    ax,ay,az,aw=a; bx,by,bz,bw=b
    return np.array([aw*bx+ax*bw+ay*bz-az*by, aw*by-ax*bz+ay*bw+az*bx,
                     aw*bz+ax*by-ay*bx+az*bw, aw*bw-ax*bx-ay*by-az*bz])
def qconj(q): return np.array([-q[0],-q[1],-q[2],q[3]])
def qrot(q,v): return quat_to_mat(q)@np.array(v)
def mat_to_quat(m):
    t=np.trace(m)
    if t>0:
        s=np.sqrt(t+1)*2; return np.array([(m[2,1]-m[1,2])/s,(m[0,2]-m[2,0])/s,(m[1,0]-m[0,1])/s,s/4])
    i=np.argmax(np.diag(m))
    if i==0:
        s=np.sqrt(1+m[0,0]-m[1,1]-m[2,2])*2
        return np.array([s/4,(m[0,1]+m[1,0])/s,(m[0,2]+m[2,0])/s,(m[2,1]-m[1,2])/s])
    if i==1:
        s=np.sqrt(1+m[1,1]-m[0,0]-m[2,2])*2
        return np.array([(m[0,1]+m[1,0])/s,s/4,(m[1,2]+m[2,1])/s,(m[0,2]-m[2,0])/s])
    s=np.sqrt(1+m[2,2]-m[0,0]-m[1,1])*2
    return np.array([(m[0,2]+m[2,0])/s,(m[1,2]+m[2,1])/s,s/4,(m[1,0]-m[0,1])/s])

# sword_model_rotation (weapon.rs), xyzw
SWORD_Q = np.array([0.156, 0.820, -0.501, 0.229])
SWORD_Q = SWORD_Q/np.linalg.norm(SWORD_Q)
b_l = qrot(SWORD_Q, np.array([0,0,-1.]))   # blade dir in pivot space
g_l = qrot(SWORD_Q, np.array([1,0,0.]))    # guard axis in pivot space
print('blade_local', np.round(b_l,3), 'guard_local', np.round(g_l,3))
b_l/=np.linalg.norm(b_l); g_l/=np.linalg.norm(g_l)

# desired pose in ARMATURE space (character faces +Z, back = -Z, right hand = -X)
P = np.array([-0.10, 0.72, -0.13])          # grip on lower-right back
D = np.array([0.38, 0.82, -0.42]); D/=np.linalg.norm(D)   # blade up toward left shoulder
N = np.array([0,0,-1.])                     # back normal (out of chest)
g_w = np.cross(N, D); g_w/=np.linalg.norm(g_w)
t_w = np.cross(D, g_w)  # = D x g ; want columns [b g t] with b x g = t? check
# right-handed basis: columns b,g,t need b x g == t? For rotation matrix R=[b g t], R proper => t = b x g? Actually x col=b,y col=g,z col=t, proper iff b x g = t? det>0 iff (b x g)·t>0 => t parallel b x g.
t_w = np.cross(b_w if False else D, g_w)
M_dst = np.column_stack([D, g_w, t_w])
t_src = np.cross(b_l, g_l)
M_src = np.column_stack([b_l, g_l, t_src])
Q_des = M_dst @ M_src.T   # since M_src orthonormal, inv = T
# verify
print('blade check', np.round(Q_des@b_l,3), 'target', np.round(D,3))
print('guard check', np.round(Q_des@g_l,3), 'target', np.round(g_w,3))
Q_des_q = mat_to_quat(Q_des)
print('Q_des quat xyzw', np.round(Q_des_q,4))

# chest bind world rel armature
W_chest_arm = world_rel_armature(name2idx['Chest'])
R_chest = W_chest_arm[:3,:3]
# pivot_local_rot = R_chest^-1 * Q_des ; pivot_local_pos = R_chest^T*(P - chest_pos)
chest_pos = W_chest_arm[:3,3]
pl_pos = R_chest.T @ (P - chest_pos)
pl_rot = mat_to_quat(R_chest.T @ Q_des)
print('chest_pos_arm', np.round(chest_pos,4))
print('pivot_local pos', np.round(pl_pos,4))
print('pivot_local quat xyzw', np.round(pl_rot,4))

# sanity: resulting sword tip world pos (armature space): grip + blade_dir * 1.27
tip = P + D*1.27
print('grip arm', np.round(P,3), 'tip arm', np.round(tip,3))
